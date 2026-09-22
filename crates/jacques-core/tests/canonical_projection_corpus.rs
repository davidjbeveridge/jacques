//! Bounded canonical-projection corpus for the implemented JSON families.
//!
//! This receipt covers derived brand-snapshot, component-contract,
//! component-registry, UI change-packet, review-bundle, skill-descriptor,
//! review-evidence, and v1.0 plus enriched v1.1 presentation-registry JSON,
//! normalized workspace-graph, and generated local-lockfile JSON. It
//! deliberately does not claim authored YAML round-tripping, comment
//! preservation, or coverage of every canonical artifact family.

use jacques_core::{
    BrandSnapshotSnapshot, RegistrySnapshot, content_digest, generate_local_lockfile,
    generate_local_lockfile_with_brand, parse_canonical_brand_snapshot_json,
    parse_canonical_component_contract_json, parse_canonical_component_registry_json,
    parse_canonical_enriched_presentation_registry_json,
    parse_canonical_presentation_registry_json, parse_canonical_review_bundle_json,
    parse_canonical_review_evidence_json, parse_canonical_skill_descriptor_json,
    parse_canonical_ui_change_packet_json, parse_workspace_graph_json, project_brand_snapshot_yaml,
    project_component_contract_yaml, project_component_registry_yaml,
    project_enriched_presentation_registry_yaml, project_presentation_registry_yaml,
    project_review_bundle_yaml, project_review_evidence_yaml, project_skill_descriptor_yaml,
    project_ui_change_packet_yaml, resolve_workspace_graph, serialize_brand_snapshot_json,
    serialize_component_contract_json, serialize_component_registry_json,
    serialize_enriched_presentation_registry_json, serialize_lockfile_json,
    serialize_presentation_registry_json, serialize_review_bundle_json,
    serialize_review_evidence_json, serialize_skill_descriptor_json,
    serialize_ui_change_packet_json, serialize_workspace_graph_json, validate_brand_snapshot_yaml,
    validate_component_contract_yaml, validate_local_lockfile_json,
    validate_local_lockfile_json_with_brand, validate_manifest_yaml,
    validate_ui_change_packet_yaml,
};
use jacques_types::{JacquesLockfile, JacquesLockfileV1_0, JacquesLockfileV1_1, JacquesManifest};

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const MINIMAL_REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
const MINIMAL_REGISTRY_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-presentation-registry.json");
const MINIMAL_BRAND: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");
const MINIMAL_BRAND_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-brand-snapshot.json");
const MINIMAL_SKILL: &str =
    include_str!("../../../fixtures/minimal/skills/interface-intuition-audit/jacques-skill.yaml");
const MINIMAL_SKILL_EXPECTED: &str = include_str!(
    "../../../fixtures/minimal/skills/interface-intuition-audit/expected-jacques-skill.json"
);
const MINIMAL_COMPONENT_CONTRACT: &str =
    include_str!("../../../fixtures/minimal/component-contract-button.yaml");
const MINIMAL_COMPONENT_CONTRACT_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-component-contract.json");
const MINIMAL_COMPONENT_REGISTRY: &str =
    include_str!("../../../fixtures/minimal/component-registry.yaml");
const MINIMAL_COMPONENT_REGISTRY_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-component-registry.json");
const MINIMAL_UI_CHANGE_PACKET: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml");
const MINIMAL_UI_CHANGE_PACKET_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-ui-change-packet.json");
const MINIMAL_UI_CHANGE_PACKET_V1_1: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results-v1.1.yaml");
const MINIMAL_UI_CHANGE_PACKET_V1_1_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-ui-change-packet-v1.1.json");
const MINIMAL_REVIEW_BUNDLE: &str =
    include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml");
const MINIMAL_REVIEW_BUNDLE_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-review-bundle.json");
const MINIMAL_REVIEW_EVIDENCE: &str =
    include_str!("../../../fixtures/minimal/review-evidence-strategy-results.yaml");
const MINIMAL_REVIEW_EVIDENCE_EXPECTED: &str =
    include_str!("../../../fixtures/minimal/expected-review-evidence.json");
const GRAPH_MANIFEST: &str = include_str!("../../../fixtures/workspace-graph-v11/jacques.yaml");
const GRAPH_EXPECTED: &str =
    include_str!("../../../fixtures/workspace-graph-v11/expected-workspace-graph.json");
const SEMANTIC_MANIFEST: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/jacques.yaml");
const SEMANTIC_REGISTRY: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const SEMANTIC_REGISTRY_EXPECTED: &str = include_str!(
    "../../../fixtures/semantic-runtime-projection/v1/expected-presentation-registry.json"
);
const SEMANTIC_BRAND: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");
const SEMANTIC_BRAND_EXPECTED: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/expected-brand-snapshot.json");

#[test]
fn authored_enriched_presentation_registry_projects_to_exact_canonical_json_and_round_trips_typed()
{
    let authored = jacques_core::validate_enriched_presentation_registry_yaml(SEMANTIC_REGISTRY);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.registry.expect("enriched registry fixture parses");
    let projected = project_enriched_presentation_registry_yaml(SEMANTIC_REGISTRY)
        .expect("enriched registry fixture projects");
    let parsed = parse_canonical_enriched_presentation_registry_json(SEMANTIC_REGISTRY_EXPECTED)
        .expect("canonical enriched registry parses");
    assert_eq!(projected, SEMANTIC_REGISTRY_EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_enriched_presentation_registry_json(&parsed).expect("typed serializes"),
        SEMANTIC_REGISTRY_EXPECTED
    );
}

