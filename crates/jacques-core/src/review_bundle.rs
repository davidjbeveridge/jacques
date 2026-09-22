//! Pure parsing and semantic validation for authored review-bundle references.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    Diagnostic, ReviewArtifactReference, ReviewBundle, Severity, SourceLocation, ValidationReport,
};
use serde_json::{Map, Value};

const SCHEMA: &str = include_str!("../../../schemas/jacques-review-bundle.schema.json");

/// Result of parsing and validating a review bundle without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewBundleValidation {
    /// Typed bundle when the authored declaration decoded.
    pub bundle: Option<ReviewBundle>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

/// Failure while deriving a canonical review-bundle JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReviewBundleProjectionError {
    /// The authored YAML did not satisfy the existing review-bundle contract.
    Validation(Box<ReviewBundleValidation>),
    /// The closed typed contract could not be serialized as JSON.
    Serialization(String),
}

/// Projects a valid authored review-bundle YAML record to canonical JSON.
///
/// The authored YAML remains authoritative. This pure projection preserves list
/// order, uses the typed contract's deterministic extension-map order, and
/// always ends in exactly one trailing newline.
///
/// # Errors
///
/// Returns the existing review-bundle validation result when the authored YAML
/// is invalid. It does not read, write, or attest to review material.
pub fn project_review_bundle_yaml(source: &str) -> Result<String, ReviewBundleProjectionError> {
    let validation = validate_review_bundle_yaml(source);
    if !validation.is_valid() {
        return Err(ReviewBundleProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(bundle) = validation.bundle.as_ref() else {
        return Err(ReviewBundleProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_review_bundle_json(bundle)
        .map_err(|error| ReviewBundleProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed review bundle as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed contract cannot be
/// represented as JSON.
pub fn serialize_review_bundle_json(bundle: &ReviewBundle) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(bundle)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid review bundle.
///
/// This rejects non-JSON input, invalid typed/schema/semantic contracts, and
/// JSON whose bytes differ from the canonical pretty projection. It deliberately
/// reuses the authored-contract validation path rather than creating a second
/// validation vocabulary for the derived form.
///
/// # Errors
///
/// Returns a concise parse, validation, or canonicality error.
pub fn parse_canonical_review_bundle_json(source: &str) -> Result<ReviewBundle, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("Review bundle JSON could not be parsed: {error}"))?;
    let validation = validate_review_bundle_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("Review bundle JSON is invalid: {messages}"));
    }
    let Some(bundle) = validation.bundle else {
        return Err("Review bundle JSON validation did not produce a typed contract".to_owned());
    };
    let canonical = serialize_review_bundle_json(&bundle)
        .map_err(|error| format!("Review bundle JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err("Review bundle JSON is valid but is not the canonical projection".to_owned());
    }
    Ok(bundle)
}

impl ReviewBundleValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.bundle.is_some() && self.report.is_valid()
    }
}

/// Parses and validates authored review references. It does not open referenced files.
#[must_use]
pub fn validate_review_bundle_yaml(source: &str) -> ReviewBundleValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(
                "JACQUES-REVIEW-BUNDLE-001",
                format!("Review bundle YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-REVIEW-BUNDLE-002",
            "The review bundle root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };
    let mut diagnostics = Vec::new();
    root_keys(root, &mut diagnostics);
    let bundle = match serde_json::from_value::<ReviewBundle>(raw.clone()) {
        Ok(bundle) => {
            semantics(&bundle, &mut diagnostics);
            Some(bundle)
        }
        Err(error) => {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-002",
                format!("Review bundle fields do not match v1: {error}"),
                "/",
            ));
            None
        }
    };
    for (pointer, message) in schema_violations(&raw) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-003",
            format!("Review bundle violates its v1 JSON Schema: {message}"),
            &pointer,
        ));
    }
    attach_locations(&mut diagnostics, source);
    ReviewBundleValidation {
        bundle,
        report: ValidationReport::new(diagnostics),
    }
}

