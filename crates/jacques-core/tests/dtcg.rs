use std::collections::BTreeMap;

use jacques_core::{
    ExchangeClassification, project_dtcg_2025_10, validate_presentation_registry_yaml,
};
use serde_json::Value;

const ONE_MODE: &str = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: portable-registry
version: 1.0.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.canvas
    type: color
    values:
      light: "#f7fafc"
  - id: space.layout.default
    type: dimension
    values:
      light: "16px"
  - id: typography.ui.family
    type: fontFamily
    values:
      light: "Inter, ui-sans-serif, system-ui"
"##;

#[test]
fn projects_direct_single_mode_values_to_deterministic_dtcg_json() {
    let validation = validate_presentation_registry_yaml(ONE_MODE);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let result = project_dtcg_2025_10(&validation.registry.expect("registry"));

    assert_eq!(result.classification, ExchangeClassification::Lossy);
    assert!(result.issues.is_empty());
    assert!(result.report.is_valid());
    assert_eq!(result.losses.len(), 6);
    for code in [
        "JACQUES-DTCG-014",
        "JACQUES-DTCG-015",
        "JACQUES-DTCG-016",
        "JACQUES-DTCG-017",
        "JACQUES-DTCG-018",
        "JACQUES-DTCG-019",
    ] {
        assert!(
            result.losses.iter().any(|loss| loss.code == code),
            "missing {code}: {:#?}",
            result.losses
        );
    }
    let output: Value = serde_json::from_str(result.source.as_deref().expect("source")).unwrap();
    assert_eq!(
        output.pointer("/$schema").and_then(Value::as_str),
        Some("https://www.designtokens.org/schemas/2025.10/format.json")
    );
    assert_eq!(
        output
            .pointer("/color/canvas/$value/colorSpace")
            .and_then(Value::as_str),
        Some("srgb")
    );
    assert_eq!(
        output
            .pointer("/color/canvas/$value/hex")
            .and_then(Value::as_str),
        Some("#f7fafc")
    );
    assert_eq!(
        output
            .pointer("/space/layout/default/$type")
            .and_then(Value::as_str),
        Some("dimension")
    );
    assert_eq!(
        output.pointer("/space/layout/default/$value"),
        Some(&serde_json::json!({"value": 16.0, "unit": "px"}))
    );
    assert_eq!(
        output.pointer("/typography/ui/family/$value"),
        Some(&serde_json::json!(["Inter", "ui-sans-serif", "system-ui"]))
    );
    let serialized = serde_json::to_value(&result).expect("serializable projection result");
    assert_eq!(
        serialized.pointer("/classification"),
        Some(&Value::String("lossy".to_owned()))
    );
    assert_eq!(
        serialized
            .pointer("/losses")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(6)
    );
    assert!(serialized.get("report").is_none());
}

#[test]
fn dtcg_projection_receipt_is_deterministic_and_fail_closed() {
    // This is a bounded receipt for the existing restricted profile. It does not claim that
    // DTCG can represent JACQUES multi-mode, alias, or enriched-metadata semantics.
    let registry = validate_presentation_registry_yaml(ONE_MODE)
        .registry
        .expect("one-mode registry");
    let first = project_dtcg_2025_10(&registry);
    let second = project_dtcg_2025_10(&registry);
    assert_deterministic_available_projection(&first, &second);

    let mut multi_mode = registry.clone();
    multi_mode.modes.push(jacques_core::PresentationMode {
        id: "dark".to_owned(),
        extends: None,
        extensions: BTreeMap::default(),
    });
    let alias = validate_presentation_registry_yaml(
        &ONE_MODE.replace("light: \"16px\"", "light: \"{space.layout.base}\""),
    )
    .registry
    .expect("alias registry remains valid JACQUES");
    let metadata = validate_presentation_registry_yaml(&ONE_MODE.replace(
        "      light: \"#f7fafc\"",
        "      light: \"#f7fafc\"\n    editable: true",
    ))
    .registry
    .expect("metadata registry remains valid JACQUES");

    for (name, refused, expected_code, expected_pointer) in [
        ("multi-mode", multi_mode, "JACQUES-DTCG-001", "/modes"),
        (
            "alias",
            alias,
            "JACQUES-DTCG-004",
            "/variables/1/values/light",
        ),
        (
            "metadata",
            metadata,
            "JACQUES-DTCG-010",
            "/variables/0/editable",
        ),
    ] {
        let first = project_dtcg_2025_10(&refused);
        let second = project_dtcg_2025_10(&refused);
        assert_deterministic_refusal(&first, &second, name, expected_code, expected_pointer);
    }
}