#[test]
fn enriched_presentation_registry_projection_refuses_invalid_or_noncanonical_json() {
    assert!(parse_canonical_enriched_presentation_registry_json("not json").is_err());
    let invalid = SEMANTIC_REGISTRY_EXPECTED.replace(
        "\"kind\": \"jacques-presentation-registry\"",
        "\"kind\": \"wrong-kind\"",
    );
    assert!(parse_canonical_enriched_presentation_registry_json(&invalid).is_err());
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(SEMANTIC_REGISTRY_EXPECTED).expect("JSON"),
    )
    .expect("compact JSON");
    assert!(parse_canonical_enriched_presentation_registry_json(&compact).is_err());
}

#[test]
fn enriched_presentation_registry_projection_refuses_v1_0_registry() {
    assert!(project_enriched_presentation_registry_yaml(MINIMAL_REGISTRY).is_err());
    assert!(
        parse_canonical_enriched_presentation_registry_json(MINIMAL_REGISTRY_EXPECTED).is_err()
    );
}

#[test]
fn authored_presentation_registry_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = jacques_core::validate_presentation_registry_yaml(MINIMAL_REGISTRY);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.registry.expect("registry fixture parses");
    let projected =
        project_presentation_registry_yaml(MINIMAL_REGISTRY).expect("registry fixture projects");
    let parsed = parse_canonical_presentation_registry_json(MINIMAL_REGISTRY_EXPECTED)
        .expect("canonical registry parses");
    assert_eq!(projected, MINIMAL_REGISTRY_EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_presentation_registry_json(&parsed).expect("typed registry serializes"),
        MINIMAL_REGISTRY_EXPECTED
    );
}

#[test]
fn presentation_registry_projection_normalizes_object_keys_and_preserves_array_order() {
    let source = "schemaVersion: \"1.0\"\nkind: jacques-presentation-registry\nid: example-registry\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\n    x-mode:\n      zeta: mode-z\n      alpha: mode-a\n  - id: dark\nvariables:\n  - id: color.one\n    type: color\n    values:\n      dark: \"#222222\"\n      light: \"#111111\"\n    projections:\n      zeta:\n        nested:\n          zeta: projection-z\n          alpha: projection-a\n      alpha:\n        nested:\n          zeta: projection-z\n          alpha: projection-a\n    x-variable:\n      zeta: variable-z\n      alpha: variable-a\nx-root:\n  zeta:\n    value: root-z\n  alpha:\n    value: root-a\n";
    let projected = project_presentation_registry_yaml(source).expect("registry projects");
    let value = serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    assert_eq!(value["modes"][0]["id"], "light");
    assert_eq!(value["modes"][1]["id"], "dark");
    assert_eq!(value["modes"][0]["x-mode"]["alpha"], "mode-a");
    assert_eq!(value["variables"][0]["x-variable"]["alpha"], "variable-a");
    assert_eq!(value["x-root"]["alpha"]["value"], "root-a");
    assert_eq!(value["variables"][0]["values"]["dark"], "#222222");
    assert_eq!(value["variables"][0]["values"]["light"], "#111111");
    let projections = value["variables"][0]["projections"]
        .as_object()
        .expect("projection map");
    assert_eq!(projections.keys().collect::<Vec<_>>(), ["alpha", "zeta"]);
    let nested = value["variables"][0]["projections"]["alpha"]["nested"]
        .as_object()
        .expect("nested projection map");
    assert_eq!(nested.keys().collect::<Vec<_>>(), ["alpha", "zeta"]);
}

#[test]
fn presentation_registry_projection_refuses_invalid_or_noncanonical_json() {
    assert!(parse_canonical_presentation_registry_json("not json").is_err());
    let invalid = MINIMAL_REGISTRY_EXPECTED.replace("minimal-presentation", "Invalid");
    assert!(parse_canonical_presentation_registry_json(&invalid).is_err());
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_REGISTRY_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_presentation_registry_json(&compact).is_err());
}

#[test]
fn presentation_registry_projection_omits_absent_optional_editable() {
    let source = MINIMAL_REGISTRY.replace("    editable: true\n", "");
    let authored = jacques_core::validate_presentation_registry_yaml(&source);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());

    let projected =
        project_presentation_registry_yaml(&source).expect("registry without editable projects");
    assert!(!projected.contains("\"editable\": null"));
    assert_eq!(
        parse_canonical_presentation_registry_json(&projected)
            .expect("self-projected registry remains canonical"),
        authored.registry.expect("typed registry")
    );
}

#[test]
fn authored_component_registry_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = jacques_core::validate_component_registry_yaml(
        MINIMAL_COMPONENT_REGISTRY,
        &std::collections::BTreeMap::new(),
    );
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored
        .registry
        .expect("component registry fixture parses");
    let projected = project_component_registry_yaml(MINIMAL_COMPONENT_REGISTRY)
        .expect("component registry fixture projects");
    let parsed = parse_canonical_component_registry_json(MINIMAL_COMPONENT_REGISTRY_EXPECTED)
        .expect("canonical component registry parses");
    assert_eq!(projected, MINIMAL_COMPONENT_REGISTRY_EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_component_registry_json(&parsed).expect("typed registry serializes"),
        MINIMAL_COMPONENT_REGISTRY_EXPECTED
    );
}

