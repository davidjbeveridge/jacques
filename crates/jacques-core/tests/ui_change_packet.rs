use jacques_core::validate_ui_change_packet_yaml;

const VALID: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml");
const V1_1: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results-v1.1.yaml");

#[test]
fn validates_the_checked_in_ui_change_packet() {
    let result = validate_ui_change_packet_yaml(VALID);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let packet = result.packet.expect("packet");
    assert_eq!(packet.id, "strategy-results");
    assert_eq!(
        packet
            .vendor_extensions
            .get("provenance")
            .map(|metadata| metadata.note.as_str()),
        Some("Provenance metadata only; not a review result or rendering API.")
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn v1_1_application_policy_rejects_each_incoherent_authored_obligation_deterministically() {
    let form_policy = "  form:\n    applicability: applicable\n    labelContentRequirementId: current-status\n    errorContentRequirementId: last-update\n";
    let cases = vec![
        (
            V1_1.replacen(
                "          interactionId: retry",
                "          interactionId: missing-interaction",
                1,
            ),
            "JACQUES-CHANGE-PACKET-020",
            "/applicationPolicy/regions/0/controls/0/interactionId",
            "Policy control 'retry-results' references undeclared interaction 'missing-interaction'.",
            "          interactionId: missing-interaction",
        ),
        (
            V1_1.replacen(
                "          componentId: button",
                "          componentId: missing-component",
                1,
            ),
            "JACQUES-CHANGE-PACKET-020",
            "/applicationPolicy/regions/0/controls/0/componentId",
            "Policy control 'retry-results' references undeclared component 'missing-component'.",
            "          componentId: missing-component",
        ),
        (
            V1_1.replacen(
                "          placement: visible",
                "          placement: overflow",
                1,
            ),
            "JACQUES-CHANGE-PACKET-021",
            "/applicationPolicy/regions/0/controls",
            "Policy controls exceed the conservative location-specific density or overflow budget.",
            "      controls:",
        ),
        (
            V1_1.replacen(
                "            usage: supplemental",
                "            usage: icon-only",
                1,
            ),
            "JACQUES-CHANGE-PACKET-022",
            "/applicationPolicy/regions/0/controls/0/icons/usage",
            "An icon-only consequential control requires no visible text, a required accessible name, a required pointer tooltip, and accessible-icon-button-names coverage.",
            "            usage: icon-only",
        ),
        (
            V1_1.replacen(
                "    technicalDetailIds: []",
                "    technicalDetailIds:\n      - missing-detail",
                1,
            )
            .replacen(
                "      advancedOptions:",
                "        - id: technical-details\n          interactionId: retry\n          componentId: status-banner\n          role: technical-details\n          boundary: native-first\n          purpose: technical-details\n          importance: secondary\n          placement: visible\n          visibleText: required\n          accessibleName: required\n          icons:\n            usage: none\n            pointerTooltip: not-applicable\n      advancedOptions:",
                1,
            ),
            "JACQUES-CHANGE-PACKET-023",
            "/applicationPolicy/content/technicalDetailIds/0",
            "technicalDetailIds references undeclared content requirement 'missing-detail'.",
            "      - missing-detail",
        ),
        (
            V1_1.replacen(
                "  form:\n    applicability: not-applicable\n",
                form_policy,
                1,
            ),
            "JACQUES-CHANGE-PACKET-024",
            "/applicationPolicy/form/applicability",
            "Applicable form policy requires label and error-explanation content links, keyboard and focus obligations, semantic and programmatic labels, accessible errors, and a recoverable-error state.",
            "    applicability: applicable",
        ),
        (
            V1_1.replacen("    motion: none", "    motion: meaningful", 1),
            "JACQUES-CHANGE-PACKET-025",
            "/applicationPolicy/visual/motion",
            "Meaningful motion requires reduced-motion support.",
            "    motion: meaningful",
        ),
        (
            V1_1.replacen(
                "          boundary: native-first",
                "          boundary: private-headless-wrapper",
                1,
            ),
            "JACQUES-CHANGE-PACKET-026",
            "/applicationPolicy/regions/0/controls/0/boundary",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
            "          boundary: private-headless-wrapper",
        ),
    ];

    for (source, code, pointer, message, line) in cases {
        let first = validate_ui_change_packet_yaml(&source);
        let second = validate_ui_change_packet_yaml(&source);
        assert_eq!(
            first, second,
            "policy validation must be deterministic: {code}"
        );
        assert_eq!(
            first.report.diagnostics().len(),
            1,
            "{code}: {:#?}",
            first.report.diagnostics()
        );
        let item = first.report.diagnostics().first().expect("one diagnostic");
        assert_eq!(item.code, code);
        assert_eq!(item.pointer.as_deref(), Some(pointer));
        assert_eq!(item.message, message);
        let line_number = source
            .lines()
            .position(|candidate| candidate == line)
            .expect("mutant source line")
            + 1;
        let column = line.len() - line.trim_start().len() + 1;
        assert_eq!(
            item.location
                .as_ref()
                .map(|location| (location.line, location.column)),
            Some((line_number, column)),
            "{code} source location"
        );
    }
}

#[test]
fn v1_1_policy_hardening_rejects_authored_contract_gaps_at_source_locations() {
    let cases = [
        (
            V1_1.replacen("          accessibleName: required", "          accessibleName: not-applicable", 1),
            "JACQUES-CHANGE-PACKET-027",
            "/applicationPolicy/regions/0/controls/0/accessibleName",
            "          accessibleName: not-applicable",
        ),
        (
            V1_1.replacen("          purpose: action", "          purpose: navigation", 1),
            "JACQUES-CHANGE-PACKET-027",
            "/applicationPolicy/regions/0/controls/0/purpose",
            "          purpose: navigation",
        ),
        (
            V1_1.replacen("      capabilityProfiles:\n        - authoring\n        - compact", "      capabilityProfiles:\n        - compact", 1)
                .replacen("      location: error-state", "      location: page-header", 1)
                .replacen(
                    "      advancedOptions:",
                    "        - id: secondary-results\n          interactionId: retry\n          componentId: button\n          role: button\n          boundary: native-first\n          purpose: action\n          importance: secondary\n          placement: visible\n          visibleText: required\n          accessibleName: required\n          icons:\n            usage: none\n            pointerTooltip: not-applicable\n      advancedOptions:",
                    1,
                ),
            "JACQUES-CHANGE-PACKET-021",
            "/applicationPolicy/regions/0/controls",
            "      controls:",
        ),
        (
            V1_1.replacen("  form:\n    applicability: not-applicable\n", "  form:\n    applicability: not-applicable\n    labelContentRequirementId: current-status\n", 1),
            "JACQUES-CHANGE-PACKET-003",
            "/applicationPolicy/form",
            "  form:",
        ),
        (
            V1_1.replacen("    technicalDetailIds: []", "    technicalDetailIds:\n      - last-update", 1),
            "JACQUES-CHANGE-PACKET-027",
            "/applicationPolicy/content/technicalDetailIds",
            "    technicalDetailIds:",
        ),
    ];

    for (source, code, pointer, line) in cases {
        let first = validate_ui_change_packet_yaml(&source);
        let second = validate_ui_change_packet_yaml(&source);
        assert_eq!(
            first, second,
            "policy hardening must be deterministic: {pointer}"
        );
        let item = first
            .report
            .diagnostics()
            .iter()
            .find(|item| item.code == code && item.pointer.as_deref() == Some(pointer))
            .unwrap_or_else(|| {
                panic!(
                    "missing {code} at {pointer}: {:#?}",
                    first.report.diagnostics()
                )
            });
        let line_number = source
            .lines()
            .position(|candidate| candidate == line)
            .unwrap()
            + 1;
        assert_eq!(
            item.location.as_ref().map(|location| location.line),
            Some(line_number)
        );
    }
}

#[test]
fn v1_1_policy_rejects_duplicate_technical_detail_ids_and_region_profiles() {
    let technical = V1_1.replacen(
        "    technicalDetailIds: []",
        "    technicalDetailIds:\n      - last-update\n      - last-update",
        1,
    );
    let profiles = V1_1.replacen(
        "        - compact",
        "        - compact\n        - compact",
        1,
    );
    for (source, pointer, line) in [
        (
            technical,
            "/applicationPolicy/content/technicalDetailIds",
            "    technicalDetailIds:",
        ),
        (
            profiles,
            "/applicationPolicy/regions/0/capabilityProfiles",
            "      capabilityProfiles:",
        ),
    ] {
        let first = validate_ui_change_packet_yaml(&source);
        let second = validate_ui_change_packet_yaml(&source);
        assert_eq!(first, second);
        let item = first
            .report
            .diagnostics()
            .first()
            .expect("schema diagnostic");
        assert_eq!(item.code, "JACQUES-CHANGE-PACKET-003");
        assert_eq!(item.pointer.as_deref(), Some(pointer));
        let line_number = source
            .lines()
            .position(|candidate| candidate == line)
            .unwrap()
            + 1;
        assert_eq!(
            item.location.as_ref().map(|location| location.line),
            Some(line_number)
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn application_policy_enforces_native_and_private_headless_control_boundaries() {
    let cases = [
        (
            V1_1.replacen(
                "          boundary: native-first",
                "          boundary: private-headless-wrapper",
                1,
            ),
            "JACQUES-CHANGE-PACKET-026",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
        (
            V1_1.replacen("      location: error-state", "      location: toolbar", 1)
                .replacen(
                    "          role: button",
                    "          role: combobox-field",
                    1,
                )
                .replacen(
                    "          purpose: action",
                    "          purpose: selection",
                    1,
                )
                .replacen(
                    "          boundary: native-first",
                    "          boundary: private-headless-wrapper",
                    1,
                ),
            "",
            "",
        ),
        (
            V1_1.replacen("      location: error-state", "      location: toolbar", 1)
                .replacen(
                    "          role: button",
                    "          role: combobox-field",
                    1,
                )
                .replacen(
                    "          purpose: action",
                    "          purpose: selection",
                    1,
                ),
            "JACQUES-CHANGE-PACKET-026",
            "This composite control role requires the authored private-headless-wrapper boundary.",
        ),
        (
            V1_1.replacen("      location: error-state", "      location: toolbar", 1)
                .replacen("          role: button", "          role: switch", 1)
                .replacen(
                    "          purpose: action",
                    "          purpose: selection",
                    1,
                ),
            "JACQUES-CHANGE-PACKET-026",
            "This composite control role requires the authored private-headless-wrapper boundary.",
        ),
        (
            V1_1.replacen("      location: error-state", "      location: toolbar", 1)
                .replacen("          role: button", "          role: disclosure", 1)
                .replacen(
                    "          purpose: action",
                    "          purpose: disclosure",
                    1,
                )
                .replacen(
                    "          boundary: native-first",
                    "          boundary: private-headless-wrapper",
                    1,
                ),
            "JACQUES-CHANGE-PACKET-026",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
        (
            V1_1.replacen("      location: error-state", "      location: toolbar", 1)
                .replacen(
                    "          role: button",
                    "          role: technical-details",
                    1,
                )
                .replacen(
                    "          purpose: action",
                    "          purpose: technical-details",
                    1,
                )
                .replacen(
                    "          boundary: native-first",
                    "          boundary: private-headless-wrapper",
                    1,
                ),
            "JACQUES-CHANGE-PACKET-026",
            "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.",
        ),
    ];

    for (source, code, message) in cases {
        let first = validate_ui_change_packet_yaml(&source);
        let second = validate_ui_change_packet_yaml(&source);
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
            Some("/applicationPolicy/regions/0/controls/0/boundary")
        );
        assert_eq!(item.message, message);
    }
}

#[test]
fn application_policy_requires_disclosure_purposes_for_menus_and_tabs() {
    for role in ["menu", "tabs"] {
        let valid = policy_region_source("toolbar", "        - authoring\n")
            .replacen(
                "          role: button",
                &format!("          role: {role}"),
                1,
            )
            .replacen(
                "          boundary: native-first",
                "          boundary: private-headless-wrapper",
                1,
            )
            .replacen(
                "          purpose: action",
                "          purpose: disclosure",
                1,
            );
        assert!(
            validate_ui_change_packet_yaml(&valid).is_valid(),
            "{role}: {:#?}",
            validate_ui_change_packet_yaml(&valid).report.diagnostics()
        );

        let invalid = valid.replacen(
            "          purpose: disclosure",
            "          purpose: action",
            1,
        );
        let result = validate_ui_change_packet_yaml(&invalid);
        assert_eq!(
            result.report.diagnostics().len(),
            1,
            "{role}: {:#?}",
            result.report.diagnostics()
        );
        let item = result.report.diagnostics().first().expect("one diagnostic");
        assert_eq!(item.code, "JACQUES-CHANGE-PACKET-027");
        assert_eq!(
            item.pointer.as_deref(),
            Some("/applicationPolicy/regions/0/controls/0/purpose")
        );
        assert_eq!(
            item.message,
            "The control role must use its required application-policy purpose."
        );
    }
}

#[test]
fn region_density_uses_the_section_41_1_location_matrix() {
    for location in ["panel-header", "table-row"] {
        let source = policy_region_source(location, "        - compact\n")
            .replacen(
                "          importance: primary",
                "          importance: secondary",
                1,
            )
            .replacen(
                "          placement: visible",
                "          placement: overflow",
                1,
            );
        assert!(
            validate_ui_change_packet_yaml(&source).is_valid(),
            "{location}: {:#?}",
            validate_ui_change_packet_yaml(&source).report.diagnostics()
        );
    }

    let compact_page_header = append_policy_control(
        &policy_region_source("page-header", "        - compact\n"),
        policy_control("secondary-results", "secondary", "overflow"),
    );
    assert!(
        validate_ui_change_packet_yaml(&compact_page_header).is_valid(),
        "{:#?}",
        validate_ui_change_packet_yaml(&compact_page_header)
            .report
            .diagnostics()
    );

    let form_footer = append_policy_control(
        &policy_region_source("form-footer", "        - authoring\n"),
        policy_control("cancel-results", "secondary", "visible"),
    );
    assert!(
        validate_ui_change_packet_yaml(&form_footer).is_valid(),
        "{:#?}",
        validate_ui_change_packet_yaml(&form_footer)
            .report
            .diagnostics()
    );
    assert_density_rejected(&form_footer.replacen(
        "          placement: visible",
        "          placement: overflow",
        1,
    ));
    assert_density_rejected(&append_policy_control(
        &form_footer,
        policy_control("destructive-results", "destructive", "visible"),
    ));

    let empty_state_with_extra = append_policy_control(
        &policy_region_source("empty-state", "        - authoring\n"),
        policy_control("secondary-results", "secondary", "visible"),
    );
    assert_density_rejected(&empty_state_with_extra);

    let error_state_with_details = append_policy_control(
        &policy_region_source("error-state", "        - authoring\n"),
        technical_details_control("technical-details", "visible"),
    );
    assert!(
        validate_ui_change_packet_yaml(&error_state_with_details).is_valid(),
        "{:#?}",
        validate_ui_change_packet_yaml(&error_state_with_details)
            .report
            .diagnostics()
    );
    let error_state_with_extra = append_policy_control(
        &error_state_with_details,
        status_control("status-details", "visible"),
    );
    assert_density_rejected(&error_state_with_extra);

    for importance in ["destructive", "bulk"] {
        let source = append_policy_control(
            &policy_region_source("page-header", "        - authoring\n"),
            policy_control(&format!("{importance}-results"), importance, "visible"),
        );
        assert_density_rejected(&source);
    }

    let toolbar = append_policy_control(
        &append_policy_control(
            &append_policy_control(
                &policy_region_source("toolbar", "        - authoring\n"),
                policy_control("secondary-results", "secondary", "visible"),
            ),
            policy_control("destructive-results", "destructive", "visible"),
        ),
        policy_control("bulk-results", "bulk", "visible"),
    );
    assert!(
        validate_ui_change_packet_yaml(&toolbar).is_valid(),
        "{:#?}",
        validate_ui_change_packet_yaml(&toolbar)
            .report
            .diagnostics()
    );
}

fn policy_region_source(location: &str, profiles: &str) -> String {
    V1_1.replacen(
        "      location: error-state",
        &format!("      location: {location}"),
        1,
    )
    .replacen(
        "      capabilityProfiles:\n        - authoring\n        - compact",
        &format!("      capabilityProfiles:\n{profiles}"),
        1,
    )
}

fn append_policy_control(source: &str, control: impl AsRef<str>) -> String {
    source.replacen(
        "      advancedOptions:",
        &format!("{}      advancedOptions:", control.as_ref()),
        1,
    )
}

fn policy_control(id: &str, importance: &str, placement: &str) -> String {
    format!(
        "        - id: {id}\n          interactionId: retry\n          componentId: button\n          role: button\n          boundary: native-first\n          purpose: action\n          importance: {importance}\n          placement: {placement}\n          visibleText: required\n          accessibleName: required\n          icons:\n            usage: none\n            pointerTooltip: not-applicable\n"
    )
}

fn technical_details_control(id: &str, placement: &str) -> String {
    format!(
        "        - id: {id}\n          interactionId: retry\n          componentId: button\n          role: technical-details\n          boundary: native-first\n          purpose: technical-details\n          importance: secondary\n          placement: {placement}\n          visibleText: required\n          accessibleName: required\n          icons:\n            usage: none\n            pointerTooltip: not-applicable\n"
    )
}

fn status_control(id: &str, placement: &str) -> String {
    format!(
        "        - id: {id}\n          interactionId: retry\n          componentId: button\n          role: status\n          boundary: native-first\n          purpose: status\n          importance: secondary\n          placement: {placement}\n          visibleText: required\n          accessibleName: required\n          icons:\n            usage: none\n            pointerTooltip: not-applicable\n"
    )
}

fn assert_density_rejected(source: &str) {
    let first = validate_ui_change_packet_yaml(source);
    let second = validate_ui_change_packet_yaml(source);
    assert_eq!(first, second, "density validation must be deterministic");
    assert_eq!(
        first.report.diagnostics().len(),
        1,
        "{:#?}",
        first.report.diagnostics()
    );
    let item = first.report.diagnostics().first().expect("one diagnostic");
    assert_eq!(item.code, "JACQUES-CHANGE-PACKET-021");
    assert_eq!(
        item.pointer.as_deref(),
        Some("/applicationPolicy/regions/0/controls")
    );
    assert_eq!(
        item.message,
        "Policy controls exceed the conservative location-specific density or overflow budget."
    );
}

#[test]
fn compact_or_companion_profiles_require_each_preservation_intent() {
    for intent in [
        "preserve-primary-content",
        "preserve-critical-context",
        "preserve-primary-action",
        "preserve-accessible-names",
    ] {
        let source = VALID.replace(&format!("    - {intent}\n"), "");
        let first = validate_ui_change_packet_yaml(&source);
        let second = validate_ui_change_packet_yaml(&source);
        assert_eq!(
            first, second,
            "missing intent must be deterministic: {intent}"
        );

        let diagnostics = first
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-CHANGE-PACKET-019")
            .collect::<Vec<_>>();
        assert_eq!(diagnostics.len(), 1, "missing intent: {intent}");
        assert_eq!(
            diagnostics[0].pointer.as_deref(),
            Some("/responsive/collapseOrder")
        );
        assert_eq!(
            diagnostics[0].message,
            format!(
                "Compact or companion responsive profiles require these preservation intents in collapseOrder: {intent}."
            )
        );
    }
}

#[test]
fn authoring_only_profile_does_not_require_preservation_intents() {
    let source = VALID
        .replace("    - authoring\n    - compact\n", "    - authoring\n")
        .replace("    - preserve-critical-context\n", "");
    let result = validate_ui_change_packet_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert!(
        !result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-CHANGE-PACKET-019")
    );
}

#[test]
fn compact_only_profile_requires_preservation_intents() {
    let source = VALID
        .replace("    - authoring\n    - compact\n", "    - compact\n")
        .replace("    - preserve-primary-action\n", "");
    let result = validate_ui_change_packet_yaml(&source);
    let diagnostics = result
        .report
        .diagnostics()
        .iter()
        .filter(|item| item.code == "JACQUES-CHANGE-PACKET-019")
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "Compact or companion responsive profiles require these preservation intents in collapseOrder: preserve-primary-action."
    );
}

#[test]
fn companion_only_profile_requires_preservation_intents() {
    let source = VALID
        .replace("    - authoring\n    - compact\n", "    - companion\n")
        .replace("    - preserve-primary-action\n", "");
    let result = validate_ui_change_packet_yaml(&source);
    let diagnostics = result
        .report
        .diagnostics()
        .iter()
        .filter(|item| item.code == "JACQUES-CHANGE-PACKET-019")
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].message,
        "Compact or companion responsive profiles require these preservation intents in collapseOrder: preserve-primary-action."
    );
}

#[test]
fn collapse_order_accepts_sparse_and_full_canonical_sequences() {
    assert!(validate_ui_change_packet_yaml(VALID).is_valid());
    let source = source_with_collapse_order(&canonical_collapse_order());
    assert!(validate_ui_change_packet_yaml(&source).is_valid());
}

#[test]
fn every_adjacent_collapse_order_inversion_has_one_exact_diagnostic() {
    let canonical = canonical_collapse_order();
    for index in 0..canonical.len() - 1 {
        let mut inversion = canonical.clone();
        inversion.swap(index, index + 1);
        let result = validate_ui_change_packet_yaml(&source_with_collapse_order(&inversion));
        let diagnostics = result
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-CHANGE-PACKET-018")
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
    let first = validate_ui_change_packet_yaml(&source);
    let second = validate_ui_change_packet_yaml(&source);
    assert_eq!(first, second);
    assert_eq!(
        first
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-CHANGE-PACKET-018")
            .count(),
        1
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
    let start_index = VALID.find(start).expect("collapseOrder start") + start.len();
    let end_index = start_index
        + VALID[start_index..]
            .find("accessibility:\n")
            .expect("accessibility after collapseOrder");
    format!(
        "{}{}{}",
        &VALID[..start_index],
        collapse_order,
        &VALID[end_index..]
    )
}

#[test]
fn rejects_broken_links_coverage_and_data_ownership() {
    let source = VALID
        .replace("      - current-status", "      - missing-content")
        .replace(
            "    toState: ready\n  - id: fetch-failed",
            "    toState: loading\n  - id: fetch-failed",
        )
        .replace("    owner: existing-query-layer", "    owner: router")
        .replace("      - long-word\n", "")
        .replace("    viewport: wide", "    viewport: narrow")
        .replace("      - recoverable-error\n", "      - missing-state\n");
    let result = validate_ui_change_packet_yaml(&source);
    assert!(!result.is_valid());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|x| x.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-CHANGE-PACKET-009"));
    assert!(codes.contains(&"JACQUES-CHANGE-PACKET-010"));
    assert!(codes.contains(&"JACQUES-CHANGE-PACKET-011"));
    assert!(codes.contains(&"JACQUES-CHANGE-PACKET-015"));
    assert!(codes.contains(&"JACQUES-CHANGE-PACKET-016"));
}

#[test]
fn terminal_array_pointer_diagnostic_uses_its_named_parent_source_location() {
    let source = VALID.replace(
        "      - recoverable-error\n    stressModes:",
        "      - missing-state\n    stressModes:",
    );
    let result = validate_ui_change_packet_yaml(&source);
    let diagnostic = result
        .report
        .diagnostics()
        .iter()
        .find(|item| {
            item.code == "JACQUES-CHANGE-PACKET-009"
                && item.pointer.as_deref() == Some("/fixtureRequirements/2/stateIds/0")
        })
        .expect("missing fixture state should be diagnosed");
    let expected_line = source
        .lines()
        .position(|line| line.trim_start().starts_with("stateIds:"))
        .expect("fixture stateIds source line")
        + 1;
    assert_eq!(
        diagnostic
            .location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((expected_line, 5))
    );
}

#[test]
fn requires_flow_steps_to_form_an_ordered_reachable_path() {
    let first_unreachable = VALID.replace(
        "    - id: load-failed\n      interactionId: fetch-failed\n      fromState: loading",
        "    - id: load-failed\n      interactionId: fetch-failed\n      fromState: ready",
    );
    let first = validate_ui_change_packet_yaml(&first_unreachable);
    assert!(first.report.diagnostics().iter().any(|item| {
        item.code == "JACQUES-CHANGE-PACKET-017"
            && item.pointer.as_deref() == Some("/flow/steps/0/fromState")
    }));

    let disconnected = VALID.replace(
        "    - id: retry-results\n      interactionId: retry\n      fromState: recoverable-error",
        "    - id: retry-results\n      interactionId: retry\n      fromState: loading",
    );
    let result = validate_ui_change_packet_yaml(&disconnected);
    assert!(result.report.diagnostics().iter().any(|item| {
        item.code == "JACQUES-CHANGE-PACKET-017"
            && item.pointer.as_deref() == Some("/flow/steps/1/fromState")
    }));
}

#[test]
fn rejects_unknown_ordinary_keys_and_preserves_closed_jacques_metadata() {
    let unknown = validate_ui_change_packet_yaml(&format!("ordinaryUnknown: true\n{VALID}"));
    assert!(!unknown.is_valid());
    assert!(
        unknown
            .report
            .diagnostics()
            .iter()
            .any(|x| x.code == "JACQUES-CHANGE-PACKET-005")
    );
    assert!(
        unknown
            .report
            .diagnostics()
            .iter()
            .any(|x| x.code == "JACQUES-CHANGE-PACKET-003")
    );

    let extensions = validate_ui_change_packet_yaml(&format!(
        "x-jacques:\n  provenance:\n    note: JACQUES-owned provenance only\n{VALID}"
    ));
    assert!(
        extensions.is_valid(),
        "{:#?}",
        extensions.report.diagnostics()
    );
    assert_eq!(
        extensions
            .packet
            .expect("packet")
            .jacques_extensions
            .get("provenance")
            .map(|metadata| metadata.note.as_str()),
        Some("JACQUES-owned provenance only")
    );
}

#[test]
fn reports_pointers_and_source_locations() {
    let result = validate_ui_change_packet_yaml(
        &VALID.replace("id: strategy-results", "id: StrategyResults"),
    );
    let item = result
        .report
        .diagnostics()
        .iter()
        .find(|item| {
            item.code == "JACQUES-CHANGE-PACKET-006" && item.pointer.as_deref() == Some("/id")
        })
        .expect("id error");
    assert_eq!(
        item.location.as_ref().map(|location| location.line),
        Some(3)
    );
}
