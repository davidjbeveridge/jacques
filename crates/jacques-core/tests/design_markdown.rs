use jacques_core::{ValidationProfile, inspect_design_markdown, validate_design_markdown};

#[test]
fn inspection_retains_the_title_and_sections() {
    let inspection =
        inspect_design_markdown("# Product\n\n## Overview\n\nText\n\n## Accessibility\n");

    assert_eq!(inspection.title.as_deref(), Some("Product"));
    assert_eq!(
        inspection.sections().collect::<Vec<_>>(),
        vec!["Overview", "Accessibility"]
    );
}

#[test]
fn jacques_profile_requires_the_initial_constitution_sections() {
    let report = validate_design_markdown("# Product\n\n## Overview\n", ValidationProfile::Jacques);

    assert!(!report.is_valid());
    assert_eq!(report.count(jacques_types::Severity::Error), 12);
    assert!(
        report
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.location.is_some())
    );
}

#[test]
fn portable_profile_accepts_a_titled_document() {
    let report = validate_design_markdown("# Product\n", ValidationProfile::Portable);

    assert!(report.is_valid());
}

#[test]
fn title_must_be_the_first_non_frontmatter_content() {
    let report = validate_design_markdown(
        "A preamble that is not frontmatter.\n\n# Product\n",
        ValidationProfile::Portable,
    );

    assert!(!report.is_valid());
    assert_eq!(report.diagnostics()[0].code, "JACQUES-DESIGN-002");
}

#[test]
fn headings_in_fenced_code_do_not_satisfy_design_requirements() {
    let markdown =
        "# Product\n\n~~~md\n## Overview\n## Accessibility\n## Source-of-truth references\n~~~\n";
    let inspection = inspect_design_markdown(markdown);
    let report = validate_design_markdown(markdown, ValidationProfile::Jacques);

    assert!(inspection.sections().next().is_none());
    assert_eq!(report.count(jacques_types::Severity::Error), 13);
}
