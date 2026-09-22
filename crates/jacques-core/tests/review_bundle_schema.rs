use jsonschema::Validator;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-review-bundle.schema.json");
const VALID: &str = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml");

#[test]
fn checked_in_review_bundle_schema_accepts_the_checked_in_fixture() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    let validator: Validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let yaml: yaml_serde::Value = yaml_serde::from_str(VALID).expect("fixture YAML");
    let fixture = serde_json::to_value(yaml).expect("fixture JSON");
    assert!(validator.is_valid(&fixture));
}