fn assert_deterministic_available_projection(
    first: &jacques_core::DtcgProjection,
    second: &jacques_core::DtcgProjection,
) {
    assert_eq!(first.classification, ExchangeClassification::Lossy);
    assert!(first.issues.is_empty());
    assert_eq!(
        issue_tuples(&first.losses),
        vec![
            (
                "JACQUES-DTCG-014",
                "/schemaVersion",
                "DTCG does not retain the JACQUES presentation-registry schemaVersion."
            ),
            (
                "JACQUES-DTCG-015",
                "/kind",
                "DTCG does not retain the JACQUES presentation-registry kind."
            ),
            (
                "JACQUES-DTCG-016",
                "/id",
                "DTCG does not retain the JACQUES presentation-registry id."
            ),
            (
                "JACQUES-DTCG-017",
                "/version",
                "DTCG does not retain the JACQUES presentation-registry version."
            ),
            (
                "JACQUES-DTCG-018",
                "/defaultMode",
                "DTCG does not retain the JACQUES presentation-registry defaultMode."
            ),
            (
                "JACQUES-DTCG-019",
                "/modes/0/id",
                "DTCG does not retain the JACQUES presentation mode id 'light'."
            ),
        ]
    );
    assert_eq!(
        serde_json::to_string_pretty(first).expect("serializable projection"),
        serde_json::to_string_pretty(second).expect("repeat serializable projection")
    );
    assert_eq!(first.source, second.source);
    assert_eq!(first.losses, second.losses);
    assert_available_source_fields(first.source.as_deref().expect("available DTCG source"));
}

fn assert_available_source_fields(source: &str) {
    assert!(source.starts_with("{\n"));
    let output: Value = serde_json::from_str(source).expect("valid DTCG JSON");
    assert_eq!(
        output.pointer("/$schema").and_then(Value::as_str),
        Some("https://www.designtokens.org/schemas/2025.10/format.json")
    );
    assert_eq!(
        output.pointer("/$description").and_then(Value::as_str),
        Some(
            "JACQUES restricted portable projection: one mode, direct color, dimension, and fontFamily values only."
        )
    );
    assert_eq!(
        output
            .pointer("/color/canvas/$value/hex")
            .and_then(Value::as_str),
        Some("#f7fafc")
    );
    assert_eq!(
        output.pointer("/space/layout/default/$value"),
        Some(&serde_json::json!({"value": 16.0, "unit": "px"}))
    );
    assert_eq!(
        output.pointer("/typography/ui/family/$value"),
        Some(&serde_json::json!(["Inter", "ui-sans-serif", "system-ui"]))
    );
}

fn assert_deterministic_refusal(
    first: &jacques_core::DtcgProjection,
    second: &jacques_core::DtcgProjection,
    name: &str,
    expected_code: &str,
    expected_pointer: &str,
) {
    assert_eq!(
        first.classification,
        ExchangeClassification::Unavailable,
        "{name} must refuse rather than flatten"
    );
    assert!(first.source.is_none(), "{name} must not emit source");
    assert!(
        second.source.is_none(),
        "{name} repeat must not emit source"
    );
    assert_eq!(
        issue_identities(&first.issues),
        vec![(expected_code, expected_pointer)],
        "{name} must expose the exact refusal identity"
    );
    assert_eq!(
        serde_json::to_string_pretty(first).expect("serializable refusal"),
        serde_json::to_string_pretty(second).expect("repeat serializable refusal"),
        "{name} refusal must be byte-identical"
    );
    assert_eq!(first.issues, second.issues, "{name} issues must repeat");
    assert_eq!(first.losses, second.losses, "{name} losses must repeat");
    assert_canonically_ordered(&first.issues, name, "issues");
    assert_canonically_ordered(&first.losses, name, "losses");
}

fn issue_tuples(items: &[jacques_core::DtcgProjectionIssue]) -> Vec<(&str, &str, &str)> {
    items
        .iter()
        .map(|item| {
            (
                item.code.as_str(),
                item.pointer.as_str(),
                item.message.as_str(),
            )
        })
        .collect()
}

fn issue_identities(items: &[jacques_core::DtcgProjectionIssue]) -> Vec<(&str, &str)> {
    items
        .iter()
        .map(|item| (item.code.as_str(), item.pointer.as_str()))
        .collect()
}

fn assert_canonically_ordered(items: &[jacques_core::DtcgProjectionIssue], name: &str, kind: &str) {
    assert!(
        items
            .windows(2)
            .all(|pair| (&pair[0].pointer, &pair[0].code, &pair[0].message)
                <= (&pair[1].pointer, &pair[1].code, &pair[1].message)),
        "{name} {kind} must be canonically ordered: {items:#?}"
    );
}

