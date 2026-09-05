#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rustix::fs::{FlockOperation, flock};
use uis_core::{
    MigrationDocumentKind, MigrationInputDocument, MigrationRequest,
    STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION, StructuralMigrationInputV1_1, content_digest,
};
use uis_runtime::{
    MigrationApplyOutcome, MigrationRecoveryOutcome, ReadOnlyWorkspace,
    apply_v1_0_to_v1_1_migration, build_descriptor_bound_v1_0_to_v1_1_migration_plan,
    load_v1_0_to_v1_1_migration_plan, persist_v1_0_to_v1_1_migration_plan,
    recover_v1_0_to_v1_1_migration,
};

const MANIFEST_V1_0: &str = include_str!("../../../fixtures/minimal/ui-system.yaml");
const LOCKFILE_V1_0: &str = include_str!("../../../fixtures/minimal/ui-system.lock.json");
const REGISTRY_V1_0: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
const REGISTRY_V1_1: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const BRAND_V1_1: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");

static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn descriptor_bound_planning_is_read_only_and_binds_every_live_input() {
    let root = fixture("read-only");
    let request = request();
    assert_ne!(
        REGISTRY_V1_0, REGISTRY_V1_1,
        "the source registry is historical material, while the live registry is the target input"
    );
    let plan = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        &request,
    );
    assert!(plan.is_valid(), "{:#?}", plan.report.diagnostics());
    assert!(
        !root.join(".ui-system").exists(),
        "planning must not create state"
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.yaml")).unwrap(),
        MANIFEST_V1_0
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.lock.json")).unwrap(),
        LOCKFILE_V1_0
    );
    remove(&root);
}

#[test]
fn descriptor_bound_planning_refuses_live_source_and_auxiliary_drift() {
    let root = fixture("drift");
    let request = request();
    fs::write(
        root.join("ui-system.lock.json"),
        format!("{LOCKFILE_V1_0}\n"),
    )
    .unwrap();
    let lockfile_refusal = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(&root).unwrap(),
        &request,
    );
    assert_eq!(
        lockfile_refusal.report.diagnostics()[0].code,
        "UIS-MIGRATION-RUNTIME-004"
    );

    fs::write(root.join("ui-system.lock.json"), LOCKFILE_V1_0).unwrap();
    fs::write(
        root.join("presentation-registry.yaml"),
        format!("{REGISTRY_V1_1}\n"),
    )
    .unwrap();
    let auxiliary_refusal = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(&root).unwrap(),
        &request,
    );
    assert_eq!(
        auxiliary_refusal.report.diagnostics()[0].code,
        "UIS-MIGRATION-RUNTIME-005"
    );
    assert!(!root.join(".ui-system").exists());
    remove(&root);
}

#[test]
fn private_migration_plan_store_is_idempotent_and_refuses_bad_paths_or_tampering() {
    let root = fixture("plan-store");
    let plan = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(&root).unwrap(),
        &request(),
    )
    .plan
    .expect("fixture should plan");
    let first = persist_v1_0_to_v1_1_migration_plan(ReadOnlyWorkspace::open(&root).unwrap(), &plan)
        .expect("plan should persist");
    let second =
        persist_v1_0_to_v1_1_migration_plan(ReadOnlyWorkspace::open(&root).unwrap(), &plan)
            .expect("same plan should be idempotent");
    assert_eq!(first, second);
    let path = first.path.expect("private path");
    assert_eq!(
        load_v1_0_to_v1_1_migration_plan(&ReadOnlyWorkspace::open(&root).unwrap(), &path)
            .unwrap()
            .0,
        plan
    );
    assert!(
        load_v1_0_to_v1_1_migration_plan(
            &ReadOnlyWorkspace::open(&root).unwrap(),
            "plans/nope.json"
        )
        .is_err()
    );
    fs::write(root.join(&path), b"{}").unwrap();
    assert!(
        load_v1_0_to_v1_1_migration_plan(&ReadOnlyWorkspace::open(&root).unwrap(), &path).is_err()
    );
    remove(&root);
}

#[test]
fn persisted_plan_applies_the_fixed_pair_after_rechecking_live_inputs() {
    let root = fixture("apply");
    let plan = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(&root).unwrap(),
        &request(),
    )
    .plan
    .unwrap();
    let artifact =
        persist_v1_0_to_v1_1_migration_plan(ReadOnlyWorkspace::open(&root).unwrap(), &plan)
            .unwrap();
    let applied = apply_v1_0_to_v1_1_migration(&root, artifact.path.as_deref().unwrap()).unwrap();
    assert_eq!(applied.outcome, MigrationApplyOutcome::Applied);
    assert_eq!(
        applied.changed_files,
        ["ui-system.lock.json", "ui-system.yaml"]
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.lock.json")).unwrap(),
        plan.operations[0].after_contents
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.yaml")).unwrap(),
        plan.operations[1].after_contents
    );
    remove(&root);
}

