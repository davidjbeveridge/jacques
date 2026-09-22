use std::fs;
#[cfg(unix)]
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use rustix::fs::{FlockOperation, flock};
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};

use jacques_core::content_digest;
use jacques_runtime::{
    GENERATED_PRESENTATION_BINDINGS_FILE, GeneratedPresentationBindingsApplyOutcome,
    GeneratedPresentationBindingsInput, GeneratedPresentationBindingsRequest, MANIFEST_FILE_NAME,
    apply_generated_presentation_bindings, apply_generated_presentation_bindings_with_revalidation,
    load_workspace, plan_generated_presentation_bindings,
    validate_generated_presentation_bindings_plan,
};
use jacques_types::FileState;

const MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn missing_target_applies_atomically_and_is_idempotent() {
    let root = workspace_fixture("missing");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_generated_presentation_bindings(&workspace, &request())
        .expect("missing target should plan");

    let first =
        apply_generated_presentation_bindings(&workspace, &plan).expect("apply should work");
    assert_eq!(
        first.outcome,
        GeneratedPresentationBindingsApplyOutcome::Changed
    );
    let target = root
        .join("app/src/jacques")
        .join(GENERATED_PRESENTATION_BINDINGS_FILE);
    assert_eq!(
        fs::read_to_string(&target).expect("target should read"),
        ":root { --jacques-accent: #0e7490; }\n"
    );
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&target)
            .expect("metadata should read")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let repeated =
        apply_generated_presentation_bindings(&workspace, &plan).expect("repeat should work");
    assert_eq!(
        repeated.outcome,
        GeneratedPresentationBindingsApplyOutcome::Unchanged
    );
    validate_generated_presentation_bindings_plan(&workspace, &plan)
        .expect("the installed output should remain valid");
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn locked_revalidation_refusal_prevents_target_creation() {
    let root = workspace_fixture("revalidation-refusal");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan =
        plan_generated_presentation_bindings(&workspace, &request()).expect("plan should work");
    let error = apply_generated_presentation_bindings_with_revalidation(&workspace, &plan, || {
        Err("trusted host rejected rebuilt inputs".to_owned())
    })
    .expect_err("revalidation must refuse before write");
    assert_eq!(error.code, "JACQUES-GEN-APPLY-004");
    assert!(
        !root
            .join("app/src/jacques/jacques.presentation.generated.css")
            .exists()
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn held_valid_apply_lock_refuses_generated_css_without_staging_recovery() {
    let root = workspace_fixture("held-valid-apply-lock");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan =
        plan_generated_presentation_bindings(&workspace, &request()).expect("plan should work");
    let target = root
        .join("app/src/jacques")
        .join(GENERATED_PRESENTATION_BINDINGS_FILE);
    let lock_path = root.join(".jacques/locks/apply.lock");
    let state_path = root.join(".jacques");
    let locks_path = state_path.join("locks");
    fs::create_dir_all(lock_path.parent().expect("lock parent should exist"))
        .expect("lock parent should create");
    fs::set_permissions(&state_path, fs::Permissions::from_mode(0o700))
        .expect("runtime state directory should be private");
    fs::set_permissions(&locks_path, fs::Permissions::from_mode(0o700))
        .expect("lock directory should be private");
    let mut lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)
        .expect("lock marker should create");
    lock.write_all(b"jacques-apply-lock-v1\n")
        .expect("lock marker should write");
    lock.set_permissions(fs::Permissions::from_mode(0o600))
        .expect("lock marker should be private");
    flock(&lock, FlockOperation::NonBlockingLockExclusive).expect("lock should hold");

    let first_error = apply_generated_presentation_bindings(&workspace, &plan)
        .expect_err("held lock must refuse generated apply");
    assert_eq!(first_error.code, "JACQUES-GEN-APPLY-002");
    assert!(!target.exists());
    assert!(!root.join(".jacques/recovery/active-v1.json").exists());
    let second_error = apply_generated_presentation_bindings(&workspace, &plan)
        .expect_err("held lock must repeatedly refuse generated apply");
    assert_eq!(second_error, first_error);
    assert!(!target.exists());
    assert!(!root.join(".jacques/recovery/active-v1.json").exists());

    drop(lock);
    let applied = apply_generated_presentation_bindings(&workspace, &plan)
        .expect("released lock should allow the unchanged plan");
    assert_eq!(
        applied.outcome,
        GeneratedPresentationBindingsApplyOutcome::Changed
    );
    assert_eq!(
        fs::read_to_string(&target).expect("generated target should read"),
        ":root { --jacques-accent: #0e7490; }\n"
    );
    remove_temporary_directory(&root);
}

#[test]
fn tampered_plan_and_registry_or_target_drift_are_rejected() {
    let root = workspace_fixture("drift");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan =
        plan_generated_presentation_bindings(&workspace, &request()).expect("plan should work");
    let mut tampered = plan.clone();
    tampered.css.push_str("/* tampered */");
    assert_eq!(
        validate_generated_presentation_bindings_plan(&workspace, &tampered)
            .expect_err("tampered plan should fail")
            .code,
        "JACQUES-GEN-APPLY-001"
    );
    fs::write(
        root.join("presentation-registry.yaml"),
        format!("{REGISTRY}\n# drift\n"),
    )
    .expect("registry should drift");
    assert_eq!(
        apply_generated_presentation_bindings(&workspace, &plan)
            .expect_err("registry drift should fail")
            .code,
        "JACQUES-GEN-APPLY-004"
    );
    fs::write(root.join("presentation-registry.yaml"), REGISTRY).expect("registry should restore");
    fs::write(root.join("app/src/main.ts"), "export {};\n").expect("adapter input should drift");
    assert_eq!(
        validate_generated_presentation_bindings_plan(&workspace, &plan)
            .expect_err("adapter input drift should invalidate the plan")
            .code,
        "JACQUES-GEN-PLAN-003"
    );
    assert_eq!(
        apply_generated_presentation_bindings(&workspace, &plan)
            .expect_err("adapter input drift should fail secure apply")
            .code,
        "JACQUES-GEN-APPLY-004"
    );
    fs::write(
        root.join("app/src/main.ts"),
        "import './jacques.presentation.generated.css';\n",
    )
    .expect("adapter input should restore");
    fs::write(root.join("app/src/main.js"), "export {};\n")
        .expect("previously absent adapter input should appear");
    assert_eq!(
        validate_generated_presentation_bindings_plan(&workspace, &plan)
            .expect_err("a required-absent adapter input must invalidate the plan")
            .code,
        "JACQUES-GEN-PLAN-003"
    );
    assert_eq!(
        apply_generated_presentation_bindings(&workspace, &plan)
            .expect_err("a required-absent adapter input must fail secure apply")
            .code,
        "JACQUES-GEN-APPLY-004"
    );
    fs::remove_file(root.join("app/src/main.js"))
        .expect("previously absent adapter input should remove");
    fs::write(
        root.join("app/src/jacques")
            .join(GENERATED_PRESENTATION_BINDINGS_FILE),
        "independent\n",
    )
    .expect("target should drift");
    assert_eq!(
        validate_generated_presentation_bindings_plan(&workspace, &plan)
            .expect_err("target drift should invalidate the plan")
            .code,
        "JACQUES-GEN-APPLY-004"
    );
    assert_eq!(
        apply_generated_presentation_bindings(&workspace, &plan)
            .expect_err("target drift should fail")
            .code,
        "JACQUES-GEN-APPLY-004"
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn symbolic_link_target_is_refused_without_following_it() {
    let root = workspace_fixture("symlink");
    let external = temporary_directory("external");
    fs::create_dir_all(&external).expect("external root should create");
    let external_target = external.join(GENERATED_PRESENTATION_BINDINGS_FILE);
    fs::write(&external_target, "outside\n").expect("external target should write");
    symlink(
        &external_target,
        root.join("app/src/jacques")
            .join(GENERATED_PRESENTATION_BINDINGS_FILE),
    )
    .expect("target symlink should create");
    let workspace = load_workspace(&root).expect("workspace should load");

    let error = plan_generated_presentation_bindings(&workspace, &request())
        .expect_err("symlink must fail planning");
    assert_eq!(error.code, "JACQUES-GEN-PLAN-003");
    assert_eq!(
        fs::read_to_string(&external_target).expect("external target should remain"),
        "outside\n"
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&external);
}

#[cfg(unix)]
#[test]
fn symbolic_link_generated_root_is_refused_without_following_it() {
    let root = workspace_fixture("parent-symlink");
    let external = temporary_directory("external-parent");
    fs::create_dir_all(&external).expect("external root should create");
    let external_target = external.join(GENERATED_PRESENTATION_BINDINGS_FILE);
    fs::write(&external_target, "outside parent\n").expect("external target should write");
    fs::remove_dir(root.join("app/src/jacques")).expect("generated root should remove");
    symlink(&external, root.join("app/src/jacques")).expect("generated-root symlink should create");
    let workspace = load_workspace(&root).expect("workspace should load");

    let error = plan_generated_presentation_bindings(&workspace, &request())
        .expect_err("generated-root symlink must fail planning");
    assert_eq!(error.code, "JACQUES-GEN-PLAN-003");
    assert_eq!(
        fs::read_to_string(&external_target).expect("external target should remain"),
        "outside parent\n"
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&external);
}

#[cfg(unix)]
#[test]
fn symbolic_link_adapter_input_is_refused_without_following_it() {
    let root = workspace_fixture("input-symlink");
    let external = temporary_directory("external-input");
    fs::create_dir_all(&external).expect("external root should create");
    let external_input = external.join("main.ts");
    fs::write(
        &external_input,
        "import './jacques.presentation.generated.css';\n",
    )
    .expect("external input should write");
    fs::remove_file(root.join("app/src/main.ts")).expect("local input should remove");
    symlink(&external_input, root.join("app/src/main.ts")).expect("input symlink should create");
    let workspace = load_workspace(&root).expect("workspace should load");

    let error = plan_generated_presentation_bindings(&workspace, &request())
        .expect_err("adapter input symlink must fail planning");
    assert_eq!(error.code, "JACQUES-GEN-PLAN-003");
    assert_eq!(
        fs::read_to_string(&external_input).expect("external input should remain"),
        "import './jacques.presentation.generated.css';\n"
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&external);
}

#[test]
fn wrong_owner_or_unsafe_root_never_authorizes_a_target() {
    let root = workspace_fixture("owner");
    fs::write(
        root.join(MANIFEST_FILE_NAME),
        MANIFEST.replace("owner: web", "owner: other"),
    )
    .expect("manifest should change");
    let workspace = load_workspace(&root).expect("workspace should load");
    assert_eq!(
        plan_generated_presentation_bindings(&workspace, &request())
            .expect_err("wrong owner must fail")
            .code,
        "JACQUES-GEN-PLAN-001"
    );
    fs::write(
        root.join(MANIFEST_FILE_NAME),
        MANIFEST.replace("path: app/src/jacques", "path: ../escape"),
    )
    .expect("manifest should change");
    let workspace = load_workspace(&root).expect("workspace should load");
    assert_eq!(
        plan_generated_presentation_bindings(&workspace, &request())
            .expect_err("unsafe root must fail")
            .code,
        "JACQUES-GEN-PLAN-001"
    );
    remove_temporary_directory(&root);
}

fn request() -> GeneratedPresentationBindingsRequest {
    let inputs = vec![
        GeneratedPresentationBindingsInput {
            path: "app/src/main.js".to_owned(),
            state: FileState::Absent,
        },
        GeneratedPresentationBindingsInput {
            path: "app/src/main.ts".to_owned(),
            state: FileState::Digest {
                sha256: content_digest(b"import './jacques.presentation.generated.css';\n"),
            },
        },
    ];
    GeneratedPresentationBindingsRequest {
        surface_id: "web".to_owned(),
        adapter_id: "jacques/react-css-modules".to_owned(),
        adapter_version: "^0.1".to_owned(),
        registry_digest: content_digest(REGISTRY.as_bytes()),
        input_digest: content_digest(
            &serde_json::to_vec(&inputs).expect("input states should serialize"),
        ),
        inputs,
        target_filename: "jacques.presentation.generated.css".to_owned(),
        css: ":root { --jacques-accent: #0e7490; }\n".to_owned(),
    }
}

fn workspace_fixture(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    fs::create_dir_all(root.join("app/src/jacques")).expect("generated root should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MANIFEST).expect("manifest should write");
    fs::write(root.join("presentation-registry.yaml"), REGISTRY).expect("registry should write");
    fs::write(
        root.join("app/src/main.ts"),
        "import './jacques.presentation.generated.css';\n",
    )
    .expect("adapter input should write");
    root
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "jacques-runtime-generated-bindings-{label}-{}-{sequence}",
        std::process::id()
    ))
}

fn remove_temporary_directory(path: &PathBuf) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary fixture should remove");
    }
}
