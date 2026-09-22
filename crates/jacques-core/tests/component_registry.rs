use std::collections::BTreeMap;

use jacques_core::validate_component_registry_yaml;

const VALID: &str = include_str!("../../../fixtures/minimal/component-registry.yaml");
const CONTRACT: &str = include_str!("../../../fixtures/minimal/component-contract-button.yaml");

#[test]
fn validates_registry_fixture_and_optional_contract_content() {
    let mut sources = BTreeMap::new();
    sources.insert(
        "fixtures/minimal/component-contract-button.yaml".to_owned(),
        CONTRACT.to_owned(),
    );
    let result = validate_component_registry_yaml(VALID, &sources);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result.registry.expect("registry").components[0].id,
        "button"
    );
}

#[test]
fn rejects_duplicate_entries_unsafe_paths_and_invalid_impact_roots() {
    let source = VALID
        .replace("contractPath: fixtures/minimal/component-contract-button.yaml", "contractPath: ../button.yaml")
        .replace("    impactRoots:\n      - presentation.action\n      - accessibility.focus", "    impactRoots:\n      - invalid/root\n      - presentation.action\n      - presentation.action")
        ;
    let result = validate_component_registry_yaml(&source, &BTreeMap::new());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-006"));
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-010"));
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-011"));
}

#[test]
fn rejects_duplicate_component_ids() {
    let source = format!(
        "{VALID}\n  - id: button\n    contractPath: fixtures/minimal/other.yaml\n    contractVersion: 0.1.0\n    status: active\n    ownership: shared\n    layer: interactive-primitive\n    consumers: []\n    impactRoots: [presentation.action]\n"
    );
    let result = validate_component_registry_yaml(&source, &BTreeMap::new());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-REGISTRY-005")
    );
}

#[test]
fn rejects_cross_contract_identity_and_lifecycle_mismatches() {
    let source = VALID
        .replace("    contractVersion: 0.1.0", "    contractVersion: 2.0.0")
        .replace("    status: active", "    status: deprecated")
        .replace("    ownership: shared", "    ownership: application");
    let mut sources = BTreeMap::new();
    sources.insert(
        "fixtures/minimal/component-contract-button.yaml".to_owned(),
        CONTRACT.to_owned(),
    );
    let result = validate_component_registry_yaml(&source, &sources);
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-014"));
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-015"));
    assert!(codes.contains(&"JACQUES-COMPONENT-REGISTRY-017"));
}

#[test]
fn does_not_open_or_require_referenced_contract_paths() {
    let result = validate_component_registry_yaml(VALID, &BTreeMap::new());
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
}

#[test]
fn rejects_an_ownership_and_layer_pair_that_contracts_forbid() {
    let source = VALID
        .replace("    ownership: shared", "    ownership: feature")
        .replace("    layer: interactive-primitive", "    layer: foundation");
    let result = validate_component_registry_yaml(&source, &BTreeMap::new());
    let diagnostic = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-REGISTRY-019")
        .expect("incompatible ownership/layer should be diagnosed");
    assert_eq!(diagnostic.pointer.as_deref(), Some("/components/0/layer"));
    assert_eq!(diagnostic.location.as_ref().map(|item| item.line), Some(11));
}

#[test]
fn lifecycle_mapping_is_symmetric_for_planned_active_deprecated_and_retired() {
    let deprecated_contract = CONTRACT.replace(
        "deprecation:\n  status: active",
        "deprecation:\n  status: deprecated\n  replacement: other-component\n  message: Migrate to the replacement.",
    );
    for registry_status in ["planned", "active"] {
        let source = VALID.replace(
            "    status: active",
            &format!("    status: {registry_status}"),
        );
        let mut sources = BTreeMap::new();
        sources.insert(
            "fixtures/minimal/component-contract-button.yaml".to_owned(),
            deprecated_contract.clone(),
        );
        assert!(
            validate_component_registry_yaml(&source, &sources)
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == "JACQUES-COMPONENT-REGISTRY-017")
        );
    }

    let active_contract = CONTRACT.to_owned();
    for registry_status in ["deprecated", "retired"] {
        let source = VALID.replace(
            "    status: active",
            &format!("    status: {registry_status}"),
        );
        let mut sources = BTreeMap::new();
        sources.insert(
            "fixtures/minimal/component-contract-button.yaml".to_owned(),
            active_contract.clone(),
        );
        assert!(
            validate_component_registry_yaml(&source, &sources)
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == "JACQUES-COMPONENT-REGISTRY-017")
        );
    }
}

#[test]
fn source_locations_follow_component_pointers_through_lists_and_repeated_keys() {
    let invalid_root = VALID.replace("      - presentation.action", "      - invalid/root");
    let result = validate_component_registry_yaml(&invalid_root, &BTreeMap::new());
    let impact_root = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-REGISTRY-010")
        .expect("invalid impact root diagnostic");
    assert_eq!(
        impact_root.pointer.as_deref(),
        Some("/components/0/impactRoots/0")
    );
    assert_eq!(
        impact_root.location.as_ref().map(|item| item.line),
        Some(16)
    );

    let duplicate = format!(
        "{VALID}\n  - id: button\n    contractPath: fixtures/minimal/other.yaml\n    contractVersion: 0.1.0\n    status: active\n    ownership: shared\n    layer: interactive-primitive\n    consumers: []\n    impactRoots: [presentation.action]\n"
    );
    let result = validate_component_registry_yaml(&duplicate, &BTreeMap::new());
    let duplicate_id = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-REGISTRY-005")
        .expect("duplicate component diagnostic");
    assert_eq!(duplicate_id.pointer.as_deref(), Some("/components/1/id"));
    assert_eq!(
        duplicate_id.location.as_ref().map(|item| item.line),
        Some(19)
    );
}
