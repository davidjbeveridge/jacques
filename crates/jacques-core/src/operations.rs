//! Pure planning and validation for the initial explicitly scoped mutation.

use jacques_types::{
    Artifact, ChangePlan, ChangePlanMaterial, ChangePlanTarget, ChangeSet, Diagnostic, Evidence,
    FileOperation, FileOperationKind, FileState, JacquesManifest, OperationEnvelope, OperationName,
    OperationOutcome, PolicyProfile, Severity, SourceLocation, ValidationReport,
};
use sha2::{Digest, Sha256};

/// Builds the canonical review-bound plan after the narrowly scoped replacement is valid.
///
/// # Errors
///
/// Returns the deterministic replacement validation report when the input cannot form a plan.
pub fn plan_review_bound_change(
    packet: ChangePlanMaterial,
    manifest: ChangePlanMaterial,
    presentation_registry: Option<ChangePlanMaterial>,
    current: &DesignDocumentSnapshot,
    request: &DesignReplaceRequest,
    manifest_value: &JacquesManifest,
) -> Result<ChangePlan, ValidationReport> {
    let envelope =
        plan_replace_design_document(manifest_value, &manifest.sha256, Some(current), request);
    let Some(changeset) = envelope.changeset else {
        return Err(ValidationReport::new(envelope.diagnostics));
    };
    let target = ChangePlanTarget {
        path: request.path.clone(),
        before_digest: content_digest(current.contents.as_bytes()),
        after_digest: content_digest(request.contents.as_bytes()),
    };
    let mut plan = ChangePlan {
        schema_version: "1.0".to_owned(),
        kind: "jacques-change-plan".to_owned(),
        id: String::new(),
        change_packet: packet,
        manifest,
        presentation_registry,
        target,
        changeset,
    };
    plan.id = review_bound_plan_id(&plan);
    Ok(plan)
}

/// Validates the complete, non-envelope review-bound plan shape before it can be applied.
#[must_use]
pub fn validate_review_bound_change_plan(plan: &ChangePlan) -> ValidationReport {
    let mut diagnostics = validate_design_replace_changeset(&plan.changeset)
        .diagnostics()
        .to_vec();
    if plan.schema_version != "1.0"
        || plan.kind != "jacques-change-plan"
        || plan.id != review_bound_plan_id(plan)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-CHANGE-PLAN-001",
            "Invalid review-bound change plan identity.",
            &plan.target.path,
            "Plans must be canonical and content-addressed.",
            "Create a new reviewed plan.",
        ));
    }
    if plan.changeset.manifest_digest != plan.manifest.sha256
        || plan.changeset.operations.first().map(|v| &v.path) != Some(&plan.target.path)
        || plan.changeset.operations.first().map(|v| &v.after_digest)
            != Some(&plan.target.after_digest)
        || plan
            .changeset
            .operations
            .first()
            .and_then(|v| match &v.before {
                FileState::Digest { sha256 } => Some(sha256),
                FileState::Absent => None,
            })
            != Some(&plan.target.before_digest)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-CHANGE-PLAN-001",
            "Plan bindings do not match its exact changeset.",
            &plan.target.path,
            "The reviewed plan must bind every mutable byte.",
            "Create a new reviewed plan.",
        ));
    }
    let materials = std::iter::once(&plan.change_packet)
        .chain(std::iter::once(&plan.manifest))
        .chain(plan.presentation_registry.iter());
    if !is_normalized_relative_path(&plan.target.path)
        || plan.manifest.path != "jacques.yaml"
        || materials
            .clone()
            .any(|m| !is_normalized_relative_path(&m.path) || !is_sha256_digest(&m.sha256))
        || !is_sha256_digest(&plan.target.before_digest)
        || !is_sha256_digest(&plan.target.after_digest)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-CHANGE-PLAN-001",
            "Plan contains unsafe paths or malformed digests.",
            &plan.target.path,
            "Review-bound plans may name only normalized in-workspace inputs.",
            "Create a new reviewed plan.",
        ));
    }
    ValidationReport::new(diagnostics)
}

/// # Panics
///
/// Panics only if these wholly serializable plan types cannot serialize.
#[must_use]
pub fn review_bound_plan_id(plan: &ChangePlan) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"jacques-change-plan-v1");
    let canonical = serde_json::to_vec(&(
        &plan.schema_version,
        &plan.kind,
        &plan.change_packet,
        &plan.manifest,
        &plan.presentation_registry,
        &plan.target,
        &plan.changeset,
    ))
    .expect("plan serializes");
    hasher.update(canonical);
    format!("sha256:{:x}", hasher.finalize())
}

use super::{ValidationProfile, validate_design_markdown};

/// A loaded declared design document presented to the pure planner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignDocumentSnapshot {
    /// Repository-relative declared path.
    pub path: String,
    /// Exact current UTF-8 source.
    pub contents: String,
}

/// An explicit request to replace one declared DESIGN.md document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignReplaceRequest {
    /// Repository-relative target path.
    pub path: String,
    /// Exact desired UTF-8 source.
    pub contents: String,
}