#[test]
fn component_registry_projection_preserves_authored_list_order() {
    let source = MINIMAL_COMPONENT_REGISTRY
        .replace(
            "      - id: account-summary\n        versionRequirement: \">=0.1.0, <1.0.0\"",
            "      - id: settings\n        versionRequirement: \">=0.1.0, <1.0.0\"\n      - id: account-summary\n        versionRequirement: \">=0.1.0, <1.0.0\"",
        )
        .replace(
            "      - presentation.action\n      - accessibility.focus",
            "      - accessibility.focus\n      - presentation.action",
        );
    let projected = project_component_registry_yaml(&source).expect("registry projects");
    let value = serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    assert_eq!(value["components"][0]["consumers"][0]["id"], "settings");
    assert_eq!(
        value["components"][0]["consumers"][1]["id"],
        "account-summary"
    );
    assert_eq!(
        value["components"][0]["impactRoots"][0],
        "accessibility.focus"
    );
    assert_eq!(
        value["components"][0]["impactRoots"][1],
        "presentation.action"
    );
}

#[test]
fn component_registry_projection_refuses_invalid_or_noncanonical_json() {
    assert!(parse_canonical_component_registry_json("not json").is_err());
    let invalid = MINIMAL_COMPONENT_REGISTRY_EXPECTED.replace("product-components", "Invalid");
    assert!(parse_canonical_component_registry_json(&invalid).is_err());
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_COMPONENT_REGISTRY_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_component_registry_json(&compact).is_err());
    assert!(project_component_registry_yaml("kind: jacques-component-registry\n").is_err());
}

#[test]
fn authored_brand_snapshots_project_to_exact_canonical_json_and_round_trip_typed() {
    for (source, expected) in [
        (MINIMAL_BRAND, MINIMAL_BRAND_EXPECTED),
        (SEMANTIC_BRAND, SEMANTIC_BRAND_EXPECTED),
    ] {
        let authored = validate_brand_snapshot_yaml(source);
        assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
        let typed = authored.snapshot.expect("brand fixture parses");
        let projected = project_brand_snapshot_yaml(source).expect("brand fixture projects");
        let parsed = parse_canonical_brand_snapshot_json(expected).expect("canonical brand parses");

        assert_eq!(projected, expected);
        assert!(projected.ends_with('\n'));
        assert_eq!(parsed, typed);
        assert_eq!(
            serialize_brand_snapshot_json(&parsed).expect("typed brand serializes"),
            expected
        );
    }
}

#[test]
fn authored_skill_descriptor_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = jacques_core::validate_skill_descriptor_yaml(MINIMAL_SKILL);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.descriptor.expect("skill fixture parses");
    let projected = project_skill_descriptor_yaml(MINIMAL_SKILL).expect("skill fixture projects");
    let parsed = parse_canonical_skill_descriptor_json(MINIMAL_SKILL_EXPECTED)
        .expect("canonical skill descriptor parses");

    assert_eq!(projected, MINIMAL_SKILL_EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_skill_descriptor_json(&parsed).expect("typed skill serializes"),
        MINIMAL_SKILL_EXPECTED
    );
}

#[test]
fn skill_descriptor_projection_normalizes_defaults_and_preserves_list_order() {
    let source =
        "schemaVersion: 1\nskill: example-skill\nprovides:\n  - review.visual\n  - review.a11y\n";
    let projected = project_skill_descriptor_yaml(source).expect("minimal descriptor projects");
    let value = serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    assert_eq!(value["provides"][0], "review.visual");
    assert_eq!(value["provides"][1], "review.a11y");
    assert_eq!(value["accepts"], serde_json::json!([]));
    assert_eq!(value["mutatesRepository"], false);
    assert!(
        !value
            .as_object()
            .expect("descriptor object")
            .contains_key("fallback")
    );
}

#[test]
fn skill_descriptor_projection_normalizes_object_keys_and_retains_nested_extensions() {
    let source = format!(
        "{MINIMAL_SKILL}x-vendor:\n  zeta:\n    value: vendor-z\n  alpha:\n    value: vendor-a\nx-jacques:\n  zeta:\n    value: jacques-z\n  alpha:\n    value: jacques-a\n"
    );
    let first = project_skill_descriptor_yaml(&source).expect("extended skill projects");
    let second = project_skill_descriptor_yaml(&source).expect("extended skill reprojects");
    assert_eq!(first, second);
    let value = serde_json::from_str::<serde_json::Value>(&first).expect("projection is JSON");
    let keys = value["x-vendor"]
        .as_object()
        .expect("vendor extension map")
        .keys()
        .collect::<Vec<_>>();
    assert_eq!(keys, ["alpha", "zeta"]);
    assert_eq!(value["x-jacques"]["alpha"]["value"], "jacques-a");
    assert_eq!(value["x-vendor"]["zeta"]["value"], "vendor-z");
}

