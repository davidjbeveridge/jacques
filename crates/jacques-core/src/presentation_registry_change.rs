//! Deterministic planning and validation for one reviewed registry value change.

use jacques_types::{
    ChangePlanMaterial, Diagnostic, JacquesManifest, PresentationRegistryValueChangeOperation,
    PresentationRegistryValueChangeOperationKind, PresentationRegistryValueChangePlan, Severity,
    SourceLocation, ValidationReport,
};
use sha2::{Digest, Sha256};

use crate::{
    content_digest, patch_presentation_registry_value_yaml, validate_presentation_registry_yaml,
};

const PLAN_SCHEMA_VERSION: &str = "1.0";
const PLAN_KIND: &str = "jacques-presentation-registry-value-change-plan";

/// An explicit semantic request to replace one direct presentation-registry value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PresentationRegistryValueChangeRequest {
    /// Stable presentation-variable identifier.
    pub variable_id: String,
    /// Declared mode that owns the direct value.
    pub mode: String,
    /// Proposed semantic value.
    pub value: String,
}

/// Plans exactly one review-bound presentation-registry value change.
///
/// This remains a pure operation: it validates the current registry and
/// creates a private-plan payload but never writes any source or plan file.
/// The lossless patcher deliberately refuses a source shape it cannot prove
/// it will preserve.
///
/// # Errors
///
/// Returns deterministic diagnostics when inputs are not valid or the target
/// does not form the one supported typed change.
pub fn plan_presentation_registry_value_change(
    packet: ChangePlanMaterial,
    manifest: ChangePlanMaterial,
    registry: ChangePlanMaterial,
    current_registry_source: &str,
    request: &PresentationRegistryValueChangeRequest,
    manifest_value: &JacquesManifest,
) -> Result<PresentationRegistryValueChangePlan, ValidationReport> {
    let diagnostics = planning_input_diagnostics(
        &packet,
        &manifest,
        &registry,
        current_registry_source,
        request,
        manifest_value,
    );
    if !diagnostics.is_empty() {
        return Err(ValidationReport::new(diagnostics));
    }

    let validation = validate_presentation_registry_yaml(current_registry_source);
    let before_value = validation
        .registry
        .as_ref()
        .and_then(|value| {
            value
                .variables
                .iter()
                .find(|item| item.id == request.variable_id)
        })
        .and_then(|variable| variable.values.get(&request.mode))
        .cloned();
    let Some(before_value) = before_value else {
        return Err(ValidationReport::new(vec![plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-002",
            "The requested registry value is unavailable for a direct typed replacement.",
            &registry.path,
            "Only one existing editable variables[id].values[mode] literal may be persisted in this slice.",
            "Choose an editable variable with a direct value in the declared mode, then create a fresh plan.",
        )]));
    };
    if before_value == request.value {
        return Err(ValidationReport::new(vec![plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-002",
            "The requested presentation value is already the canonical direct value.",
            &registry.path,
            "A typed value-change plan must make one semantic value change; it must not normalize unrelated source formatting.",
            "Choose a different value or keep the current canonical registry unchanged.",
        )]));
    }
    let contents = patch_presentation_registry_value_yaml(
        current_registry_source,
        &request.variable_id,
        &request.mode,
        &request.value,
    )
    .map_err(|_| {
        ValidationReport::new(vec![plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-002",
            "The requested registry value cannot form one safe lossless typed replacement.",
            &registry.path,
            "This persistence route refuses ambiguous, inherited, locked, invalid, or unsupported registry source shapes.",
            "Use one editable direct literal value in a supported registry layout, or make a separately reviewed registry structural change.",
        )])
    })?;
    let operation = PresentationRegistryValueChangeOperation {
        kind: PresentationRegistryValueChangeOperationKind::ReplacePresentationRegistryValue,
        path: registry.path.clone(),
        before_digest: registry.sha256.clone(),
        after_digest: content_digest(contents.as_bytes()),
        variable_id: request.variable_id.clone(),
        mode: request.mode.clone(),
        before_value,
        after_value: request.value.clone(),
        contents,
    };
    let mut plan = PresentationRegistryValueChangePlan {
        schema_version: PLAN_SCHEMA_VERSION.to_owned(),
        kind: PLAN_KIND.to_owned(),
        id: String::new(),
        change_packet: packet,
        manifest,
        registry,
        operation,
    };
    plan.id = presentation_registry_value_change_plan_id(&plan);
    let report = validate_presentation_registry_value_change_plan(&plan);
    if report.is_valid() {
        Ok(plan)
    } else {
        Err(report)
    }
}

