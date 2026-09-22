use jacques_core::validate_component_registry_yaml;

const SCHEMA: &str = include_str!("../../../schemas/jacques-component-registry.schema.json");
const VALID: &str = include_str!("../../../fixtures/minimal/component-registry.yaml");

#[test]
fn schema_is_valid_and_fixture_decodes() {
    let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    assert!(validate_component_registry_yaml(VALID, &BTreeMap::default()).is_valid());
}

#[test]
fn schema_rejects_unknown_registry_fields() {
    let result = validate_component_registry_yaml(
        &VALID.replace("components:", "unexpected: true\ncomponents:"),
        &BTreeMap::default(),
    );
    assert!(!result.is_valid());
    let diagnostic = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-REGISTRY-002")
        .expect("unknown registry field should fail schema validation");
    assert_eq!(diagnostic.pointer.as_deref(), Some("/"));
    assert_eq!(diagnostic.location.as_ref().map(|item| item.line), Some(5));
}
use std::collections::BTreeMap;
