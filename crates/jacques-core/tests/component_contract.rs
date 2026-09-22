use jacques_core::validate_component_contract_yaml;

const VALID: &str = include_str!("../../../fixtures/minimal/component-contract-button.yaml");
const V1_1: &str = include_str!("../../../fixtures/minimal/component-contract-button-v1.1.yaml");
const UNDECLARED_FIXTURE_STATE: &str =
    include_str!("../../../fixtures/minimal/component-contract-undeclared-fixture-state.yaml");
const UNCOVERED_STATE: &str =
    include_str!("../../../fixtures/minimal/component-contract-uncovered-state.yaml");

#[test]
fn validates_the_checked_in_portable_component_contract() {
    let result = validate_component_contract_yaml(VALID);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(result.contract.expect("contract").id, "button");
}

#[test]
fn application_policy_enforces_native_and_private_headless_control_boundaries() {
    let cases = [
        (
            V1_1.replace(
                "boundary: native-first",
                "boundary: private-headless-wrapper",
            ),
            "JACQUES-COMPONENT-020",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
        (
            V1_1.replace("role: button", "role: combobox-field")
                .replace(
                    "boundary: native-first",
                    "boundary: private-headless-wrapper",
                ),
            "",
            "",
        ),
        (V1_1.replace("role: button", "role: disclosure"), "", ""),
        (V1_1.replace("role: button", "role: status"), "", ""),
        (
            V1_1.replace("role: button", "role: technical-details"),
            "",
            "",
        ),
        (
            V1_1.replace("role: button", "role: combobox-field"),
            "JACQUES-COMPONENT-020",
            "This composite control role requires the authored private-headless-wrapper boundary.",
        ),
        (
            V1_1.replace("role: button", "role: switch"),
            "JACQUES-COMPONENT-020",
            "This composite control role requires the authored private-headless-wrapper boundary.",
        ),
        (
            V1_1.replace("role: button", "role: disclosure").replace(
                "boundary: native-first",
                "boundary: private-headless-wrapper",
            ),
            "JACQUES-COMPONENT-020",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
        (
            V1_1.replace("role: button", "role: status").replace(
                "boundary: native-first",
                "boundary: private-headless-wrapper",
            ),
            "JACQUES-COMPONENT-020",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
        (
            V1_1.replace("role: button", "role: technical-details")
                .replace(
                    "boundary: native-first",
                    "boundary: private-headless-wrapper",
                ),
            "JACQUES-COMPONENT-020",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
    ];

    for (source, code, message) in cases {
        let first = validate_component_contract_yaml(&source);
        let second = validate_component_contract_yaml(&source);
        assert_eq!(first, second, "boundary validation must be deterministic");
        if code.is_empty() {
            assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
            continue;
        }
        assert_eq!(
            first.report.diagnostics().len(),
            1,
            "{:#?}",
            first.report.diagnostics()
        );
        let item = first.report.diagnostics().first().expect("one diagnostic");
        assert_eq!(item.code, code);
        assert_eq!(
            item.pointer.as_deref(),
            Some("/applicationPolicy/control/boundary")
        );
        assert_eq!(item.message, message);
    }
}

#[test]
fn application_policy_control_labelling_diagnostics_are_deterministic() {
    let cases = [
        (
            V1_1.replace("accessibleName: required", "accessibleName: not-applicable"),
            "/applicationPolicy/control/accessibleName",
            "An applicable control requires an accessible name declaration.",
        ),
        (
            V1_1.replace("visibleText: required", "visibleText: not-applicable"),
            "/applicationPolicy/control/visibleText",
            "A non-icon-only control requires visible text.",
        ),
        (
            V1_1.replace("icon: none", "icon: supplemental")
                .replace("visibleText: required", "visibleText: not-applicable"),
            "/applicationPolicy/control/visibleText",
            "A non-icon-only control requires visible text.",
        ),
        (
            V1_1.replace("icon: none", "icon: icon-only"),
            "/applicationPolicy/control/icon",
            "An icon-only control requires no visible text plus required accessible name and pointer tooltip declarations.",
        ),
    ];

    for (source, pointer, message) in cases {
        let first = validate_component_contract_yaml(&source);
        let second = validate_component_contract_yaml(&source);
        assert_eq!(first, second, "labelling validation must be deterministic");
        let diagnostics = first
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-COMPONENT-021")
            .collect::<Vec<_>>();
        assert_eq!(diagnostics.len(), 1, "{:#?}", first.report.diagnostics());
        assert_eq!(diagnostics[0].pointer.as_deref(), Some(pointer));
        assert_eq!(diagnostics[0].message, message);
    }
}

#[test]
fn compact_or_companion_profiles_require_all_preservation_intents() {
    for intent in [
        "preserve-primary-content",
        "preserve-critical-context",
        "preserve-primary-action",
        "preserve-accessible-names",
    ] {
        let source = VALID.replace(&format!("    - {intent}\n"), "");
        let result = validate_component_contract_yaml(&source);
        let diagnostics = result.report.diagnostics();
        let policy = diagnostics
            .iter()
            .find(|item| item.code == "JACQUES-COMPONENT-016")
            .expect("missing preservation intent policy diagnostic");
        assert_eq!(policy.pointer.as_deref(), Some("/responsive/collapseOrder"));
        assert_eq!(
            diagnostics
                .iter()
                .filter(|item| item.code == "JACQUES-COMPONENT-016")
                .count(),
            1
        );
    }
}

#[test]
fn authoring_only_profile_does_not_require_preservation_intents() {
    let source = VALID
        .replace(
            "    - authoring\n    - compact\n    - companion\n",
            "    - authoring\n",
        )
        .replace("    - preserve-critical-context\n", "");
    let result = validate_component_contract_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert!(
        !result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-016")
    );
}

#[test]
fn compact_only_profile_requires_missing_preservation_intent() {
    let source = VALID
        .replace(
            "    - authoring\n    - compact\n    - companion\n",
            "    - compact\n",
        )
        .replace("    - preserve-critical-context\n", "");
    let result = validate_component_contract_yaml(&source);
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-016")
    );
}

#[test]
fn companion_only_profile_requires_missing_preservation_intent() {
    let source = VALID
        .replace(
            "    - authoring\n    - compact\n    - companion\n",
            "    - companion\n",
        )
        .replace("    - preserve-critical-context\n", "");
    let result = validate_component_contract_yaml(&source);
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-016")
    );
}

#[test]
fn responsive_policy_diagnostic_is_deterministic() {
    let source = VALID.replace("    - preserve-critical-context\n", "");
    let first = validate_component_contract_yaml(&source);
    let second = validate_component_contract_yaml(&source);
    assert_eq!(first, second);
}

#[test]
fn canonical_full_collapse_order_is_valid() {
    let source = source_with_collapse_order(&[
        "remove-decoration",
        "reduce-nonessential-metadata",
        "use-approved-short-labels",
        "move-infrequent-actions-to-overflow",
        "recompose-multi-column-layouts",
        "reduce-density-within-approved-limits",
        "preserve-primary-content",
        "preserve-critical-context",
        "preserve-primary-action",
        "preserve-accessible-names",
    ]);
    let result = validate_component_contract_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
}

#[test]
fn sparse_collapse_order_is_a_valid_subsequence() {
    let result = validate_component_contract_yaml(VALID);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert!(
        !result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-018")
    );
}

#[test]
fn every_adjacent_collapse_order_inversion_has_one_exact_diagnostic() {
    let canonical = canonical_collapse_order();
    for index in 0..canonical.len() - 1 {
        let mut inversion = canonical.clone();
        inversion.swap(index, index + 1);
        let result = validate_component_contract_yaml(&source_with_collapse_order(&inversion));
        let diagnostics = result
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-COMPONENT-018")
            .collect::<Vec<_>>();
        assert_eq!(diagnostics.len(), 1, "inversion at {index}");
        assert_eq!(
            diagnostics[0].pointer.as_deref(),
            Some("/responsive/collapseOrder")
        );
        assert_eq!(
            diagnostics[0].message,
            format!(
                "Responsive collapseOrder must be a strictly increasing subsequence of the canonical collapse sequence: '{}' appears before '{}'.",
                canonical[index + 1],
                canonical[index],
            )
        );
    }
}

#[test]
fn cross_boundary_collapse_order_inversion_is_rejected_once_and_deterministically() {
    let mut inversion = canonical_collapse_order();
    inversion.swap(5, 6);
    let source = source_with_collapse_order(&inversion);
    let first = validate_component_contract_yaml(&source);
    let second = validate_component_contract_yaml(&source);
    assert_eq!(first, second);
    let diagnostics = first
        .report
        .diagnostics()
        .iter()
        .filter(|item| item.code == "JACQUES-COMPONENT-018")
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].pointer.as_deref(),
        Some("/responsive/collapseOrder")
    );
}