#[test]
fn skill_descriptor_projection_refuses_invalid_or_noncanonical_json() {
    assert!(parse_canonical_skill_descriptor_json("not json").is_err());
    let invalid = MINIMAL_SKILL_EXPECTED.replace("review.novice-usability", "review");
    assert!(parse_canonical_skill_descriptor_json(&invalid).is_err());
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_SKILL_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_skill_descriptor_json(&compact).is_err());
}

#[test]
fn brand_snapshot_projection_ignores_authored_object_key_order_but_preserves_array_order() {
    let permuted = MINIMAL_BRAND.replacen(
        "  sourceId: fixture-brand-source\n  sourceKind: local\n  sourceRevision: fixture-1\n  contentHash: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
        "  contentHash: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  sourceRevision: fixture-1\n  sourceKind: local\n  sourceId: fixture-brand-source\n",
        1,
    );

    assert_eq!(
        project_brand_snapshot_yaml(&permuted).expect("permuted brand projects"),
        MINIMAL_BRAND_EXPECTED
    );
    assert_eq!(
        validate_brand_snapshot_yaml(&permuted).snapshot,
        validate_brand_snapshot_yaml(MINIMAL_BRAND).snapshot
    );

    let source_color_order = "  - id: brand-blue\n    value: \"#0F4C81\"\n    name: Brand blue\n    description: Primary brand recognition color retained from the fixture source.\n  - id: neutral-ink\n    value: \"#102B3A\"\n    name: Neutral ink\n    description: Default dark brand neutral retained from the fixture source.\n";
    let reversed_color_order = "  - id: neutral-ink\n    value: \"#102B3A\"\n    name: Neutral ink\n    description: Default dark brand neutral retained from the fixture source.\n  - id: brand-blue\n    value: \"#0F4C81\"\n    name: Brand blue\n    description: Primary brand recognition color retained from the fixture source.\n";
    let array_permuted = MINIMAL_BRAND.replacen(source_color_order, reversed_color_order, 1);
    let projected =
        project_brand_snapshot_yaml(&array_permuted).expect("array-permuted brand projects");
    let projected_value =
        serde_json::from_str::<serde_json::Value>(&projected).expect("projected brand is JSON");
    let colors = projected_value
        .get("colors")
        .and_then(serde_json::Value::as_array)
        .expect("projected brand has colors");
    assert_eq!(colors[0]["id"], "neutral-ink");
    assert_eq!(colors[1]["id"], "brand-blue");
}

#[test]
fn brand_snapshot_projection_refuses_invalid_yaml_and_invalid_or_noncanonical_json() {
    let invalid_yaml = MINIMAL_BRAND.replace("id: example-brand", "id: Brand");
    assert!(project_brand_snapshot_yaml(&invalid_yaml).is_err());

    let invalid_json =
        MINIMAL_BRAND_EXPECTED.replace("\"id\": \"example-brand\"", "\"id\": \"Brand\"");
    assert!(parse_canonical_brand_snapshot_json(&invalid_json).is_err());

    let valid_noncanonical = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_BRAND_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_brand_snapshot_json(&valid_noncanonical).is_err());
}

#[test]
fn authored_component_contract_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = validate_component_contract_yaml(MINIMAL_COMPONENT_CONTRACT);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.contract.expect("component fixture parses");
    let projected = project_component_contract_yaml(MINIMAL_COMPONENT_CONTRACT)
        .expect("component fixture projects");
    let parsed = parse_canonical_component_contract_json(MINIMAL_COMPONENT_CONTRACT_EXPECTED)
        .expect("canonical component contract parses");

    assert_eq!(projected, MINIMAL_COMPONENT_CONTRACT_EXPECTED);
    assert!(projected.ends_with('\n'));
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_component_contract_json(&parsed).expect("typed component contract serializes"),
        MINIMAL_COMPONENT_CONTRACT_EXPECTED
    );
}

#[test]
fn component_contract_projection_preserves_list_order_and_refuses_invalid_or_noncanonical_json() {
    let source_state_order = "  - id: ready\n    kind: ready\n  - id: loading\n    kind: loading\n  - id: disabled\n    kind: disabled\n";
    let reordered_state_order = "  - id: disabled\n    kind: disabled\n  - id: loading\n    kind: loading\n  - id: ready\n    kind: ready\n";
    let array_permuted =
        MINIMAL_COMPONENT_CONTRACT.replacen(source_state_order, reordered_state_order, 1);
    let projected = project_component_contract_yaml(&array_permuted)
        .expect("array-permuted component contract projects");
    let projected_value =
        serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    let states = projected_value
        .get("states")
        .and_then(serde_json::Value::as_array)
        .expect("projection has states");
    assert_eq!(states[0]["id"], "disabled");
    assert_eq!(states[2]["id"], "ready");

    let invalid_yaml = MINIMAL_COMPONENT_CONTRACT.replace("id: button", "id: Button");
    assert!(project_component_contract_yaml(&invalid_yaml).is_err());

    let invalid_json =
        MINIMAL_COMPONENT_CONTRACT_EXPECTED.replace("\"id\": \"button\"", "\"id\": \"Button\"");
    assert!(parse_canonical_component_contract_json(&invalid_json).is_err());

    let valid_noncanonical = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_COMPONENT_CONTRACT_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_component_contract_json(&valid_noncanonical).is_err());
}