/// Returns a stable SHA-256 content digest.
#[must_use]
pub fn content_digest(contents: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(contents);
    format!("sha256:{:x}", hasher.finalize())
}

/// Returns the canonical identity of a normalized changeset.
#[must_use]
pub fn change_set_id(change_set: &ChangeSet) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"jacques-changeset-v1");
    update_string(&mut hasher, &change_set.manifest_digest);
    update_string_sequence(&mut hasher, &change_set.scope);
    hasher.update((change_set.operations.len() as u64).to_be_bytes());
    for operation in &change_set.operations {
        update_string(&mut hasher, &operation.path);
        hasher.update(match operation.kind {
            FileOperationKind::ReplaceUtf8 => [1],
        });
        match &operation.before {
            FileState::Absent => hasher.update([0]),
            FileState::Digest { sha256 } => {
                hasher.update([1]);
                update_string(&mut hasher, sha256);
            }
        }
        update_string(&mut hasher, &operation.after_digest);
        update_string(&mut hasher, &operation.contents);
    }
    format!("sha256:{:x}", hasher.finalize())
}

/// Plans a replacement of exactly one manifest-declared design entry point.
///
/// This is deliberately not a generic write planner. It is the first safe
/// vertical slice for a reviewable DESIGN.md mutation; future operation kinds
/// must receive their own typed contract and conformance tests.
#[must_use]
pub fn plan_replace_design_document(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    current: Option<&DesignDocumentSnapshot>,
    request: &DesignReplaceRequest,
) -> OperationEnvelope {
    let current = match validate_plan_input(manifest, manifest_digest, current, request) {
        Ok(current) => current,
        Err(envelope) => return *envelope,
    };

    let profile = match manifest.policy.profile {
        PolicyProfile::Portable => ValidationProfile::Portable,
        PolicyProfile::Jacques => ValidationProfile::Jacques,
    };
    let validation = validate_design_markdown(&request.contents, profile);
    if !validation.is_valid() {
        let mut diagnostics = validation.diagnostics().to_vec();
        for diagnostic in &mut diagnostics {
            attach_path(diagnostic, &request.path);
        }
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-002",
            "Proposed DESIGN.md content fails the applicable validation profile.",
            &request.path,
            "A preview may be reviewed, but an invalid design constitution must not become an applyable mutation.",
            "Resolve the design diagnostics and create a new plan.",
        ));
        return invalid_plan(diagnostics);
    }

    let operation = FileOperation {
        path: request.path.clone(),
        kind: FileOperationKind::ReplaceUtf8,
        before: FileState::Digest {
            sha256: content_digest(current.contents.as_bytes()),
        },
        after_digest: content_digest(request.contents.as_bytes()),
        contents: request.contents.clone(),
    };
    let mut changeset = ChangeSet {
        id: String::new(),
        manifest_digest: manifest_digest.to_owned(),
        scope: vec![request.path.clone()],
        operations: vec![operation],
    };
    changeset.normalize();
    changeset.id = change_set_id(&changeset);

    OperationEnvelope::new(
        OperationName::Plan,
        OperationOutcome::Planned,
        Vec::new(),
        Some(changeset),
        vec![Artifact {
            id: format!("design-document:{}", request.path),
            kind: "design-document".to_owned(),
            path: Some(request.path.clone()),
            digest: Some(content_digest(request.contents.as_bytes())),
        }],
        vec![Evidence {
            id: "design-document-validation".to_owned(),
            kind: "deterministic-validation".to_owned(),
            subject: request.path.clone(),
            status: "passed".to_owned(),
        }],
    )
}

fn validate_plan_input<'a>(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    current: Option<&'a DesignDocumentSnapshot>,
    request: &DesignReplaceRequest,
) -> Result<&'a DesignDocumentSnapshot, Box<OperationEnvelope>> {
    if !is_sha256_digest(manifest_digest) {
        return Err(Box::new(invalid_plan(vec![plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement plan requires a valid SHA-256 manifest digest.",
            &request.path,
            "A plan must bind its reviewed scope and content to the manifest snapshot that authorized it.",
            "Reload and validate jacques.yaml before creating a new plan.",
        )])));
    }
    if !is_normalized_relative_path(&request.path) {
        return Err(Box::new(invalid_plan(vec![plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement target must be a normalized repository-relative path.",
            &request.path,
            "JACQUES plans use portable, explicit paths so all hosts resolve the same target.",
            "Use a nonempty relative path without backslashes, '.', '..', or an absolute root.",
        )])));
    }
    if !manifest
        .design
        .entry_points
        .iter()
        .any(|path| path == &request.path)
    {
        return Err(Box::new(invalid_plan(vec![plan_diagnostic(
            "JACQUES-PLAN-001",
            format!(
                "Design replacement target '{}' is not a declared design.entryPoints path.",
                request.path
            ),
            &request.path,
            "A plan may mutate only an explicit workspace design entry point.",
            "Choose a path declared in jacques.yaml or update the manifest through its own reviewed operation.",
        )])));
    }
    let Some(current) = current else {
        return Err(Box::new(invalid_plan(vec![plan_diagnostic(
            "JACQUES-PLAN-003",
            format!(
                "No current source snapshot is available for declared design entry point '{}'.",
                request.path
            ),
            &request.path,
            "A plan needs an exact current digest to fail safely if the document drifts before apply.",
            "Read the declared design document again and create a fresh plan.",
        )])));
    };
    if current.path != request.path {
        return Err(Box::new(invalid_plan(vec![plan_diagnostic(
            "JACQUES-PLAN-003",
            "The current document snapshot does not match the requested design replacement target.",
            &request.path,
            "The planner must bind proposed content to the exact declared document it inspected.",
            "Reload the requested declared design document and create a fresh plan.",
        )])));
    }
    Ok(current)
}

