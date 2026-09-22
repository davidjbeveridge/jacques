use jacques_core::validate_brand_snapshot_yaml;

const VALID: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");

#[test]
fn validates_the_checked_in_brand_snapshot() {
    let result = validate_brand_snapshot_yaml(VALID);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(result.snapshot.expect("snapshot").id, "example-brand");
}

#[test]
fn rejects_duplicate_ids_duplicate_asset_locations_and_repeated_role_media() {
    let source = VALID
        .replace("id: neutral-ink", "id: brand-blue")
        .replace(
            "character:\n",
            "  - id: alternate-logo\n    kind: logo\n    path: assets/brand/primary-logo.svg\ncharacter:\n",
        )
        .replace(
            "- typography\n      - icon",
            "- typography\n      - typography\n      - icon",
        );
    let result = validate_brand_snapshot_yaml(&source);
    assert!(!result.is_valid());
    assert!(has_code(&result, "JACQUES-BRAND-008"));
}

#[test]
fn rejects_bad_provenance_hash_and_unsafe_asset_path_with_precise_pointers() {
    let source = VALID
        .replace(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "ABC",
        )
        .replace("assets/brand/primary-logo.svg", "../secrets/logo.svg");
    let result = validate_brand_snapshot_yaml(&source);
    assert!(!result.is_valid());
    assert!(result.report.diagnostics().iter().any(|item| {
        item.code == "JACQUES-BRAND-006"
            && item.pointer.as_deref() == Some("/provenance/contentHash")
    }));
    assert!(result.report.diagnostics().iter().any(|item| {
        item.code == "JACQUES-BRAND-007" && item.pointer.as_deref() == Some("/assets/0/path")
    }));
}

#[test]
fn rejects_unknown_keys_and_preserves_only_reserved_extension_metadata() {
    let unknown = validate_brand_snapshot_yaml(&format!("ordinaryUnknown: true\n{VALID}"));
    assert!(!unknown.is_valid());
    assert!(has_code(&unknown, "JACQUES-BRAND-005"));
    assert!(has_code(&unknown, "JACQUES-BRAND-003"));

    let source = format!("x-jacques:\n  provenance:\n    note: JACQUES-owned provenance\n{VALID}");
    let parsed = validate_brand_snapshot_yaml(&source);
    assert!(parsed.is_valid(), "{:#?}", parsed.report.diagnostics());
    assert_eq!(
        parsed
            .snapshot
            .expect("snapshot")
            .jacques_extensions
            .get("provenance")
            .map(|metadata| metadata.note.as_str()),
        Some("JACQUES-owned provenance")
    );
}

#[test]
fn diagnostics_are_located_deterministically() {
    let result = validate_brand_snapshot_yaml(&VALID.replace("id: example-brand", "id: Brand"));
    let item = result
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-BRAND-006" && item.pointer.as_deref() == Some("/id"))
        .expect("id diagnostic");
    assert_eq!(
        item.location.as_ref().map(|location| location.line),
        Some(3)
    );
}

fn has_code(result: &jacques_core::BrandSnapshotValidation, code: &str) -> bool {
    result
        .report
        .diagnostics()
        .iter()
        .any(|item| item.code == code)
}
