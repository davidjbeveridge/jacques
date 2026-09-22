use jacques_core::{
    parse_canonical_component_contract_json, project_component_contract_yaml,
    serialize_component_contract_json, validate_component_contract_yaml,
};

const SOURCE: &str = include_str!("../../../fixtures/minimal/component-contract-button-v1.1.yaml");
const EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-component-contract-v1.1.json");

#[test]
fn v11_projection_is_exact_canonical_and_typed_round_trip() {
    let authored = validate_component_contract_yaml(SOURCE);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.contract.expect("typed v1.1 contract");
    let projected = project_component_contract_yaml(SOURCE).expect("fixture projects");
    assert_eq!(projected, EXPECTED);
    assert!(projected.ends_with('\n'));
    let parsed =
        parse_canonical_component_contract_json(EXPECTED).expect("expected canonical JSON parses");
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_component_contract_json(&parsed).unwrap(),
        EXPECTED
    );
}

#[test]
fn v11_projection_rejects_noncanonical_json() {
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(EXPECTED).expect("expected JSON"),
    )
    .expect("compact JSON");
    assert!(parse_canonical_component_contract_json("not json").is_err());
    assert!(parse_canonical_component_contract_json(&compact).is_err());
}
