use jacques_core::{
    ExchangeClassification, content_digest, design_frontmatter_digest, export_extended_jacques,
    export_strict_stitch, validate_design_contract,
};

const EXTENDED: &str = "---\nversion: alpha\nname: Example\ncolors:\n  primary: '#123456'\nx-jacques:\n  extends: base/DESIGN.md\ncustom-tool:\n  enabled: true\n---\n# Example\n\nKeep this body exactly.\n";
const EXTERNAL_CONTENT_RICH_DIGEST: &str =
    "sha256:d391ceb0c1410d4c46390a9941598d3668d7a90971865f04a73ac4c70894aa4f";
const EXTERNAL_CONTENT_RICH_STRICT_DIGEST: &str =
    "sha256:6a6107b565408e1f4c9911d95fcc4c9d7763096dd1a21a7b7dc2fdad84cd4ea6";

#[test]
fn extended_export_is_byte_identical_and_preserves_unknown_keys() {
    let result = export_extended_jacques(EXTENDED);
    assert_eq!(result.classification, ExchangeClassification::Lossless);
    assert_eq!(result.source.as_deref(), Some(EXTENDED));
    assert!(result.losses.is_empty());
}

#[test]
fn strict_export_removes_only_unsupported_top_level_blocks() {
    let result = export_strict_stitch(EXTENDED);
    assert_eq!(result.classification, ExchangeClassification::Lossy);
    assert_eq!(
        result.source.as_deref(),
        Some(
            "---\nversion: alpha\nname: Example\ncolors:\n  primary: '#123456'\n---\n# Example\n\nKeep this body exactly.\n"
        )
    );
    assert_eq!(
        result
            .losses
            .iter()
            .map(|loss| loss.pointer.as_str())
            .collect::<Vec<_>>(),
        vec!["/frontmatter/custom-tool", "/frontmatter/x-jacques"]
    );
}

#[test]
fn strict_export_is_lossless_without_extensions_or_unknown_keys() {
    let source = "---\nversion: alpha\nname: Example\n---\n# Example\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Lossless);
    assert_eq!(result.source.as_deref(), Some(source));
}

#[test]
fn rejects_non_mapping_extensions_and_unclosed_frontmatter() {
    let invalid_extension = validate_design_contract("---\nx-jacques: false\n---\n# Example\n");
    assert!(!invalid_extension.is_valid());
    assert!(
        invalid_extension
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-003")
    );
    assert_eq!(
        export_strict_stitch("---\nx-jacques: false\n---\n# Example\n").classification,
        ExchangeClassification::Unavailable
    );

    let unclosed = validate_design_contract("---\nname: Example\n# not closed\n");
    assert!(!unclosed.is_valid());
    assert!(!unclosed.has_frontmatter);
}

#[test]
fn frontmatter_digest_preserves_raw_fences_but_excludes_markdown_body() {
    let source = "---\nname: Example\n# retained comment\n---\n# Body\n";
    let digest = design_frontmatter_digest(source)
        .expect("valid frontmatter")
        .expect("frontmatter");
    assert_eq!(
        digest,
        design_frontmatter_digest("---\nname: Example\n# retained comment\n---\n# Changed body\n")
            .expect("valid frontmatter")
            .expect("frontmatter")
    );
    assert_ne!(
        digest,
        design_frontmatter_digest("---\nname: Example\n# changed comment\n---\n# Body\n")
            .expect("valid frontmatter")
            .expect("frontmatter")
    );
    assert!(
        design_frontmatter_digest("# No frontmatter\n")
            .expect("valid source")
            .is_none()
    );
    assert!(
        design_frontmatter_digest("---\nname: Example\n")
            .expect_err("unclosed frontmatter must refuse")
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-001")
    );
}

#[test]
fn strict_export_refuses_quoted_unknown_key_instead_of_rewriting_it() {
    let source =
        "---\nversion: alpha\nname: Example\n'custom-tool':\n  enabled: true\n---\n# Example\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-004")
    );
}

#[test]
fn strict_export_fails_closed_for_malformed_recognized_fields() {
    let source = include_str!("../../../fixtures/design-contract/malformed-known-fields.md");
    let extended = export_extended_jacques(source);
    assert_eq!(extended.classification, ExchangeClassification::Lossless);
    assert_eq!(extended.source.as_deref(), Some(source));

    let strict = export_strict_stitch(source);
    assert_eq!(strict.classification, ExchangeClassification::Unavailable);
    assert!(strict.source.is_none());
    let pointers = strict
        .report
        .diagnostics()
        .iter()
        .filter(|item| item.code == "JACQUES-DESIGN-CONTRACT-005")
        .filter_map(|item| item.pointer.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        pointers,
        vec![
            "/frontmatter/version",
            "/frontmatter/name",
            "/frontmatter/colors",
            "/frontmatter/typography",
            "/frontmatter/rounded",
            "/frontmatter/spacing",
            "/frontmatter/components",
        ]
    );
}

