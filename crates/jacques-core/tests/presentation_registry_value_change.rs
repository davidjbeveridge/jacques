use jacques_core::{
    PresentationRegistryValueChangeRequest, content_digest,
    plan_presentation_registry_value_change, validate_manifest_yaml,
    validate_presentation_registry_value_change_plan,
};
use jacques_types::{ChangePlanMaterial, PresentationRegistryValueChangeOperationKind};

const MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");

#[test]
fn plans_one_lossless_review_bound_registry_value_change() {
    let manifest = valid_manifest();
    let plan = plan_presentation_registry_value_change(
        material("packet.yaml", "packet"),
        material("jacques.yaml", MANIFEST),
        material("presentation-registry.yaml", REGISTRY),
        REGISTRY,
        &PresentationRegistryValueChangeRequest {
            variable_id: "color.canvas".to_owned(),
            mode: "light".to_owned(),
            value: "#fefefe".to_owned(),
        },
        &manifest,
    )
    .expect("one editable direct literal should plan");

    assert_eq!(
        plan.operation.kind,
        PresentationRegistryValueChangeOperationKind::ReplacePresentationRegistryValue
    );
    assert_eq!(plan.operation.before_value, "#ffffff");
    assert_eq!(plan.operation.after_value, "#fefefe");
    assert_eq!(
        plan.operation.before_digest,
        content_digest(REGISTRY.as_bytes())
    );
    assert_eq!(
        plan.operation.contents,
        REGISTRY.replace("      light: \"#ffffff\"", "      light: \"#fefefe\"")
    );
    assert!(validate_presentation_registry_value_change_plan(&plan).is_valid());

    let mut tampered = plan;
    tampered.operation.contents.push_str("# unrelated tamper\n");
    assert!(
        !validate_presentation_registry_value_change_plan(&tampered).is_valid(),
        "contents and plan identity must be bound"
    );
}

#[test]
fn refuses_undeclared_targets_and_noop_semantic_requests() {
    let manifest = valid_manifest();
    let request = PresentationRegistryValueChangeRequest {
        variable_id: "color.canvas".to_owned(),
        mode: "light".to_owned(),
        value: "#ffffff".to_owned(),
    };
    let unchanged = plan_presentation_registry_value_change(
        material("packet.yaml", "packet"),
        material("jacques.yaml", MANIFEST),
        material("presentation-registry.yaml", REGISTRY),
        REGISTRY,
        &request,
        &manifest,
    );
    assert!(unchanged.is_err(), "no semantic value change must not plan");

    let undeclared = plan_presentation_registry_value_change(
        material("packet.yaml", "packet"),
        material("jacques.yaml", MANIFEST),
        material("other-registry.yaml", REGISTRY),
        REGISTRY,
        &PresentationRegistryValueChangeRequest {
            value: "#fefefe".to_owned(),
            ..request
        },
        &manifest,
    );
    assert!(
        undeclared.is_err(),
        "the manifest must name the registry target"
    );
}

fn material(path: &str, contents: &str) -> ChangePlanMaterial {
    ChangePlanMaterial {
        path: path.to_owned(),
        sha256: content_digest(contents.as_bytes()),
    }
}

fn valid_manifest() -> jacques_types::JacquesManifest {
    validate_manifest_yaml(MANIFEST)
        .manifest
        .expect("fixture manifest should decode")
}
