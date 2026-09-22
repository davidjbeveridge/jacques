use jacques_core::validate_review_bundle_yaml;

const VALID: &str = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml");

#[test]
fn validates_the_checked_in_review_bundle_reference_index() {
    let result = validate_review_bundle_yaml(VALID);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(result.bundle.expect("bundle").id, "strategy-results-review");
}

#[test]
fn validates_v11_policy_deviation_binding_without_changing_v10() {
    assert_eq!(
        validate_review_bundle_yaml(VALID)
            .bundle
            .expect("v1 bundle")
            .schema_version,
        "1.0"
    );
    let source = VALID.replacen("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"", 1).replace(
        "title: Strategy results status review",
        "title: Strategy results review bundle.\nworkspaceManifest:\n  id: workspace-manifest\n  path: jacques.yaml\n  description: Authored workspace manifest containing declared policy deviations.\npolicyDeviations:\n  schemaVersion: jacques-policy-deviations/v1\n  policyId: strict-simple\n  items:\n    - id: allow-runtime-css-in-js\n      ruleId: strict-simple.runtime-css-in-js\n      surfaceIds: [web]\n      reason: Required temporarily while the owned editor surface is migrated.",
    );
    assert!(validate_review_bundle_yaml(&source).is_valid());
    let unicode_reason = "é".repeat(1000);
    let unicode_valid = source.replace(
        "reason: Required temporarily while the owned editor surface is migrated.",
        &format!("reason: \"{unicode_reason}\""),
    );
    assert!(validate_review_bundle_yaml(&unicode_valid).is_valid());
    let unicode_too_long = unicode_valid.replace(&unicode_reason, &"é".repeat(1001));
    assert!(!validate_review_bundle_yaml(&unicode_too_long).is_valid());
    assert!(
        !validate_review_bundle_yaml(
            &source.replace("path: jacques.yaml", "path: manifests/jacques.yaml")
        )
        .is_valid()
    );
    assert!(
        !validate_review_bundle_yaml(&source.replace(
            "reason: Required temporarily while the owned editor surface is migrated.",
            "reason: ' Required temporarily while the owned editor surface is migrated.'",
        ))
        .is_valid()
    );
}

#[test]
fn rejects_unsafe_paths_duplicate_ids_and_broken_visual_relationships() {
    let source = VALID
        .replace("review/strategy-results/code.diff", "../code.diff")
        .replace("id: after-wide", "id: before-wide")
        .replace(
            "afterScreenshotId: after-wide",
            "afterScreenshotId: missing-after",
        );
    let result = validate_review_bundle_yaml(&source);
    assert!(!result.is_valid());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-REVIEW-BUNDLE-006"));
    assert!(codes.contains(&"JACQUES-REVIEW-BUNDLE-007"));
    assert!(codes.contains(&"JACQUES-REVIEW-BUNDLE-009"));
}

#[test]
fn rejects_ambiguous_screenshot_comparison_pairs() {
    let source = VALID.replace(
        "afterScreenshots:\n  - id: after-wide",
        "afterScreenshots:\n  - id: after-compact\n    comparisonId: wide-ready\n    path: review/strategy-results/after-compact.png\n    description: Another declared after screenshot.\n  - id: after-wide",
    );
    let result = validate_review_bundle_yaml(&source);
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-REVIEW-BUNDLE-008")
    );
}

#[test]
fn rejects_windows_absolute_unc_and_backslash_traversal_paths() {
    for unsafe_path in [
        "C:/review/code.diff",
        "//server/share/code.diff",
        "review\\..\\code.diff",
    ] {
        let result = validate_review_bundle_yaml(
            &VALID.replace("review/strategy-results/code.diff", unsafe_path),
        );
        assert!(
            result.report.diagnostics().iter().any(|item| {
                item.code == "JACQUES-REVIEW-BUNDLE-007"
                    && item.pointer.as_deref() == Some("/codeDiff/path")
            }),
            "{unsafe_path}: {:#?}",
            result.report.diagnostics()
        );
    }
}

