use jaques_core::project_sarif_2_1_0;
use jaques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde_json::Value;

#[test]
fn projects_a_report_to_the_stable_sarif_2_1_0_shape() {
    let report = ValidationReport::new(vec![
        Diagnostic::new(
            "JAQUES-Z-001",
            Severity::Note,
            "A note.",
            Some(SourceLocation::with_path("docs/guide #1.md", 8, 4)),
        ),
        Diagnostic::new(
            "JAQUES-A-001",
            Severity::Error,
            "An error.",
            Some(SourceLocation::with_path("src/main.rs", 2, 1)),
        ),
        Diagnostic::new("JAQUES-A-001", Severity::Warning, "A warning.", None),
    ]);

    let sarif = project_sarif_2_1_0(&report);

    assert_eq!(
        sarif["$schema"],
        "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json"
    );
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(sarif["runs"][0]["tool"]["driver"]["name"], "JAQUES");
    assert_eq!(
        sarif["runs"][0]["tool"]["driver"]["rules"],
        serde_json::json!([
            {"id": "JAQUES-A-001", "name": "JAQUES-A-001"},
            {"id": "JAQUES-Z-001", "name": "JAQUES-Z-001"},
        ])
    );

    let results = sarif["runs"][0]["results"].as_array().expect("results");
    assert_eq!(
        results
            .iter()
            .map(|item| item["ruleId"].as_str())
            .collect::<Vec<_>>(),
        vec![
            Some("JAQUES-A-001"),
            Some("JAQUES-Z-001"),
            Some("JAQUES-A-001"),
        ]
    );
    assert_eq!(results[0]["level"], "warning");
    assert_eq!(results[1]["level"], "note");
    assert_eq!(results[2]["level"], "error");
    assert_eq!(
        results[1]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "docs/guide%20%231.md"
    );
    assert_eq!(
        results[1]["locations"][0]["physicalLocation"]["region"],
        serde_json::json!({"startLine": 8, "startColumn": 4})
    );
}

#[test]
fn omits_unsafe_or_incomplete_locations() {
    let report = ValidationReport::new(vec![
        Diagnostic::new(
            "JAQUES-001",
            Severity::Error,
            "absolute",
            Some(SourceLocation::with_path("/private/input.yaml", 1, 1)),
        ),
        Diagnostic::new(
            "JAQUES-002",
            Severity::Warning,
            "traversal",
            Some(SourceLocation::with_path("docs/../secret.md", 1, 1)),
        ),
        Diagnostic::new(
            "JAQUES-003",
            Severity::Note,
            "zero",
            Some(SourceLocation::with_path("docs/input.md", 0, 1)),
        ),
        Diagnostic::new(
            "JAQUES-004",
            Severity::Error,
            "scheme",
            Some(SourceLocation::with_path("https:external", 1, 1)),
        ),
    ]);

    let results = project_sarif_2_1_0(&report)["runs"][0]["results"]
        .as_array()
        .expect("results")
        .clone();
    assert!(
        results
            .iter()
            .all(|result| result.get("locations").is_none())
    );
}

#[test]
fn report_projection_is_independent_of_input_diagnostic_order() {
    let first = Diagnostic::new(
        "JAQUES-002",
        Severity::Warning,
        "later",
        Some(SourceLocation::with_path("src/b.rs", 2, 1)),
    );
    let second = Diagnostic::new(
        "JAQUES-001",
        Severity::Error,
        "earlier",
        Some(SourceLocation::with_path("src/a.rs", 1, 1)),
    );

    let left = project_sarif_2_1_0(&ValidationReport::new(vec![first.clone(), second.clone()]));
    let right = project_sarif_2_1_0(&ValidationReport::new(vec![second, first]));
    assert_eq!(left, right);
}

#[test]
fn emitted_locations_are_relative_uris() {
    let report = ValidationReport::new(vec![Diagnostic::new(
        "JAQUES-001",
        Severity::Error,
        "unicode",
        Some(SourceLocation::with_path("src/caf\u{e9}.rs", 1, 1)),
    )]);
    let sarif = project_sarif_2_1_0(&report);
    let uri = sarif.pointer("/runs/0/results/0/locations/0/physicalLocation/artifactLocation/uri");
    assert_eq!(uri, Some(&Value::String("src/caf%C3%A9.rs".to_owned())));
}
