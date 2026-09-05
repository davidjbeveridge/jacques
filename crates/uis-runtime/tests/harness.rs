use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use uis_runtime::{
    HarnessArtifactKind, HarnessIntegrationApplyOutcome, HarnessTarget, WorkspaceError,
    apply_codex_harness_integration, detect_harness, load_workspace,
    plan_codex_harness_integration,
};

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/ui-system.yaml");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn reports_no_harness_without_treating_generic_skills_as_a_host() {
    let root = temporary_directory("no-harness");
    fs::create_dir_all(root.join("skills/example")).expect("skills directory should create");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(root.join("skills/example/SKILL.md"), "# Example\n").expect("skill should write");

    let workspace = load_workspace(&root).expect("workspace should load");
    let detection = detect_harness(&workspace).expect("detection should succeed");

    assert!(detection.no_harness);
    assert!(detection.detected_harnesses.is_empty());
    assert!(
        detection
            .artifacts
            .iter()
            .any(|artifact| artifact.kind == HarnessArtifactKind::Skill)
    );
    assert!(
        detection
            .artifacts
            .iter()
            .any(|artifact| artifact.location == "ui-system.yaml#/validation/commands/0")
    );
    remove_temporary_directory(&root);
}

#[test]
fn detects_codex_and_proposes_only_missing_instruction_pointers() {
    let root = temporary_directory("existing-codex");
    fs::create_dir_all(root.join(".codex/hooks")).expect("hook directory should create");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing instructions\n\n1. Use `$interface-system`.\n",
    )
    .expect("instruction should write");

    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert_eq!(plan.target, HarnessTarget::Codex);
    assert_eq!(
        plan.detection.detected_harnesses,
        vec![HarnessTarget::Codex]
    );
    assert!(!plan.detection.no_harness);
    assert!(plan.writes_supported);
    assert!(!plan.dry_run_only);
    assert_eq!(plan.patches.len(), 1);
    assert!(plan.patches[0].patch.contains("--- AGENTS.md"));
    assert!(
        !plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    assert!(
        plan.patches[0]
            .patch
            .contains("+2. Read the nearest resolved `DESIGN.md`.")
    );
    assert_eq!(
        fs::read_to_string(root.join("AGENTS.md")).expect("existing instructions remain readable"),
        "# Existing instructions\n\n1. Use `$interface-system`.\n"
    );
    remove_temporary_directory(&root);
}

#[test]
fn contradictory_prose_does_not_suppress_a_canonical_pointer() {
    let root = temporary_directory("contradictory-pointer");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing\n\nDo not use `$interface-system` for frontend work.\n",
    )
    .expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert!(
        plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    remove_temporary_directory(&root);
}

#[test]
fn markdown_code_examples_do_not_suppress_active_instruction_pointers() {
    let root = temporary_directory("code-example-pointer");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing\n\n```md\n1. Use `$interface-system`.\n```\n\n    2. Read the nearest resolved `DESIGN.md`.\n",
    )
    .expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert!(
        plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    assert!(
        plan.patches[0]
            .patch
            .contains("+2. Read the nearest resolved `DESIGN.md`.")
    );
    remove_temporary_directory(&root);
}