const REQUIRED: &[&str] = &[
    "schemaVersion",
    "kind",
    "id",
    "version",
    "title",
    "changePacket",
    "implementationPlan",
    "codeDiff",
    "presentationDiff",
    "componentContractDiff",
    "beforeScreenshots",
    "afterScreenshots",
    "visualDiffs",
    "accessibilityReport",
    "overflowReport",
    "contentQualityReport",
    "responsiveReport",
    "consumerImpactReport",
    "externalSkillFindings",
    "finalVerdict",
];
const ROOT: &[&str] = &[
    "schemaVersion",
    "kind",
    "id",
    "version",
    "title",
    "workspaceManifest",
    "policyDeviations",
    "changePacket",
    "implementationPlan",
    "codeDiff",
    "presentationDiff",
    "componentContractDiff",
    "beforeScreenshots",
    "afterScreenshots",
    "visualDiffs",
    "accessibilityReport",
    "overflowReport",
    "contentQualityReport",
    "responsiveReport",
    "consumerImpactReport",
    "externalSkillFindings",
    "finalVerdict",
    "x-jacques",
    "x-vendor",
];

fn root_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    for key in REQUIRED {
        if !root.contains_key(*key) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-004",
                format!("Review bundle requires a '{key}' field."),
                &format!("/{key}"),
            ));
        }
    }
    if root.get("schemaVersion").and_then(Value::as_str) == Some("1.1") {
        for key in ["workspaceManifest", "policyDeviations"] {
            if !root.contains_key(key) {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-004",
                    format!("Review bundle schemaVersion '1.1' requires a '{key}' field."),
                    &format!("/{key}"),
                ));
            }
        }
    }
    for key in root.keys() {
        if !ROOT.contains(&key.as_str()) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-005",
                format!("Unknown ordinary review-bundle key '{key}'."),
                &format!("/{key}"),
            ));
        }
    }
}

fn semantics(bundle: &ReviewBundle, diagnostics: &mut Vec<Diagnostic>) {
    validate_policy_binding(bundle, diagnostics);
    let mut state = ReferenceState::default();
    validate_artifacts(bundle, &mut state, diagnostics);
    validate_screenshots(bundle, &mut state, diagnostics);
    validate_visual_diffs(bundle, &mut state, diagnostics);
}

const WORKSPACE_MANIFEST_DESCRIPTION: &str =
    "Authored workspace manifest containing declared policy deviations.";
const STRICT_SIMPLE_RULE_IDS: &[&str] = &[
    "strict-simple.tailwind",
    "strict-simple.shadcn-ui",
    "strict-simple.panda-css",
    "strict-simple.park-ui",
    "strict-simple.mantine",
    "strict-simple.material-ui-public-architecture",
    "strict-simple.chakra-ui",
    "strict-simple.ant-design",
    "strict-simple.prime-react",
    "strict-simple.fluent-ui-public-architecture",
    "strict-simple.runtime-css-in-js",
    "strict-simple.sx-props",
    "strict-simple.utility-class-strings",
    "strict-simple.generic-style-prop-systems",
    "strict-simple.generic-box-components",
    "strict-simple.generalized-theme-engines",
    "strict-simple.direct-private-library-imports",
    "strict-simple.arbitrary-polymorphic-component-props",
];