#[test]
fn authored_ui_change_packet_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = validate_ui_change_packet_yaml(MINIMAL_UI_CHANGE_PACKET);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.packet.expect("change-packet fixture parses");
    let projected = project_ui_change_packet_yaml(MINIMAL_UI_CHANGE_PACKET)
        .expect("change-packet fixture projects");
    assert_eq!(projected, MINIMAL_UI_CHANGE_PACKET_EXPECTED);
    assert!(projected.ends_with('\n'));
    let parsed = parse_canonical_ui_change_packet_json(MINIMAL_UI_CHANGE_PACKET_EXPECTED)
        .expect("canonical change packet parses");
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_ui_change_packet_json(&parsed).expect("typed change packet serializes"),
        MINIMAL_UI_CHANGE_PACKET_EXPECTED
    );
}

#[test]
fn authored_v1_1_ui_change_packet_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = validate_ui_change_packet_yaml(MINIMAL_UI_CHANGE_PACKET_V1_1);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.packet.expect("v1.1 change-packet fixture parses");
    let projected = project_ui_change_packet_yaml(MINIMAL_UI_CHANGE_PACKET_V1_1)
        .expect("v1.1 change-packet fixture projects");
    assert_eq!(projected, MINIMAL_UI_CHANGE_PACKET_V1_1_EXPECTED);
    assert!(projected.ends_with('\n'));
    let parsed = parse_canonical_ui_change_packet_json(MINIMAL_UI_CHANGE_PACKET_V1_1_EXPECTED)
        .expect("canonical v1.1 change packet parses");
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_ui_change_packet_json(&parsed).expect("typed v1.1 change packet serializes"),
        MINIMAL_UI_CHANGE_PACKET_V1_1_EXPECTED
    );
}

#[test]
fn ui_change_packet_projection_preserves_list_order_and_refuses_invalid_or_noncanonical_json() {
    let source_state_order = "  - id: loading\n    kind: loading\n    description: Results are being requested.\n  - id: ready\n    kind: ready\n    description: Current results are available.\n";
    let reordered_state_order = "  - id: ready\n    kind: ready\n    description: Current results are available.\n  - id: loading\n    kind: loading\n    description: Results are being requested.\n";
    let array_permuted =
        MINIMAL_UI_CHANGE_PACKET.replacen(source_state_order, reordered_state_order, 1);
    let projected = project_ui_change_packet_yaml(&array_permuted)
        .expect("array-permuted change packet projects");
    let projected_value =
        serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    let states = projected_value
        .get("states")
        .and_then(serde_json::Value::as_array)
        .expect("projection has states");
    assert_eq!(states[0]["id"], "ready");
    assert_eq!(states[1]["id"], "loading");

    let invalid_yaml =
        MINIMAL_UI_CHANGE_PACKET.replace("id: strategy-results", "id: StrategyResults");
    assert!(project_ui_change_packet_yaml(&invalid_yaml).is_err());

    let invalid_json = MINIMAL_UI_CHANGE_PACKET_EXPECTED.replace(
        "\"id\": \"strategy-results\"",
        "\"id\": \"StrategyResults\"",
    );
    assert!(parse_canonical_ui_change_packet_json(&invalid_json).is_err());

    let valid_noncanonical = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_UI_CHANGE_PACKET_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_ui_change_packet_json(&valid_noncanonical).is_err());
}

#[test]
fn authored_review_bundle_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = jacques_core::validate_review_bundle_yaml(MINIMAL_REVIEW_BUNDLE);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.bundle.expect("review-bundle fixture parses");
    let projected =
        project_review_bundle_yaml(MINIMAL_REVIEW_BUNDLE).expect("review-bundle fixture projects");
    assert_eq!(projected, MINIMAL_REVIEW_BUNDLE_EXPECTED);
    assert!(projected.ends_with('\n'));
    let parsed = parse_canonical_review_bundle_json(MINIMAL_REVIEW_BUNDLE_EXPECTED)
        .expect("canonical review bundle parses");
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_review_bundle_json(&parsed).expect("typed review bundle serializes"),
        MINIMAL_REVIEW_BUNDLE_EXPECTED
    );
}

#[test]
fn authored_review_evidence_projects_to_exact_canonical_json_and_round_trips_typed() {
    let authored = jacques_core::validate_review_evidence_yaml(MINIMAL_REVIEW_EVIDENCE);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.descriptor.expect("review-evidence fixture parses");
    let projected = project_review_evidence_yaml(MINIMAL_REVIEW_EVIDENCE)
        .expect("review-evidence fixture projects");
    assert_eq!(projected, MINIMAL_REVIEW_EVIDENCE_EXPECTED);
    assert!(projected.ends_with('\n'));
    let parsed = parse_canonical_review_evidence_json(MINIMAL_REVIEW_EVIDENCE_EXPECTED)
        .expect("canonical review evidence parses");
    assert_eq!(parsed, typed);
    assert_eq!(
        serialize_review_evidence_json(&parsed).expect("typed serializes"),
        MINIMAL_REVIEW_EVIDENCE_EXPECTED
    );
}

