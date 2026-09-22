use jacques_types::PresentationRegistryValueChangePlan;
use serde_json::{Value, json};

const SCHEMA: &str =
    include_str!("../../../schemas/jacques-presentation-registry-change-plan.schema.json");

#[test]
fn registry_value_change_plan_schema_is_strict_about_the_one_typed_operation() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let plan = valid_plan();
    assert!(validator.is_valid(&plan));

    let mut missing_contents = plan.clone();
    missing_contents["operation"]
        .as_object_mut()
        .expect("operation object")
        .remove("contents");
    assert!(!validator.is_valid(&missing_contents));

    let mut generic_kind = plan.clone();
    generic_kind["operation"]["kind"] = json!("replace-utf8");
    assert!(!validator.is_valid(&generic_kind));

    let mut multiple_operation_shape = plan;
    multiple_operation_shape["operation"]["anotherValue"] = json!("not permitted");
    assert!(!validator.is_valid(&multiple_operation_shape));
}

#[test]
fn typed_registry_value_change_plan_rejects_unknown_fields_and_operation_kinds() {
    let mut unknown_field = valid_plan();
    unknown_field["operation"]["unexpected"] = json!(true);
    assert!(serde_json::from_value::<PresentationRegistryValueChangePlan>(unknown_field).is_err());

    let mut invalid_kind = valid_plan();
    invalid_kind["operation"]["kind"] = json!("replace-utf8");
    assert!(serde_json::from_value::<PresentationRegistryValueChangePlan>(invalid_kind).is_err());
}

fn valid_plan() -> Value {
    json!({
        "schemaVersion": "1.0",
        "kind": "jacques-presentation-registry-value-change-plan",
        "id": digest("0"),
        "changePacket": {"path": "packet.yaml", "sha256": digest("1")},
        "manifest": {"path": "jacques.yaml", "sha256": digest("2")},
        "registry": {"path": "design/presentation/registry.yaml", "sha256": digest("3")},
        "operation": {
            "kind": "replace-presentation-registry-value",
            "path": "design/presentation/registry.yaml",
            "beforeDigest": digest("3"),
            "afterDigest": digest("4"),
            "variableId": "color.action.primary",
            "mode": "light",
            "beforeValue": "#0e7490",
            "afterValue": "#0f6f8f",
            "contents": "schemaVersion: \"1.0\"\\n"
        }
    })
}

fn digest(fill: &str) -> String {
    format!("sha256:{}", fill.repeat(64))
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("schema JSON")
}