fn validate_policy_binding(bundle: &ReviewBundle, diagnostics: &mut Vec<Diagnostic>) {
    match bundle.schema_version.as_str() {
        "1.0" => {
            if bundle.workspace_manifest.is_some() || bundle.policy_deviations.is_some() {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-011",
                    "Review bundle schemaVersion '1.0' cannot declare policy deviations."
                        .to_owned(),
                    "/",
                ));
            }
        }
        "1.1" => {
            let Some(manifest) = bundle.workspace_manifest.as_ref() else {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-011",
                    "Review bundle schemaVersion '1.1' requires workspaceManifest.".to_owned(),
                    "/workspaceManifest",
                ));
                return;
            };
            if manifest.id != "workspace-manifest"
                || manifest.path != "jacques.yaml"
                || manifest.description != WORKSPACE_MANIFEST_DESCRIPTION
            {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-011",
                    "workspaceManifest must be the fixed jacques.yaml policy-deviation reference."
                        .to_owned(),
                    "/workspaceManifest",
                ));
            }
            let Some(deviations) = bundle.policy_deviations.as_ref() else {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-011",
                    "Review bundle schemaVersion '1.1' requires policyDeviations.".to_owned(),
                    "/policyDeviations",
                ));
                return;
            };
            if deviations.schema_version != "jacques-policy-deviations/v1"
                || deviations.policy_id != "strict-simple"
                || deviations.items.is_empty()
            {
                diagnostics.push(diag(
                    "JACQUES-REVIEW-BUNDLE-011",
                    "policyDeviations must be a nonempty strict-simple v1 declaration.".to_owned(),
                    "/policyDeviations",
                ));
            }
            let mut ids = BTreeSet::new();
            for (index, item) in deviations.items.iter().enumerate() {
                let pointer = format!("/policyDeviations/items/{index}");
                let mut surfaces = BTreeSet::new();
                if !valid_id(&item.id)
                    || !ids.insert(&item.id)
                    || !STRICT_SIMPLE_RULE_IDS.contains(&item.rule_id.as_str())
                    || item.surface_ids.is_empty()
                    || item
                        .surface_ids
                        .iter()
                        .any(|surface| !valid_id(surface) || !surfaces.insert(surface))
                    || item.reason.trim().is_empty()
                    || item.reason != item.reason.trim()
                    || item.reason.chars().count() > 1000
                {
                    diagnostics.push(diag("JACQUES-REVIEW-BUNDLE-011", "policyDeviations items must be unique, canonical strict-simple deviations with scoped surfaces and a trimmed reason.".to_owned(), &pointer));
                }
            }
        }
        _ => diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-011",
            "Review bundle schemaVersion must be '1.0' or '1.1'.".to_owned(),
            "/schemaVersion",
        )),
    }
}

fn valid_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

#[derive(Default)]
struct ReferenceState {
    ids: BTreeSet<String>,
    paths: BTreeSet<String>,
    before: BTreeSet<String>,
    after: BTreeSet<String>,
    screenshot_comparisons: BTreeMap<String, String>,
    before_comparisons: BTreeMap<String, usize>,
    after_comparisons: BTreeMap<String, usize>,
}

fn validate_artifacts(
    bundle: &ReviewBundle,
    state: &mut ReferenceState,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let artifacts = [
        ("workspaceManifest", bundle.workspace_manifest.as_ref()),
        ("changePacket", Some(&bundle.change_packet)),
        ("implementationPlan", Some(&bundle.implementation_plan)),
        ("codeDiff", Some(&bundle.code_diff)),
        ("presentationDiff", Some(&bundle.presentation_diff)),
        (
            "componentContractDiff",
            Some(&bundle.component_contract_diff),
        ),
        ("accessibilityReport", Some(&bundle.accessibility_report)),
        ("overflowReport", Some(&bundle.overflow_report)),
        ("contentQualityReport", Some(&bundle.content_quality_report)),
        ("responsiveReport", Some(&bundle.responsive_report)),
        ("consumerImpactReport", Some(&bundle.consumer_impact_report)),
    ];
    for (field, item) in artifacts {
        if let Some(item) = item {
            reference(item, &format!("/{field}"), state, diagnostics);
        }
    }
    for (index, item) in bundle.external_skill_findings.iter().enumerate() {
        reference(
            item,
            &format!("/externalSkillFindings/{index}"),
            state,
            diagnostics,
        );
    }
}

fn validate_screenshots(
    bundle: &ReviewBundle,
    state: &mut ReferenceState,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (index, item) in bundle.before_screenshots.iter().enumerate() {
        screenshot(
            &item.id,
            &item.comparison_id,
            &item.path,
            &format!("/beforeScreenshots/{index}"),
            state,
            true,
            diagnostics,
        );
    }
    for (index, item) in bundle.after_screenshots.iter().enumerate() {
        screenshot(
            &item.id,
            &item.comparison_id,
            &item.path,
            &format!("/afterScreenshots/{index}"),
            state,
            false,
            diagnostics,
        );
    }
    let comparisons = state
        .before_comparisons
        .keys()
        .chain(state.after_comparisons.keys())
        .collect::<BTreeSet<_>>();
    for comparison in comparisons {
        if state.before_comparisons.get(comparison) != Some(&1)
            || state.after_comparisons.get(comparison) != Some(&1)
        {
            diagnostics.push(diag("JACQUES-REVIEW-BUNDLE-008", format!("Screenshot comparison '{comparison}' must have both a before and after reference."), "/"));
        }
    }
}

