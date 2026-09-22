//! No-follow, lock-bound workspace semantic presentation resolution.

use jacques_adapter_api::{ResolvedPresentationInput, ResolvedPresentationValue};
use jacques_core::{
    BrandSnapshotSnapshot, RegistrySnapshot, SemanticResolutionContext, content_digest,
    resolve_enriched_presentation_registry, validate_brand_snapshot_yaml,
    validate_enriched_presentation_registry_yaml, validate_local_lockfile_json_with_brand,
    validate_manifest_yaml,
};
use jacques_types::ValidationReport;
use serde::Serialize;

use crate::{LOCKFILE_FILE_NAME, ReadOnlyWorkspace};

const INPUT_MAX: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSemanticResolution {
    pub schema_version: String,
    pub surface_id: String,
    pub adapter_id: String,
    pub adapter_version_requirement: String,
    pub capability_profile_id: String,
    pub mode_id: String,
    pub values: std::collections::BTreeMap<String, jacques_core::SemanticResolvedValue>,
    pub report: ValidationReport,
}

/// Converts a valid, lock-bound semantic resolution into the adapter-neutral
/// projection input. This deliberately drops workspace and provenance data;
/// adapters receive only the resolved values plus the surface/profile/mode
/// identity required to bind their generated receipt.
///
/// # Errors
///
/// Returns a fixed redacted error if a caller provides a mutable or otherwise
/// invalid resolution instead of one returned by this module.
pub fn resolved_presentation_input(
    resolution: &WorkspaceSemanticResolution,
) -> Result<ResolvedPresentationInput, String> {
    if resolution.schema_version != "jacques-presentation-resolution/v1"
        || !resolution.report.is_valid()
    {
        return Err("semantic presentation resolution cannot be projected".to_owned());
    }
    let mut values = Vec::with_capacity(resolution.values.len());
    for (id, resolved) in &resolution.values {
        if id != &resolved.variable_id {
            return Err("semantic presentation resolution cannot be projected".to_owned());
        }
        values.push(ResolvedPresentationValue {
            variable_id: id.clone(),
            value: resolved.value.clone(),
        });
    }
    ResolvedPresentationInput::new(
        resolution.surface_id.clone(),
        resolution.capability_profile_id.clone(),
        resolution.mode_id.clone(),
        values,
    )
    .map_err(|_| "semantic presentation resolution cannot be projected".to_owned())
}

/// Resolves an enriched v1.1 registry only after validating the fixed root lockfile.
///
/// # Errors
///
/// Returns a redacted reason when the pinned workspace inputs are unavailable,
/// unsafe, invalid, unbound, or cannot resolve for the declared surface.
pub fn resolve_workspace_semantic_presentation(
    root: &ReadOnlyWorkspace,
    surface_id: &str,
    requested_mode: Option<&str>,
) -> Result<WorkspaceSemanticResolution, String> {
    validate_presentation_request(surface_id, requested_mode)?;
    let manifest_source = root.read_relative_utf8("jacques.yaml", INPUT_MAX)?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Err("workspace manifest is invalid".to_owned());
    }
    let manifest = manifest_validation
        .manifest
        .ok_or("workspace manifest is invalid")?;
    if manifest.schema_version != "1.1" {
        return Err("presentation resolve requires a schemaVersion 1.1 manifest".to_owned());
    }
    let registry_path = manifest
        .design
        .registry
        .clone()
        .ok_or("presentation resolve requires design.registry")?;
    let brand_path = manifest
        .design
        .brand_snapshot
        .clone()
        .ok_or("presentation resolve requires design.brandSnapshot")?;
    let surface = manifest
        .surfaces
        .iter()
        .find(|surface| surface.id == surface_id)
        .ok_or("requested surface is not declared")?
        .clone();
    let registry_source = root.read_relative_utf8(&registry_path, INPUT_MAX)?;
    let brand_source = root.read_relative_utf8(&brand_path, INPUT_MAX)?;
    let lock_source = root.read_relative_utf8(LOCKFILE_FILE_NAME, INPUT_MAX)?;
    let lock_report = validate_local_lockfile_json_with_brand(
        &manifest,
        &content_digest(manifest_source.as_bytes()),
        Some(&RegistrySnapshot {
            path: registry_path.clone(),
            contents: registry_source.clone(),
        }),
        Some(&BrandSnapshotSnapshot {
            path: brand_path.clone(),
            contents: brand_source.clone(),
        }),
        &lock_source,
    );
    if !lock_report.is_valid() {
        return Err("workspace lockfile does not bind the current semantic inputs".to_owned());
    }
    let registry_validation = validate_enriched_presentation_registry_yaml(&registry_source);
    let brand_validation = validate_brand_snapshot_yaml(&brand_source);
    if !registry_validation.is_valid() || !brand_validation.is_valid() {
        return Err("semantic inputs are invalid".to_owned());
    }
    let registry = registry_validation
        .registry
        .ok_or("semantic registry is invalid")?;
    let mode = requested_mode.unwrap_or(&registry.default_mode).to_owned();
    let result = resolve_enriched_presentation_registry(
        &registry,
        &brand_validation
            .snapshot
            .ok_or("brand snapshot is invalid")?,
        SemanticResolutionContext {
            mode_id: &mode,
            capability_profile_id: Some(&surface.capability_profile),
            surface_id: Some(surface_id),
        },
    );
    if !result.report.is_valid() {
        return Err(
            "semantic presentation resolution was refused by registry constraints".to_owned(),
        );
    }
    Ok(WorkspaceSemanticResolution {
        schema_version: "jacques-presentation-resolution/v1".to_owned(),
        surface_id: surface_id.to_owned(),
        adapter_id: surface.adapter.id,
        adapter_version_requirement: surface.adapter.version,
        capability_profile_id: surface.capability_profile,
        mode_id: mode,
        values: result.values,
        report: result.report,
    })
}

/// Opens one workspace root and resolves its bound semantic presentation inputs.
///
/// Callers that already own a [`ReadOnlyWorkspace`] must use
/// [`resolve_workspace_semantic_presentation`] so reads remain bound to that capability.
///
/// # Errors
///
/// Returns a redacted reason when the root cannot be opened or semantic resolution is refused.
pub fn resolve_workspace_semantic_presentation_at_path(
    workspace_root: &std::path::Path,
    surface_id: &str,
    requested_mode: Option<&str>,
) -> Result<WorkspaceSemanticResolution, String> {
    validate_presentation_request(surface_id, requested_mode)?;
    let root = ReadOnlyWorkspace::open(workspace_root)?;
    resolve_workspace_semantic_presentation(&root, surface_id, requested_mode)
}

fn validate_presentation_request(
    surface_id: &str,
    requested_mode: Option<&str>,
) -> Result<(), String> {
    if !presentation_identifier(surface_id) {
        return Err("presentation resolve requires a lowercase surface identifier".to_owned());
    }
    if requested_mode.is_some_and(|mode| !presentation_identifier(mode)) {
        return Err("presentation resolve requires a lowercase mode identifier".to_owned());
    }
    Ok(())
}

fn presentation_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}
