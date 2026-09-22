use jacques_adapter_api::{
    AdapterDescriptor, AdapterDescriptorProjectionError, parse_canonical_adapter_descriptor_json,
    project_adapter_descriptor_yaml, serialize_adapter_descriptor_json,
};

const DESCRIPTOR: &str = include_str!("../../../fixtures/minimal/adapter-descriptor.yaml");
const EXPECTED: &str = include_str!("../../../fixtures/minimal/expected-adapter-descriptor.json");

#[test]
fn authored_descriptor_projects_to_exact_canonical_json_and_round_trips_typed() {
    let typed_value: serde_json::Value = yaml_serde::from_str(DESCRIPTOR).expect("fixture YAML");
    let typed: AdapterDescriptor = serde_json::from_value(typed_value).expect("typed descriptor");
    let projected = project_adapter_descriptor_yaml(DESCRIPTOR).expect("fixture projects");
    let parsed =
        parse_canonical_adapter_descriptor_json(EXPECTED).expect("canonical descriptor parses");

    assert_eq!(projected, EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_adapter_descriptor_json(&parsed).expect("typed descriptor serializes"),
        EXPECTED
    );
}

#[test]
fn descriptor_projection_refuses_invalid_and_byte_noncanonical_inputs() {
    assert!(project_adapter_descriptor_yaml("schemaVersion: '1.0'\n").is_err());
    assert!(parse_canonical_adapter_descriptor_json("not json").is_err());

    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(EXPECTED).expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_adapter_descriptor_json(&compact).is_err());

    let invalid = EXPECTED.replace("jacques-adapter-descriptor", "wrong-kind");
    assert!(parse_canonical_adapter_descriptor_json(&invalid).is_err());
}

#[test]
fn descriptor_projection_enforces_protocol_vector_order() {
    let unordered = DESCRIPTOR.replace("  - detect\n  - inspect\n", "  - inspect\n  - detect\n");
    assert!(matches!(
        project_adapter_descriptor_yaml(&unordered),
        Err(AdapterDescriptorProjectionError::Validation(error)) if error.code == "JACQUES-ADAPTER-011"
    ));
}

#[test]
fn descriptor_projection_rejects_unordered_or_duplicate_required_executables() {
    let executables = "requiredExecutables:\n  - name: node\n    versionRequirement: \">=20\"\n";
    let ordered = DESCRIPTOR.replace(
        executables,
        "requiredExecutables:\n  - name: cargo\n    versionRequirement: \">=1\"\n  - name: node\n    versionRequirement: \">=20\"\n",
    );
    assert!(project_adapter_descriptor_yaml(&ordered).is_ok());

    let unordered = DESCRIPTOR.replace(
        executables,
        "requiredExecutables:\n  - name: node\n    versionRequirement: \">=20\"\n  - name: cargo\n    versionRequirement: \">=1\"\n",
    );
    assert!(matches!(
        project_adapter_descriptor_yaml(&unordered),
        Err(AdapterDescriptorProjectionError::Validation(error)) if error.code == "JACQUES-ADAPTER-011"
    ));

    let duplicate = DESCRIPTOR.replace(
        executables,
        "requiredExecutables:\n  - name: node\n    versionRequirement: \">=20\"\n  - name: node\n    versionRequirement: \">=21\"\n",
    );
    assert!(matches!(
        project_adapter_descriptor_yaml(&duplicate),
        Err(AdapterDescriptorProjectionError::Validation(error)) if error.code == "JACQUES-ADAPTER-011"
    ));
}

#[test]
fn descriptor_projection_normalizes_omitted_required_executables_and_version_requirement() {
    let no_executables = DESCRIPTOR.replace(
        "requiredExecutables:\n  - name: node\n    versionRequirement: \">=20\"\n",
        "",
    );
    let no_executables_json =
        project_adapter_descriptor_yaml(&no_executables).expect("optional list defaults");
    let no_executables_value: serde_json::Value =
        serde_json::from_str(&no_executables_json).expect("projection is JSON");
    assert_eq!(
        no_executables_value["requiredExecutables"],
        serde_json::json!([])
    );
    assert!(parse_canonical_adapter_descriptor_json(&no_executables_json).is_ok());

    let no_requirement = DESCRIPTOR.replace("    versionRequirement: \">=20\"\n", "");
    let no_requirement_json =
        project_adapter_descriptor_yaml(&no_requirement).expect("optional field omits");
    let no_requirement_value: serde_json::Value =
        serde_json::from_str(&no_requirement_json).expect("projection is JSON");
    assert_eq!(
        no_requirement_value["requiredExecutables"],
        serde_json::json!([{"name": "node"}])
    );
    assert!(parse_canonical_adapter_descriptor_json(&no_requirement_json).is_ok());
}
