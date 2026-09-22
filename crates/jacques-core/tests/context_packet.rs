use jacques_core::validate_context_packet_yaml;

const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn accepts_closed_vendor_neutral_packet_with_x_extensions() {
    let source = format!(
        "schemaVersion: \"1\"\nkind: jacques-context-packet\nid: local-context\nconsumers: [stitch, codex, github-copilot]\nmaterials:\n  - id: design-constitution\n    path: design/DESIGN.md\n    sha256: {DIGEST}\n    x-label: local\nx-owner: author\n"
    );
    assert!(validate_context_packet_yaml(&source).is_valid());
}

#[test]
fn refuses_duplicate_material_identity_path_and_non_extension_keys() {
    let source = format!(
        "schemaVersion: \"1\"\nkind: jacques-context-packet\nid: local-context\nconsumers: [codex]\nmaterials:\n  - id: duplicate\n    path: design/DESIGN.md\n    sha256: {DIGEST}\n  - id: duplicate\n    path: design/DESIGN.md\n    sha256: {DIGEST}\nnotAllowed: true\n"
    );
    let validation = validate_context_packet_yaml(&source);
    assert!(!validation.is_valid());
    assert!(
        validation
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-CONTEXT-003")
    );
}
