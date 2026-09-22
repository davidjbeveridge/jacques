use jacques_core::validate_brand_snapshot_yaml;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-brand-snapshot.schema.json");
const FIXTURE: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");

#[test]
fn brand_snapshot_schema_is_a_valid_draft_2020_12_schema() {
    jsonschema::draft202012::meta::validate(&schema())
        .expect("brand snapshot schema must satisfy its meta-schema");
}

#[test]
fn brand_snapshot_schema_accepts_the_fixture_and_reserved_extensions() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let fixture: Value = yaml_serde::from_str(FIXTURE).expect("fixture yaml");
    assert!(validator.is_valid(&fixture));

    let source =
        format!("x-jacques:\n  provenance:\n    note: JACQUES-owned provenance\n{FIXTURE}");
    let extension: Value = yaml_serde::from_str(&source).expect("extension yaml");
    assert!(validator.is_valid(&extension));
    assert!(validate_brand_snapshot_yaml(&source).is_valid());
}

#[test]
fn structural_cases_agree_with_the_core_validator() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    for source in [
        FIXTURE.to_owned(),
        FIXTURE.replace("id: example-brand", "id: Brand"),
        format!("ordinaryUnknown: true\n{FIXTURE}"),
        FIXTURE.replace("sourceKind: local", "sourceKind: remote"),
        FIXTURE.replace("assets/brand/primary-logo.svg", "../secrets/logo.svg"),
        FIXTURE.replace("version: 0.1.0", "version: 1.0.0-01"),
        FIXTURE.replace(
            "note: Synthetic fixture provenance only; not a live brand-source assertion.",
            "style: red",
        ),
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("test yaml");
        assert_eq!(
            validator.is_valid(&instance),
            validate_brand_snapshot_yaml(&source).is_valid(),
            "schema/core drifted for:\n{source}"
        );
    }
}

#[test]
fn schema_and_core_reject_whitespace_only_brand_text() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    for (label, source) in [
        (
            "required color value",
            FIXTURE.replace("value: \"#0F4C81\"", "value: \"   \""),
        ),
        (
            "optional color name",
            FIXTURE.replace("name: Brand blue", "name: \"  \t  \""),
        ),
        (
            "required provenance source id",
            FIXTURE.replace("sourceId: fixture-brand-source", "sourceId: \"  \""),
        ),
        (
            "optional provenance source revision",
            FIXTURE.replace("sourceRevision: fixture-1", "sourceRevision: \"  \""),
        ),
        (
            "required guidance text",
            FIXTURE.replace("guidance: Write plainly and precisely.", "guidance: \"  \""),
        ),
        (
            "extension note",
            FIXTURE.replace(
                "note: Synthetic fixture provenance only; not a live brand-source assertion.",
                "note: \"  \"",
            ),
        ),
        (
            "extension reference",
            format!(
                "x-jacques:\n  evidence:\n    note: retained\n    references:\n      - \"  \"\n{FIXTURE}"
            ),
        ),
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("test yaml");
        assert!(
            !validator.is_valid(&instance),
            "schema accepted whitespace-only {label}"
        );
        assert!(
            !validate_brand_snapshot_yaml(&source).is_valid(),
            "core accepted whitespace-only {label}"
        );
    }
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("schema JSON")
}