fn canonical_collapse_order() -> Vec<&'static str> {
    vec![
        "remove-decoration",
        "reduce-nonessential-metadata",
        "use-approved-short-labels",
        "move-infrequent-actions-to-overflow",
        "recompose-multi-column-layouts",
        "reduce-density-within-approved-limits",
        "preserve-primary-content",
        "preserve-critical-context",
        "preserve-primary-action",
        "preserve-accessible-names",
    ]
}

fn source_with_collapse_order(steps: &[&str]) -> String {
    let collapse_order = steps.iter().fold(String::new(), |mut order, step| {
        order.push_str("    - ");
        order.push_str(step);
        order.push('\n');
        order
    });
    let start = "  collapseOrder:\n";
    let end = "platformBehavior:\n";
    let start_index = VALID.find(start).expect("collapseOrder in fixture") + start.len();
    let end_index = VALID[start_index..]
        .find(end)
        .map(|index| start_index + index)
        .expect("platformBehavior after collapseOrder");
    format!(
        "{}{}{}",
        &VALID[..start_index],
        collapse_order,
        &VALID[end_index..]
    )
}

#[test]
fn platform_behaviors_require_accessibility_prerequisites() {
    let cases = [
        (
            "native-focus",
            &["keyboard-navigation", "visible-focus"][..],
        ),
        ("native-dismissal", &["escape-and-dismissal"][..]),
        ("native-text-scaling", &["zoom-and-text-resizing"][..]),
        (
            "native-accessibility",
            &["correct-semantics", "programmatic-labels"][..],
        ),
    ];
    for (behavior, prerequisites) in cases {
        let valid_source = platform_behavior_source(behavior, prerequisites);
        let valid_result = validate_component_contract_yaml(&valid_source);
        assert!(
            valid_result.is_valid(),
            "{behavior} exact prerequisites: {:#?}",
            valid_result.report.diagnostics()
        );

        for missing in prerequisites {
            let source = if prerequisites.len() == 1 {
                valid_source.replace(
                    &format!("  requirements:\n    - {missing}\n"),
                    "  requirements: []\n",
                )
            } else {
                valid_source.replace(&format!("    - {missing}\n"), "")
            };
            let first = validate_component_contract_yaml(&source);
            let second = validate_component_contract_yaml(&source);
            assert_eq!(first, second, "{behavior} missing {missing}");
            let diagnostics = first
                .report
                .diagnostics()
                .iter()
                .filter(|item| item.code == "JACQUES-COMPONENT-017")
                .collect::<Vec<_>>();
            assert_eq!(diagnostics.len(), 1, "{behavior} missing {missing}");
            assert_eq!(
                diagnostics[0].pointer.as_deref(),
                Some("/platformBehavior/0/behaviors")
            );
            assert_eq!(
                diagnostics[0].message,
                format!(
                    "Platform 'Web' declares behavior prerequisites that are missing from accessibility.requirements: {missing}."
                )
            );
        }
    }
}

