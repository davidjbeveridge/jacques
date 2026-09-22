//! Pure validation for the separate content-addressed review evidence contract.

use jacques_types::{
    Diagnostic, ReviewBundle, ReviewEvidenceDescriptor, Severity, ValidationReport,
};
use serde_json::Value;
use std::collections::BTreeSet;

const SCHEMA: &str = include_str!("../../../schemas/jacques-review-evidence.schema.json");

/// Failure while deriving a canonical review-evidence JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReviewEvidenceProjectionError {
    /// The authored YAML did not satisfy the existing review-evidence contract.
    Validation(Box<ReviewEvidenceValidation>),
    /// The closed typed descriptor could not be serialized as JSON.
    Serialization(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewEvidenceValidation {
    pub descriptor: Option<ReviewEvidenceDescriptor>,
    pub report: ValidationReport,
}
impl ReviewEvidenceValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.descriptor.is_some() && self.report.is_valid()
    }
}

/// Projects valid authored review-evidence YAML to canonical JSON.
///
/// # Errors
///
/// Returns the existing validation result for invalid authored YAML or a
/// serialization error for an unrepresentable typed descriptor.
pub fn project_review_evidence_yaml(source: &str) -> Result<String, ReviewEvidenceProjectionError> {
    let validation = validate_review_evidence_yaml(source);
    if !validation.is_valid() {
        return Err(ReviewEvidenceProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(descriptor) = validation.descriptor.as_ref() else {
        return Err(ReviewEvidenceProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_review_evidence_json(descriptor)
        .map_err(|error| ReviewEvidenceProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed review-evidence descriptor as canonical JSON.
///
/// # Errors
///
/// Returns the serialization error if the descriptor cannot be represented as
/// JSON.
pub fn serialize_review_evidence_json(
    descriptor: &ReviewEvidenceDescriptor,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(descriptor)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of valid review evidence.
///
/// # Errors
///
/// Returns a parse, validation, or canonicality error.
pub fn parse_canonical_review_evidence_json(
    source: &str,
) -> Result<ReviewEvidenceDescriptor, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("review evidence JSON could not be parsed: {error}"))?;
    let validation = validate_review_evidence_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("review evidence JSON is invalid: {messages}"));
    }
    let Some(descriptor) = validation.descriptor else {
        return Err(
            "review evidence JSON validation did not produce a typed descriptor".to_owned(),
        );
    };
    let canonical = serialize_review_evidence_json(&descriptor)
        .map_err(|error| format!("review evidence JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err("review evidence JSON is valid but is not the canonical projection".to_owned());
    }
    Ok(descriptor)
}

/// # Panics
///
/// Panics only if the checked-in evidence schema is invalid.
#[must_use]
pub fn validate_review_evidence_yaml(source: &str) -> ReviewEvidenceValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(v) => v,
        Err(e) => {
            return result(
                None,
                vec![diag(
                    "JACQUES-REVIEW-EVIDENCE-001",
                    format!("Review evidence YAML could not be parsed: {e}"),
                )],
            );
        }
    };
    let mut diagnostics = Vec::new();
    let descriptor = match serde_json::from_value::<ReviewEvidenceDescriptor>(raw.clone()) {
        Ok(v) => {
            semantics(&v, &mut diagnostics);
            Some(v)
        }
        Err(e) => {
            diagnostics.push(diag(
                "JACQUES-REVIEW-EVIDENCE-002",
                format!("Review evidence fields do not match v1: {e}"),
            ));
            None
        }
    };
    let schema: Value = serde_json::from_str(SCHEMA).expect("checked-in schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in schema must compile");
    let mut errors = validator
        .iter_errors(&raw)
        .map(|e| e.to_string())
        .collect::<Vec<_>>();
    errors.sort_unstable();
    diagnostics.extend(errors.into_iter().map(|e| {
        diag(
            "JACQUES-REVIEW-EVIDENCE-003",
            format!("Review evidence violates its v1 JSON Schema: {e}"),
        )
    }));
    result(descriptor, diagnostics)
}

#[must_use]
pub fn review_bundle_materials(bundle: &ReviewBundle) -> Vec<(String, String)> {
    let mut values = vec![
        (&bundle.change_packet.id, &bundle.change_packet.path),
        (
            &bundle.implementation_plan.id,
            &bundle.implementation_plan.path,
        ),
        (&bundle.code_diff.id, &bundle.code_diff.path),
        (&bundle.presentation_diff.id, &bundle.presentation_diff.path),
        (
            &bundle.component_contract_diff.id,
            &bundle.component_contract_diff.path,
        ),
        (
            &bundle.accessibility_report.id,
            &bundle.accessibility_report.path,
        ),
        (&bundle.overflow_report.id, &bundle.overflow_report.path),
        (
            &bundle.content_quality_report.id,
            &bundle.content_quality_report.path,
        ),
        (&bundle.responsive_report.id, &bundle.responsive_report.path),
        (
            &bundle.consumer_impact_report.id,
            &bundle.consumer_impact_report.path,
        ),
    ]
    .into_iter()
    .map(|(id, path)| (id.clone(), path.clone()))
    .collect::<Vec<_>>();
    if let Some(manifest) = bundle.workspace_manifest.as_ref() {
        values.push((manifest.id.clone(), manifest.path.clone()));
    }
    values.extend(
        bundle
            .external_skill_findings
            .iter()
            .map(|v| (v.id.clone(), v.path.clone())),
    );
    values.extend(
        bundle
            .before_screenshots
            .iter()
            .map(|v| (v.id.clone(), v.path.clone())),
    );
    values.extend(
        bundle
            .after_screenshots
            .iter()
            .map(|v| (v.id.clone(), v.path.clone())),
    );
    values.extend(
        bundle
            .visual_diffs
            .iter()
            .map(|v| (v.id.clone(), v.path.clone())),
    );
    values.sort_unstable();
    values
}
fn semantics(value: &ReviewEvidenceDescriptor, out: &mut Vec<Diagnostic>) {
    if value.schema_version != "1.0" || value.kind != "jacques-review-evidence" {
        out.push(diag(
            "JACQUES-REVIEW-EVIDENCE-004",
            "Evidence must use the v1 schema and kind.".to_owned(),
        ));
    }
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for item in &value.materials {
        if !safe_path(&item.path) {
            out.push(diag(
                "JACQUES-REVIEW-EVIDENCE-005",
                format!("Material '{}' has an unsafe path.", item.id),
            ));
        }
        if !ids.insert(&item.id) || !paths.insert(&item.path) {
            out.push(diag(
                "JACQUES-REVIEW-EVIDENCE-006",
                "Material ids and paths must be unique.".to_owned(),
            ));
        }
    }
    if ids.contains(&value.bundle.id) || paths.contains(&value.bundle.path) {
        out.push(diag(
            "JACQUES-REVIEW-EVIDENCE-007",
            "Bundle id and path must not alias a material.".to_owned(),
        ));
    }
    if !safe_path(&value.bundle.path) {
        out.push(diag(
            "JACQUES-REVIEW-EVIDENCE-005",
            "Bundle has an unsafe path.".to_owned(),
        ));
    }
}
fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains('\\')
        && path.as_bytes().get(1).is_none_or(|b| *b != b':')
        && path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}
fn diag(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}
fn result(
    descriptor: Option<ReviewEvidenceDescriptor>,
    diagnostics: Vec<Diagnostic>,
) -> ReviewEvidenceValidation {
    ReviewEvidenceValidation {
        descriptor,
        report: ValidationReport::new(diagnostics),
    }
}