fn planning_input_diagnostics(
    packet: &ChangePlanMaterial,
    manifest: &ChangePlanMaterial,
    registry: &ChangePlanMaterial,
    current_registry_source: &str,
    request: &PresentationRegistryValueChangeRequest,
    manifest_value: &JacquesManifest,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if manifest.path != "jacques.yaml"
        || !is_normalized_relative_path(&packet.path)
        || !is_normalized_relative_path(&manifest.path)
        || !is_normalized_relative_path(&registry.path)
        || !is_sha256_digest(&packet.sha256)
        || !is_sha256_digest(&manifest.sha256)
        || !is_sha256_digest(&registry.sha256)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-001",
            "Registry value planning requires normalized paths and SHA-256-bound inputs.",
            &registry.path,
            "The reviewed plan may name only exact in-workspace inputs.",
            "Reload the packet, manifest, and declared registry before creating a new plan.",
        ));
    }
    if manifest_value.design.registry.as_deref() != Some(registry.path.as_str()) {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-001",
            "The requested registry target is not the manifest-declared design.registry path.",
            &registry.path,
            "A registry value plan may mutate only the exact registry declared by the reviewed manifest.",
            "Use the declared design.registry path or review a manifest change separately.",
        ));
    }
    if content_digest(current_registry_source.as_bytes()) != registry.sha256 {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-001",
            "The supplied registry material does not match the exact current registry source.",
            &registry.path,
            "The plan must bind its semantic operation to the registry bytes it inspected.",
            "Reload the current registry and create a fresh plan.",
        ));
    }
    if request.variable_id.is_empty() || request.mode.is_empty() {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-001",
            "A registry value plan requires one nonempty variable identifier and declared mode.",
            &registry.path,
            "The typed operation must identify one concrete semantic value.",
            "Select one declared editable variable and one declared direct mode value.",
        ));
    }
    diagnostics
}

/// Validates a deserialized registry value plan before any host may use it.
#[must_use]
pub fn validate_presentation_registry_value_change_plan(
    plan: &PresentationRegistryValueChangePlan,
) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let operation = &plan.operation;
    if plan.schema_version != PLAN_SCHEMA_VERSION
        || plan.kind != PLAN_KIND
        || plan.id != presentation_registry_value_change_plan_id(plan)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-003",
            "Presentation registry value change plan identity is invalid.",
            &operation.path,
            "A reviewed plan is content-addressed and cannot be silently altered.",
            "Create a fresh reviewed registry value plan.",
        ));
    }
    if plan.manifest.path != "jacques.yaml"
        || !is_normalized_relative_path(&plan.change_packet.path)
        || !is_normalized_relative_path(&plan.manifest.path)
        || !is_normalized_relative_path(&plan.registry.path)
        || !is_normalized_relative_path(&operation.path)
        || !is_sha256_digest(&plan.change_packet.sha256)
        || !is_sha256_digest(&plan.manifest.sha256)
        || !is_sha256_digest(&plan.registry.sha256)
        || !is_sha256_digest(&operation.before_digest)
        || !is_sha256_digest(&operation.after_digest)
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-003",
            "Presentation registry value plan paths or digests are invalid.",
            &operation.path,
            "The plan must bind exact normalized repository inputs and source digests.",
            "Create a fresh reviewed registry value plan.",
        ));
    }
    if operation.kind
        != PresentationRegistryValueChangeOperationKind::ReplacePresentationRegistryValue
        || operation.path != plan.registry.path
        || operation.before_digest != plan.registry.sha256
        || operation.after_digest != content_digest(operation.contents.as_bytes())
        || operation.variable_id.is_empty()
        || operation.mode.is_empty()
        || operation.before_value.is_empty()
        || operation.after_value.is_empty()
        || operation.before_value == operation.after_value
    {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-003",
            "Presentation registry value plan does not describe one exact semantic replacement.",
            &operation.path,
            "The v1 persistence contract permits only one existing direct value change in the manifest-declared registry.",
            "Create a fresh reviewed registry value plan.",
        ));
    }
    let validation = validate_presentation_registry_yaml(&operation.contents);
    let after_matches = validation.registry.as_ref().and_then(|registry| {
        registry
            .variables
            .iter()
            .find(|variable| variable.id == operation.variable_id)
            .and_then(|variable| variable.values.get(&operation.mode))
    }) == Some(&operation.after_value);
    if !validation.is_valid() || !after_matches {
        diagnostics.push(plan_diagnostic(
            "JACQUES-REGISTRY-PLAN-003",
            "Presentation registry value plan contents are not a valid exact after-state.",
            &operation.path,
            "The private source bytes must decode as the proposed direct semantic value.",
            "Create a fresh reviewed registry value plan.",
        ));
    }
    ValidationReport::new(diagnostics)
}

/// Returns the canonical content address of a registry value plan.
///
/// # Panics
///
/// Panics only if the wholly serializable plan fields cannot serialize.
#[must_use]
pub fn presentation_registry_value_change_plan_id(
    plan: &PresentationRegistryValueChangePlan,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"jacques-presentation-registry-value-change-plan-v1");
    let canonical = serde_json::to_vec(&(
        &plan.schema_version,
        &plan.kind,
        &plan.change_packet,
        &plan.manifest,
        &plan.registry,
        &plan.operation,
    ))
    .expect("registry value change plan serializes");
    hasher.update(canonical);
    format!("sha256:{:x}", hasher.finalize())
}

fn plan_diagnostic(
    code: &str,
    message: &str,
    path: &str,
    explanation: &str,
    remediation: &str,
) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::with_path(path, 1, 1)),
    )
    .with_context("/operation", explanation, remediation)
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