#[test]
fn requires_one_visual_diff_for_every_complete_screenshot_pair() {
    let no_diff = validate_review_bundle_yaml(&VALID.replace(
        "visualDiffs:\n  - id: visual-diff-wide\n    beforeScreenshotId: before-wide\n    afterScreenshotId: after-wide\n    path: review/strategy-results/wide.diff.png\n    description: Declared visual-diff reference.",
        "visualDiffs: []",
    ));
    assert!(
        no_diff
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-REVIEW-BUNDLE-003")
    );

    let uncovered = VALID.replace(
        "afterScreenshots:\n  - id: after-wide",
        "afterScreenshots:\n  - id: after-compact\n    comparisonId: compact-ready\n    path: review/strategy-results/after-compact.png\n    description: Declared after screenshot reference.\n  - id: after-wide",
    ).replace(
        "beforeScreenshots:\n  - id: before-wide",
        "beforeScreenshots:\n  - id: before-compact\n    comparisonId: compact-ready\n    path: review/strategy-results/before-compact.png\n    description: Declared before screenshot reference.\n  - id: before-wide",
    );
    let uncovered_result = validate_review_bundle_yaml(&uncovered);
    assert!(uncovered_result.report.diagnostics().iter().any(|item| {
        item.code == "JACQUES-REVIEW-BUNDLE-010" && item.pointer.as_deref() == Some("/visualDiffs")
    }));
}

#[test]
fn rejects_mismatched_or_duplicate_visual_diff_pairs() {
    let mismatch = VALID.replace(
        "afterScreenshots:\n  - id: after-wide",
        "afterScreenshots:\n  - id: after-compact\n    comparisonId: compact-ready\n    path: review/strategy-results/after-compact.png\n    description: Declared after screenshot reference.\n  - id: after-wide",
    ).replace("afterScreenshotId: after-wide", "afterScreenshotId: after-compact");
    let mismatch_result = validate_review_bundle_yaml(&mismatch);
    assert!(
        mismatch_result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-REVIEW-BUNDLE-010")
    );

    let duplicate = VALID.replace(
        "accessibilityReport:",
        "  - id: visual-diff-wide-copy\n    beforeScreenshotId: before-wide\n    afterScreenshotId: after-wide\n    path: review/strategy-results/wide-copy.diff.png\n    description: Duplicate pair.\naccessibilityReport:",
    );
    let duplicate_result = validate_review_bundle_yaml(&duplicate);
    assert!(
        duplicate_result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-REVIEW-BUNDLE-010")
    );
}

#[test]
fn nested_diagnostics_locate_the_actual_reference_occurrence() {
    let source = VALID.replace("review/strategy-results/code.diff", "C:/review/code.diff");
    let expected_line = source
        .lines()
        .position(|line| line == "  path: C:/review/code.diff")
        .expect("changed path")
        + 1;
    let validation = validate_review_bundle_yaml(&source);
    let diagnostic = validation
        .report
        .diagnostics()
        .iter()
        .find(|item| item.code == "JACQUES-REVIEW-BUNDLE-007")
        .expect("unsafe path diagnostic");
    assert_eq!(diagnostic.pointer.as_deref(), Some("/codeDiff/path"));
    assert_eq!(
        diagnostic.location.as_ref().map(|location| location.line),
        Some(expected_line)
    );

    let nested_source = VALID.replace(
        "review/strategy-results/wide.diff.png",
        "C:/review/wide.diff.png",
    );
    let nested_expected_line = nested_source
        .lines()
        .position(|line| line == "    path: C:/review/wide.diff.png")
        .expect("changed nested path")
        + 1;
    let nested_validation = validate_review_bundle_yaml(&nested_source);
    let nested_diagnostic = nested_validation
        .report
        .diagnostics()
        .iter()
        .find(|item| item.pointer.as_deref() == Some("/visualDiffs/0/path"))
        .expect("unsafe nested path diagnostic");
    assert_eq!(
        nested_diagnostic
            .location
            .as_ref()
            .map(|location| location.line),
        Some(nested_expected_line)
    );
}
