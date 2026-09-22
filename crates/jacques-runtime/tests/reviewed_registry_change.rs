use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jacques_core::{
    PresentationRegistryValueChangeRequest, content_digest,
    plan_presentation_registry_value_change, presentation_registry_value_change_plan_id,
    validate_manifest_yaml, validate_presentation_registry_yaml,
};
use jacques_runtime::{
    PreviewAccess, PreviewChange, PreviewSession, PreviewSessionOpen, ReadOnlyWorkspace,
    ReviewedPresentationRegistryChange, ReviewedPresentationRegistryChangeApplyOutcome,
    ReviewedPresentationRegistryChangeConfirmation, ReviewedPresentationRegistryChangeRequest,
    ReviewedPresentationRegistryPreviewApplyError,
    persist_review_bound_presentation_registry_value_change_plan,
};
use jacques_types::ChangePlanMaterial;
use sha2::{Digest, Sha256};

const MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const DESIGN: &str = include_str!("../../../fixtures/minimal/DESIGN.md");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
const PACKET: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml");

static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn reviewed_registry_value_change_applies_once_and_is_idempotent() {
    let root = workspace_fixture("reviewed-registry-change");
    let plan = registry_value_plan(&root, "#fefefe");
    let artifact = persist_review_bound_presentation_registry_value_change_plan(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        &plan,
    )
    .expect("private plan should persist");
    let plan_path = artifact.path.expect("private plan path");
    write_accepted_review_evidence(&root, &plan_path);

    let capability = ReviewedPresentationRegistryChange::open(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        ReviewedPresentationRegistryChangeRequest {
            plan_file: plan_path.clone(),
            review_evidence: "review-evidence.yaml".to_owned(),
        },
    )
    .expect("accepted review should open one capability");
    assert_eq!(
        capability.summary().target_path,
        "presentation-registry.yaml"
    );
    assert_eq!(capability.summary().variable_id, "color.canvas");
    assert_eq!(capability.summary().mode, "light");
    assert_eq!(capability.summary().before_value, "#ffffff");
    assert_eq!(capability.summary().after_value, "#fefefe");

    let changed = capability.apply().expect("apply should complete");
    assert_eq!(
        changed.outcome(),
        ReviewedPresentationRegistryChangeApplyOutcome::Changed
    );
    assert!(changed.restart_required());
    assert_eq!(
        fs::read_to_string(root.join("presentation-registry.yaml")).expect("registry should read"),
        plan.operation.contents
    );
    let repeated = capability.apply().expect("repeat should complete");
    assert_eq!(
        repeated.outcome(),
        ReviewedPresentationRegistryChangeApplyOutcome::Unchanged
    );
    assert!(!repeated.restart_required());
    assert!(
        !root.join(".jacques/locks/apply.lock").exists(),
        "the apply lock must be released"
    );
    remove_temporary_directory(&root);
}