fn validate_visual_diffs(
    bundle: &ReviewBundle,
    state: &mut ReferenceState,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut diff_pairs = BTreeSet::new();
    let mut diff_comparisons = BTreeSet::new();
    for (index, item) in bundle.visual_diffs.iter().enumerate() {
        let pointer = format!("/visualDiffs/{index}");
        if !state.ids.insert(item.id.clone()) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-006",
                format!("Review reference id '{}' is duplicated.", item.id),
                &format!("{pointer}/id"),
            ));
        }
        if !safe_path(&item.path) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-007",
                "Review artifact paths must be safe repository-relative references.".to_owned(),
                &format!("{pointer}/path"),
            ));
        }
        if !state.paths.insert(item.path.clone()) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-006",
                format!("Review artifact path '{}' is duplicated.", item.path),
                &format!("{pointer}/path"),
            ));
        }
        if !state.before.contains(&item.before_screenshot_id)
            || !state.after.contains(&item.after_screenshot_id)
        {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-009",
                "A visual diff must reference declared before and after screenshots.".to_owned(),
                &pointer,
            ));
            continue;
        }
        let before_comparison = state
            .screenshot_comparisons
            .get(&item.before_screenshot_id)
            .expect("declared before screenshot has a comparison id");
        let after_comparison = state
            .screenshot_comparisons
            .get(&item.after_screenshot_id)
            .expect("declared after screenshot has a comparison id");
        if before_comparison != after_comparison {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-010",
                "A visual diff must pair screenshots with the same comparison id.".to_owned(),
                &pointer,
            ));
            continue;
        }
        if !diff_pairs.insert((
            item.before_screenshot_id.clone(),
            item.after_screenshot_id.clone(),
        )) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-010",
                "A screenshot pair may have only one declared visual diff.".to_owned(),
                &pointer,
            ));
        }
        diff_comparisons.insert(before_comparison.clone());
    }
    for comparison in state
        .before_comparisons
        .keys()
        .chain(state.after_comparisons.keys())
        .collect::<BTreeSet<_>>()
    {
        if !diff_comparisons.contains(comparison) {
            diagnostics.push(diag(
                "JACQUES-REVIEW-BUNDLE-010",
                format!("Screenshot comparison '{comparison}' requires one declared visual diff."),
                "/visualDiffs",
            ));
        }
    }
}

fn reference(
    item: &ReviewArtifactReference,
    pointer: &str,
    state: &mut ReferenceState,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !state.ids.insert(item.id.clone()) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-006",
            format!("Review reference id '{}' is duplicated.", item.id),
            &format!("{pointer}/id"),
        ));
    }
    if !safe_path(&item.path) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-007",
            "Review artifact paths must be safe repository-relative references.".to_owned(),
            &format!("{pointer}/path"),
        ));
    }
    if !state.paths.insert(item.path.clone()) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-006",
            format!("Review artifact path '{}' is duplicated.", item.path),
            &format!("{pointer}/path"),
        ));
    }
}