/// Validates the exact first-slice replacement-plan shape before a runtime applies it.
#[must_use]
pub fn validate_design_replace_changeset(change_set: &ChangeSet) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let Some(operation) = change_set.operations.first() else {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement changeset must contain exactly one operation.",
            "jacques.yaml",
            "The initial apply contract is intentionally restricted to one reviewed document replacement.",
            "Create a fresh plan with one declared DESIGN.md replacement.",
        ));
        return ValidationReport::new(diagnostics);
    };
    if !is_sha256_digest(&change_set.manifest_digest) {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement changeset requires a valid manifestDigest.",
            &operation.path,
            "Apply must reject plans that are not bound to a reviewed manifest snapshot.",
            "Create a fresh plan from the current workspace manifest.",
        ));
    }
    if change_set.operations.len() != 1 {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement changeset must contain exactly one operation.",
            &operation.path,
            "The initial apply contract is intentionally restricted to one reviewed document replacement.",
            "Create separate plans for each declared DESIGN.md replacement.",
        ));
    }
    if !is_normalized_relative_path(&operation.path) {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A changeset operation path must be normalized and repository-relative.",
            &operation.path,
            "Plans cannot be allowed to escape their declared workspace through path syntax.",
            "Use a nonempty relative path without backslashes, '.', '..', or an absolute root.",
        ));
    }
    if change_set.scope != [operation.path.clone()] {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement changeset scope must contain exactly its one operation path.",
            &operation.path,
            "The apply runtime can authorize only the file that the reviewed plan names.",
            "Create a fresh plan instead of editing its scope.",
        ));
    }
    if operation.kind != FileOperationKind::ReplaceUtf8 {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "The changeset uses an unsupported operation kind for this apply contract.",
            &operation.path,
            "Only a typed DESIGN.md UTF-8 replacement is available in this first mutation slice.",
            "Create a fresh design replacement plan.",
        ));
    }
    match &operation.before {
        FileState::Digest { sha256 } if is_sha256_digest(sha256) => {}
        FileState::Digest { .. } | FileState::Absent => diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "A design replacement changeset requires a valid current SHA-256 digest precondition.",
            &operation.path,
            "Apply must detect source drift instead of overwriting a document changed after review.",
            "Create a fresh plan from the current declared design document.",
        )),
    }
    if !is_sha256_digest(&operation.after_digest)
        || operation.after_digest != content_digest(operation.contents.as_bytes())
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "The changeset afterDigest does not match its exact UTF-8 contents.",
            &operation.path,
            "The reviewable plan must bind its displayed content to the bytes that apply would write.",
            "Create a fresh plan instead of editing its contents or digest.",
        ));
    }
    let mut normalized = change_set.clone();
    normalized.normalize();
    if change_set.id != change_set_id(&normalized) {
        diagnostics.push(plan_diagnostic(
            "JACQUES-PLAN-003",
            "The changeset id does not match its canonical scoped operation content.",
            &operation.path,
            "A plan id prevents a reviewed plan from being silently altered before apply.",
            "Create a fresh plan instead of editing the serialized changeset.",
        ));
    }

    ValidationReport::new(diagnostics)
}

fn invalid_plan(diagnostics: Vec<Diagnostic>) -> OperationEnvelope {
    OperationEnvelope::new(
        OperationName::Plan,
        OperationOutcome::Invalid,
        diagnostics,
        None,
        Vec::new(),
        Vec::new(),
    )
}

fn attach_path(diagnostic: &mut Diagnostic, path: &str) {
    if let Some(location) = &mut diagnostic.location {
        if location.path.is_none() {
            location.path = Some(path.to_owned());
        }
    } else {
        diagnostic.location = Some(SourceLocation::with_path(path, 1, 1));
    }
}

fn plan_diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    path: impl Into<String>,
    explanation: impl Into<String>,
    remediation: impl Into<String>,
) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::with_path(path, 1, 1)),
    )
    .with_context("/changeset", explanation, remediation)
}

fn is_normalized_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains('\\')
        && path.as_bytes().get(1).is_none_or(|byte| *byte != b':')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_sha256_digest(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn update_string_sequence(hasher: &mut Sha256, values: &[String]) {
    hasher.update((values.len() as u64).to_be_bytes());
    for value in values {
        update_string(hasher, value);
    }
}

fn update_string(hasher: &mut Sha256, value: &str) {
    hasher.update((value.len() as u64).to_be_bytes());
    hasher.update(value.as_bytes());
}