#[test]
fn reviewed_registry_value_change_uses_one_exact_preview_bound_apply_seam() {
    let root = workspace_fixture("reviewed-registry-preview-apply");
    let plan = registry_value_plan(&root, "#fefefe");
    let artifact = persist_review_bound_presentation_registry_value_change_plan(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        &plan,
    )
    .expect("private plan should persist");
    let plan_path = artifact.path.expect("private plan path");
    write_accepted_review_evidence(&root, &plan_path);
    let capability = ReviewedPresentationRegistryChange::open(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        ReviewedPresentationRegistryChangeRequest {
            plan_file: plan_path,
            review_evidence: "review-evidence.yaml".to_owned(),
        },
    )
    .expect("accepted review should open one capability");
    let summary = capability.summary();
    let confirmation = ReviewedPresentationRegistryChangeConfirmation {
        plan_id: summary.plan_id.clone(),
        target_path: summary.target_path.clone(),
        variable_id: summary.variable_id.clone(),
        mode: summary.mode.clone(),
        before_digest: summary.before_digest.clone(),
        after_digest: summary.after_digest.clone(),
    };
    let registry = validate_presentation_registry_yaml(REGISTRY)
        .registry
        .expect("fixture registry should validate");
    let preview = PreviewSession::open(PreviewSessionOpen {
        access: PreviewAccess {
            workspace_id: "private-workspace".to_owned(),
            worktree_id: "private-worktree".to_owned(),
            session_id: "private-session".to_owned(),
            expected_revision: "private-revision".to_owned(),
        },
        registry,
        initial_mode: Some("light".to_owned()),
        initial_profile: None,
    })
    .expect("preview should open");

    assert!(matches!(
        capability.apply_if_matching_preview(&preview, &confirmation),
        Err(ReviewedPresentationRegistryPreviewApplyError::PreviewMismatch)
    ));
    let mut incorrect = confirmation.clone();
    incorrect.mode = "dark".to_owned();
    assert!(matches!(
        capability.apply_if_matching_preview(&preview, &incorrect),
        Err(ReviewedPresentationRegistryPreviewApplyError::ConfirmationRefused)
    ));
    assert!(matches!(
        capability.apply_if_matching_mcp_preview(
            &preview,
            "sha256:not-the-reviewed-plan",
            &confirmation.variable_id,
            &confirmation.mode,
            &confirmation.before_digest,
            &confirmation.after_digest,
        ),
        Err(ReviewedPresentationRegistryPreviewApplyError::ConfirmationRefused)
    ));
    assert_eq!(
        fs::read_to_string(root.join("presentation-registry.yaml")).expect("registry should read"),
        REGISTRY
    );

    preview
        .apply(PreviewChange::SetVariable {
            variable_id: confirmation.variable_id.clone(),
            value: "#fefefe".to_owned(),
        })
        .expect("exact preview should apply");
    let response = capability
        .apply_if_matching_mcp_preview(
            &preview,
            &confirmation.plan_id,
            &confirmation.variable_id,
            &confirmation.mode,
            &confirmation.before_digest,
            &confirmation.after_digest,
        )
        .expect("exact preview and confirmation should apply reviewed source");
    assert_eq!(
        response.outcome,
        ReviewedPresentationRegistryChangeApplyOutcome::Changed
    );
    assert!(response.restart_required);
    assert!(
        !preview.is_available(),
        "changed source must close preview before returning"
    );
    assert_eq!(
        fs::read_to_string(root.join("presentation-registry.yaml")).expect("registry should read"),
        plan.operation.contents
    );
    remove_temporary_directory(&root);
}

#[test]
fn reviewed_registry_value_change_refuses_drift_without_overwriting() {
    let root = workspace_fixture("reviewed-registry-drift");
    let plan = registry_value_plan(&root, "#fefefe");
    let artifact = persist_review_bound_presentation_registry_value_change_plan(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        &plan,
    )
    .expect("private plan should persist");
    let plan_path = artifact.path.expect("private plan path");
    write_accepted_review_evidence(&root, &plan_path);
    let drifted = REGISTRY.replace("      light: \"#ffffff\"", "      light: \"#eeeeee\"");
    fs::write(root.join("presentation-registry.yaml"), &drifted).expect("registry should drift");

    let refused = ReviewedPresentationRegistryChange::open(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        ReviewedPresentationRegistryChangeRequest {
            plan_file: plan_path,
            review_evidence: "review-evidence.yaml".to_owned(),
        },
    )
    .expect_err("drifted source must not become a capability");
    assert_eq!(refused.reason(), "revision drift");
    assert_eq!(
        fs::read_to_string(root.join("presentation-registry.yaml"))
            .expect("drifted registry should remain"),
        drifted
    );
    remove_temporary_directory(&root);
}

#[test]
fn reviewed_registry_value_change_refuses_a_plan_with_unrelated_after_source() {
    let root = workspace_fixture("reviewed-registry-unrelated-source");
    let mut plan = registry_value_plan(&root, "#fefefe");
    plan.operation
        .contents
        .push_str("# unrelated source mutation\n");
    plan.operation.after_digest = content_digest(plan.operation.contents.as_bytes());
    plan.id = presentation_registry_value_change_plan_id(&plan);
    let artifact = persist_review_bound_presentation_registry_value_change_plan(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        &plan,
    )
    .expect("private plan should persist");
    let plan_path = artifact.path.expect("private plan path");
    write_accepted_review_evidence(&root, &plan_path);

    let refused = ReviewedPresentationRegistryChange::open(
        ReadOnlyWorkspace::open(&root).expect("workspace should pin"),
        ReviewedPresentationRegistryChangeRequest {
            plan_file: plan_path,
            review_evidence: "review-evidence.yaml".to_owned(),
        },
    )
    .expect_err("plan must contain exactly one re-derived scalar replacement");
    assert_eq!(refused.reason(), "invalid plan");
    assert_eq!(
        fs::read_to_string(root.join("presentation-registry.yaml"))
            .expect("registry should remain"),
        REGISTRY
    );
    remove_temporary_directory(&root);
}