#[test]
fn native_size_class_has_no_accessibility_prerequisite() {
    let source = platform_behavior_source("native-size-class", &[]);
    let result = validate_component_contract_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
}

fn platform_behavior_source(behavior: &str, prerequisites: &[&str]) -> String {
    let requirements = if prerequisites.is_empty() {
        "  requirements: []\n".to_owned()
    } else {
        let values = prerequisites
            .iter()
            .fold(String::new(), |mut values, requirement| {
                values.push_str("    - ");
                values.push_str(requirement);
                values.push('\n');
                values
            });
        format!("  requirements:\n{values}")
    };
    VALID
        .replace(
            "accessibility:\n  requirements:\n    - keyboard-navigation\n    - visible-focus\n    - correct-semantics\n    - programmatic-labels\n    - practical-hit-areas\nresponsive:\n",
            &format!("accessibility:\n{requirements}responsive:\n"),
        )
        .replace(
            "      - native-accessibility\n",
            "      - native-size-class\n",
        )
        .replace("      - native-focus\n", &format!("      - {behavior}\n"))
}

#[test]
fn rejects_cross_field_contract_failures_with_stable_codes() {
    let source = VALID
        .replace("ownership: shared", "ownership: feature")
        .replace("      - disabled\n", "      - absent\n")
        .replace("  status: active", "  status: deprecated")
        .replace(
            "implementations: []",
            "implementations:\n  - surfaceId: web\n    status: planned\n  - surfaceId: web\n    status: implemented",
        );
    let result = validate_component_contract_yaml(&source);
    assert!(!result.is_valid());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-COMPONENT-007"));
    assert!(codes.contains(&"JACQUES-COMPONENT-008"));
    assert!(codes.contains(&"JACQUES-COMPONENT-009"));
    assert!(codes.contains(&"JACQUES-COMPONENT-010"));
    assert!(codes.contains(&"JACQUES-COMPONENT-013"));
}

