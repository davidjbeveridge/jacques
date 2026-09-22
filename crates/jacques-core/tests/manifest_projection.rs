use jacques_core::{
    ManifestProjectionError, parse_canonical_manifest_json, project_manifest_yaml,
    serialize_manifest_json, validate_manifest_yaml,
};

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const V11_WORKSPACE_MANIFEST: &str =
    include_str!("../../../fixtures/workspace-topologies-v11/jacques.yaml");

#[test]
fn projects_minimal_manifest_to_a_typed_canonical_round_trip() {
    let projected = project_manifest_yaml(MINIMAL_MANIFEST).expect("minimal manifest projects");
    assert!(projected.ends_with('\n'));
    assert!(!projected.ends_with("\n\n"));

    let parsed = parse_canonical_manifest_json(&projected).expect("canonical manifest parses");
    assert_eq!(parsed.id, "minimal-workspace");
    assert_eq!(
        serialize_manifest_json(&parsed).expect("typed manifest serializes"),
        projected
    );
}

#[test]
fn projects_v11_workspace_manifest_to_a_typed_canonical_round_trip() {
    let projected = project_manifest_yaml(V11_WORKSPACE_MANIFEST).expect("v1.1 manifest projects");
    let parsed = parse_canonical_manifest_json(&projected).expect("canonical v1.1 manifest parses");
    let expected = validate_manifest_yaml(V11_WORKSPACE_MANIFEST)
        .manifest
        .expect("v1.1 manifest validates");

    assert_eq!(parsed, expected);
    assert_eq!(
        serialize_manifest_json(&parsed).expect("typed manifest serializes"),
        projected
    );
}

#[test]
fn refuses_invalid_and_noncanonical_manifest_json() {
    assert!(project_manifest_yaml("schemaVersion: '1.0'\n").is_err());
    assert!(parse_canonical_manifest_json("not json").is_err());

    let canonical = project_manifest_yaml(MINIMAL_MANIFEST).expect("minimal manifest projects");
    assert!(parse_canonical_manifest_json(canonical.trim_end()).is_err());
    assert!(parse_canonical_manifest_json(&canonical.replace('\n', "")).is_err());

    let invalid = canonical.replace("\"id\": \"minimal-workspace\"", "\"id\": \"\"");
    assert!(parse_canonical_manifest_json(&invalid).is_err());

    match project_manifest_yaml("schemaVersion: '1.0'\n") {
        Err(ManifestProjectionError::Validation(validation)) => assert!(!validation.is_valid()),
        result => panic!("expected validation error, got {result:?}"),
    }
}
