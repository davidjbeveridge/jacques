use jacques_types::ChangePlan;
use serde_json::{Value, json};

const SCHEMA: &str = include_str!("../../../schemas/jacques-change-plan.schema.json");

#[test]
fn change_plan_schema_is_strict_about_the_single_replace_operation_shape() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let plan = valid_plan();
    assert!(validator.is_valid(&plan));

    let mut missing_contents = plan.clone();
    missing_contents["changeset"]["operations"][0]
        .as_object_mut()
        .expect("operation object")
        .remove("contents");
    assert!(!validator.is_valid(&missing_contents));

    let mut generic_kind = plan.clone();
    generic_kind["changeset"]["operations"][0]["kind"] = json!("delete");
    assert!(!validator.is_valid(&generic_kind));

    let mut absent_precondition = plan.clone();
    absent_precondition["changeset"]["operations"][0]["before"] = json!({"kind": "absent"});
    assert!(!validator.is_valid(&absent_precondition));

    let mut multiple = plan;
    let second = multiple["changeset"]["operations"][0].clone();
    multiple["changeset"]["operations"]
        .as_array_mut()
        .expect("operations array")
        .push(second);
    assert!(!validator.is_valid(&multiple));
}

#[test]
fn typed_change_plan_rejects_unknown_fields_absent_state_and_explicit_registry_null() {
    let mut unknown_operation = valid_plan();
    unknown_operation["changeset"]["operations"][0]["unexpected"] = json!(true);
    assert!(serde_json::from_value::<ChangePlan>(unknown_operation).is_err());

    let mut absent_state = valid_plan();
    absent_state["changeset"]["operations"][0]["before"] = json!({"kind": "absent"});
    let decoded = serde_json::from_value::<ChangePlan>(absent_state)
        .expect("legacy state vocabulary remains decodable");
    assert!(!jacques_core::validate_review_bound_change_plan(&decoded).is_valid());

    let mut explicit_null = valid_plan();
    explicit_null["presentationRegistry"] = Value::Null;
    assert!(serde_json::from_value::<ChangePlan>(explicit_null).is_err());
}

fn valid_plan() -> Value {
    let digest = format!("sha256:{}", "0".repeat(64));
    json!({
        "schemaVersion": "1.0",
        "kind": "jacques-change-plan",
        "id": digest,
        "changePacket": {"path": "packet.yaml", "sha256": format!("sha256:{}", "1".repeat(64))},
        "manifest": {"path": "jacques.yaml", "sha256": format!("sha256:{}", "2".repeat(64))},
        "target": {"path": "DESIGN.md", "beforeDigest": format!("sha256:{}", "3".repeat(64)), "afterDigest": format!("sha256:{}", "4".repeat(64))},
        "changeset": {
            "id": format!("sha256:{}", "5".repeat(64)),
            "manifestDigest": format!("sha256:{}", "2".repeat(64)),
            "scope": ["DESIGN.md"],
            "operations": [{
                "path": "DESIGN.md",
                "kind": "replace-utf8",
                "before": {"kind": "digest", "sha256": format!("sha256:{}", "3".repeat(64))},
                "afterDigest": format!("sha256:{}", "4".repeat(64)),
                "contents": "# Design\n"
            }]
        }
    })
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("schema JSON")
}