#[test]
fn refuses_multiple_modes_without_selecting_or_flattening_one() {
    let source = ONE_MODE.replace(
        "  - id: light\nvariables:",
        "  - id: light\n  - id: dark\nvariables:",
    );
    let validation = validate_presentation_registry_yaml(&source);
    assert!(
        !validation.is_valid(),
        "registry validator should require all mode values"
    );

    // The projection remains defensive when callers construct or retain typed data despite a
    // validation failure: mutate a valid typed registry to prove it never chooses a mode.
    let mut valid = validate_presentation_registry_yaml(ONE_MODE)
        .registry
        .expect("registry");
    valid.modes.push(jacques_core::PresentationMode {
        id: "dark".to_owned(),
        extends: None,
        extensions: BTreeMap::default(),
    });
    let result = project_dtcg_2025_10(&valid);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-001")
    );
}

#[test]
fn refuses_aliases_and_unknown_types_instead_of_flattening_them() {
    let source = ONE_MODE.replace(
        "  - id: space.layout.default\n    type: dimension\n    values:\n      light: \"16px\"",
        "  - id: space.layout.default\n    type: dimension\n    values:\n      light: \"{space.layout.base}\"\n  - id: space.layout.base\n    type: dimension\n    values:\n      light: \"16px\"\n  - id: shadow.card\n    type: shadow\n    values:\n      light: \"0 1px 2px #000\"",
    );
    let validation = validate_presentation_registry_yaml(&source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let result = project_dtcg_2025_10(&validation.registry.expect("registry"));

    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-004")
    );
    assert!(
        result
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-006")
    );
    assert!(!result.report.is_valid());
}

#[test]
fn refuses_jacques_only_metadata_that_the_default_profile_cannot_represent() {
    let source = ONE_MODE
        .replace(
            "defaultMode: light",
            "defaultMode: light\nx-jacques:\n  authority: local",
        )
        .replace("  - id: light", "  - id: light\n    x-mode:\n      note: local")
        .replace(
            "      light: \"#f7fafc\"",
            "      light: \"#f7fafc\"\n    editable: true\n    projections:\n      css:\n        customProperty: --canvas\n    x-variable:\n      note: local",
        );
    let validation = validate_presentation_registry_yaml(&source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );

    let result = project_dtcg_2025_10(&validation.registry.expect("registry"));
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    for code in [
        "JACQUES-DTCG-008",
        "JACQUES-DTCG-009",
        "JACQUES-DTCG-010",
        "JACQUES-DTCG-011",
        "JACQUES-DTCG-012",
    ] {
        assert!(
            result.issues.iter().any(|issue| issue.code == code),
            "missing {code}: {:#?}",
            result.issues
        );
    }
}

#[test]
fn refuses_quoted_or_escaped_css_font_family_syntax() {
    let source = ONE_MODE.replace(
        "light: \"Inter, ui-sans-serif, system-ui\"",
        "light: \"'Open Sans', system-ui\"",
    );
    let validation = validate_presentation_registry_yaml(&source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let result = project_dtcg_2025_10(&validation.registry.expect("registry"));

    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-013")
    );
}

#[test]
fn refuses_extra_or_unknown_value_mode_keys_in_defensive_typed_input() {
    let mut registry = validate_presentation_registry_yaml(ONE_MODE)
        .registry
        .expect("registry");
    registry.variables[0]
        .values
        .insert("night".to_owned(), "#000000".to_owned());

    let result = project_dtcg_2025_10(&registry);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(result.issues.iter().any(|issue| {
        issue.code == "JACQUES-DTCG-021" && issue.pointer == "/variables/0/values/night"
    }));
}

#[test]
fn refuses_malformed_token_paths_and_reports_token_group_collisions() {
    let mut malformed = validate_presentation_registry_yaml(ONE_MODE)
        .registry
        .expect("registry");
    malformed.variables[0].id = "foo..bar".to_owned();
    let malformed_result = project_dtcg_2025_10(&malformed);
    assert_eq!(
        malformed_result.classification,
        ExchangeClassification::Unavailable
    );
    assert!(
        malformed_result.issues.iter().any(|issue| {
            issue.code == "JACQUES-DTCG-022" && issue.pointer == "/variables/0/id"
        })
    );

    let collision_source = ONE_MODE.replace(
        "  - id: color.canvas",
        "  - id: color\n    type: color\n    values:\n      light: \"#102b3a\"\n  - id: color.canvas",
    );
    let validation = validate_presentation_registry_yaml(&collision_source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let collision_result = project_dtcg_2025_10(&validation.registry.expect("registry"));
    assert_eq!(
        collision_result.classification,
        ExchangeClassification::Unavailable
    );
    assert!(
        collision_result
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-007")
    );
}