fn registry_value_plan(
    root: &Path,
    value: &str,
) -> jacques_types::PresentationRegistryValueChangePlan {
    let manifest = validate_manifest_yaml(MANIFEST)
        .manifest
        .expect("fixture manifest should decode");
    plan_presentation_registry_value_change(
        material("ui-change-packet.yaml", PACKET),
        material("jacques.yaml", MANIFEST),
        material("presentation-registry.yaml", REGISTRY),
        &fs::read_to_string(root.join("presentation-registry.yaml")).expect("registry should read"),
        &PresentationRegistryValueChangeRequest {
            variable_id: "color.canvas".to_owned(),
            mode: "light".to_owned(),
            value: value.to_owned(),
        },
        &manifest,
    )
    .expect("fixture should plan")
}

fn material(path: &str, contents: &str) -> ChangePlanMaterial {
    ChangePlanMaterial {
        path: path.to_owned(),
        sha256: content_digest(contents.as_bytes()),
    }
}

fn workspace_fixture(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    fs::write(root.join("jacques.yaml"), MANIFEST).expect("manifest should write");
    fs::write(root.join("DESIGN.md"), DESIGN).expect("design should write");
    fs::write(root.join("presentation-registry.yaml"), REGISTRY).expect("registry should write");
    fs::write(root.join("ui-change-packet.yaml"), PACKET).expect("packet should write");
    root
}

fn write_accepted_review_evidence(root: &Path, plan_path: &str) {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let review = root.join("review/strategy-results");
    fs::create_dir_all(&review).expect("review directory should create");
    for name in [
        "code.diff",
        "presentation.diff",
        "component-contract.diff",
        "before-wide.png",
        "after-wide.png",
        "wide.diff.png",
        "accessibility.md",
        "overflow.md",
        "content-quality.md",
        "responsive.md",
        "consumer-impact.md",
        "novice-audit.md",
    ] {
        fs::copy(
            fixture_root.join("review/strategy-results").join(name),
            review.join(name),
        )
        .expect("review material should copy");
    }
    let bundle = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml")
        .replace(
            "fixtures/minimal/ui-change-packet-strategy-results.yaml",
            "ui-change-packet.yaml",
        )
        .replace("docs/BUILD-PLAN.md", plan_path)
        .replace("status: pending", "status: accepted");
    fs::write(root.join("review-bundle.yaml"), &bundle).expect("review bundle should write");
    let bundle_digest = sha256_hex(bundle.as_bytes());
    let packet_digest =
        sha256_hex(&fs::read(root.join("ui-change-packet.yaml")).expect("packet should read"));
    let plan_digest = sha256_hex(&fs::read(root.join(plan_path)).expect("plan should read"));
    let checked_in_plan_digest = sha256_hex(include_bytes!("../../../docs/BUILD-PLAN.md"));
    let evidence = include_str!("../../../fixtures/minimal/review-evidence-strategy-results.yaml")
        .replace(
            "fixtures/minimal/review-bundle-strategy-results.yaml",
            "review-bundle.yaml",
        )
        .replace(
            "432dc504da98ab2444fe40838069909d83b043c437605b22f0081a1787816830",
            &bundle_digest,
        )
        .replace(
            "fixtures/minimal/ui-change-packet-strategy-results.yaml",
            "ui-change-packet.yaml",
        )
        .replace(
            "475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c",
            &packet_digest,
        )
        .replace("docs/BUILD-PLAN.md", plan_path)
        .replace(&checked_in_plan_digest, &plan_digest);
    fs::write(root.join("review-evidence.yaml"), evidence).expect("review evidence should write");
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "jacques-runtime-review-registry-{label}-{}-{sequence}",
        std::process::id()
    ));
    if root.exists() {
        fs::remove_dir_all(&root).expect("old temporary directory should remove");
    }
    fs::create_dir_all(&root).expect("temporary directory should create");
    root
}

fn remove_temporary_directory(path: &Path) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary directory should remove");
    }
}