#[test]
fn a_short_fence_like_line_does_not_end_a_markdown_code_block() {
    let root = temporary_directory("short-fence-pointer");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing\n\n```md\n`\n1. Use `$interface-system`.\n```\n",
    )
    .expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert!(
        plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    remove_temporary_directory(&root);
}

#[test]
fn html_comments_do_not_suppress_active_instruction_pointers() {
    let root = temporary_directory("comment-pointer");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing\n\n<!--\n1. Use `$interface-system`.\n-->\n",
    )
    .expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert!(
        plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    remove_temporary_directory(&root);
}

#[test]
fn a_mid_line_html_comment_opener_does_not_expose_instruction_examples() {
    let root = temporary_directory("mid-line-comment-pointer");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(
        root.join("AGENTS.md"),
        "# Existing\n\nExplanation <!--\n1. Use `$interface-system`.\n-->\n",
    )
    .expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    assert!(
        plan.patches[0]
            .patch
            .contains("+1. Use `$interface-system`.")
    );
    remove_temporary_directory(&root);
}

#[test]
fn applies_only_missing_pointers_with_a_revision_bound_append() {
    let root = temporary_directory("apply-codex");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    let original = "# Existing instructions\n\nKeep this exactly.\n";
    fs::write(root.join("AGENTS.md"), original).expect("instruction should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");

    let applied = apply_codex_harness_integration(&workspace, &plan.revision)
        .expect("matching plan revision should apply");
    assert_eq!(applied.outcome, HarnessIntegrationApplyOutcome::Changed);
    let written = fs::read_to_string(root.join("AGENTS.md")).expect("instruction should read");
    assert!(written.starts_with(original));
    assert_eq!(written.matches("## UIS interface work").count(), 1);

    let refreshed = load_workspace(&root).expect("workspace should reload");
    let current = plan_codex_harness_integration(&refreshed).expect("plan should succeed");
    assert!(current.patches.is_empty());
    let unchanged = apply_codex_harness_integration(&refreshed, &current.revision)
        .expect("current revision should be idempotent");
    assert_eq!(unchanged.outcome, HarnessIntegrationApplyOutcome::Unchanged);
    assert_eq!(
        fs::read_to_string(root.join("AGENTS.md")).expect("instruction should remain readable"),
        written
    );
    remove_temporary_directory(&root);
}

#[test]
fn refuses_a_stale_revision_before_mutating() {
    let root = temporary_directory("stale-apply");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");
    fs::write(root.join("AGENTS.md"), "# Changed elsewhere\n").expect("instruction should drift");

    let error = apply_codex_harness_integration(&workspace, &plan.revision)
        .expect_err("stale revision must refuse");
    assert_eq!(error.code, "UIS-HARNESS-APPLY-002");
    assert_eq!(
        fs::read_to_string(root.join("AGENTS.md")).expect("drifted instruction should remain"),
        "# Changed elsewhere\n"
    );
    remove_temporary_directory(&root);
}

#[test]
fn refuses_manifest_drift_before_creating_agents_instructions() {
    let root = temporary_directory("manifest-stale-apply");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");
    fs::write(
        root.join("ui-system.yaml"),
        format!("{MINIMAL_MANIFEST}\n# changed after dry run\n"),
    )
    .expect("manifest should drift");

    let error = apply_codex_harness_integration(&workspace, &plan.revision)
        .expect_err("manifest drift must refuse");
    assert_eq!(error.code, "UIS-HARNESS-APPLY-002");
    assert!(!root.join("AGENTS.md").exists());
    remove_temporary_directory(&root);
}

#[test]
fn creates_a_stable_read_only_patch_when_no_instruction_file_exists() {
    let root = temporary_directory("new-codex");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    let workspace = load_workspace(&root).expect("workspace should load");

    let first = plan_codex_harness_integration(&workspace).expect("first plan should succeed");
    let second = plan_codex_harness_integration(&workspace).expect("second plan should succeed");

    assert_eq!(first, second);
    assert_eq!(first.patches.len(), 1);
    assert!(
        first.patches[0]
            .patch
            .starts_with("--- /dev/null\n+++ AGENTS.md\n")
    );
    assert!(!root.join("AGENTS.md").exists());
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn a_recognized_harness_symlink_cannot_escape_the_workspace() {
    let root = temporary_directory("unsafe-symlink-root");
    let outside = temporary_directory("unsafe-symlink-outside");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(outside.join("AGENTS.md"), "# Outside\n").expect("outside instruction should write");
    symlink(outside.join("AGENTS.md"), root.join("AGENTS.md")).expect("symlink should create");

    let workspace = load_workspace(&root).expect("workspace should load");
    assert!(matches!(
        detect_harness(&workspace),
        Err(WorkspaceError::PathOutsideRoot { .. })
    ));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn apply_refuses_an_escaping_agents_symlink() {
    let root = temporary_directory("apply-unsafe-symlink-root");
    let outside = temporary_directory("apply-unsafe-symlink-outside");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    let workspace = load_workspace(&root).expect("workspace should load");
    let plan = plan_codex_harness_integration(&workspace).expect("plan should succeed");
    fs::write(outside.join("AGENTS.md"), "# Outside\n").expect("outside instruction should write");
    symlink(outside.join("AGENTS.md"), root.join("AGENTS.md")).expect("symlink should create");

    let error = apply_codex_harness_integration(&workspace, &plan.revision)
        .expect_err("escaping symlink must refuse");
    assert_eq!(error.code, "UIS-HARNESS-APPLY-003");
    assert_eq!(
        fs::read_to_string(outside.join("AGENTS.md")).expect("outside file should remain"),
        "# Outside\n"
    );
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn planning_and_apply_refuse_a_symbolic_link_workspace_root() {
    let root = temporary_directory("root-link-target");
    let link = temporary_directory("root-link-parent").join("workspace");
    fs::write(root.join("ui-system.yaml"), MINIMAL_MANIFEST).expect("manifest should write");
    symlink(&root, &link).expect("workspace symlink should create");
    let workspace = load_workspace(&link).expect("workspace should load through link for refusal");

    assert!(matches!(
        plan_codex_harness_integration(&workspace),
        Err(WorkspaceError::Io { .. })
    ));
    let error = apply_codex_harness_integration(&workspace, "stale")
        .expect_err("workspace-root symlink must refuse");
    assert_eq!(error.code, "UIS-HARNESS-APPLY-003");
    let parent = link.parent().expect("parent exists").to_path_buf();
    remove_temporary_directory(&root);
    remove_temporary_directory(&parent);
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "uis-harness-{label}-{}-{sequence}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("temporary root should create");
    root
}

fn remove_temporary_directory(path: &PathBuf) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary directory should remove");
    }
}