#[test]
fn review_evidence_projection_preserves_list_order_and_refuses_invalid_or_noncanonical_json() {
    let external = "  - { id: external-skill-finding, path: review/strategy-results/novice-audit.md, sha256: 416b7d529af5a3f847dfd5b750f388138662616790d8b5ceb71a186a5769e0b8 }\n";
    let packet = "  - { id: packet, path: fixtures/minimal/ui-change-packet-strategy-results.yaml, sha256: 475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c }\n";
    let source = MINIMAL_REVIEW_EVIDENCE.replacen(external, "", 1).replacen(
        packet,
        &format!("{external}{packet}"),
        1,
    );
    let projected = project_review_evidence_yaml(&source).expect("reordered evidence projects");
    let value = serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    assert_eq!(value["materials"][0]["id"], "external-skill-finding");
    assert_eq!(value["materials"][1]["id"], "packet");

    let invalid_yaml = MINIMAL_REVIEW_EVIDENCE.replace("id: packet", "id: Packet");
    assert!(project_review_evidence_yaml(&invalid_yaml).is_err());
    assert!(parse_canonical_review_evidence_json("not json").is_err());
    let invalid =
        MINIMAL_REVIEW_EVIDENCE_EXPECTED.replace("\"id\": \"packet\"", "\"id\": \"Packet\"");
    assert!(parse_canonical_review_evidence_json(&invalid).is_err());
    let compact = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_REVIEW_EVIDENCE_EXPECTED)
            .expect("expected JSON"),
    )
    .expect("JSON serializes");
    assert!(parse_canonical_review_evidence_json(&compact).is_err());
}

#[test]
fn review_bundle_projection_retains_nested_extension_maps_deterministically() {
    let source = format!(
        "{MINIMAL_REVIEW_BUNDLE}x-jacques:\n  zeta:\n    note: JACQUES metadata retained without changing review semantics.\n    references:\n      - JACQUES-42\n    tags:\n      - fixture\n  alpha:\n    note: A second JACQUES extension demonstrates deterministic map order.\nx-vendor:\n  provenance:\n    note: Vendor provenance retained without changing review semantics.\n    references:\n      - vendor-7\n    tags:\n      - fixture\n  workflow:\n    note: Vendor workflow metadata is descriptive only.\n"
    );
    let authored = jacques_core::validate_review_bundle_yaml(&source);
    assert!(authored.is_valid(), "{:#?}", authored.report.diagnostics());
    let typed = authored.bundle.expect("extended review bundle parses");
    let first = project_review_bundle_yaml(&source).expect("extended review bundle projects");
    let second = project_review_bundle_yaml(&source).expect("extended review bundle reprojects");
    assert_eq!(first, second);
    let projected = serde_json::from_str::<serde_json::Value>(&first).expect("projection is JSON");
    assert_eq!(
        projected["x-jacques"]["alpha"]["note"],
        "A second JACQUES extension demonstrates deterministic map order."
    );
    assert_eq!(
        projected["x-jacques"]["zeta"]["references"][0],
        "JACQUES-42"
    );
    assert_eq!(projected["x-vendor"]["provenance"]["tags"][0], "fixture");
    assert_eq!(
        projected["x-vendor"]["workflow"]["note"],
        "Vendor workflow metadata is descriptive only."
    );
    assert!(
        first.find("\"alpha\"").expect("alpha present")
            < first.find("\"zeta\"").expect("zeta present")
    );
    assert_eq!(
        parse_canonical_review_bundle_json(&first)
            .expect("canonical extended review bundle parses"),
        typed
    );
}

