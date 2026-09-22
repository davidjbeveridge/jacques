use jacques_core::{
    CheckId, CheckPlanRequest, CheckSelectionReason, CheckTier, FastCheck, RuntimeFixture, UiCheck,
    plan_checks, validate_manifest_yaml,
};

const MANIFEST_SOURCE: &str = include_str!("../../../fixtures/minimal/jacques.yaml");

fn manifest() -> jacques_types::JacquesManifest {
    validate_manifest_yaml(MANIFEST_SOURCE)
        .manifest
        .expect("checked-in manifest should be valid")
}

fn selected_ids(plan: &jacques_core::CheckPlan) -> Vec<CheckId> {
    plan.checks.iter().map(|check| check.id.clone()).collect()
}

#[test]
fn no_explicit_change_set_runs_the_entire_implemented_fast_tier() {
    let plan = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: Vec::new(),
        },
    );

    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::Design),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Fast(FastCheck::Lockfile),
        ]
    );
    assert!(
        plan.checks
            .iter()
            .all(|check| check.reasons.contains(&CheckSelectionReason::NoChangeSet))
    );
}

#[test]
fn plans_only_design_validation_for_a_declared_design_change() {
    let plan = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: vec!["DESIGN.md".to_owned()],
        },
    );

    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::Design)
        ]
    );
    assert_eq!(
        plan.checks[1].reasons,
        vec![CheckSelectionReason::DesignChanged]
    );
    assert!(
        plan.checks[0]
            .reasons
            .contains(&CheckSelectionReason::ManifestPrecondition)
    );
}

#[test]
fn lockfile_changes_include_the_registry_precondition() {
    let plan = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: vec!["jacques.lock.json".to_owned()],
        },
    );

    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Fast(FastCheck::Lockfile),
        ]
    );
    assert_eq!(
        plan.checks[1].reasons,
        vec![CheckSelectionReason::RegistryPrecondition]
    );
    assert!(
        plan.checks[2]
            .reasons
            .contains(&CheckSelectionReason::LockfileChanged)
    );
}

#[test]
fn unclassified_changes_fail_closed_to_the_full_implemented_fast_tier() {
    let first = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: vec!["src/feature.rs".to_owned(), "src/feature.rs".to_owned()],
        },
    );
    let second = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: vec!["src/feature.rs".to_owned()],
        },
    );

    assert!(first.is_valid(), "{:#?}", first.diagnostics);
    assert_eq!(first, second);
    assert_eq!(
        selected_ids(&first),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::Design),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Fast(FastCheck::Lockfile),
        ]
    );
    assert!(first.checks.iter().all(|check| {
        check
            .reasons
            .contains(&CheckSelectionReason::UnclassifiedChange)
    }));
}

#[test]
fn refuses_unsafe_change_paths_and_unimplemented_tiers_without_a_partial_plan() {
    let unsafe_path = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Fast,
            changed_paths: vec!["../DESIGN.md".to_owned()],
        },
    );
    assert!(!unsafe_path.is_valid());
    assert!(unsafe_path.checks.is_empty());
    assert!(
        unsafe_path
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-CHECK-001")
    );

    let unavailable_tier = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Release,
            changed_paths: vec!["DESIGN.md".to_owned()],
        },
    );
    assert!(!unavailable_tier.is_valid());
    assert!(unavailable_tier.checks.is_empty());
    assert!(
        unavailable_tier
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-CHECK-002")
    );
}

#[test]
fn ui_tier_maps_design_registry_surface_and_generated_changes_deterministically() {
    let manifest = manifest();
    let design = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["DESIGN.md".to_owned(), "DESIGN.md".to_owned()],
        },
    );
    assert!(design.is_valid(), "{:#?}", design.diagnostics);
    assert_eq!(design.changed_paths, ["DESIGN.md"]);
    assert_eq!(
        selected_ids(&design),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::Design),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Ui(UiCheck::StaticSurface("web".to_owned())),
        ]
    );
    assert!(
        design.checks[3]
            .reasons
            .contains(&CheckSelectionReason::DesignChanged)
    );

    let registry = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["presentation-registry.yaml".to_owned()],
        },
    );
    assert!(registry.is_valid(), "{:#?}", registry.diagnostics);
    assert!(
        registry.checks[2]
            .reasons
            .contains(&CheckSelectionReason::PresentationRegistryChanged)
    );

    let surface = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["app/src/Button.tsx".to_owned()],
        },
    );
    assert_eq!(
        selected_ids(&surface),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Ui(UiCheck::StaticSurface("web".to_owned())),
        ]
    );
    assert_eq!(
        surface.checks[2].reasons,
        vec![CheckSelectionReason::SurfaceChanged]
    );

    let generated = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["app/src/jacques/output.css".to_owned()],
        },
    );
    assert_eq!(
        generated.checks[2].reasons,
        vec![CheckSelectionReason::GeneratedChanged]
    );
}

