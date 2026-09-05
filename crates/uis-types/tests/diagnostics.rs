use uis_types::{Diagnostic, Severity, SourceLocation, ValidationReport};

#[test]
fn reports_sort_diagnostics_by_location_then_code() {
    let report = ValidationReport::new(vec![
        Diagnostic::new(
            "UIS-020",
            Severity::Warning,
            "later",
            Some(SourceLocation::new(4, 1)),
        ),
        Diagnostic::new(
            "UIS-010",
            Severity::Error,
            "first",
            Some(SourceLocation::new(2, 1)),
        ),
    ]);

    assert_eq!(report.diagnostics()[0].code, "UIS-010");
    assert_eq!(report.diagnostics()[1].code, "UIS-020");
    assert!(!report.is_valid());
}