#[test]
fn recovery_rolls_back_a_lockfile_only_partial_apply_then_allows_reapply() {
    let root = fixture("recover-lockfile-only");
    let (plan, artifact_path) = persisted_plan(&root);
    fs::write(
        root.join("ui-system.lock.json"),
        &plan.operations[0].after_contents,
    )
    .unwrap();
    write_migration_journal(&root, &plan, 1);

    assert_eq!(
        recover_v1_0_to_v1_1_migration(&root).unwrap(),
        MigrationRecoveryOutcome::RolledBackLockfile
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.lock.json")).unwrap(),
        plan.operations[0].before_contents
    );
    assert_eq!(
        fs::read_to_string(root.join("ui-system.yaml")).unwrap(),
        plan.operations[1].before_contents
    );
    assert!(!migration_journal_path(&root).exists());

    assert_eq!(
        apply_v1_0_to_v1_1_migration(&root, &artifact_path)
            .unwrap()
            .outcome,
        MigrationApplyOutcome::Applied
    );
    remove(&root);
}

#[test]
fn recovery_cleans_committed_pair_without_mutating_targets() {
    let root = fixture("recover-committed");
    let (plan, _) = persisted_plan(&root);
    for operation in &plan.operations {
        fs::write(root.join(&operation.path), &operation.after_contents).unwrap();
    }
    write_migration_journal(&root, &plan, 2);
    let targets_before = target_contents(&root);

    assert_eq!(
        recover_v1_0_to_v1_1_migration(&root).unwrap(),
        MigrationRecoveryOutcome::ReconciledCommitted
    );
    assert_eq!(target_contents(&root), targets_before);
    assert!(!migration_journal_path(&root).exists());
    remove(&root);
}

#[test]
fn recovery_refuses_ambiguous_pair_without_overwriting_or_removing_evidence() {
    let root = fixture("recover-ambiguous");
    let (plan, _) = persisted_plan(&root);
    fs::write(
        root.join("ui-system.lock.json"),
        &plan.operations[0].after_contents,
    )
    .unwrap();
    fs::write(
        root.join("ui-system.yaml"),
        &plan.operations[1].after_contents,
    )
    .unwrap();
    write_migration_journal(&root, &plan, 0);
    let targets_before = target_contents(&root);
    let journal_before = fs::read(migration_journal_path(&root)).unwrap();

    assert_eq!(
        recover_v1_0_to_v1_1_migration(&root).unwrap(),
        MigrationRecoveryOutcome::ConflictNoOverwrite
    );
    assert_eq!(target_contents(&root), targets_before);
    assert_eq!(
        fs::read(migration_journal_path(&root)).unwrap(),
        journal_before
    );
    remove(&root);
}

#[test]
fn recovery_preserves_a_progress_marked_journal_when_both_targets_are_before() {
    let root = fixture("recover-progress-before");
    let (plan, _) = persisted_plan(&root);
    write_migration_journal(&root, &plan, 1);
    let targets_before = target_contents(&root);
    let journal_before = fs::read(migration_journal_path(&root)).unwrap();

    assert_eq!(
        recover_v1_0_to_v1_1_migration(&root).unwrap(),
        MigrationRecoveryOutcome::ConflictNoOverwrite
    );
    assert_eq!(target_contents(&root), targets_before);
    assert_eq!(
        fs::read(migration_journal_path(&root)).unwrap(),
        journal_before
    );
    remove(&root);
}

#[test]
fn recovery_refuses_drifted_target_without_overwriting_or_removing_evidence() {
    let root = fixture("recover-drifted");
    let (plan, _) = persisted_plan(&root);
    fs::write(
        root.join("ui-system.lock.json"),
        "unrelated lockfile drift\n",
    )
    .unwrap();
    write_migration_journal(&root, &plan, 1);
    let targets_before = target_contents(&root);
    let journal_before = fs::read(migration_journal_path(&root)).unwrap();

    assert_eq!(
        recover_v1_0_to_v1_1_migration(&root).unwrap(),
        MigrationRecoveryOutcome::ConflictNoOverwrite
    );
    assert_eq!(target_contents(&root), targets_before);
    assert_eq!(
        fs::read(migration_journal_path(&root)).unwrap(),
        journal_before
    );
    remove(&root);
}

#[test]
fn held_apply_lock_blocks_migration_without_changing_targets() {
    let root = fixture("held-lock");
    let (_, artifact_path) = persisted_plan(&root);
    let targets_before = target_contents(&root);
    let lock_path = root.join(".ui-system/locks/apply.lock");
    fs::create_dir_all(lock_path.parent().unwrap()).unwrap();
    let mut lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)
        .unwrap();
    lock.write_all(b"uis-apply-lock-v1\n").unwrap();
    lock.set_permissions(fs::Permissions::from_mode(0o600))
        .unwrap();
    flock(&lock, FlockOperation::NonBlockingLockExclusive).unwrap();

    assert!(apply_v1_0_to_v1_1_migration(&root, &artifact_path).is_err());
    assert_eq!(target_contents(&root), targets_before);
    assert!(!migration_journal_path(&root).exists());
    drop(lock);
    remove(&root);
}