#[test]
fn ui_tier_unclassified_and_unsafe_paths_fail_closed() {
    let all = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["unclassified/file.txt".to_owned()],
        },
    );
    assert!(all.is_valid(), "{:#?}", all.diagnostics);
    assert_eq!(all.checks.len(), 4);
    assert!(all.checks.iter().all(|check| {
        check
            .reasons
            .contains(&CheckSelectionReason::UnclassifiedChange)
    }));

    let unsafe_path = plan_checks(
        Some(&manifest()),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["../app/src/Button.tsx".to_owned()],
        },
    );
    assert!(!unsafe_path.is_valid());
    assert!(unsafe_path.checks.is_empty());
    assert!(
        unsafe_path
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-CHECK-001")
    );
}

#[test]
fn ui_tier_selects_only_closed_opted_in_runtime_fixtures_in_stable_order() {
    let source = MANIFEST_SOURCE
        .replace("id: web\n    path: app", "id: react-fixture\n    path: fixtures/react-vite-bindings")
        .replace(
            "capabilityProfile: web-default\ngenerated:",
            "capabilityProfile: web-default\n    x-jacques:\n      runtimeFixture: react-vite-ssr-hydration\ngenerated:",
        );
    let manifest = validate_manifest_yaml(&source)
        .manifest
        .expect("fixture manifest");
    let plan = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["scripts/validate-vite-keyboard-accessibility.mjs".to_owned()],
        },
    );
    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Fast(FastCheck::Lockfile),
            CheckId::Ui(UiCheck::RuntimeFixture(
                RuntimeFixture::ReactViteSsrHydration
            )),
        ]
    );
    assert_eq!(
        plan.checks[3].reasons,
        vec![CheckSelectionReason::RuntimeRunnerChanged]
    );
    assert_eq!(
        plan.checks[2].reasons,
        vec![CheckSelectionReason::LockfilePrecondition]
    );
}

#[test]
fn ui_runtime_fixture_requires_lockfile_validation_before_execution() {
    let source = MANIFEST_SOURCE
        .replace("id: web\n    path: app", "id: react-fixture\n    path: fixtures/react-vite-bindings")
        .replace(
            "capabilityProfile: web-default\ngenerated:",
            "capabilityProfile: web-default\n    x-jacques:\n      runtimeFixture: react-vite-ssr-hydration\ngenerated:",
        );
    let manifest = validate_manifest_yaml(&source)
        .manifest
        .expect("fixture manifest");
    let plan = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["fixtures/react-vite-bindings/src/App.tsx".to_owned()],
        },
    );

    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Fast(FastCheck::Lockfile),
            CheckId::Ui(UiCheck::StaticSurface("react-fixture".to_owned())),
            CheckId::Ui(UiCheck::RuntimeFixture(
                RuntimeFixture::ReactViteSsrHydration
            )),
        ]
    );
    assert_eq!(
        plan.checks[2].reasons,
        vec![CheckSelectionReason::LockfilePrecondition]
    );
}

#[test]
fn ui_runtime_fixture_rejects_the_generic_react_adapter() {
    let source = MANIFEST_SOURCE
        .replace("jacques/react-css-modules", "jacques/react")
        .replace("id: web\n    path: app", "id: react-fixture\n    path: fixtures/react-vite-bindings")
        .replace(
            "capabilityProfile: web-default\ngenerated:",
            "capabilityProfile: web-default\n    x-jacques:\n      runtimeFixture: react-vite-ssr-hydration\ngenerated:",
        );
    let manifest = validate_manifest_yaml(&source)
        .manifest
        .expect("fixture manifest");
    let plan = plan_checks(
        Some(&manifest),
        CheckPlanRequest {
            tier: CheckTier::Ui,
            changed_paths: vec!["fixtures/react-vite-bindings/src/App.tsx".to_owned()],
        },
    );

    assert!(plan.is_valid(), "{:#?}", plan.diagnostics);
    assert_eq!(
        selected_ids(&plan),
        [
            CheckId::Fast(FastCheck::Manifest),
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckId::Ui(UiCheck::StaticSurface("react-fixture".to_owned())),
        ]
    );
}
