use jacques_core::{
    AssetFormat, AssetIntakeProvenance, validate_asset_intake_path, validate_asset_intake_yaml,
};
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-asset-intake.schema.json");
const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn valid(format: &str, path: &str) -> String {
    format!(
        "schemaVersion: '1'\nkind: jacques-asset-intake\nid: primary-logo\nprovenance: author-declared\nasset:\n  path: {path}\n  format: {format}\n  sha256: {DIGEST}\n"
    )
}

#[test]
fn schema_is_draft_2020_12_valid_and_accepts_a_minimal_descriptor() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let yaml: yaml_serde::Value =
        yaml_serde::from_str(&valid("svg", "assets/logo.svg")).expect("descriptor YAML");
    assert!(validator.is_valid(&serde_json::to_value(yaml).expect("descriptor JSON")));
}

#[test]
fn parses_a_closed_read_only_asset_declaration() {
    let result = validate_asset_intake_yaml(&valid("pdf", "brand/guide.pdf"));
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let descriptor = result.descriptor.expect("typed descriptor");
    assert_eq!(descriptor.id, "primary-logo");
    assert_eq!(descriptor.provenance, AssetIntakeProvenance::AuthorDeclared);
    assert_eq!(descriptor.asset.format, AssetFormat::Pdf);
    assert_eq!(descriptor.asset.sha256, DIGEST);
}

#[test]
fn rejects_unknown_fields_and_never_reflects_untrusted_values_in_diagnostics() {
    let source = valid("svg", "assets/logo.svg")
        .replace("asset:\n", "unexpected: SECRET-\u{202e}\nasset:\n");
    let result = validate_asset_intake_yaml(&source);
    assert!(!result.is_valid());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-ASSET-INTAKE-003")
    );
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .all(|item| { !item.message.contains("SECRET") && !item.message.contains('\u{202e}') })
    );
}

#[test]
fn rejects_unsafe_yaml_and_duplicate_keys_before_json_conversion_without_reflection() {
    let valid_source = valid("svg", "assets/logo.svg");
    let hostile_sources = [
        valid_source.replace("asset:\n", "asset: &asset\n"),
        valid_source.replace("asset:\n", "asset: !untrusted\n"),
        valid_source.replace("asset:\n", "<<: {unexpected: SECRET-anchor}\nasset:\n"),
        valid_source.replace("asset:\n", "other: *missing\nasset:\n"),
        valid_source.replace("id: primary-logo", "id: primary-logo\nid: SECRET-duplicate"),
        valid_source.replace("id: primary-logo", "id: \"SECRET-unterminated"),
        valid_source.replace("asset:\n", "? [SECRET-unclosed\n: value\nasset:\n"),
    ];
    for source in hostile_sources {
        let result = validate_asset_intake_yaml(&source);
        assert!(!result.is_valid());
        assert!(
            result
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == "JACQUES-ASSET-INTAKE-001")
        );
        assert!(result.report.diagnostics().iter().all(|item| {
            !item.message.contains("SECRET")
                && !item.message.contains("anchor")
                && !item.message.contains("duplicate")
        }));
    }
}

#[test]
fn bom_is_fail_closed_and_document_markers_do_not_bypass_validation() {
    let bom_source = format!("\u{feff}---\n{}...\n", valid("svg", "assets/logo.svg"));
    let bom = validate_asset_intake_yaml(&bom_source);
    assert!(!bom.is_valid());
    assert_eq!(bom.report.diagnostics()[0].code, "JACQUES-ASSET-INTAKE-001");
    assert!(!bom.report.diagnostics()[0].message.contains('\u{feff}'));

    let marked_source = format!("---\n{}...\n", valid("svg", "assets/logo.svg"));
    let marked = validate_asset_intake_yaml(&marked_source);
    assert!(marked.is_valid(), "{:#?}", marked.report.diagnostics());
}

#[test]
fn rejects_noncanonical_digests_and_unsafe_paths() {
    for path in [
        "/absolute/logo.svg",
        "\\\\server\\logo.svg",
        "C:/logo.svg",
        "assets//logo.svg",
        "assets/./logo.svg",
        "assets/../logo.svg",
        "assets/logo\u{0000}.svg",
        "assets/logo\u{001b}.svg",
        "assets/logo\u{202e}.svg",
        "assets/l\u{00f3}go.svg",
    ] {
        assert!(
            !validate_asset_intake_path(path),
            "path helper must reject {path:?}"
        );
        let result = validate_asset_intake_yaml(&valid("svg", path));
        assert!(!result.is_valid(), "{path:?} must be rejected");
        assert!(result.report.diagnostics().iter().any(|item| matches!(
            item.code.as_str(),
            "JACQUES-ASSET-INTAKE-001" | "JACQUES-ASSET-INTAKE-003" | "JACQUES-ASSET-INTAKE-006"
        )));
    }
    assert!(validate_asset_intake_path("assets/logo.svg"));
    assert!(validate_asset_intake_path("assets/a/assets/a.svg"));

    for digest in [
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        let result =
            validate_asset_intake_yaml(&valid("svg", "assets/logo.svg").replace(DIGEST, digest));
        assert!(!result.is_valid(), "{digest:?} must be rejected");
        assert!(
            result
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == "JACQUES-ASSET-INTAKE-007")
        );
    }
}

#[test]
fn rejects_wrong_constants_bad_ids_and_unsupported_formats() {
    let invalid_sources = [
        valid("svg", "assets/logo.svg").replace("schemaVersion: '1'", "schemaVersion: '2'"),
        valid("svg", "assets/logo.svg").replace("id: primary-logo", "id: Primary-logo"),
        valid("svg", "assets/logo.svg").replace(
            "provenance: author-declared",
            "provenance: imported-from-a-url",
        ),
        valid("png", "assets/logo.svg"),
    ];
    for source in invalid_sources {
        assert!(!validate_asset_intake_yaml(&source).is_valid());
    }
}