#[test]
fn review_bundle_projection_preserves_list_order_and_refuses_invalid_or_noncanonical_json() {
    let original = "externalSkillFindings:\n  - id: external-skill-finding\n    path: review/strategy-results/novice-audit.md\n    description: Declared external-skill finding reference.\n";
    let reordered = "externalSkillFindings:\n  - id: external-skill-finding-second\n    path: review/strategy-results/second-audit.md\n    description: Second declared external-skill finding reference.\n  - id: external-skill-finding\n    path: review/strategy-results/novice-audit.md\n    description: Declared external-skill finding reference.\n";
    let source = MINIMAL_REVIEW_BUNDLE
        .replacen(original, reordered, 1)
        .replacen(
            "beforeScreenshots:\n  - id: before-wide\n    comparisonId: wide-ready\n    path: review/strategy-results/before-wide.png\n    description: Declared before screenshot reference.\n",
            "beforeScreenshots:\n  - id: before-narrow\n    comparisonId: narrow-ready\n    path: review/strategy-results/before-narrow.png\n    description: Second declared before screenshot reference.\n  - id: before-wide\n    comparisonId: wide-ready\n    path: review/strategy-results/before-wide.png\n    description: Declared before screenshot reference.\n",
            1,
        )
        .replacen(
            "afterScreenshots:\n  - id: after-wide\n    comparisonId: wide-ready\n    path: review/strategy-results/after-wide.png\n    description: Declared after screenshot reference.\n",
            "afterScreenshots:\n  - id: after-narrow\n    comparisonId: narrow-ready\n    path: review/strategy-results/after-narrow.png\n    description: Second declared after screenshot reference.\n  - id: after-wide\n    comparisonId: wide-ready\n    path: review/strategy-results/after-wide.png\n    description: Declared after screenshot reference.\n",
            1,
        )
        .replacen(
            "visualDiffs:\n  - id: visual-diff-wide\n    beforeScreenshotId: before-wide\n    afterScreenshotId: after-wide\n    path: review/strategy-results/wide.diff.png\n    description: Declared visual-diff reference.\n",
            "visualDiffs:\n  - id: visual-diff-narrow\n    beforeScreenshotId: before-narrow\n    afterScreenshotId: after-narrow\n    path: review/strategy-results/narrow.diff.png\n    description: Second declared visual-diff reference.\n  - id: visual-diff-wide\n    beforeScreenshotId: before-wide\n    afterScreenshotId: after-wide\n    path: review/strategy-results/wide.diff.png\n    description: Declared visual-diff reference.\n",
            1,
        );
    let projected = project_review_bundle_yaml(&source).expect("reordered review bundle projects");
    let projected_value =
        serde_json::from_str::<serde_json::Value>(&projected).expect("projection is JSON");
    let findings = projected_value
        .get("externalSkillFindings")
        .and_then(serde_json::Value::as_array)
        .expect("projection has external skill findings");
    assert_eq!(findings[0]["id"], "external-skill-finding-second");
    assert_eq!(findings[1]["id"], "external-skill-finding");
    let before_screenshots = projected_value
        .get("beforeScreenshots")
        .and_then(serde_json::Value::as_array)
        .expect("projection has before screenshots");
    assert_eq!(before_screenshots[0]["id"], "before-narrow");
    assert_eq!(before_screenshots[1]["id"], "before-wide");
    let visual_diffs = projected_value
        .get("visualDiffs")
        .and_then(serde_json::Value::as_array)
        .expect("projection has visual diffs");
    assert_eq!(visual_diffs[0]["id"], "visual-diff-narrow");
    assert_eq!(visual_diffs[1]["id"], "visual-diff-wide");

    let invalid_yaml =
        MINIMAL_REVIEW_BUNDLE.replace("id: strategy-results-review", "id: StrategyResultsReview");
    assert!(project_review_bundle_yaml(&invalid_yaml).is_err());

    let invalid_json = MINIMAL_REVIEW_BUNDLE_EXPECTED.replace(
        "\"id\": \"strategy-results-review\"",
        "\"id\": \"StrategyResultsReview\"",
    );
    assert!(parse_canonical_review_bundle_json(&invalid_json).is_err());

    let mut relationship_value =
        serde_json::from_str::<serde_json::Value>(MINIMAL_REVIEW_BUNDLE_EXPECTED)
            .expect("expected fixture is JSON");
    relationship_value["visualDiffs"][0]["beforeScreenshotId"] =
        serde_json::Value::String("missing-screenshot".to_owned());
    let mut relationship_invalid =
        serde_json::to_string_pretty(&relationship_value).expect("JSON value serializes");
    relationship_invalid.push('\n');
    let relationship_validation = jacques_core::validate_review_bundle_yaml(&relationship_invalid);
    assert!(
        relationship_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REVIEW-BUNDLE-009")
    );
    assert!(parse_canonical_review_bundle_json(&relationship_invalid).is_err());

    let valid_noncanonical = serde_json::to_string(
        &serde_json::from_str::<serde_json::Value>(MINIMAL_REVIEW_BUNDLE_EXPECTED)
            .expect("expected fixture is JSON"),
    )
    .expect("JSON value serializes");
    assert!(parse_canonical_review_bundle_json(&valid_noncanonical).is_err());
}

#[test]
fn workspace_graph_v11_resolves_parses_and_reserializes_canonically() {
    let graph = graph_from(GRAPH_MANIFEST);
    let canonical = serialize_workspace_graph_json(&graph).expect("graph serializes");
    let parsed = parse_workspace_graph_json(&canonical).expect("canonical graph parses");

    assert_eq!(canonical, GRAPH_EXPECTED);
    assert_eq!(parsed, graph);
    assert_eq!(
        serialize_workspace_graph_json(&parsed).expect("parsed graph serializes"),
        canonical
    );
}

#[test]
fn workspace_graph_projection_is_invariant_under_fixture_declaration_order() {
    let canonical = graph_from(GRAPH_MANIFEST);
    let permuted = graph_from(&permuted_graph_manifest());

    assert_eq!(permuted, canonical);
    assert_eq!(
        serialize_workspace_graph_json(&permuted).expect("permuted graph serializes"),
        serialize_workspace_graph_json(&canonical).expect("canonical graph serializes")
    );
}

#[test]
fn generated_v10_lockfile_is_byte_stable_valid_and_typed_round_trippable() {
    let manifest = manifest_from(MINIMAL_MANIFEST);
    let digest = content_digest(MINIMAL_MANIFEST.as_bytes());
    let registry = RegistrySnapshot {
        path: "presentation-registry.yaml".to_owned(),
        contents: MINIMAL_REGISTRY.to_owned(),
    };

    let first = generate_local_lockfile(&manifest, &digest, Some(&registry));
    let second = generate_local_lockfile(&manifest, &digest, Some(&registry));
    let first_json = first.canonical_json.expect("v1.0 lockfile generates");
    let second_json = second.canonical_json.expect("v1.0 lockfile regenerates");
    let typed = first.lockfile.expect("v1.0 typed lockfile generates");

    assert!(first.report.is_valid());
    assert!(second.report.is_valid());
    assert_eq!(first_json, second_json);
    assert!(first_json.ends_with('\n'));
    assert!(
        validate_local_lockfile_json(&manifest, &digest, Some(&registry), &first_json).is_valid()
    );
    assert_typed_lockfile_round_trip(&first_json, &typed);
}

