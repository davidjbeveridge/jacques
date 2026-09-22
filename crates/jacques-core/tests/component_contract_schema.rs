use jacques_core::validate_component_contract_yaml;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-component-contract.schema.json");
const FIXTURE: &str = include_str!("../../../fixtures/minimal/component-contract-button.yaml");

#[test]
fn component_contract_schema_is_a_valid_draft_2020_12_schema() {
    jsonschema::draft202012::meta::validate(&schema())
        .expect("component schema must satisfy its meta-schema");
}

#[test]
fn component_contract_schema_accepts_fixture_and_extension() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let instance: Value = yaml_serde::from_str(FIXTURE).expect("fixture yaml");
    assert!(validator.is_valid(&instance));
}

#[test]
fn structural_cases_agree_with_the_core_validator() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    for source in [
        FIXTURE.to_owned(),
        FIXTURE.replace("id: button", "id: Button"),
        format!("ordinaryUnknown: true\n{FIXTURE}"),
        FIXTURE.replace("polymorphism: forbidden", "polymorphism: as-child"),
        FIXTURE.replace("x-example-vendor:", "x-a:"),
        FIXTURE.replace(
            "x-example-vendor:\n  note: Retained provenance metadata only; not a styling or rendering API.\n  tags:\n    - fixture",
            "x-example-vendor: true",
        ),
        FIXTURE.replace("overflowPolicy: wrap", "overflowPolicy: truncate-lines"),
        FIXTURE.replace("version: 0.1.0", "version: 1.0.0-01"),
    ] {
        let instance: Value = yaml_serde::from_str(&source).expect("test yaml");
        assert_eq!(
            validator.is_valid(&instance),
            validate_component_contract_yaml(&source).is_valid(),
            "schema/core drifted for:\n{source}"
        );
    }
}

#[test]
fn schema_and_core_accept_reserved_jacques_metadata_and_reject_invalid_semver_prereleases() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let valid = format!("x-jacques:\n  provenance:\n    note: JACQUES-owned provenance\n{FIXTURE}");
    let valid_value: Value = yaml_serde::from_str(&valid).expect("valid yaml");
    assert!(validator.is_valid(&valid_value));
    assert!(validate_component_contract_yaml(&valid).is_valid());

    let invalid = FIXTURE.replace("version: 0.1.0", "version: 1.0.0-01");
    let invalid_value: Value = yaml_serde::from_str(&invalid).expect("invalid-semver yaml");
    assert!(!validator.is_valid(&invalid_value));
    assert!(!validate_component_contract_yaml(&invalid).is_valid());
}

#[test]
fn schema_versions_keep_v1_0_closed_and_require_v1_1_policy() {
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let v1_1 = v1_1_source();
    let value: Value = yaml_serde::from_str(&v1_1).expect("v1.1 yaml");
    assert!(validator.is_valid(&value));
    assert!(validate_component_contract_yaml(&v1_1).is_valid());

    let v1_0_with_policy = v1_1.replace("schemaVersion: \"1.1\"", "schemaVersion: \"1.0\"");
    let value: Value = yaml_serde::from_str(&v1_0_with_policy).expect("v1.0 yaml");
    assert!(!validator.is_valid(&value));
    assert!(!validate_component_contract_yaml(&v1_0_with_policy).is_valid());

    let v1_1_without_policy = FIXTURE.replace("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"");
    let value: Value = yaml_serde::from_str(&v1_1_without_policy).expect("v1.1 yaml");
    assert!(!validator.is_valid(&value));
    assert!(!validate_component_contract_yaml(&v1_1_without_policy).is_valid());
}

#[test]
fn v1_1_policy_semantics_reject_incoherent_authored_obligations() {
    for (source, code) in [
        (
            v1_1_source().replace(
                "boundary: native-first",
                "boundary: private-headless-wrapper",
            ),
            "JACQUES-COMPONENT-020",
        ),
        (
            v1_1_source().replace("icon: none", "icon: icon-only"),
            "JACQUES-COMPONENT-021",
        ),
        (
            v1_1_source().replace("accessibleName: required", "accessibleName: not-applicable"),
            "JACQUES-COMPONENT-021",
        ),
        (
            v1_1_source().replace("visibleText: required", "visibleText: not-applicable"),
            "JACQUES-COMPONENT-021",
        ),
        (
            v1_1_source()
                .replace("icon: none", "icon: supplemental")
                .replace("visibleText: required", "visibleText: not-applicable"),
            "JACQUES-COMPONENT-021",
        ),
        (
            v1_1_source().replace(
                "technicalDetailSlotIds: []",
                "technicalDetailSlotIds:\n      - missing-detail",
            ),
            "JACQUES-COMPONENT-022",
        ),
        (
            v1_1_source().replace(
                "  form:\n    applicability: not-applicable\n  visual",
                "  form:\n    applicability: field\n  visual",
            ),
            "JACQUES-COMPONENT-023",
        ),
        (
            v1_1_source().replace("motion: none", "motion: meaningful"),
            "JACQUES-COMPONENT-024",
        ),
        (
            v1_1_source().replace(
                "colorStatus: not-status",
                "colorStatus: non-color-cue-required",
            ),
            "JACQUES-COMPONENT-026",
        ),
    ] {
        let validation = validate_component_contract_yaml(&source);
        assert!(
            validation
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == code),
            "expected {code}: {:#?}",
            validation.report.diagnostics()
        );
    }
}

