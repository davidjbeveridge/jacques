use jacques_adapter_api::{AdapterDescriptor, validate_descriptor};
use serde_json::Value;

const DESCRIPTOR_SCHEMA: &str =
    include_str!("../../../schemas/jacques-adapter-descriptor.schema.json");
const MESSAGE_SCHEMA: &str = include_str!("../../../schemas/jacques-adapter-message.schema.json");
const FIXTURE: &str = include_str!("../../../fixtures/minimal/adapter-descriptor.yaml");

#[test]
fn schemas_are_valid_draft_2020_12_schemas() {
    for source in [DESCRIPTOR_SCHEMA, MESSAGE_SCHEMA] {
        let schema: Value = serde_json::from_str(source).expect("schema JSON");
        jsonschema::draft202012::meta::validate(&schema).expect("schema meta validation");
    }
}

#[test]
fn descriptor_schema_and_typed_protocol_accept_the_portable_fixture() {
    let schema: Value = serde_json::from_str(DESCRIPTOR_SCHEMA).expect("schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("compile schema");
    let value: Value = yaml_serde::from_str(FIXTURE).expect("fixture YAML");
    assert!(validator.is_valid(&value));
    let descriptor: AdapterDescriptor = serde_json::from_value(value).expect("typed descriptor");
    validate_descriptor(&descriptor).expect("semantic descriptor");
}

#[test]
fn descriptor_schema_cannot_make_a_conformance_claim() {
    let schema: Value = serde_json::from_str(DESCRIPTOR_SCHEMA).expect("schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("compile schema");
    let mut claimed: Value = yaml_serde::from_str(FIXTURE).expect("fixture YAML");
    claimed["conformance"] = Value::String("verified".to_owned());
    assert!(!validator.is_valid(&claimed));
}

#[test]
fn message_schema_rejects_a_shell_like_operation_and_unknown_operation_fields() {
    let schema: Value = serde_json::from_str(MESSAGE_SCHEMA).expect("schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("compile schema");
    let valid = serde_json::json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "a",
      "protocolVersion": "1.0.0", "operation": {"type": "detect", "evidenceRoot": "apps/web"}
    });
    let shell = serde_json::json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "a",
      "protocolVersion": "1.0.0", "operation": {"type": "detect", "evidenceRoot": "apps/web", "command": "echo nope"}
    });
    assert!(validator.is_valid(&valid));
    assert!(!validator.is_valid(&shell));
}

#[test]
fn message_schema_requires_explicit_output_roots_for_artifact_operations() {
    let schema: Value = serde_json::from_str(MESSAGE_SCHEMA).expect("schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("compile schema");
    for operation in [
        serde_json::json!({"type": "installDevBridge", "surface": {"id": "web", "root": "apps/web"}}),
        serde_json::json!({"type": "buildFixturePlan", "componentId": "button", "contractPath": "apps/web/button.json"}),
        serde_json::json!({"type": "capturePlan", "surface": {"id": "web", "root": "apps/web"}, "targetId": "button"}),
        serde_json::json!({"type": "testPlan", "surface": {"id": "web", "root": "apps/web"}}),
    ] {
        let request = serde_json::json!({
          "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "a",
          "protocolVersion": "1.0.0", "operation": operation
        });
        assert!(!validator.is_valid(&request));
    }
}

#[test]
fn schemas_reject_control_characters_in_workspace_paths() {
    let descriptor_schema: Value = serde_json::from_str(DESCRIPTOR_SCHEMA).expect("schema JSON");
    let descriptor_validator = jsonschema::draft202012::options()
        .build(&descriptor_schema)
        .expect("compile schema");
    let mut descriptor: Value = yaml_serde::from_str(FIXTURE).expect("fixture YAML");
    descriptor["paths"]["read"][0] = Value::String("apps/\u{0001}web".to_owned());
    assert!(!descriptor_validator.is_valid(&descriptor));

    let message_schema: Value = serde_json::from_str(MESSAGE_SCHEMA).expect("schema JSON");
    let message_validator = jsonschema::draft202012::options()
        .build(&message_schema)
        .expect("compile schema");
    let request = serde_json::json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "a",
      "protocolVersion": "1.0.0", "operation": {
        "type": "inspect", "surface": {"id": "web", "root": "apps/\u{007f}web"}
      }
    });
    assert!(!message_validator.is_valid(&request));
}

#[test]
fn message_schema_rejects_terminal_controls_in_every_surfaceable_text_field() {
    let schema: Value = serde_json::from_str(MESSAGE_SCHEMA).expect("schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("compile schema");
    for outcome in [
        serde_json::json!({"status":"failure","error":{"code":"failed","message":"bad\u{001b}[2J"}}),
        serde_json::json!({"status":"failure","error":{"code":"failed","message":"bad","remediation":"\u{0085}bad"}}),
        serde_json::json!({"status":"success","result":{"result":"inspection","surface":{"id":"web","root":"apps/web"},"facts":["\u{001b}[2J"]}}),
        serde_json::json!({"status":"success","result":{"result":"validation","diagnostics":[{"code":"JACQUES\u{009b}","severity":"error","message":"bad"}]}}),
        serde_json::json!({"status":"success","result":{"result":"validation","diagnostics":[{"code":"JACQUES-1","severity":"error","message":"bad\u{001b}[2J"}]}}),
    ] {
        let response = serde_json::json!({
          "schemaVersion":"1.0", "kind":"jacques-adapter-response", "requestId":"a",
          "protocolVersion":"1.0.0", "outcome": outcome
        });
        assert!(!validator.is_valid(&response), "{response}");
    }
    let request = serde_json::json!({
      "schemaVersion":"1.0", "kind":"jacques-adapter-request", "requestId":"safe\u{001b}",
      "protocolVersion":"1.0.0", "operation":{"type":"detect","evidenceRoot":"apps/web"}
    });
    assert!(!validator.is_valid(&request));
}