#[test]
fn strict_export_rejects_bad_literals_references_and_known_section_structure() {
    let source = "---\nname: Example\ncolors:\n  primary: rgb(nope)\ntypography:\n  body: { fontWeight: zero, lineHeight: -1, letterSpacing: -0.02em }\nrounded:\n  md: -8px\nspacing:\n  md: -1\ncomponents:\n  button: { backgroundColor: '{colors.missing}' }\n---\n# Colors\n## Overview\n## Overview\n## Unknown retained\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    let diagnostics = result.report.diagnostics();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/colors"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/typography"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/rounded"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/spacing"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/components"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-006")
    );
}

#[test]
fn strict_export_accepts_safe_literals_and_resolved_component_reference() {
    let source = "---\nname: Example\ncolors:\n  primary: '#abcd'\n  transparent: transparent\ntypography:\n  body: { fontFamily: Inter, fontSize: 16px, fontWeight: '400', lineHeight: 1.5, letterSpacing: -0.02em }\nrounded:\n  md: 8px\nspacing:\n  md: 16px\ncomponents:\n  button: { backgroundColor: '{colors.primary}' }\n---\n## Overview\n## Colors\n## Custom Retained\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Lossless);
    assert_eq!(result.source.as_deref(), Some(source));
}

#[test]
fn strict_export_requires_the_public_closing_fence_but_extended_preserves_legacy_fence() {
    let source = "---\nname: Example\n...\n## Overview\n";
    let extended = export_extended_jacques(source);
    assert_eq!(extended.classification, ExchangeClassification::Lossless);
    assert_eq!(extended.source.as_deref(), Some(source));
    let strict = export_strict_stitch(source);
    assert_eq!(strict.classification, ExchangeClassification::Unavailable);
    assert!(
        strict
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-007")
    );
}

#[test]
fn strict_export_checks_known_sections_when_frontmatter_is_omitted() {
    let result = export_strict_stitch("# Title\n\n## Colors\n\n## Overview\n");
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-DESIGN-CONTRACT-006")
    );
}

#[test]
fn strict_export_rejects_component_reference_to_a_removed_foreign_block() {
    let source = "---\nname: Example\ncolors:\n  primary: '#102b3a'\ncomponents:\n  button: { backgroundColor: '{foreign-tool.palette}' }\nforeign-tool:\n  palette: '#0e7490'\n---\n# Example\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(result.source.is_none());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/components"))
    );
}

#[test]
fn strict_export_rejects_component_reference_to_non_token_frontmatter() {
    let source =
        "---\nname: Example\ncomponents:\n  button: { textColor: '{name}' }\n---\n# Example\n";
    let result = export_strict_stitch(source);
    assert_eq!(result.classification, ExchangeClassification::Unavailable);
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.pointer.as_deref() == Some("/frontmatter/components"))
    );
}

#[test]
fn external_content_canary_preserves_extended_bytes_and_strict_compatible_content() {
    let source = include_str!("../../../fixtures/design-contract/external-content-rich.md");
    let expected_strict =
        include_str!("../../../fixtures/design-contract/external-content-rich-strict.md");
    let before_digest = content_digest(source.as_bytes());
    assert_eq!(before_digest, EXTERNAL_CONTENT_RICH_DIGEST);
    assert_eq!(
        content_digest(expected_strict.as_bytes()),
        EXTERNAL_CONTENT_RICH_STRICT_DIGEST
    );

    let extended = export_extended_jacques(source);
    assert_eq!(extended.classification, ExchangeClassification::Lossless);
    assert_eq!(extended.source.as_deref(), Some(source));
    assert!(extended.losses.is_empty());
    assert_eq!(content_digest(source.as_bytes()), before_digest);

    let repeated_extended = export_extended_jacques(source);
    assert_eq!(repeated_extended, extended);
    assert_eq!(content_digest(source.as_bytes()), before_digest);

    let strict = export_strict_stitch(source);
    assert_eq!(strict.classification, ExchangeClassification::Lossy);
    assert_eq!(strict.source.as_deref(), Some(expected_strict));
    assert_eq!(
        strict
            .source
            .as_deref()
            .map(|output| content_digest(output.as_bytes())),
        Some(EXTERNAL_CONTENT_RICH_STRICT_DIGEST.to_owned())
    );
    assert_eq!(
        strict
            .losses
            .iter()
            .map(|loss| (loss.pointer.as_str(), loss.reason.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (
                "/frontmatter/vendor-metadata",
                "The pinned strict Stitch-compatible subset does not define this key."
            ),
            (
                "/frontmatter/x-foreign",
                "The pinned strict Stitch-compatible subset does not define this key."
            ),
        ]
    );
    assert_eq!(content_digest(source.as_bytes()), before_digest);

    let repeated_strict = export_strict_stitch(source);
    assert_eq!(repeated_strict, strict);
    assert_eq!(content_digest(source.as_bytes()), before_digest);
}
