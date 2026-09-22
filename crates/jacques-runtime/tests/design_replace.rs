use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};

use jacques_core::{DesignReplaceRequest, change_set_id, content_digest};
use jacques_runtime::{
    MANIFEST_FILE_NAME, ReadOnlyWorkspace, apply_design_replace, apply_review_bound_design_replace,
    load_workspace, plan_design_replace,
};
use jacques_types::OperationOutcome;

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const MINIMAL_DESIGN: &str = include_str!("../../../fixtures/minimal/DESIGN.md");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn planning_does_not_persist_and_apply_is_idempotent() {
    let root = workspace_fixture("plan-apply");
    let workspace = load_workspace(&root).expect("workspace should load");
    let requested = format!("{MINIMAL_DESIGN}\n\nThis change came from a reviewed plan.\n");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: requested.clone(),
    };

    let planned = plan_design_replace(&workspace, &request);

    assert_eq!(planned.outcome, OperationOutcome::Planned);
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design should remain readable"),
        MINIMAL_DESIGN
    );
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain its changeset");
    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Applied);
    assert_eq!(applied.evidence[0].status, "changed");
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("applied design should read"),
        requested
    );
    let repeated = apply_design_replace(&workspace, changeset);
    assert_eq!(repeated.outcome, OperationOutcome::Applied);
    assert_eq!(repeated.evidence[0].status, "unchanged");
    assert!(
        !root.join(".jacques/locks/apply.lock").exists(),
        "apply lock should be removed after the apply guard is released"
    );
    remove_temporary_directory(&root);
}

#[test]
fn drifted_document_is_not_overwritten() {
    let root = workspace_fixture("drift");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nPlanned content.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    let drifted = format!("{MINIMAL_DESIGN}\n\nIndependent local edit.\n");
    fs::write(root.join("DESIGN.md"), &drifted).expect("drifted document should write");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-002")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("drifted document should remain"),
        drifted
    );
    remove_temporary_directory(&root);
}

#[test]
fn tampered_or_undeclared_requests_cannot_write() {
    let root = workspace_fixture("tampered");
    let workspace = load_workspace(&root).expect("workspace should load");
    let undeclared = DesignReplaceRequest {
        path: "other.md".to_owned(),
        contents: MINIMAL_DESIGN.to_owned(),
    };

    let rejected = plan_design_replace(&workspace, &undeclared);

    assert_eq!(rejected.outcome, OperationOutcome::Invalid);
    assert!(rejected.changeset.is_none());
    assert!(
        rejected
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-001")
    );

    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nExpected plan content.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let mut tampered = planned.changeset.expect("plan should retain changeset");
    tampered.operations[0].contents.push_str("tampered");

    let applied = apply_design_replace(&workspace, &tampered);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-003")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("original design should remain"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[test]
fn review_bound_apply_rejects_empty_or_multiple_operations_before_indexing() {
    let root = workspace_fixture("review-bound-invalid-shape");
    let workspace = load_workspace(&root).expect("workspace should load");
    let planned = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: "DESIGN.md".to_owned(),
            contents: format!("{MINIMAL_DESIGN}\n\nReviewed content.\n"),
        },
    );
    let changeset = planned.changeset.expect("plan should retain a changeset");

    let mut empty = changeset.clone();
    empty.operations.clear();
    let empty_result = apply_review_bound_design_replace(
        ReadOnlyWorkspace::open(&root).expect("secure read workspace"),
        &empty,
        None,
    );
    assert_eq!(empty_result.outcome, OperationOutcome::Invalid);
    assert!(
        empty_result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-003")
    );

    let mut multiple = changeset;
    multiple.operations.push(multiple.operations[0].clone());
    let multiple_result = apply_review_bound_design_replace(
        ReadOnlyWorkspace::open(&root).expect("secure read workspace"),
        &multiple,
        None,
    );
    assert_eq!(multiple_result.outcome, OperationOutcome::Invalid);
    assert!(
        multiple_result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-003")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn review_bound_apply_writes_the_opened_root_after_its_name_is_replaced() {
    let root = workspace_fixture("review-bound-root-replacement");
    let moved = root.with_extension("moved");
    let outside = root.with_extension("outside");
    fs::create_dir_all(&outside).expect("outside root should create");
    fs::copy(root.join("jacques.yaml"), outside.join("jacques.yaml"))
        .expect("outside manifest should copy");
    fs::write(outside.join("DESIGN.md"), "# Outside\n").expect("outside design should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let changeset = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: "DESIGN.md".to_owned(),
            contents: format!("{MINIMAL_DESIGN}\n\nPinned descriptor write.\n"),
        },
    )
    .changeset
    .expect("plan should retain changeset");
    let reader = ReadOnlyWorkspace::open(&root).expect("reader should pin root");
    fs::rename(&root, &moved).expect("root should move");
    symlink(&outside, &root).expect("replacement root symlink should create");

    let applied = apply_review_bound_design_replace(reader, &changeset, None);
    assert_eq!(applied.outcome, OperationOutcome::Applied);
    assert!(
        fs::read_to_string(moved.join("DESIGN.md"))
            .expect("original root design should read")
            .contains("Pinned descriptor write.")
    );
    assert_eq!(
        fs::read_to_string(outside.join("DESIGN.md")).expect("outside design should read"),
        "# Outside\n"
    );
    fs::remove_file(&root).expect("replacement symlink should remove");
    remove_temporary_directory(&moved);
    remove_temporary_directory(&outside);
}