#[test]
fn v1_1_technical_detail_slots_require_the_explicit_technical_details_role() {
    let source = v1_1_source()
        .replace(
            "technicalDetailSlotIds: []",
            "technicalDetailSlotIds:\n      - technical-detail",
        )
        .replace(
            "  - id: label\n    semanticKind: label\n    required: true\n    overflowPolicy: wrap\n",
            "  - id: label\n    semanticKind: label\n    required: true\n    overflowPolicy: wrap\n  - id: technical-detail\n    semanticKind: description\n    required: false\n    overflowPolicy: wrap\n",
        );
    let validator = jsonschema::draft202012::options()
        .build(&schema())
        .expect("schema compiles");
    let value: Value = yaml_serde::from_str(&source).expect("technical-detail yaml");
    assert!(!validator.is_valid(&value));

    let validation = validate_component_contract_yaml(&source);
    assert_eq!(validation, validate_component_contract_yaml(&source));
    let item = validation
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-025")
        .expect("technical-details role diagnostic");
    assert_eq!(
        item.pointer.as_deref(),
        Some("/applicationPolicy/control/role")
    );
    assert_eq!(
        item.location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((line_of(&source, "    role: button"), 5))
    );
}

#[test]
fn v1_1_policy_diagnostics_use_exact_nested_source_locations() {
    let form_source = v1_1_source().replace(
        "  form:\n    applicability: not-applicable\n  visual",
        "  form:\n    applicability: field\n  visual",
    );
    let form_validation = validate_component_contract_yaml(&form_source);
    let form_diagnostic = form_validation
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-023")
        .expect("form policy diagnostic");
    assert_eq!(
        form_diagnostic
            .location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((line_of(&form_source, "    applicability: field"), 5))
    );

    let boundary_source = v1_1_source().replace(
        "boundary: native-first",
        "boundary: private-headless-wrapper",
    );
    let boundary_validation = validate_component_contract_yaml(&boundary_source);
    let boundary_diagnostic = boundary_validation
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-020")
        .expect("boundary policy diagnostic");
    assert_eq!(
        boundary_diagnostic
            .location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((
            line_of(&boundary_source, "    boundary: private-headless-wrapper"),
            5
        ))
    );

    for (source, code, pointer, line) in [
        (
            v1_1_source().replace("motion: none", "motion: meaningful"),
            "JACQUES-COMPONENT-024",
            "/applicationPolicy/visual/motion",
            "    motion: meaningful",
        ),
        (
            v1_1_source().replace(
                "colorStatus: not-status",
                "colorStatus: non-color-cue-required",
            ),
            "JACQUES-COMPONENT-026",
            "/applicationPolicy/visual/colorStatus",
            "    colorStatus: non-color-cue-required",
        ),
    ] {
        let validation = validate_component_contract_yaml(&source);
        assert_eq!(validation, validate_component_contract_yaml(&source));
        let item = validation
            .report
            .diagnostics()
            .iter()
            .find(|item| item.code == code)
            .expect("visual policy diagnostic");
        assert_eq!(item.pointer.as_deref(), Some(pointer));
        assert_eq!(
            item.location
                .as_ref()
                .map(|location| (location.line, location.column)),
            Some((line_of(&source, line), 5))
        );
    }
}

fn v1_1_source() -> String {
    FIXTURE
        .replace("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"")
        .replace(
            "purpose: Performs one clearly labelled semantic action.\n",
            "purpose: Performs one clearly labelled semantic action.\napplicationPolicy:\n  ruleSet: jacques-application-contract-policy/v1\n  control:\n    applicability: applicable\n    role: button\n    boundary: native-first\n    icon: none\n    visibleText: required\n    accessibleName: required\n    pointerTooltip: not-applicable\n  content:\n    source: semantic-model\n    ordinaryRawOutput: forbidden\n    essentialCssGeneratedText: forbidden\n    technicalDetailSlotIds: []\n  form:\n    applicability: not-applicable\n  visual:\n    motion: none\n    colorStatus: not-status\n",
        )
}

fn line_of(source: &str, expected: &str) -> usize {
    source
        .lines()
        .position(|line| line == expected)
        .map(|index| index + 1)
        .expect("expected source line")
}

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("schema JSON")
}
