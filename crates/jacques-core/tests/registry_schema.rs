use jacques_core::validate_presentation_registry_yaml;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-presentation-registry.schema.json");
const MINIMAL_REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");

#[test]
fn registry_schema_is_a_valid_draft_2020_12_schema() {
    let schema = load_schema();

    jsonschema::draft202012::meta::validate(&schema)
        .expect("the checked-in registry schema must satisfy its declared meta-schema");
}

#[test]
fn registry_schema_accepts_the_minimal_fixture_and_extensions() {
    let schema = load_schema();
    let instance = load_minimal_registry();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in registry schema must compile");

    assert!(validator.is_valid(&instance));
}

#[test]
fn registry_schema_rejects_unknown_keys_and_invalid_semantic_paths() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in registry schema must compile");

    let mut unknown_key = load_minimal_registry();
    unknown_key
        .as_object_mut()
        .expect("fixture root is an object")
        .insert("ordinaryUnknown".to_owned(), Value::Bool(true));
    assert!(!validator.is_valid(&unknown_key));

    let mut invalid_identifier = load_minimal_registry();
    invalid_identifier["variables"][0]["id"] = Value::String("Color.Canvas".to_owned());
    assert!(!validator.is_valid(&invalid_identifier));

    let mut invalid_projection = load_minimal_registry();
    invalid_projection["variables"][0]["projections"] = serde_json::json!({ "CSS Name": {} });
    assert!(!validator.is_valid(&invalid_projection));
}

#[test]
fn structural_contract_cases_agree_with_the_core_validator() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in registry schema must compile");

    let valid = MINIMAL_REGISTRY.to_owned();
    let unknown_root = format!("{MINIMAL_REGISTRY}\nordinaryUnknown: true\n");
    let invalid_variable_identifier = MINIMAL_REGISTRY.replace("color.canvas", "Color.Canvas");
    let invalid_projection = MINIMAL_REGISTRY.replace("      css:\n", "      CSS Name:\n");

    for source in [
        valid,
        unknown_root,
        invalid_variable_identifier,
        invalid_projection,
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("test source should be YAML");
        assert_eq!(
            validator.is_valid(&instance),
            validate_presentation_registry_yaml(&source).is_valid(),
            "schema/core drifted for:\n{source}"
        );
    }
}

fn load_schema() -> Value {
    serde_json::from_str(SCHEMA).expect("the checked-in registry schema must be JSON")
}

fn load_minimal_registry() -> Value {
    yaml_serde::from_str(MINIMAL_REGISTRY).expect("the minimal registry fixture must be YAML")
}