#[test]
fn retains_extensions_and_rejects_ordinary_unknown_keys() {
    let result = validate_component_contract_yaml(&VALID.replace(
        "x-example-vendor:",
        "ordinaryUnknown: true\nx-example-vendor:",
    ));
    assert!(!result.is_valid());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-005")
    );
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-003")
    );
}

#[test]
fn extensions_are_preserved_only_as_closed_metadata_and_support_one_character_names() {
    let valid = VALID.replace("x-example-vendor:", "x-a:");
    let parsed = validate_component_contract_yaml(&valid);
    assert!(parsed.is_valid());
    assert_eq!(
        parsed
            .contract
            .expect("valid extension metadata")
            .extensions
            .get("x-a")
            .map(|metadata| metadata.note.as_str()),
        Some("Retained provenance metadata only; not a styling or rendering API.")
    );

    let invalid = VALID.replace(
        "x-example-vendor:\n  note: Retained provenance metadata only; not a styling or rendering API.\n  tags:\n    - fixture",
        "x-example-vendor:\n  style: \"color: red\"",
    );
    let result = validate_component_contract_yaml(&invalid);
    assert!(!result.is_valid());
    assert!(
        result.report.diagnostics().iter().any(
            |item| item.code == "JACQUES-COMPONENT-002" || item.code == "JACQUES-COMPONENT-003"
        ),
        "{:#?}",
        result.report.diagnostics()
    );
}

#[test]
fn preserves_jacques_owned_extension_metadata_without_treating_it_as_vendor_metadata() {
    let source = format!("x-jacques:\n  provenance:\n    note: JACQUES-owned provenance\n{VALID}");
    let result = validate_component_contract_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result
            .contract
            .expect("valid x-jacques metadata")
            .jacques_extensions
            .get("provenance")
            .map(|metadata| metadata.note.as_str()),
        Some("JACQUES-owned provenance")
    );
}

#[test]
fn requires_full_dynamic_text_coverage_and_explicit_truncation_limits() {
    let missing_stress = VALID.replace("      - long-word\n", "");
    let stress = validate_component_contract_yaml(&missing_stress);
    assert!(
        stress
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-015")
    );

    let missing_limit = VALID.replace("overflowPolicy: wrap", "overflowPolicy: truncate-lines");
    let limit = validate_component_contract_yaml(&missing_limit);
    assert!(
        limit
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-014")
    );

    let valid_limit = VALID.replace(
        "overflowPolicy: wrap",
        "overflowPolicy: truncate-lines\n    maxLines: 2",
    );
    assert!(validate_component_contract_yaml(&valid_limit).is_valid());

    let excess_limit = VALID.replace(
        "overflowPolicy: wrap",
        "overflowPolicy: wrap\n    maxLines: 2",
    );
    let excess = validate_component_contract_yaml(&excess_limit);
    assert!(
        excess
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-COMPONENT-014")
    );
}

#[test]
fn diagnostic_has_a_pointer_and_source_location() {
    let result = validate_component_contract_yaml(&VALID.replace("id: button", "id: Button"));
    let item = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-COMPONENT-006" && item.pointer.as_deref() == Some("/id"))
        .expect("id error");
    assert_eq!(item.code, "JACQUES-COMPONENT-006");
    assert_eq!(item.location.as_ref().map(|value| value.line), Some(3));
}

#[test]
fn undeclared_fixture_state_points_to_its_exact_nested_list_item() {
    let result = validate_component_contract_yaml(UNDECLARED_FIXTURE_STATE);
    let item = result
        .report
        .diagnostics()
        .iter()
        .find(|item| {
            item.code == "JACQUES-COMPONENT-009"
                && item.pointer.as_deref() == Some("/fixtures/1/states/0")
        })
        .expect("undeclared fixture state diagnostic");
    assert_eq!(item.location.as_ref().map(|value| value.line), Some(78));
    assert_eq!(item.location.as_ref().map(|value| value.column), Some(7));
}

#[test]
fn uncovered_state_points_to_its_exact_top_level_state_id() {
    let result = validate_component_contract_yaml(UNCOVERED_STATE);
    let item = result
        .report
        .diagnostics()
        .iter()
        .find(|item| {
            item.code == "JACQUES-COMPONENT-010" && item.pointer.as_deref() == Some("/states/1/id")
        })
        .expect("uncovered state diagnostic");
    assert_eq!(item.location.as_ref().map(|value| value.line), Some(28));
    assert_eq!(item.location.as_ref().map(|value| value.column), Some(5));
}