fn request() -> MigrationRequest {
    let target = MANIFEST_V1_0
        .replacen("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"", 1)
        .replacen("design:\n", "repositories:\n  - id: design-local\n    role: design-system\n    topology: monorepo\n    location:\n      type: workspace\n      path: packages/design\nsystems:\n  - id: primitives\n    kind: design-contract\n    version: 0.1.0\n    repository: design-local\n    location:\n      type: workspace\n      path: packages/design/contracts\ndesign:\n", 1)
        .replacen("  registry: presentation-registry.yaml\n", "  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml\n", 1)
        .replacen("    capabilityProfile: web-default\n", "    capabilityProfile: web-default\n    consumes:\n      - system: primitives\n        version: ^0.1\n", 1);
    MigrationRequest {
        document_kind: MigrationDocumentKind::Lockfile,
        source: LOCKFILE_V1_0.to_owned(),
        expected_input_digest: content_digest(LOCKFILE_V1_0.as_bytes()),
        target_schema_version: "1.1".to_owned(),
        structural_v1_1: Some(StructuralMigrationInputV1_1 {
            schema_version: STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION.to_owned(),
            source_manifest: input("ui-system.yaml", MANIFEST_V1_0),
            target_manifest: input("ui-system.yaml", &target),
            source_registry: Some(input("presentation-registry.yaml", REGISTRY_V1_0)),
            registry: Some(input("presentation-registry.yaml", REGISTRY_V1_1)),
            brand_snapshot: Some(input("brand-snapshot.yaml", BRAND_V1_1)),
        }),
    }
}

fn input(path: &str, contents: &str) -> MigrationInputDocument {
    MigrationInputDocument {
        path: path.to_owned(),
        contents: contents.to_owned(),
        expected_digest: content_digest(contents.as_bytes()),
    }
}

fn persisted_plan(root: &Path) -> (uis_core::MigrationPlanV1_0ToV1_1, String) {
    let plan = build_descriptor_bound_v1_0_to_v1_1_migration_plan(
        &ReadOnlyWorkspace::open(root).unwrap(),
        &request(),
    )
    .plan
    .unwrap();
    let artifact =
        persist_v1_0_to_v1_1_migration_plan(ReadOnlyWorkspace::open(root).unwrap(), &plan).unwrap();
    (plan, artifact.path.unwrap())
}

fn target_contents(root: &Path) -> (String, String) {
    (
        fs::read_to_string(root.join("ui-system.lock.json")).unwrap(),
        fs::read_to_string(root.join("ui-system.yaml")).unwrap(),
    )
}

fn migration_journal_path(root: &Path) -> PathBuf {
    root.join(".ui-system/migration-recovery/active-v1.json")
}

fn write_migration_journal(root: &Path, plan: &uis_core::MigrationPlanV1_0ToV1_1, progress: usize) {
    let operations = plan
        .operations
        .iter()
        .enumerate()
        .map(|(index, operation)| MigrationJournalOperation {
            path: operation.path.clone(),
            before: operation.before_contents.clone(),
            before_sha256: operation.before_digest.clone(),
            after: operation.after_contents.clone(),
            after_sha256: operation.after_digest.clone(),
            temporary_basename: format!(
                ".uis-migration-apply-v1-{}-{index}",
                plan.id.strip_prefix("sha256:").unwrap()
            ),
        })
        .collect();
    let journal = MigrationJournal {
        schema_version: "uis-migration-apply-recovery/v1",
        plan_id: &plan.id,
        operations,
        progress,
    };
    let mut bytes = serde_json::to_string_pretty(&journal).unwrap().into_bytes();
    bytes.push(b'\n');
    let path = migration_journal_path(root);
    let recovery = path.parent().unwrap();
    fs::create_dir_all(recovery).unwrap();
    fs::set_permissions(recovery, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(&path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MigrationJournal<'a> {
    schema_version: &'a str,
    plan_id: &'a str,
    operations: Vec<MigrationJournalOperation>,
    progress: usize,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MigrationJournalOperation {
    path: String,
    before: String,
    before_sha256: String,
    after: String,
    after_sha256: String,
    temporary_basename: String,
}

fn fixture(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "uis-runtime-migration-{label}-{}-{}",
        std::process::id(),
        TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("ui-system.yaml"), MANIFEST_V1_0).unwrap();
    fs::write(root.join("ui-system.lock.json"), LOCKFILE_V1_0).unwrap();
    fs::write(root.join("presentation-registry.yaml"), REGISTRY_V1_1).unwrap();
    fs::write(root.join("brand-snapshot.yaml"), BRAND_V1_1).unwrap();
    root
}

fn remove(path: &Path) {
    fs::remove_dir_all(path).unwrap();
}
