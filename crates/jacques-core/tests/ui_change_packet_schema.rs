use jacques_core::validate_ui_change_packet_yaml;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-ui-change-packet.schema.json");
const FIXTURE: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml");
const V1_1_FIXTURE: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results-v1.1.yaml");

#[test]
fn ui_change_packet_schema_is_a_valid_draft_2020_12_schema() {
    jsonschema::draft202012::meta::validate(&schema())
        .expect("schema must satisfy its meta-schema");
}

#[test]
fn schema_accepts_fixture_and_closed_extensions() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let fixture: Value = yaml_serde::from_str(FIXTURE).expect("fixture yaml");
    assert!(validator.is_valid(&fixture));
    let extension: Value = yaml_serde::from_str(&format!(
        "x-jacques:\n  provenance:\n    note: JACQUES-owned provenance only\n{FIXTURE}"
    ))
    .expect("extension yaml");
    assert!(validator.is_valid(&extension));
    let v1_1: Value = yaml_serde::from_str(V1_1_FIXTURE).expect("v1.1 fixture yaml");
    assert!(validator.is_valid(&v1_1));
}

#[test]
fn schema_versions_keep_v1_0_closed_and_require_v1_1_policy() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");

    let v1_0_with_policy = V1_1_FIXTURE.replace("schemaVersion: \"1.1\"", "schemaVersion: \"1.0\"");
    let value: Value = yaml_serde::from_str(&v1_0_with_policy).expect("v1.0 policy yaml");
    assert!(!validator.is_valid(&value));
    assert!(!validate_ui_change_packet_yaml(&v1_0_with_policy).is_valid());

    let policy_start = V1_1_FIXTURE
        .find("applicationPolicy:\n")
        .expect("v1.1 policy start");
    let policy_end = V1_1_FIXTURE
        .find("informationHierarchy:\n")
        .expect("v1.1 policy end");
    let v1_1_without_policy = format!(
        "{}{}",
        &V1_1_FIXTURE[..policy_start],
        &V1_1_FIXTURE[policy_end..]
    );
    let value: Value = yaml_serde::from_str(&v1_1_without_policy).expect("v1.1 no-policy yaml");
    assert!(!validator.is_valid(&value));
    assert!(!validate_ui_change_packet_yaml(&v1_1_without_policy).is_valid());
}

#[test]
fn structural_cases_agree_with_core_validation() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    for source in [
        FIXTURE.to_owned(),
        FIXTURE.replace("id: strategy-results", "id: StrategyResults"),
        format!("ordinaryUnknown: true\n{FIXTURE}"),
        FIXTURE.replace("workflowStage: design", "workflowStage: ship"),
        FIXTURE.replace("version: 0.1.0", "version: 1.0.0-01"),
        FIXTURE.replace("x-vendor:", "x-a:"),
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("test yaml");
        assert_eq!(
            validator.is_valid(&instance),
            validate_ui_change_packet_yaml(&source).is_valid(),
            "schema/core drifted for:\n{source}"
        );
    }
}

#[test]
fn v1_1_fixed_copy_content_and_visual_constants_are_enforced_by_schema_and_core() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    for source in [
        V1_1_FIXTURE.replace("source: semantic-model", "source: raw-api"),
        V1_1_FIXTURE.replace("userVocabulary: required", "userVocabulary: not-applicable"),
        V1_1_FIXTURE.replace(
            "presentation: semantic-variables-only",
            "presentation: arbitrary-css",
        ),
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("mutant yaml");
        assert!(!validator.is_valid(&instance));
        assert!(!validate_ui_change_packet_yaml(&source).is_valid());
    }
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("schema JSON")
}