#[test]
fn generated_v11_graph_lockfile_is_byte_stable_valid_and_typed_round_trippable() {
    let manifest = manifest_from(GRAPH_MANIFEST);
    let digest = content_digest(GRAPH_MANIFEST.as_bytes());
    let registry = semantic_registry();
    let brand = semantic_brand();

    let first =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));
    let second =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));
    let first_json = first.canonical_json.expect("v1.1 lockfile generates");
    let second_json = second.canonical_json.expect("v1.1 lockfile regenerates");
    let typed = first.lockfile.expect("v1.1 typed lockfile generates");

    assert!(first.report.is_valid());
    assert!(second.report.is_valid());
    assert!(matches!(&typed, JacquesLockfile::V1_1(_)));
    assert_eq!(first_json, second_json);
    assert!(first_json.ends_with('\n'));
    assert!(
        validate_local_lockfile_json_with_brand(
            &manifest,
            &digest,
            Some(&registry),
            Some(&brand),
            &first_json,
        )
        .is_valid()
    );
    assert_typed_lockfile_round_trip(&first_json, &typed);
}

#[test]
fn semantic_runtime_fixture_v11_manifest_generates_a_stable_v10_lockfile_projection() {
    let manifest = manifest_from(SEMANTIC_MANIFEST);
    let digest = content_digest(SEMANTIC_MANIFEST.as_bytes());
    let registry = semantic_registry();
    let brand = semantic_brand();

    let first =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));
    let second =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));
    let first_json = first.canonical_json.expect("semantic lockfile generates");
    let second_json = second
        .canonical_json
        .expect("semantic lockfile regenerates");
    let typed = first.lockfile.expect("semantic typed lockfile generates");

    assert!(matches!(&typed, JacquesLockfile::V1_0(_)));
    assert_eq!(first_json, second_json);
    assert!(
        validate_local_lockfile_json_with_brand(
            &manifest,
            &digest,
            Some(&registry),
            Some(&brand),
            &first_json,
        )
        .is_valid()
    );
    assert_typed_lockfile_round_trip(&first_json, &typed);
}

fn manifest_from(source: &str) -> JacquesManifest {
    let validation = validate_manifest_yaml(source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    validation.manifest.expect("fixture manifest parses")
}

fn graph_from(source: &str) -> jacques_core::WorkspaceGraph {
    let result = resolve_workspace_graph(&manifest_from(source));
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    result.graph.expect("fixture graph resolves")
}

fn semantic_registry() -> RegistrySnapshot {
    RegistrySnapshot {
        path: "presentation-registry.yaml".to_owned(),
        contents: SEMANTIC_REGISTRY.to_owned(),
    }
}

fn semantic_brand() -> BrandSnapshotSnapshot {
    BrandSnapshotSnapshot {
        path: "brand-snapshot.yaml".to_owned(),
        contents: SEMANTIC_BRAND.to_owned(),
    }
}

fn assert_typed_lockfile_round_trip(source: &str, expected: &JacquesLockfile) {
    let parsed = match expected {
        JacquesLockfile::V1_0(_) => JacquesLockfile::V1_0(
            serde_json::from_str::<JacquesLockfileV1_0>(source).expect("v1.0 lockfile parses"),
        ),
        JacquesLockfile::V1_1(_) => JacquesLockfile::V1_1(
            serde_json::from_str::<JacquesLockfileV1_1>(source).expect("v1.1 lockfile parses"),
        ),
    };
    assert_eq!(&parsed, expected);
    assert_eq!(
        serialize_lockfile_json(&parsed).expect("parsed lockfile serializes"),
        source
    );
}

fn permuted_graph_manifest() -> String {
    let design_repository = r"  - id: design-repo
    role: design-system
    topology: monorepo
    location:
      type: workspace
      path: packages/design
";
    let remote_repository = r"  - id: remote-repo
    role: mixed
    topology: microfrontend
    location:
      type: workspace
      path: apps/remotes
";
    let primitives_system = r"  - id: primitives
    kind: design-contract
    version: 1.2.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/contracts
";
    let ui_kit_system = r"  - id: ui-kit
    kind: design-system
    version: 1.3.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/ui
    dependencies:
      - system: primitives
        version: ^1.2
";
    let web_surface = r"  - id: web
    path: apps/web
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: ui-kit
        version: ^1.3
";
    let remote_surface = r"  - id: remote
    path: apps/remotes/catalog
    adapter:
      id: jacques/vue-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: primitives
        version: ^1.2
";

    GRAPH_MANIFEST
        .replacen(
            &format!("{design_repository}{remote_repository}"),
            &format!("{remote_repository}{design_repository}"),
            1,
        )
        .replacen(
            &format!("{primitives_system}{ui_kit_system}"),
            &format!("{ui_kit_system}{primitives_system}"),
            1,
        )
        .replacen(
            &format!("{web_surface}{remote_surface}"),
            &format!("{remote_surface}{web_surface}"),
            1,
        )
}