fn screenshot(
    id: &str,
    comparison: &str,
    path: &str,
    pointer: &str,
    state: &mut ReferenceState,
    before: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !state.ids.insert(id.to_owned()) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-006",
            format!("Review reference id '{id}' is duplicated."),
            &format!("{pointer}/id"),
        ));
    }
    if !safe_path(path) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-007",
            "Review artifact paths must be safe repository-relative references.".to_owned(),
            &format!("{pointer}/path"),
        ));
    }
    if !state.paths.insert(path.to_owned()) {
        diagnostics.push(diag(
            "JACQUES-REVIEW-BUNDLE-006",
            format!("Review artifact path '{path}' is duplicated."),
            &format!("{pointer}/path"),
        ));
    }
    if before {
        state.before.insert(id.to_owned());
    } else {
        state.after.insert(id.to_owned());
    }
    state
        .screenshot_comparisons
        .insert(id.to_owned(), comparison.to_owned());
    let counts = if before {
        &mut state.before_comparisons
    } else {
        &mut state.after_comparisons
    };
    *counts.entry(comparison.to_owned()).or_default() += 1;
}

fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains('\\')
        && path.as_bytes().get(1).is_none_or(|byte| *byte != b':')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}
fn schema_violations(raw: &Value) -> Vec<(String, String)> {
    let schema: Value =
        serde_json::from_str(SCHEMA).expect("checked-in review-bundle schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in review-bundle schema must compile");
    let mut values = validator
        .iter_errors(raw)
        .map(|error| {
            let p = error.instance_path().to_string();
            (
                if p.is_empty() { "/".to_owned() } else { p },
                error.to_string(),
            )
        })
        .collect::<Vec<_>>();
    values.sort_unstable();
    values
}
fn invalid(code: &str, message: String, pointer: &str, source: &str) -> ReviewBundleValidation {
    let mut item = diag(code, message, pointer);
    item.location = location_for(source, pointer);
    ReviewBundleValidation {
        bundle: None,
        report: ValidationReport::new(vec![item]),
    }
}
fn diag(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(pointer, "Review bundles are authored references only; v1 must fail closed on unsafe or ambiguous references.", "Correct this authored reference and validate the review bundle again.")
}
fn attach_locations(diagnostics: &mut [Diagnostic], source: &str) {
    for item in diagnostics {
        if let Some(pointer) = item.pointer.as_deref() {
            item.location = location_for(source, pointer);
        }
    }
}
fn location_for(source: &str, pointer: &str) -> Option<SourceLocation> {
    let segments = pointer
        .split('/')
        .skip(1)
        .map(|segment| segment.replace("~1", "/").replace("~0", "~"))
        .collect::<Vec<_>>();
    if segments.is_empty() {
        return source
            .lines()
            .position(|line| !line.trim().is_empty())
            .map(|index| SourceLocation::new(index + 1, 1));
    }
    let lines = source.lines().collect::<Vec<_>>();
    let mut range = 0..lines.len();
    let mut parent_indent = 0;
    let mut location = None;
    for (position, segment) in segments.iter().enumerate() {
        if let Ok(item_index) = segment.parse::<usize>() {
            let expected_indent = parent_indent + 2;
            let mut matches = range
                .clone()
                .filter(|index| is_list_item(lines[*index], expected_indent));
            let line_index = matches.nth(item_index)?;
            location = Some(location_at(lines[line_index], line_index));
            range = child_range(&lines, line_index, expected_indent);
            parent_indent = expected_indent;
            continue;
        }
        let expected_indent = if position == 0 { 0 } else { parent_indent + 2 };
        let line_index = range
            .clone()
            .find(|index| is_key(lines[*index], expected_indent, segment))?;
        location = Some(location_at(lines[line_index], line_index));
        range = child_range(&lines, line_index, expected_indent);
        parent_indent = expected_indent;
    }
    location
}

fn is_key(line: &str, indent: usize, key: &str) -> bool {
    indentation(line) == indent && line[indent..].starts_with(&format!("{key}:"))
}

fn is_list_item(line: &str, indent: usize) -> bool {
    indentation(line) == indent && line[indent..].starts_with("- ")
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn child_range(lines: &[&str], line_index: usize, indent: usize) -> std::ops::Range<usize> {
    let end = ((line_index + 1)..lines.len())
        .find(|index| !lines[*index].trim().is_empty() && indentation(lines[*index]) <= indent)
        .unwrap_or(lines.len());
    (line_index + 1)..end
}

fn location_at(line: &str, index: usize) -> SourceLocation {
    SourceLocation::new(index + 1, indentation(line) + 1)
}