#[test]
fn self_consistent_invalid_plan_contents_are_revalidated_before_apply() {
    let root = workspace_fixture("self-consistent-invalid");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nExpected plan content.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let mut tampered = planned.changeset.expect("plan should retain changeset");
    tampered.operations[0].contents = "# Incomplete constitution\n".to_owned();
    tampered.operations[0].after_digest =
        content_digest(tampered.operations[0].contents.as_bytes());
    tampered.id = change_set_id(&tampered);

    let applied = apply_design_replace(&workspace, &tampered);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-007")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("original design should remain"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[test]
fn manifest_drift_after_planning_is_not_overwritten() {
    let root = workspace_fixture("manifest-drift");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nExpected plan content.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    fs::write(
        root.join(MANIFEST_FILE_NAME),
        format!("{MINIMAL_MANIFEST}\n# independently changed after planning\n"),
    )
    .expect("manifest drift should write");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-002")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("original design should remain"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[test]
fn concurrent_apply_lock_refuses_to_write() {
    let root = workspace_fixture("lock");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nLocked plan content.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    let lock_path = root.join(".jacques/locks/apply.lock");
    fs::create_dir_all(lock_path.parent().expect("lock parent should exist"))
        .expect("lock parent should create");
    fs::write(&lock_path, "another apply holds this lock\n").expect("lock should write");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-003")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("original design should remain"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[test]
fn stale_apply_lock_requires_manual_cleanup_before_a_fresh_plan_can_apply() {
    let root = workspace_fixture("stale-lock-manual-recovery");
    let requested = format!("{MINIMAL_DESIGN}\n\nRecovered plan content.\n");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: requested.clone(),
    };
    let workspace = load_workspace(&root).expect("workspace should load");
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    let lock_path = root.join(".jacques/locks/apply.lock");
    let state_path = root.join(".jacques");
    let locks_path = state_path.join("locks");
    fs::create_dir_all(lock_path.parent().expect("lock parent should exist"))
        .expect("lock parent should create");
    fs::set_permissions(&state_path, fs::Permissions::from_mode(0o700))
        .expect("runtime state directory should be private");
    fs::set_permissions(&locks_path, fs::Permissions::from_mode(0o700))
        .expect("runtime lock directory should be private");
    let stale_lock_contents = "stale apply lock requires explicit operator cleanup\n";
    fs::write(&lock_path, stale_lock_contents).expect("stale lock should write");

    let refused = apply_design_replace(&workspace, changeset);

    assert_eq!(refused.outcome, OperationOutcome::Invalid);
    assert!(
        refused
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-003")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("original design should remain"),
        MINIMAL_DESIGN
    );
    assert_eq!(
        fs::read_to_string(&lock_path).expect("stale lock should remain for manual recovery"),
        stale_lock_contents
    );

    fs::remove_file(&lock_path).expect("only the known stale apply lock should be removed");
    assert!(
        !lock_path.exists(),
        "manual recovery must remove exactly the stale apply lock before retrying"
    );

    let recovered_workspace = load_workspace(&root).expect("workspace should reload after cleanup");
    let recovered_plan = plan_design_replace(&recovered_workspace, &request);
    let recovered_changeset = recovered_plan
        .changeset
        .as_ref()
        .expect("fresh plan should retain changeset after manual cleanup");
    let recovered_apply = apply_design_replace(&recovered_workspace, recovered_changeset);

    assert_eq!(
        recovered_apply.outcome,
        OperationOutcome::Applied,
        "recovered apply should succeed: {recovered_apply:#?}"
    );
    assert_eq!(recovered_apply.evidence[0].status, "changed");
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("recovered design should read"),
        requested
    );
    assert!(
        !lock_path.exists(),
        "recovered apply should remove its lock after the apply guard is released"
    );
    remove_temporary_directory(&root);
}

#[test]
fn nonregular_declared_target_is_never_read_or_written() {
    let root = workspace_fixture("directory-target");
    fs::remove_file(root.join("DESIGN.md")).expect("declared design should remove");
    fs::create_dir(root.join("DESIGN.md")).expect("nonregular target should create");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: MINIMAL_DESIGN.to_owned(),
    };

    let planned = plan_design_replace(&workspace, &request);

    assert_eq!(planned.outcome, OperationOutcome::Invalid);
    assert!(
        planned
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-004")
    );
    assert!(root.join("DESIGN.md").is_dir());
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn apply_preserves_the_declared_document_permissions() {
    let root = workspace_fixture("permissions");
    let design_path = root.join("DESIGN.md");
    fs::set_permissions(&design_path, fs::Permissions::from_mode(0o640))
        .expect("fixture permissions should set");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nPermissions should persist.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Applied);
    assert_eq!(
        fs::metadata(&design_path)
            .expect("applied document metadata should read")
            .permissions()
            .mode()
            & 0o777,
        0o640
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn shared_workspace_root_refuses_to_write() {
    let root = workspace_fixture("shared-workspace-root");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o777))
        .expect("fixture root should be shared");
    let workspace = load_workspace(&root).expect("workspace should load");
    let planned = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: "DESIGN.md".to_owned(),
            contents: format!("{MINIMAL_DESIGN}\n\nThis must not persist.\n"),
        },
    );

    let applied = apply_design_replace(
        &workspace,
        planned
            .changeset
            .as_ref()
            .expect("plan should retain its changeset"),
    );

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-001")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn insecure_runtime_state_refuses_to_write() {
    let root = workspace_fixture("insecure-runtime-state");
    let state = root.join(".jacques");
    fs::create_dir_all(&state).expect("runtime state fixture should create");
    fs::set_permissions(&state, fs::Permissions::from_mode(0o777))
        .expect("runtime state fixture should be shared");
    let workspace = load_workspace(&root).expect("workspace should load");
    let planned = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: "DESIGN.md".to_owned(),
            contents: format!("{MINIMAL_DESIGN}\n\nThis must not persist.\n"),
        },
    );

    let applied = apply_design_replace(
        &workspace,
        planned
            .changeset
            .as_ref()
            .expect("plan should retain its changeset"),
    );

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-003")
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn shared_declared_target_refuses_to_write() {
    let root = workspace_fixture("shared-target");
    let design_path = root.join("DESIGN.md");
    fs::set_permissions(&design_path, fs::Permissions::from_mode(0o666))
        .expect("declared target should be shared");
    let workspace = load_workspace(&root).expect("workspace should load");
    let planned = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: "DESIGN.md".to_owned(),
            contents: format!("{MINIMAL_DESIGN}\n\nThis must not persist.\n"),
        },
    );

    let applied = apply_design_replace(
        &workspace,
        planned
            .changeset
            .as_ref()
            .expect("plan should retain its changeset"),
    );

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-001")
    );
    assert_eq!(
        fs::read_to_string(&design_path).expect("design should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn symbolic_link_target_is_never_planned_or_applied() {
    let root = workspace_fixture("symlink");
    let target = root.join("actual-design.md");
    fs::write(&target, MINIMAL_DESIGN).expect("actual design should write");
    fs::remove_file(root.join("DESIGN.md")).expect("declared design should remove");
    symlink(&target, root.join("DESIGN.md")).expect("declared design symlink should create");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nShould never be written.\n"),
    };

    let planned = plan_design_replace(&workspace, &request);

    assert_eq!(planned.outcome, OperationOutcome::Invalid);
    assert!(
        planned
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-004")
    );
    assert_eq!(
        fs::read_to_string(&target).expect("actual target should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn target_swapped_to_a_symbolic_link_after_planning_is_not_followed() {
    let root = workspace_fixture("apply-target-symlink");
    let external = temporary_directory("external-target");
    fs::create_dir_all(&external).expect("external directory should create");
    let external_target = external.join("DESIGN.md");
    fs::write(&external_target, MINIMAL_DESIGN).expect("external target should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nMust not reach external target.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    fs::remove_file(root.join("DESIGN.md")).expect("declared design should remove");
    symlink(&external_target, root.join("DESIGN.md")).expect("target symlink should create");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-001")
    );
    assert_eq!(
        fs::read_to_string(&external_target).expect("external target should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&external);
}

#[cfg(unix)]
#[test]
fn intermediate_directory_swapped_to_a_symbolic_link_after_planning_is_not_followed() {
    let root = temporary_directory("apply-parent-symlink");
    let external = temporary_directory("external-parent");
    fs::create_dir_all(root.join("docs")).expect("workspace docs should create");
    fs::create_dir_all(&external).expect("external directory should create");
    fs::write(
        root.join(MANIFEST_FILE_NAME),
        MINIMAL_MANIFEST.replace("    - DESIGN.md", "    - docs/DESIGN.md"),
    )
    .expect("manifest should write");
    fs::write(root.join("docs/DESIGN.md"), MINIMAL_DESIGN).expect("design should write");
    let external_target = external.join("DESIGN.md");
    fs::write(&external_target, MINIMAL_DESIGN).expect("external target should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let request = DesignReplaceRequest {
        path: "docs/DESIGN.md".to_owned(),
        contents: format!("{MINIMAL_DESIGN}\n\nMust not reach external parent.\n"),
    };
    let planned = plan_design_replace(&workspace, &request);
    let changeset = planned
        .changeset
        .as_ref()
        .expect("plan should retain changeset");
    fs::rename(root.join("docs"), root.join("docs-original"))
        .expect("original docs directory should move");
    symlink(&external, root.join("docs")).expect("parent symlink should create");

    let applied = apply_design_replace(&workspace, changeset);

    assert_eq!(applied.outcome, OperationOutcome::Invalid);
    assert!(
        applied
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-APPLY-001")
    );
    assert_eq!(
        fs::read_to_string(&external_target).expect("external target should remain readable"),
        MINIMAL_DESIGN
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&external);
}

fn workspace_fixture(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    fs::create_dir_all(&root).expect("fixture root should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(root.join("DESIGN.md"), MINIMAL_DESIGN).expect("design document should write");
    root
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "jacques-runtime-design-replace-{label}-{}-{sequence}",
        std::process::id()
    ))
}

fn remove_temporary_directory(path: &PathBuf) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary fixture should remove");
    }
}
