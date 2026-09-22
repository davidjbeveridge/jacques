//! Explicit filesystem ports for JACQUES operations.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use jacques_core::{
    DesignDocumentSnapshot, DesignReplaceRequest, ManifestValidation, MigrationPlanV1_0ToV1_1,
    MigrationPlanValidation, MigrationRequest, SkillProviderSource, ValidationProfile,
    WorkspaceGraph, build_v1_0_to_v1_1_migration_plan, content_digest,
    plan_replace_design_document, resolve_workspace_graph, review_bundle_materials,
    validate_design_markdown, validate_design_replace_changeset,
    validate_enriched_presentation_registry_yaml, validate_manifest_yaml,
    validate_presentation_registry_yaml, validate_review_bound_change_plan,
    validate_review_bundle_yaml, validate_review_evidence_yaml, validate_skill_descriptor_yaml,
    validate_skill_provider_catalog_yaml, validate_ui_change_packet_yaml,
    validate_v1_0_to_v1_1_migration_plan,
};
use jacques_types::{
    Artifact, ChangePlan, ChangePlanMaterial, ChangeSet, Diagnostic, Evidence, JacquesManifest,
    OperationEnvelope, OperationName, OperationOutcome, PolicyDeviations, PolicyProfile,
    ReviewEvidenceMaterial, Severity, SourceLocation, ValidationReport,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

mod adapter_conformance;
mod affinity;
mod asset;
mod context_packet;
mod figma;
mod flatten;
mod four_way_drift;
mod generated_bindings;
mod html;
mod mcp_source;
mod penpot;
mod preview_session;
mod preview_store;
mod reviewed_registry_change;
mod screenshot;
mod semantic_resolution;
mod stitch;

#[cfg(unix)]
mod migration_apply;
#[cfg(unix)]
mod secure_apply;

mod harness;

pub use adapter_conformance::{
    AdapterConformanceInspection, AdapterConformanceInspectionLimits,
    AdapterConformanceInspectionOutcome, inspect_adapter_conformance,
};
pub use asset::{
    AssetIntakeInspection, AssetIntakeMetadata, AssetIntakeOutcome, inspect_asset_intake,
};
pub use context_packet::{
    ContextPacketInspection, ContextPacketInspectionLimits, ContextPacketInspectionOutcome,
    ContextPacketSummary, inspect_context_packet,
};
pub use flatten::{
    DesignContractFlattenClassification, DesignContractFlattenResult, FlattenLayerProvenance,
    FlattenSurface, flatten_design_contract,
};
pub use four_way_drift::{
    inspect_workspace_four_way_drift, inspect_workspace_four_way_drift_at_path,
};
pub use mcp_source::{
    McpDesignSourceInspection, McpDesignSourceInspectionLimits, McpDesignSourceInspectionOutcome,
    inspect_mcp_design_source,
};
pub use semantic_resolution::{
    WorkspaceSemanticResolution, resolve_workspace_semantic_presentation,
    resolve_workspace_semantic_presentation_at_path, resolved_presentation_input,
};
pub use stitch::{
    StitchImportCandidate, StitchImportConflict, StitchImportLoss, StitchImportPlan,
    plan_stitch_import,
};

/// Validates a loaded workspace with the same authority used by `jacques validate --workspace`.
///
/// The optional profile override exists only for the CLI's explicit `--profile` flag. MCP callers
/// pass `None`, thereby using the manifest-declared policy profile.
///
/// # Panics
///
/// Panics only if a workspace reports a valid manifest validation without retaining its typed
/// manifest, which violates the runtime's `Workspace` invariant.
#[must_use]
pub fn validate_loaded_workspace(
    workspace: &Workspace,
    profile_override: Option<ValidationProfile>,
) -> ValidationReport {
    let mut diagnostics = workspace_manifest_validation_report(workspace)
        .diagnostics()
        .to_vec();

    if workspace.manifest_validation.is_valid() {
        let manifest = workspace
            .manifest()
            .expect("a valid workspace manifest must be available");
        let profile = profile_override.unwrap_or(match manifest.policy.profile {
            PolicyProfile::Portable => ValidationProfile::Portable,
            PolicyProfile::Jacques => ValidationProfile::Jacques,
        });
        diagnostics.extend(
            validate_declared_design_documents(workspace, profile)
                .diagnostics()
                .iter()
                .cloned(),
        );
        diagnostics.extend(
            validate_declared_presentation_registry(workspace)
                .diagnostics()
                .iter()
                .cloned(),
        );
    }

    ValidationReport::new(diagnostics)
}

/// Serializes the standard validation envelope for CLI and MCP wire parity.
///
/// # Panics
///
/// Panics only if the serializable JACQUES operation-envelope contract cannot be encoded as JSON.
#[must_use]
pub fn validation_envelope_json(report: &ValidationReport) -> String {
    serde_json::to_string(&jacques_types::OperationEnvelope::from_validation(report))
        .expect("JACQUES validation envelopes are serializable")
}

pub fn workspace_manifest_validation_report(workspace: &Workspace) -> ValidationReport {
    let mut diagnostics = workspace.manifest_validation.report.diagnostics().to_vec();
    for diagnostic in &mut diagnostics {
        attach_document_path(diagnostic, MANIFEST_FILE_NAME);
    }
    ValidationReport::new(diagnostics)
}

pub fn validate_declared_design_documents(
    workspace: &Workspace,
    profile: ValidationProfile,
) -> ValidationReport {
    let mut diagnostics = Vec::new();
    match read_design_documents(workspace) {
        Ok(documents) => {
            for document in documents {
                for mut diagnostic in validate_design_markdown(&document.source, profile)
                    .diagnostics()
                    .iter()
                    .cloned()
                {
                    attach_document_path(&mut diagnostic, &document.relative_path);
                    diagnostics.push(diagnostic);
                }
            }
        }
        Err(error) => diagnostics.push(workspace_read_diagnostic(&workspace.root, error)),
    }
    ValidationReport::new(diagnostics)
}

pub fn validate_declared_presentation_registry(workspace: &Workspace) -> ValidationReport {
    let mut diagnostics = Vec::new();
    match read_presentation_registry(workspace) {
        Ok(Some(registry)) => {
            let report = if workspace
                .manifest()
                .is_some_and(|manifest| manifest.schema_version == "1.1")
            {
                validate_enriched_presentation_registry_yaml(&registry.source).report
            } else {
                validate_presentation_registry_yaml(&registry.source).report
            };
            for mut diagnostic in report.diagnostics().iter().cloned() {
                attach_document_path(&mut diagnostic, &registry.relative_path);
                diagnostics.push(diagnostic);
            }
        }
        Ok(None) => {}
        Err(error) => diagnostics.push(registry_read_diagnostic(&workspace.root, error)),
    }
    ValidationReport::new(diagnostics)
}

fn attach_document_path(diagnostic: &mut Diagnostic, path: &str) {
    if let Some(location) = &mut diagnostic.location {
        if location.path.is_none() {
            location.path = Some(path.to_owned());
        }
    } else {
        diagnostic.location = Some(SourceLocation::with_path(path, 1, 1));
    }
}

fn registry_read_diagnostic(root: &Path, error: WorkspaceError) -> Diagnostic {
    match error {
        WorkspaceError::Io { path, message } => {
            let relative_path = path
                .strip_prefix(root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            Diagnostic::new(
                "JACQUES-REGISTRY-014",
                Severity::Error,
                format!(
                    "Declared presentation registry '{relative_path}' could not be read: {message}"
                ),
                Some(SourceLocation::with_path(relative_path, 1, 1)),
            )
        }
        WorkspaceError::PathOutsideRoot { .. } => Diagnostic::new(
            "JACQUES-REGISTRY-014",
            Severity::Error,
            "A declared presentation registry resolves outside the workspace root.",
            Some(SourceLocation::with_path(MANIFEST_FILE_NAME, 1, 1)),
        ),
        WorkspaceError::ManifestNotFound { .. }
        | WorkspaceError::ManifestUnavailable
        | WorkspaceError::WorkspaceGraphUnavailable => Diagnostic::new(
            "JACQUES-REGISTRY-014",
            Severity::Error,
            "Declared presentation registry could not be read.",
            None,
        ),
    }
}

fn workspace_read_diagnostic(root: &Path, error: WorkspaceError) -> Diagnostic {
    match error {
        WorkspaceError::Io { path, message } => {
            let relative_path = path
                .strip_prefix(root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            Diagnostic::new(
                "JACQUES-DESIGN-004",
                Severity::Error,
                format!(
                    "Declared design entry point '{relative_path}' could not be read: {message}"
                ),
                Some(SourceLocation::with_path(relative_path, 1, 1)),
            )
        }
        WorkspaceError::PathOutsideRoot { .. } => Diagnostic::new(
            "JACQUES-DESIGN-004",
            Severity::Error,
            "A declared design entry point resolves outside the workspace root.",
            Some(SourceLocation::with_path(MANIFEST_FILE_NAME, 1, 1)),
        ),
        WorkspaceError::ManifestNotFound { .. }
        | WorkspaceError::ManifestUnavailable
        | WorkspaceError::WorkspaceGraphUnavailable => Diagnostic::new(
            "JACQUES-DESIGN-004",
            Severity::Error,
            "Declared design entry point could not be read.",
            None,
        ),
    }
}

#[cfg(unix)]
use secure_apply::SecureWorkspace;

/// One regular file read while walking a bounded descriptor-relative tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReadOnlyWorkspaceRelativeFile {
    pub(crate) path: String,
    pub(crate) bytes: Vec<u8>,
}

/// A bounded file-tree snapshot and the identity of its root directory descriptor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReadOnlyWorkspaceRelativeFileTree {
    pub(crate) root_identity: (u64, u64),
    pub(crate) files: Vec<ReadOnlyWorkspaceRelativeFile>,
}

/// A bounded, descriptor-relative read-only workspace handle.
///
/// On Unix, opening the root and every declared relative component refuses symbolic links.
/// Other hosts explicitly report that this secure route is unavailable.
#[derive(Debug)]
pub struct ReadOnlyWorkspace {
    #[cfg(unix)]
    inner: secure_apply::SecureReadWorkspace,
}

impl ReadOnlyWorkspace {
    /// Opens one root directory for subsequent no-follow relative reads.
    ///
    /// # Errors
    ///
    /// Returns an error when the root is absent, non-directory, symbolic-linked, or this host
    /// cannot provide descriptor-relative no-follow reads.
    pub fn open(root: &Path) -> Result<Self, String> {
        #[cfg(unix)]
        {
            secure_apply::SecureReadWorkspace::open(root)
                .map(|inner| Self { inner })
                .map_err(|_| {
                    "read-only workspace root is missing, symbolic-linked, or unsafe".to_owned()
                })
        }
        #[cfg(not(unix))]
        {
            let _ = root;
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Clones this already-opened workspace boundary without resolving its path again.
    ///
    /// # Errors
    ///
    /// Returns an error only when the pinned root descriptor cannot be duplicated.
    pub fn try_clone(&self) -> Result<Self, String> {
        #[cfg(unix)]
        {
            self.inner
                .try_clone()
                .map(|inner| Self { inner })
                .map_err(|_| "read-only workspace boundary is unavailable".to_owned())
        }
        #[cfg(not(unix))]
        {
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Returns whether `root` still names the exact directory opened by this capability.
    ///
    /// This performs no reads through `root`; it only rejects a missing, symbolic-linked, or
    /// replacement root pathname before a host uses its ordinary workspace loader.
    ///
    /// # Errors
    ///
    /// Returns an error if the pinned descriptor cannot check the supplied root safely.
    pub fn matches_root_path(&self, root: &Path) -> Result<bool, String> {
        #[cfg(unix)]
        {
            self.inner.matches_root_path(root).map_err(|_| {
                "read-only workspace root is missing, symbolic-linked, or unsafe".to_owned()
            })
        }
        #[cfg(not(unix))]
        {
            let _ = root;
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Reads one normalized UTF-8 regular file through the pinned no-follow root.
    ///
    /// # Errors
    ///
    /// Returns an error when the declared path is unsafe, symbolic-linked, non-regular, too
    /// large, unavailable, or not valid UTF-8.
    pub fn read_relative_utf8(
        &self,
        relative_path: &str,
        maximum_bytes: usize,
    ) -> Result<String, String> {
        #[cfg(unix)]
        {
            self.inner
                .read_relative_bytes(relative_path, maximum_bytes)
                .map_err(|error| match error {
                    secure_apply::SecureReadError::Unsafe => "declared input is missing, symbolic-linked, non-regular, or has an unsafe parent".to_owned(),
                    secure_apply::SecureReadError::TooLarge => "declared input exceeds the route's fixed size limit".to_owned(),
                })
                .and_then(|bytes| String::from_utf8(bytes).map_err(|error| format!("declared input is not valid UTF-8: {error}")))
        }
        #[cfg(not(unix))]
        {
            let _ = (relative_path, maximum_bytes);
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Reads a bounded regular file without following any declared path component.
    ///
    /// # Errors
    ///
    /// Returns an error for unsafe paths, symlinks, non-regular files, or size limits.
    pub fn read_relative_bytes(
        &self,
        relative_path: &str,
        maximum_bytes: usize,
    ) -> Result<Vec<u8>, String> {
        #[cfg(unix)]
        {
            self.inner.read_relative_bytes(relative_path, maximum_bytes).map_err(|error| match error { secure_apply::SecureReadError::Unsafe => "declared input is missing, symbolic-linked, non-regular, or has an unsafe parent".to_owned(), secure_apply::SecureReadError::TooLarge => "declared input exceeds the route's fixed size limit".to_owned() })
        }
        #[cfg(not(unix))]
        {
            let _ = (relative_path, maximum_bytes);
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Verifies one declared workspace-relative directory through the pinned
    /// no-follow boundary without listing or reading its contents.
    ///
    /// # Errors
    ///
    /// Returns an error when the path is unsafe, absent, symbolic-linked,
    /// non-directory, or this host cannot provide the required containment.
    pub fn require_relative_directory(&self, relative_path: &str) -> Result<(), String> {
        #[cfg(unix)]
        {
            self.inner
                .require_relative_directory(relative_path)
                .map_err(|_| {
                    "declared directory is missing, symbolic-linked, non-directory, or has an unsafe parent"
                        .to_owned()
                })
        }
        #[cfg(not(unix))]
        {
            let _ = relative_path;
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Captures a bounded UTF-8 regular-file tree through the pinned no-follow root.
    ///
    /// Returned names remain repository-relative. This is a read-only, fixed-limit
    /// bridge for hosts that need to pass an explicit static surface snapshot to
    /// an in-process adapter; it does not execute any captured source.
    ///
    /// # Errors
    ///
    /// Returns an error for unsafe paths, links, non-regular entries, UTF-8
    /// failures, or an exceeded fixed count, depth, aggregate-size, or per-file limit.
    pub fn snapshot_relative_utf8_files(
        &self,
        relative_root: &str,
        maximum_files: usize,
        maximum_depth: usize,
        maximum_total_bytes: usize,
        maximum_file_bytes: usize,
    ) -> Result<Vec<(String, String)>, String> {
        let tree = self.snapshot_relative_regular_files(
            relative_root,
            maximum_files,
            maximum_depth,
            maximum_total_bytes,
            maximum_file_bytes,
        )?;
        tree.files
            .into_iter()
            .map(|file| {
                String::from_utf8(file.bytes)
                    .map(|contents| (file.path, contents))
                    .map_err(|error| format!("declared input is not valid UTF-8: {error}"))
            })
            .collect()
    }

    /// Snapshots a bounded regular-file tree through the pinned no-follow root.
    ///
    /// # Errors
    ///
    /// Returns an error for unsafe paths, links, non-regular entries, empty unlisted
    /// subdirectories, or any fixed count, depth, aggregate-size, or per-file limit.
    pub(crate) fn snapshot_relative_regular_files(
        &self,
        relative_root: &str,
        maximum_files: usize,
        maximum_depth: usize,
        maximum_total_bytes: usize,
        maximum_file_bytes: usize,
    ) -> Result<ReadOnlyWorkspaceRelativeFileTree, String> {
        #[cfg(unix)]
        {
            self.inner
                .snapshot_relative_regular_files(
                    relative_root,
                    maximum_files,
                    maximum_depth,
                    maximum_total_bytes,
                    maximum_file_bytes,
                )
                .map(|(root_identity, files)| ReadOnlyWorkspaceRelativeFileTree {
                    root_identity,
                    files: files
                        .into_iter()
                        .map(|(path, bytes)| ReadOnlyWorkspaceRelativeFile { path, bytes })
                        .collect(),
                })
                .map_err(|error| match error {
                    secure_apply::SecureReadError::Unsafe => "declared tree is missing, symbolic-linked, non-regular, or has an unsafe entry".to_owned(),
                    secure_apply::SecureReadError::TooLarge => "declared tree exceeds the route's fixed count, depth, or size limit".to_owned(),
                })
        }
        #[cfg(not(unix))]
        {
            let _ = (
                relative_root,
                maximum_files,
                maximum_depth,
                maximum_total_bytes,
                maximum_file_bytes,
            );
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    /// Returns whether a declared directory still resolves to one captured descriptor identity.
    pub(crate) fn relative_directory_matches_identity(
        &self,
        relative_root: &str,
        expected: (u64, u64),
    ) -> Result<bool, String> {
        #[cfg(unix)]
        {
            self.inner
                .relative_directory_matches_identity(relative_root, expected)
                .map_err(|_| {
                    "declared tree is missing, symbolic-linked, non-directory, or has an unsafe parent"
                        .to_owned()
                })
        }
        #[cfg(not(unix))]
        {
            let _ = (relative_root, expected);
            Err(
                "descriptor-relative read-only workspace access is unsupported on this host"
                    .to_owned(),
            )
        }
    }

    #[cfg(unix)]
    fn into_secure_workspace(self) -> Result<SecureWorkspace, String> {
        self.inner.into_secure_workspace()
    }
}

/// Sanitized, deterministic result of resolving explicit review material.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEvidenceResolution {
    pub schema_version: String,
    pub outcome: String,
    pub bundle: Option<ReviewEvidenceMaterial>,
    pub materials: Vec<ReviewEvidenceMaterial>,
    pub implementation_plan: Option<ReviewEvidenceMaterial>,
    pub change_packet: Option<ReviewEvidenceMaterial>,
    pub final_verdict: Option<jacques_types::ReviewVerdictStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy_deviations: Option<PolicyDeviations>,
    pub limitations: Vec<String>,
    pub diagnostics: Vec<String>,
}

/// Resolves only named bytes under an already pinned read-only workspace.
///
/// # Panics
///
/// Panics only when a core validator reports valid data without its typed value.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn resolve_review_evidence(
    root: &ReadOnlyWorkspace,
    descriptor_path: &str,
) -> ReviewEvidenceResolution {
    const MAX: usize = 16 * 1024 * 1024;
    let source = match root.read_relative_utf8(descriptor_path, MAX) {
        Ok(v) => v,
        Err(e) => return evidence_failure(vec![format!("descriptor: {e}")]),
    };
    let descriptor_validation = validate_review_evidence_yaml(&source);
    if !descriptor_validation.is_valid() {
        return evidence_failure(vec!["descriptor-invalid".to_owned()]);
    }
    let descriptor = descriptor_validation
        .descriptor
        .expect("valid descriptor exists");
    let bytes = match root.read_relative_bytes(&descriptor.bundle.path, MAX) {
        Ok(v) => v,
        Err(e) => return evidence_failure(vec![format!("bundle: {e}")]),
    };
    if digest_hex(&bytes) != descriptor.bundle.sha256 {
        return evidence_failure(vec!["bundle digest does not match descriptor".to_owned()]);
    }
    let Ok(bundle_source) = String::from_utf8(bytes) else {
        return evidence_failure(vec!["bundle is not UTF-8".to_owned()]);
    };
    let bundle_validation = validate_review_bundle_yaml(&bundle_source);
    if !bundle_validation.is_valid() {
        return evidence_failure(vec!["bundle-invalid".to_owned()]);
    }
    let bundle = bundle_validation.bundle.expect("valid bundle exists");
    if descriptor.bundle.id != bundle.id {
        return evidence_failure(vec![
            "descriptor bundle id does not match authored bundle id".to_owned(),
        ]);
    }
    let expected = review_bundle_materials(&bundle)
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let actual = descriptor
        .materials
        .iter()
        .map(|v| (v.id.clone(), v.path.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut diagnostics = Vec::new();
    if expected != actual {
        return evidence_failure(vec![
            "declared material identity/path set does not exactly match authored bundle".to_owned(),
        ]);
    }
    let mut materials = descriptor.materials.clone();
    materials.sort_by(|a, b| a.id.cmp(&b.id));
    let mut material_bytes = BTreeMap::new();
    for material in &materials {
        match root.read_relative_bytes(&material.path, MAX) {
            Ok(value) if digest_hex(&value) == material.sha256 => {
                material_bytes.insert(material.path.clone(), value);
            }
            Ok(_) => diagnostics.push(format!(
                "material '{}' digest does not match descriptor",
                material.id
            )),
            Err(e) => diagnostics.push(format!("material '{}': {e}", material.id)),
        }
    }
    let policy_deviations = if bundle.schema_version == "1.1" {
        let manifest = bundle
            .workspace_manifest
            .as_ref()
            .expect("valid v1.1 bundle has workspace manifest");
        match material_bytes
            .get(&manifest.path)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .map(validate_manifest_yaml)
        {
            Some(validation) if validation.is_valid() => {
                let manifest = validation.manifest.expect("valid manifest exists");
                let expected = bundle
                    .policy_deviations
                    .as_ref()
                    .expect("valid v1.1 bundle has policy deviations");
                match manifest.policy.deviations {
                    Some(actual)
                        if normalized_policy_deviations(&actual)
                            == normalized_policy_deviations(expected) =>
                    {
                        Some(normalized_policy_deviations(expected))
                    }
                    _ => {
                        diagnostics.push(
                            "workspace manifest policy deviations do not match review bundle"
                                .to_owned(),
                        );
                        None
                    }
                }
            }
            _ => {
                diagnostics.push("workspace manifest is missing or not authored-valid".to_owned());
                None
            }
        }
    } else {
        None
    };
    let packet = materials
        .iter()
        .find(|v| v.id == bundle.change_packet.id && v.path == bundle.change_packet.path);
    match packet
        .and_then(|v| material_bytes.get(&v.path))
        .and_then(|v| String::from_utf8(v.clone()).ok())
    {
        Some(v) if validate_ui_change_packet_yaml(&v).is_valid() => {}
        _ => diagnostics.push("change packet is missing or not authored-valid".to_owned()),
    }
    let plan = materials
        .iter()
        .find(|v| {
            v.id == bundle.implementation_plan.id && v.path == bundle.implementation_plan.path
        })
        .cloned();
    let change_packet = materials
        .iter()
        .find(|v| v.id == bundle.change_packet.id && v.path == bundle.change_packet.path)
        .cloned();
    let limitations=vec!["Implementation-plan linkage is limited to the authored review-bundle reference and matching digest; JACQUES v1 does not infer semantic linkage from arbitrary plan text.".to_owned(),"Resolved bytes establish local material identity only; they do not establish visual, accessibility, or report truth.".to_owned()];
    ReviewEvidenceResolution {
        schema_version: if bundle.schema_version == "1.1" {
            "jacques-review-evidence-resolution/v2".to_owned()
        } else {
            "jacques-review-evidence-resolution/v1".to_owned()
        },
        outcome: if diagnostics.is_empty() {
            "valid".to_owned()
        } else {
            "invalid".to_owned()
        },
        bundle: if diagnostics.is_empty() {
            Some(descriptor.bundle)
        } else {
            None
        },
        materials: if diagnostics.is_empty() {
            materials
        } else {
            Vec::new()
        },
        implementation_plan: if diagnostics.is_empty() { plan } else { None },
        change_packet: if diagnostics.is_empty() {
            change_packet
        } else {
            None
        },
        final_verdict: if diagnostics.is_empty() {
            Some(bundle.final_verdict.status)
        } else {
            None
        },
        policy_deviations: if diagnostics.is_empty() {
            policy_deviations
        } else {
            None
        },
        limitations,
        diagnostics,
    }
}
fn digest_hex(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}
fn evidence_failure(diagnostics: Vec<String>) -> ReviewEvidenceResolution {
    ReviewEvidenceResolution {
        schema_version: "jacques-review-evidence-resolution/v1".to_owned(),
        outcome: "invalid".to_owned(),
        bundle: None,
        materials: Vec::new(),
        implementation_plan: None,
        change_packet: None,
        final_verdict: None,
        policy_deviations: None,
        limitations: vec!["No material contents are emitted.".to_owned()],
        diagnostics,
    }
}

fn normalized_policy_deviations(value: &PolicyDeviations) -> PolicyDeviations {
    let mut normalized = value.clone();
    for item in &mut normalized.items {
        item.surface_ids.sort();
    }
    normalized
        .items
        .sort_by(|left, right| left.id.cmp(&right.id));
    normalized
}

const REVIEWED_DESIGN_CHANGE_SCHEMA_VERSION: &str = "jacques-reviewed-design-change/v1";
const REVIEWED_DESIGN_CHANGE_APPLY_SCHEMA_VERSION: &str = "jacques-reviewed-design-apply/v1";
const REVIEWED_DESIGN_CHANGE_INPUT_MAX: usize = 16 * 1024 * 1024;

/// The two repository-relative artifacts that authorize one reviewed design replacement.
///
/// This is deliberately narrower than a generic persistence request. The plan and evidence are
/// selected when the host launches, never from an HTTP request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewedDesignChangeRequest {
    pub plan_file: String,
    pub review_evidence: String,
}

/// Safe metadata for one accepted reviewed design replacement.
///
/// The summary intentionally omits plan/evidence locations and replacement content.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedDesignChangeSummary {
    pub schema_version: &'static str,
    pub plan_id: String,
    pub target_path: String,
    pub before_digest: String,
    pub after_digest: String,
    pub review_status: &'static str,
}

/// A sanitized reason an accepted reviewed-design capability could no longer proceed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewedDesignChangeError {
    InvalidPlan,
    ReviewEvidenceInvalid,
    ReviewNotAccepted,
    PacketMismatch,
    PlanNotReviewed,
    RevisionDrift,
    WorkspaceUnavailable,
}

impl ReviewedDesignChangeError {
    /// Returns the stable, content-free refusal reason used by host surfaces.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::InvalidPlan => "invalid plan",
            Self::ReviewEvidenceInvalid => "review evidence invalid",
            Self::ReviewNotAccepted => "review not accepted",
            Self::PacketMismatch => "packet mismatch",
            Self::PlanNotReviewed => "plan-not-reviewed",
            Self::RevisionDrift => "revision drift",
            Self::WorkspaceUnavailable => "workspace unavailable",
        }
    }
}

impl fmt::Display for ReviewedDesignChangeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.reason())
    }
}

impl Error for ReviewedDesignChangeError {}

/// A pinned capability that can apply exactly one accepted review-bound design plan.
///
/// It holds an already-opened no-follow workspace descriptor. Each apply duplicates that
/// descriptor, reloads the approved inputs, and passes only the verified changeset to the
/// existing locked writer. It never exposes a generic filesystem mutation API.
pub struct ReviewedDesignChange {
    workspace: ReadOnlyWorkspace,
    request: ReviewedDesignChangeRequest,
    summary: ReviewedDesignChangeSummary,
}

impl fmt::Debug for ReviewedDesignChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReviewedDesignChange")
            .field("summary", &self.summary)
            .finish_non_exhaustive()
    }
}

/// The safe result categories for a reviewed design apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewedDesignChangeApplyOutcome {
    Changed,
    Unchanged,
    ChangedUnverified,
    Refused,
}

/// A content-free response suitable for a local host API.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedDesignChangeApplyResponse {
    pub schema_version: &'static str,
    pub outcome: ReviewedDesignChangeApplyOutcome,
    pub summary: ReviewedDesignChangeSummary,
    pub restart_required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

/// An internal reviewed-design apply result with a redacted operation projection for CLI hosts.
///
/// The raw operation is retained only so trusted in-process command hosts can emit their existing
/// redacted protocol envelope. Network hosts must use [`Self::safe_response`].
pub struct ReviewedDesignChangeApplyResult {
    summary: ReviewedDesignChangeSummary,
    outcome: ReviewedDesignChangeApplyOutcome,
    operation: OperationEnvelope,
}

impl fmt::Debug for ReviewedDesignChangeApplyResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReviewedDesignChangeApplyResult")
            .field("summary", &self.summary)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl ReviewedDesignChangeApplyResult {
    /// Returns the content-free outcome category.
    #[must_use]
    pub const fn outcome(&self) -> ReviewedDesignChangeApplyOutcome {
        self.outcome
    }

    /// Returns whether a repository replacement occurred or could have occurred without
    /// post-write verification. Preview state must be restarted in either case.
    #[must_use]
    pub const fn restart_required(&self) -> bool {
        matches!(
            self.outcome,
            ReviewedDesignChangeApplyOutcome::Changed
                | ReviewedDesignChangeApplyOutcome::ChangedUnverified
        )
    }

    /// Returns a safe response for a local host API.
    #[must_use]
    pub fn safe_response(&self) -> ReviewedDesignChangeApplyResponse {
        ReviewedDesignChangeApplyResponse {
            schema_version: REVIEWED_DESIGN_CHANGE_APPLY_SCHEMA_VERSION,
            outcome: self.outcome,
            summary: self.summary.clone(),
            restart_required: self.restart_required(),
            reason: (self.outcome == ReviewedDesignChangeApplyOutcome::Refused)
                .then_some("apply-refused"),
        }
    }

    /// Returns the existing CLI operation envelope with all proposed replacement bytes removed.
    ///
    /// # Panics
    ///
    /// Panics only if the internal typed operation envelope cannot serialize to JSON, which would
    /// violate the operation protocol's serialization invariant.
    #[must_use]
    pub fn redacted_operation_value(&self) -> serde_json::Value {
        let mut value =
            serde_json::to_value(&self.operation).expect("operation envelope serializes");
        if let Some(operations) = value
            .pointer_mut("/changeset/operations")
            .and_then(serde_json::Value::as_array_mut)
        {
            for operation in operations {
                if let Some(operation) = operation.as_object_mut() {
                    operation.remove("contents");
                }
            }
        }
        value
    }
}

impl ReviewedDesignChange {
    /// Opens one accepted reviewed-design capability from an already pinned workspace boundary.
    ///
    /// # Errors
    ///
    /// Refuses missing, malformed, unaccepted, mismatched, or drifted review material.
    pub fn open(
        workspace: ReadOnlyWorkspace,
        request: ReviewedDesignChangeRequest,
    ) -> Result<Self, ReviewedDesignChangeError> {
        let (_, summary) = resolve_reviewed_design_change(&workspace, &request)?;
        Ok(Self {
            workspace,
            request,
            summary,
        })
    }

    /// Returns the accepted plan's content-free summary.
    #[must_use]
    pub fn summary(&self) -> &ReviewedDesignChangeSummary {
        &self.summary
    }

    /// Returns true only for the exact confirmation material shown by this capability.
    #[must_use]
    pub fn confirms(
        &self,
        plan_id: &str,
        target_path: &str,
        before_digest: &str,
        after_digest: &str,
    ) -> bool {
        self.summary.plan_id == plan_id
            && self.summary.target_path == target_path
            && self.summary.before_digest == before_digest
            && self.summary.after_digest == after_digest
    }

    /// Reloads and applies the exact launch-bound reviewed plan through the secure writer.
    ///
    /// # Errors
    ///
    /// Refuses when any authorization input or repository precondition drifted before the locked
    /// writer starts. A locked writer refusal is returned as a safe [`ReviewedDesignChangeApplyResult`].
    pub fn apply(&self) -> Result<ReviewedDesignChangeApplyResult, ReviewedDesignChangeError> {
        #[cfg(unix)]
        {
            let verification_workspace = self
                .workspace
                .try_clone()
                .map_err(|_| ReviewedDesignChangeError::WorkspaceUnavailable)?;
            let secure_workspace = self
                .workspace
                .try_clone()
                .map_err(|_| ReviewedDesignChangeError::WorkspaceUnavailable)?
                .into_secure_workspace()
                .map_err(|_| ReviewedDesignChangeError::WorkspaceUnavailable)?;
            let _lock = secure_workspace
                .acquire_apply_lock()
                .map_err(|_| ReviewedDesignChangeError::WorkspaceUnavailable)?;
            let (plan, summary) =
                resolve_reviewed_design_change(&verification_workspace, &self.request)?;
            if summary != self.summary {
                return Err(ReviewedDesignChangeError::PlanNotReviewed);
            }
            Ok(reviewed_design_apply_result(
                summary,
                apply_design_replace_with_locked_secure_workspace(
                    &secure_workspace,
                    &plan.changeset,
                    plan.presentation_registry.as_ref(),
                ),
            ))
        }
        #[cfg(not(unix))]
        {
            Err(ReviewedDesignChangeError::WorkspaceUnavailable)
        }
    }
}

fn reviewed_design_apply_result(
    summary: ReviewedDesignChangeSummary,
    operation: OperationEnvelope,
) -> ReviewedDesignChangeApplyResult {
    let outcome = if operation.outcome == OperationOutcome::Applied {
        match operation
            .evidence
            .iter()
            .find(|evidence| evidence.id == "design-replace-apply")
            .map(|evidence| evidence.status.as_str())
        {
            Some("changed") => ReviewedDesignChangeApplyOutcome::Changed,
            Some("unchanged") => ReviewedDesignChangeApplyOutcome::Unchanged,
            _ => ReviewedDesignChangeApplyOutcome::ChangedUnverified,
        }
    } else {
        ReviewedDesignChangeApplyOutcome::Refused
    };
    ReviewedDesignChangeApplyResult {
        summary,
        outcome,
        operation,
    }
}

fn resolve_reviewed_design_change(
    workspace: &ReadOnlyWorkspace,
    request: &ReviewedDesignChangeRequest,
) -> Result<(ChangePlan, ReviewedDesignChangeSummary), ReviewedDesignChangeError> {
    let (plan, plan_bytes) = load_review_bound_change_plan(workspace, &request.plan_file)
        .map_err(|_| ReviewedDesignChangeError::InvalidPlan)?;
    let resolution = resolve_review_evidence(workspace, &request.review_evidence);
    if resolution.outcome != "valid" {
        return Err(ReviewedDesignChangeError::ReviewEvidenceInvalid);
    }
    if resolution.final_verdict != Some(jacques_types::ReviewVerdictStatus::Accepted) {
        return Err(ReviewedDesignChangeError::ReviewNotAccepted);
    }
    let packet_matches = resolution.change_packet.as_ref().is_some_and(|material| {
        material.path == plan.change_packet.path
            && material.sha256 == plan.change_packet.sha256.trim_start_matches("sha256:")
    });
    if !packet_matches {
        return Err(ReviewedDesignChangeError::PacketMismatch);
    }
    let plan_matches = resolution
        .implementation_plan
        .as_ref()
        .is_some_and(|material| {
            material.path == request.plan_file
                && material.sha256 == content_digest(&plan_bytes).trim_start_matches("sha256:")
        });
    if !plan_matches {
        return Err(ReviewedDesignChangeError::PlanNotReviewed);
    }
    let manifest = workspace
        .read_relative_utf8(MANIFEST_FILE_NAME, REVIEWED_DESIGN_CHANGE_INPUT_MAX)
        .map_err(|_| ReviewedDesignChangeError::RevisionDrift)?;
    if content_digest(manifest.as_bytes()) != plan.manifest.sha256 {
        return Err(ReviewedDesignChangeError::RevisionDrift);
    }
    if let Some(registry) = &plan.presentation_registry {
        let current_registry = workspace
            .read_relative_bytes(&registry.path, REVIEWED_DESIGN_CHANGE_INPUT_MAX)
            .map_err(|_| ReviewedDesignChangeError::RevisionDrift)?;
        if content_digest(&current_registry) != registry.sha256 {
            return Err(ReviewedDesignChangeError::RevisionDrift);
        }
    }
    let target = workspace
        .read_relative_utf8(&plan.target.path, REVIEWED_DESIGN_CHANGE_INPUT_MAX)
        .map_err(|_| ReviewedDesignChangeError::RevisionDrift)?;
    let target_digest = content_digest(target.as_bytes());
    if target_digest != plan.target.before_digest && target_digest != plan.target.after_digest {
        return Err(ReviewedDesignChangeError::RevisionDrift);
    }
    let summary = ReviewedDesignChangeSummary {
        schema_version: REVIEWED_DESIGN_CHANGE_SCHEMA_VERSION,
        plan_id: plan.id.clone(),
        target_path: plan.target.path.clone(),
        before_digest: plan.target.before_digest.clone(),
        after_digest: plan.target.after_digest.clone(),
        review_status: "accepted",
    };
    Ok((plan, summary))
}

pub use affinity::{
    AffinityInspection, AffinityObservedExport, AffinityObservedSource, AffinitySidecarSummary,
    inspect_affinity_sidecar,
};
pub use figma::{
    FigmaExportBundleSummary, FigmaInspection, FigmaObservedExport, FigmaObservedSource,
    inspect_figma_export_bundle,
};
pub use generated_bindings::{
    GENERATED_PRESENTATION_BINDINGS_FILE, GENERATED_VITE_DEV_BRIDGE_FILE,
    GeneratedPresentationBindingsApplyOutcome, GeneratedPresentationBindingsApplyResult,
    GeneratedPresentationBindingsError, GeneratedPresentationBindingsInput,
    GeneratedPresentationBindingsPlan, GeneratedPresentationBindingsRequest,
    apply_generated_presentation_bindings, apply_generated_presentation_bindings_with_revalidation,
    plan_generated_presentation_bindings, validate_generated_presentation_bindings_plan,
};
pub use harness::{
    HarnessArtifact, HarnessArtifactKind, HarnessDetection, HarnessIntegrationApplyOutcome,
    HarnessIntegrationApplyResult, HarnessIntegrationError, HarnessIntegrationPlan, HarnessPatch,
    HarnessTarget, apply_codex_harness_integration, detect_harness, plan_codex_harness_integration,
};
pub use html::{HtmlInspection, HtmlMetadata, HtmlStructure, inspect_html_intake};
pub use penpot::{
    PenpotExportBundleSummary, PenpotInspection, PenpotObservedExport, PenpotObservedSource,
    inspect_penpot_export_bundle,
};
pub use preview_session::{
    PRESENTATION_PREVIEW_CHANGE_SET_SCHEMA_VERSION, PRESENTATION_PREVIEW_SCHEMA_VERSION,
    PreviewSession, PreviewSessionChangeSet, PreviewSessionSnapshot,
    REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION,
    ReviewedPresentationRegistryPreviewMatch,
};
pub use preview_store::{
    MAX_PREVIEW_HISTORY, MAX_PREVIEW_IDENTIFIER_BYTES, MAX_PREVIEW_VALUE_BYTES, PreviewAccess,
    PreviewChange, PreviewChangeSet, PreviewOverride, PreviewSessionOpen, PreviewSnapshot,
    PreviewStore, PreviewStoreError,
};
pub use reviewed_registry_change::{
    REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION, ReviewedPresentationRegistryChange,
    ReviewedPresentationRegistryChangeApplyOutcome,
    ReviewedPresentationRegistryChangeApplyResponse, ReviewedPresentationRegistryChangeApplyResult,
    ReviewedPresentationRegistryChangeConfirmation, ReviewedPresentationRegistryChangeError,
    ReviewedPresentationRegistryChangeRequest, ReviewedPresentationRegistryChangeSummary,
    ReviewedPresentationRegistryPreviewApplyError,
    load_review_bound_presentation_registry_value_change_plan,
    persist_review_bound_presentation_registry_value_change_plan,
};
pub use screenshot::{ScreenshotInspection, ScreenshotMetadata, inspect_screenshot_intake};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MigrationApplyOutcome {
    Applied,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationApplyResult {
    pub changed_files: Vec<String>,
    pub outcome: MigrationApplyOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MigrationRecoveryOutcome {
    NoActiveRecovery,
    CleanedUntouched,
    RolledBackLockfile,
    ReconciledCommitted,
    ConflictNoOverwrite,
}

#[cfg(unix)]
pub use migration_apply::{apply_v1_0_to_v1_1_migration, recover_v1_0_to_v1_1_migration};

#[cfg(not(unix))]
pub fn apply_v1_0_to_v1_1_migration(
    _root: &Path,
    _plan_path: &str,
) -> Result<MigrationApplyResult, String> {
    Err("v1.0-to-v1.1 migration apply is currently Unix-only".to_owned())
}

#[cfg(not(unix))]
pub fn recover_v1_0_to_v1_1_migration(_root: &Path) -> Result<MigrationRecoveryOutcome, String> {
    Err("v1.0-to-v1.1 migration recovery is currently Unix-only".to_owned())
}

/// Result of explicitly reconciling the one durable bounded-apply journal.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApplyRecoveryOutcome {
    NoActiveRecovery,
    NotAppliedClean,
    NotAppliedCleaned,
    AppliedReconciled,
    ConflictNoOverwrite,
}

/// Inspects and reconciles only the canonical bounded-apply recovery journal.
/// It never writes pending plan contents and never restores a pre-rename file.
///
/// # Errors
///
/// Returns an error only when the workspace boundary, lock, or recovery state
/// cannot be safely inspected; an ambiguous journal returns `ConflictNoOverwrite`.
pub fn recover_apply_workspace(workspace: &Workspace) -> Result<ApplyRecoveryOutcome, String> {
    recover_apply_path(&workspace.root)
}

/// Reconciles bounded apply state from an explicitly supplied workspace root.
/// This intentionally does not read the manifest: recovery is journal-bound.
///
/// # Errors
///
/// Returns an error only for an unsafe workspace boundary or unavailable lock;
/// malformed and ambiguous journals return `ConflictNoOverwrite`.
pub fn recover_apply_path(root: &Path) -> Result<ApplyRecoveryOutcome, String> {
    #[cfg(unix)]
    {
        let secure = secure_apply::SecureWorkspace::open(root)?;
        let _lock = secure.acquire_apply_lock()?;
        match secure.reconcile_recovery() {
            Err(error) if error.starts_with("conflict-no-overwrite:") => {
                Ok(ApplyRecoveryOutcome::ConflictNoOverwrite)
            }
            Err(error) => Err(error),
            Ok(outcome) => match outcome {
                secure_apply::RecoveryOutcome::NoActiveRecovery => {
                    Ok(ApplyRecoveryOutcome::NoActiveRecovery)
                }
                secure_apply::RecoveryOutcome::NotAppliedClean => {
                    Ok(ApplyRecoveryOutcome::NotAppliedClean)
                }
                secure_apply::RecoveryOutcome::NotAppliedCleaned => {
                    Ok(ApplyRecoveryOutcome::NotAppliedCleaned)
                }
                secure_apply::RecoveryOutcome::AppliedReconciled => {
                    Ok(ApplyRecoveryOutcome::AppliedReconciled)
                }
            },
        }
    }
    #[cfg(not(unix))]
    {
        let _ = root;
        Err("bounded apply recovery is currently Unix-only".to_owned())
    }
}

/// The manifest filename used for workspace discovery.
pub const MANIFEST_FILE_NAME: &str = "jacques.yaml";

/// The fixed generated lockfile filename at a workspace root.
///
/// The first lockfile slice reads this path only for validation. Generation is
/// deliberately read-only until a separately scoped generated-file write
/// protocol exists.
pub const LOCKFILE_FILE_NAME: &str = "jacques.lock.json";

/// The fixed repository-local directory inspected for skill files.
pub const SKILLS_DIRECTORY_NAME: &str = "skills";

/// The optional descriptor filename recognized beside a `SKILL.md` file.
pub const SKILL_DESCRIPTOR_FILE_NAME: &str = "jacques-skill.yaml";

const WORKSPACE_GRAPH_MANIFEST_MAX_BYTES: usize = 1024 * 1024;

/// A loaded workspace and its manifest validation result.
#[derive(Clone, Debug)]
pub struct Workspace {
    /// Directory containing the discovered manifest.
    pub root: PathBuf,
    /// Full path to the manifest.
    pub manifest_path: PathBuf,
    /// Original manifest YAML.
    pub manifest_source: String,
    /// Parsed manifest and deterministic validation result.
    pub manifest_validation: ManifestValidation,
}

impl Workspace {
    /// Returns the typed manifest if parsing succeeded.
    #[must_use]
    pub fn manifest(&self) -> Option<&JacquesManifest> {
        self.manifest_validation.manifest.as_ref()
    }
}

/// A graph resolved from one securely reopened local workspace manifest.
///
/// The graph records only explicit workspace-local declarations. Its paths
/// have already been reopened through the runtime's no-follow boundary, but
/// this value does not carry directory handles or grant filesystem authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedWorkspaceGraph {
    /// Root that supplied the securely reopened manifest.
    pub root: PathBuf,
    /// Canonical pure projection of the declared local graph.
    pub graph: WorkspaceGraph,
}

/// A loaded design-entry document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignDocument {
    /// Manifest-relative path.
    pub relative_path: String,
    /// Absolute filesystem path used by the runtime.
    pub path: PathBuf,
    /// Raw Markdown source.
    pub source: String,
}

/// A loaded presentation-registry document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryDocument {
    /// Manifest-relative path.
    pub relative_path: String,
    /// Absolute filesystem path used by the runtime.
    pub path: PathBuf,
    /// Raw registry source.
    pub source: String,
}

/// A loaded workspace-root lockfile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LockfileDocument {
    /// Absolute filesystem path used by the runtime.
    pub path: PathBuf,
    /// Raw lockfile JSON source.
    pub source: String,
}

/// A repository-local skill discovered without inspecting user or host directories.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredSkill {
    /// Stable skill name, derived from the directory name.
    pub name: String,
    /// Repository-relative `SKILL.md` path.
    pub skill_path: String,
    /// The first Markdown H1, when present.
    pub description: Option<String>,
    /// Repository-relative optional descriptor path.
    pub descriptor_path: Option<String>,
    /// Parsed descriptor only when it passes validation.
    pub descriptor: Option<jacques_core::SkillDescriptor>,
    /// Descriptor validation report; empty when no descriptor exists.
    pub report: ValidationReport,
}

/// The trust origin of a provider considered by the deterministic resolver.
///
/// This is descriptive provenance only. Discovering or selecting a provider does not execute it
/// and never grants permission to mutate a repository.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SkillProviderOrigin {
    /// A skill declared beneath this repository's fixed `skills/` directory.
    Repository,
    /// A provider supplied through an explicit workspace catalog entry.
    Workspace,
    /// A provider supplied through an explicit user catalog entry.
    User,
    /// A provider supplied through an explicit bundled catalog entry.
    Bundled,
    /// A provider supplied through an explicit generic fallback catalog entry.
    Fallback,
}

impl SkillProviderOrigin {
    fn from_catalog_source(source: SkillProviderSource) -> Self {
        match source {
            SkillProviderSource::Workspace => Self::Workspace,
            SkillProviderSource::User => Self::User,
            SkillProviderSource::Bundled => Self::Bundled,
            SkillProviderSource::Fallback => Self::Fallback,
        }
    }

    fn precedence(self) -> u8 {
        match self {
            Self::Repository => 0,
            Self::Workspace => 1,
            Self::User => 2,
            Self::Bundled => 3,
            Self::Fallback => 4,
        }
    }

    fn unavailable_source(self) -> Option<&'static str> {
        match self {
            Self::Repository => None,
            Self::Workspace => Some("workspace-skill-providers:not-configured"),
            Self::User => Some("user-installed-skills:not-configured"),
            Self::Bundled => Some("bundled-first-party-skills:not-configured"),
            Self::Fallback => Some("generic-first-party-fallback:not-configured"),
        }
    }

    /// Returns the stable lower-case provenance label used in human output.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Repository => "repository",
            Self::Workspace => "workspace",
            Self::User => "user",
            Self::Bundled => "bundled",
            Self::Fallback => "fallback",
        }
    }
}

impl fmt::Display for SkillProviderOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// An external catalog provider reduced to safe descriptive metadata.
///
/// Neither catalog paths, provider paths, raw source, digest values, nor descriptor extensions
/// are exposed. The `mutates_repository` field reports a provider claim; it is not authority to
/// write anything.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredSkillProvider {
    /// Stable provider name verified against its descriptor.
    pub name: String,
    /// Catalog provenance used for deterministic precedence.
    pub origin: SkillProviderOrigin,
    /// The first Markdown H1, when present.
    pub description: Option<String>,
    /// Capabilities copied from the validated descriptor.
    pub provides: Vec<String>,
    /// The descriptor's declarative mutation claim, which grants no authority.
    pub mutates_repository: bool,
    /// Hosts declared by the validated descriptor.
    pub supported_hosts: Vec<String>,
}

/// One explicit external provider catalog input.
///
/// The only constructor accepts a caller-named catalog file. It records no serializable path and
/// the runtime does not infer or scan user, host, or bundled directories.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillProviderCatalogRequest {
    root: PathBuf,
    catalog_path: String,
}

impl SkillProviderCatalogRequest {
    /// Creates a request for exactly one explicitly named catalog file.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error when the caller did not name a usable file path. File existence,
    /// containment, content, and digests are checked only when discovery occurs.
    pub fn from_catalog_file(
        catalog_file: impl AsRef<Path>,
    ) -> Result<Self, SkillProviderCatalogError> {
        let catalog_file = catalog_file.as_ref();
        let Some(file_name) = catalog_file
            .file_name()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty() && *value != "." && *value != "..")
        else {
            return Err(SkillProviderCatalogError::Invalid);
        };
        let root = catalog_file
            .parent()
            .filter(|value| !value.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        Ok(Self {
            root,
            catalog_path: file_name.to_owned(),
        })
    }
}

/// A sanitized failure while loading caller-supplied external provider catalogs.
#[derive(Debug)]
pub enum SkillProviderCatalogError {
    /// A repository-local workspace prerequisite failed.
    Workspace(WorkspaceError),
    /// An explicit catalog, a declared file, or a declared digest was invalid or unavailable.
    Invalid,
}

impl fmt::Display for SkillProviderCatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Workspace(error) => error.fmt(formatter),
            Self::Invalid => {
                formatter.write_str("skill provider catalog is invalid or unavailable")
            }
        }
    }
}

impl Error for SkillProviderCatalogError {}

impl From<WorkspaceError> for SkillProviderCatalogError {
    fn from(error: WorkspaceError) -> Self {
        Self::Workspace(error)
    }
}

/// Deterministic skill discovery output.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDiscovery {
    /// Local skills, sorted by stable name.
    pub skills: Vec<DiscoveredSkill>,
    /// Verified external catalog providers, with all filesystem details redacted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub catalog_providers: Vec<DiscoveredSkillProvider>,
    /// Capability bindings from the validated workspace manifest.
    pub bindings: std::collections::BTreeMap<String, jacques_types::SkillBinding>,
    /// Provider origins not supplied through an explicit catalog input.
    pub unavailable_sources: Vec<String>,
}

/// The source and outcome of one deterministic capability resolution.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillResolution {
    /// Requested capability.
    pub capability: String,
    /// Explicit skill selection, if supplied.
    pub explicit_selection: Option<String>,
    /// Selected provider name, if one is available.
    pub selected: Option<String>,
    /// Safe metadata for the selected catalog provider, when applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_provider: Option<DiscoveredSkillProvider>,
    /// Ordered names considered from explicit selection and manifest binding.
    pub considered: Vec<String>,
    /// Provider origins not supplied through an explicit catalog input.
    pub unavailable_sources: Vec<String>,
}

/// A filesystem-scoped workspace error.
#[derive(Debug)]
pub enum WorkspaceError {
    /// No ancestor contains a JACQUES manifest.
    ManifestNotFound {
        /// Start directory that was searched.
        start: PathBuf,
    },
    /// A required filesystem operation failed.
    Io {
        /// Path involved in the operation.
        path: PathBuf,
        /// Underlying error text.
        message: String,
    },
    /// A manifest-declared file resolves outside the workspace root.
    PathOutsideRoot {
        /// Lexical path declared by the manifest.
        path: PathBuf,
        /// Canonical workspace root that bounds the operation.
        root: PathBuf,
    },
    /// The caller requested manifest-dependent data before the manifest parsed.
    ManifestUnavailable,
    /// The local graph declaration or one of its declared roots was unsafe or unavailable.
    WorkspaceGraphUnavailable,
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManifestNotFound { start } => {
                write!(
                    formatter,
                    "no {MANIFEST_FILE_NAME} found from {}",
                    start.display()
                )
            }
            Self::Io { path, message } => write!(formatter, "{}: {message}", path.display()),
            Self::PathOutsideRoot { path, root } => write!(
                formatter,
                "declared path {} resolves outside workspace root {}",
                path.display(),
                root.display()
            ),
            Self::ManifestUnavailable => {
                formatter.write_str("workspace manifest is unavailable because parsing failed")
            }
            Self::WorkspaceGraphUnavailable => {
                formatter.write_str("workspace graph is unavailable or unsafe")
            }
        }
    }
}

impl Error for WorkspaceError {}

/// Finds the nearest ancestor containing a JACQUES manifest.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestNotFound`] when no ancestor of `start`
/// contains `jacques.yaml`.
pub fn discover_workspace(start: impl AsRef<Path>) -> Result<PathBuf, WorkspaceError> {
    let start = start.as_ref();
    let mut directory = if start.is_file() {
        start.parent().map(Path::to_path_buf)
    } else {
        Some(start.to_path_buf())
    }
    .ok_or_else(|| WorkspaceError::ManifestNotFound {
        start: start.to_path_buf(),
    })?;

    loop {
        if directory.join(MANIFEST_FILE_NAME).is_file() {
            return Ok(directory);
        }
        let Some(parent) = directory.parent() else {
            return Err(WorkspaceError::ManifestNotFound {
                start: start.to_path_buf(),
            });
        };
        if parent == directory {
            return Err(WorkspaceError::ManifestNotFound {
                start: start.to_path_buf(),
            });
        }
        directory = parent.to_path_buf();
    }
}

/// Reads and validates the nearest JACQUES workspace manifest.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestNotFound`] when discovery fails or
/// [`WorkspaceError::Io`] when the discovered manifest cannot be read.
pub fn load_workspace(start: impl AsRef<Path>) -> Result<Workspace, WorkspaceError> {
    let root = discover_workspace(start)?;
    let manifest_path = root.join(MANIFEST_FILE_NAME);
    let manifest_source =
        fs::read_to_string(&manifest_path).map_err(|error| WorkspaceError::Io {
            path: manifest_path.clone(),
            message: error.to_string(),
        })?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);

    Ok(Workspace {
        root,
        manifest_path,
        manifest_source,
        manifest_validation,
    })
}

/// Resolves the explicit local workspace graph through no-follow directory checks.
///
/// This route deliberately does not discover sibling repositories, follow
/// package links, or resolve remote systems. Every declared repository and
/// system root must be a real directory beneath the pinned workspace root.
///
/// # Errors
///
/// Returns [`WorkspaceError::WorkspaceGraphUnavailable`] when the root,
/// manifest, graph declaration, or a declared local directory is unsafe.
pub fn load_workspace_graph(
    start: impl AsRef<Path>,
) -> Result<LoadedWorkspaceGraph, WorkspaceError> {
    let workspace = load_workspace(start)?;
    let reader = ReadOnlyWorkspace::open(&workspace.root)
        .map_err(|_| WorkspaceError::WorkspaceGraphUnavailable)?;
    let source = reader
        .read_relative_utf8(MANIFEST_FILE_NAME, WORKSPACE_GRAPH_MANIFEST_MAX_BYTES)
        .map_err(|_| WorkspaceError::WorkspaceGraphUnavailable)?;
    let manifest_validation = validate_manifest_yaml(&source);
    if !manifest_validation.is_valid() {
        return Err(WorkspaceError::WorkspaceGraphUnavailable);
    }
    let manifest = manifest_validation
        .manifest
        .ok_or(WorkspaceError::WorkspaceGraphUnavailable)?;
    let graph = resolve_workspace_graph(&manifest)
        .graph
        .ok_or(WorkspaceError::WorkspaceGraphUnavailable)?;

    require_workspace_graph_roots(&reader, &manifest, &graph)
        .map_err(|_| WorkspaceError::WorkspaceGraphUnavailable)?;

    Ok(LoadedWorkspaceGraph {
        root: workspace.root,
        graph,
    })
}

/// Verifies every declared local graph and surface root through one pinned,
/// no-follow workspace reader.
///
/// The caller supplies already-validated manifest and graph values so it can
/// bind those declarations without rediscovering the workspace or reopening
/// its manifest. No directory contents are listed or read.
///
/// # Errors
///
/// Returns an error when any declared local root is unsafe, missing, a
/// symbolic link, or not a directory.
pub fn require_workspace_graph_roots(
    reader: &ReadOnlyWorkspace,
    manifest: &JacquesManifest,
    graph: &WorkspaceGraph,
) -> Result<(), String> {
    let mut roots = BTreeSet::new();
    roots.extend(
        graph
            .repositories
            .iter()
            .map(|repository| repository.path.as_str()),
    );
    roots.extend(graph.systems.iter().map(|system| system.path.as_str()));
    roots.extend(
        manifest
            .surfaces
            .iter()
            .map(|surface| surface.path.as_str()),
    );
    for root in roots {
        reader.require_relative_directory(root)?;
    }
    Ok(())
}

/// Discovers only repository-local skills beneath the fixed `skills/` directory.
///
/// User-installed, bundled, and arbitrary host paths are intentionally not
/// inspected. Missing descriptors are valid: the `SKILL.md` directory name and
/// H1 remain an ordinary usable skill identity and description.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestUnavailable`] when the manifest is not
/// usable, or [`WorkspaceError::Io`] / [`WorkspaceError::PathOutsideRoot`] for
/// a local filesystem failure or escaping symlink.
pub fn discover_repository_skills(workspace: &Workspace) -> Result<SkillDiscovery, WorkspaceError> {
    if !workspace.manifest_validation.is_valid() {
        return Err(WorkspaceError::ManifestUnavailable);
    }
    let bindings = manifest_skill_bindings(workspace)?;
    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let skills_root = workspace.root.join(SKILLS_DIRECTORY_NAME);
    if !skills_root.exists() {
        return Ok(SkillDiscovery {
            skills: Vec::new(),
            catalog_providers: Vec::new(),
            bindings,
            unavailable_sources: unavailable_skill_sources(),
        });
    }
    let canonical_skills_root =
        fs::canonicalize(&skills_root).map_err(|error| WorkspaceError::Io {
            path: skills_root.clone(),
            message: error.to_string(),
        })?;
    if !canonical_skills_root.starts_with(&canonical_root) {
        return Err(WorkspaceError::PathOutsideRoot {
            path: skills_root,
            root: canonical_root,
        });
    }
    let skills = discover_skills_in_directory(&canonical_root, &canonical_skills_root)?;
    Ok(SkillDiscovery {
        skills,
        catalog_providers: Vec::new(),
        bindings,
        unavailable_sources: unavailable_skill_sources(),
    })
}

fn discover_skills_in_directory(
    root: &Path,
    skills_root: &Path,
) -> Result<Vec<DiscoveredSkill>, WorkspaceError> {
    let entries = fs::read_dir(skills_root).map_err(|error| WorkspaceError::Io {
        path: skills_root.to_path_buf(),
        message: error.to_string(),
    })?;
    let mut skills = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| WorkspaceError::Io {
            path: skills_root.to_path_buf(),
            message: error.to_string(),
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let file_type = entry.file_type().map_err(|error| WorkspaceError::Io {
            path: entry.path(),
            message: error.to_string(),
        })?;
        if file_type.is_symlink() {
            let canonical_entry = bounded_canonical_path(root, &entry.path())?;
            if !canonical_entry.is_dir() {
                continue;
            }
        }
        if !file_type.is_dir() && !file_type.is_symlink() {
            continue;
        }
        let skill_file = entry.path().join("SKILL.md");
        if !skill_file.is_file() {
            continue;
        }
        let canonical_skill = bounded_canonical_path(root, &skill_file)?;
        let source = fs::read_to_string(&canonical_skill).map_err(|error| WorkspaceError::Io {
            path: canonical_skill.clone(),
            message: error.to_string(),
        })?;
        let descriptor_file = entry.path().join(SKILL_DESCRIPTOR_FILE_NAME);
        let (descriptor_path, descriptor, report) = if descriptor_file.exists() {
            let canonical_descriptor = bounded_canonical_path(root, &descriptor_file)?;
            let descriptor_source =
                fs::read_to_string(&canonical_descriptor).map_err(|error| WorkspaceError::Io {
                    path: canonical_descriptor.clone(),
                    message: error.to_string(),
                })?;
            let validation = validate_skill_descriptor_yaml(&descriptor_source);
            let mut report = validation.report;
            let descriptor = validation.descriptor.filter(|value| value.skill == name);
            if descriptor.is_none() && report.is_valid() {
                report = ValidationReport::new(vec![Diagnostic::new(
                    "JACQUES-SKILL-008",
                    Severity::Error,
                    format!(
                        "Descriptor skill name does not match repository-local directory '{name}'."
                    ),
                    Some(SourceLocation::with_path(
                        relative_path(root, &canonical_descriptor),
                        1,
                        1,
                    )),
                )]);
            }
            (
                Some(relative_path(root, &canonical_descriptor)),
                descriptor,
                report,
            )
        } else {
            (None, None, ValidationReport::new(Vec::new()))
        };
        skills.push(DiscoveredSkill {
            name,
            skill_path: relative_path(root, &canonical_skill),
            description: skill_description(&source),
            descriptor_path,
            descriptor,
            report,
        });
    }
    skills.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(skills)
}

fn manifest_skill_bindings(
    workspace: &Workspace,
) -> Result<std::collections::BTreeMap<String, jacques_types::SkillBinding>, WorkspaceError> {
    workspace
        .manifest()
        .map(|manifest| manifest.skills.bindings.clone())
        .ok_or(WorkspaceError::ManifestUnavailable)
}

/// Resolves a provider using only explicit local selection, manifest bindings,
/// and repository-local descriptor capabilities.
///
/// The output explicitly records the required user-level and bundled sources
/// that this safe local slice does not inspect.
///
/// # Errors
///
/// Returns the same workspace and bounded-filesystem errors as
/// [`discover_repository_skills`].
pub fn resolve_repository_skill(
    workspace: &Workspace,
    capability: &str,
    explicit_selection: Option<&str>,
) -> Result<SkillResolution, WorkspaceError> {
    let discovery = discover_repository_skills(workspace)?;
    let mut considered = Vec::new();
    let mut selected = None;
    if let Some(explicit) = explicit_selection {
        considered.push(explicit.to_owned());
        if discovery.skills.iter().any(|skill| skill.name == explicit) {
            selected = Some(explicit.to_owned());
        }
    }
    if selected.is_none() {
        if let Some(binding) = discovery.bindings.get(capability) {
            for candidate in binding.prefer.iter().chain(&binding.fallback) {
                considered.push(candidate.clone());
                if discovery
                    .skills
                    .iter()
                    .any(|skill| skill.name == *candidate)
                {
                    selected = Some(candidate.clone());
                    break;
                }
            }
        }
    }
    if selected.is_none() {
        for skill in &discovery.skills {
            if skill.descriptor.as_ref().is_some_and(|descriptor| {
                descriptor
                    .provides
                    .iter()
                    .any(|provided| provided == capability)
            }) {
                considered.push(skill.name.clone());
                selected = Some(skill.name.clone());
                break;
            }
        }
    }
    Ok(SkillResolution {
        capability: capability.to_owned(),
        explicit_selection: explicit_selection.map(str::to_owned),
        selected,
        selected_provider: None,
        considered,
        unavailable_sources: discovery.unavailable_sources,
    })
}

/// Discovers repository-local skills plus providers named in explicit catalog files.
///
/// This route never scans home directories, host installations, or bundled directories. Every
/// external file is read through a separate no-follow [`ReadOnlyWorkspace`] rooted at the
/// caller-named catalog file's parent directory. This v1 secure route is currently available on
/// Unix only; unsupported hosts refuse the catalog rather than use weaker path handling.
/// Cataloged `SKILL.md` and descriptor bytes must match their declared SHA-256 digests before any
/// safe metadata is returned.
///
/// # Errors
///
/// Returns a sanitized catalog error if any explicit catalog or its declared content is unsafe,
/// unavailable, invalid, or digest-mismatched. It does not return partial catalog results.
pub fn discover_skills_with_catalogs(
    workspace: &Workspace,
    catalog_requests: &[SkillProviderCatalogRequest],
) -> Result<SkillDiscovery, SkillProviderCatalogError> {
    let mut discovery = discover_repository_skills(workspace)?;
    let (providers, configured_origins) = load_catalog_providers(catalog_requests)?;
    discovery.catalog_providers = providers;
    discovery.unavailable_sources = unavailable_skill_sources_for(&configured_origins);
    Ok(discovery)
}

/// Resolves one capability across repository-local and explicitly cataloged providers.
///
/// Selection is descriptive only: it neither executes a skill nor grants mutation authority.
/// The ordered policy is explicit selection, manifest binding, then capability discovery by
/// repository, workspace, user, bundled, and fallback provenance. A declared host mismatch
/// makes a provider ineligible.
///
/// # Errors
///
/// Returns the same bounded workspace errors as local discovery and a sanitized catalog error if
/// an explicit catalog input fails validation or byte verification.
pub fn resolve_skill_with_catalogs(
    workspace: &Workspace,
    capability: &str,
    explicit_selection: Option<&str>,
    host: &str,
    catalog_requests: &[SkillProviderCatalogRequest],
) -> Result<SkillResolution, SkillProviderCatalogError> {
    let discovery = discover_skills_with_catalogs(workspace, catalog_requests)?;
    let mut considered = Vec::new();
    let mut selected = None;

    if let Some(explicit) = explicit_selection {
        considered.push(explicit.to_owned());
        selected = find_named_skill_provider(&discovery, explicit, host);
    }
    if selected.is_none() {
        if let Some(binding) = discovery.bindings.get(capability) {
            for candidate in binding.prefer.iter().chain(&binding.fallback) {
                considered.push(candidate.clone());
                if let Some(provider) = find_named_skill_provider(&discovery, candidate, host) {
                    selected = Some(provider);
                    break;
                }
            }
        }
    }
    if selected.is_none() {
        selected = find_capability_skill_provider(&discovery, capability, host, &mut considered);
    }

    let (selected, selected_provider) =
        selected.map_or((None, None), |(name, provider)| (Some(name), provider));
    Ok(SkillResolution {
        capability: capability.to_owned(),
        explicit_selection: explicit_selection.map(str::to_owned),
        selected,
        selected_provider,
        considered,
        unavailable_sources: discovery.unavailable_sources,
    })
}

const MAXIMUM_SKILL_PROVIDER_CATALOG_BYTES: usize = 256 * 1024;
const MAXIMUM_SKILL_PROVIDER_FILE_BYTES: usize = 1024 * 1024;

fn load_catalog_providers(
    catalog_requests: &[SkillProviderCatalogRequest],
) -> Result<(Vec<DiscoveredSkillProvider>, BTreeSet<SkillProviderOrigin>), SkillProviderCatalogError>
{
    let mut providers = Vec::new();
    let mut configured_origins = BTreeSet::new();
    let mut identities = BTreeSet::new();

    for request in catalog_requests {
        let read_only = ReadOnlyWorkspace::open(&request.root)
            .map_err(|_| SkillProviderCatalogError::Invalid)?;
        let catalog_source = read_only
            .read_relative_utf8(&request.catalog_path, MAXIMUM_SKILL_PROVIDER_CATALOG_BYTES)
            .map_err(|_| SkillProviderCatalogError::Invalid)?;
        let catalog_validation = validate_skill_provider_catalog_yaml(&catalog_source);
        if !catalog_validation.is_valid() {
            return Err(SkillProviderCatalogError::Invalid);
        }
        let catalog = catalog_validation
            .catalog
            .expect("a valid provider catalog must retain its typed catalog");

        for entry in catalog.providers {
            let origin = SkillProviderOrigin::from_catalog_source(entry.source);
            let skill_bytes = read_only
                .read_relative_bytes(&entry.skill_path, MAXIMUM_SKILL_PROVIDER_FILE_BYTES)
                .map_err(|_| SkillProviderCatalogError::Invalid)?;
            if !catalog_digest_matches(&skill_bytes, &entry.skill_sha256) {
                return Err(SkillProviderCatalogError::Invalid);
            }
            let skill_source =
                String::from_utf8(skill_bytes).map_err(|_| SkillProviderCatalogError::Invalid)?;
            let descriptor_bytes = read_only
                .read_relative_bytes(&entry.descriptor_path, MAXIMUM_SKILL_PROVIDER_FILE_BYTES)
                .map_err(|_| SkillProviderCatalogError::Invalid)?;
            if !catalog_digest_matches(&descriptor_bytes, &entry.descriptor_sha256) {
                return Err(SkillProviderCatalogError::Invalid);
            }
            let descriptor_source = String::from_utf8(descriptor_bytes)
                .map_err(|_| SkillProviderCatalogError::Invalid)?;
            let descriptor_validation = validate_skill_descriptor_yaml(&descriptor_source);
            if !descriptor_validation.is_valid() {
                return Err(SkillProviderCatalogError::Invalid);
            }
            let descriptor = descriptor_validation
                .descriptor
                .expect("a valid skill descriptor must retain its typed descriptor");
            if descriptor.skill != entry.skill || !identities.insert((origin, entry.skill.clone()))
            {
                return Err(SkillProviderCatalogError::Invalid);
            }
            configured_origins.insert(origin);
            providers.push(DiscoveredSkillProvider {
                name: entry.skill,
                origin,
                description: skill_description(&skill_source),
                provides: descriptor.provides,
                mutates_repository: descriptor.mutates_repository,
                supported_hosts: descriptor.supported_hosts,
            });
        }
    }
    Ok((providers, configured_origins))
}

fn catalog_digest_matches(bytes: &[u8], expected: &str) -> bool {
    content_digest(bytes).strip_prefix("sha256:") == Some(expected)
}

fn find_named_skill_provider(
    discovery: &SkillDiscovery,
    name: &str,
    host: &str,
) -> Option<(String, Option<DiscoveredSkillProvider>)> {
    if discovery.skills.iter().any(|skill| {
        skill.name == name
            && skill.descriptor.as_ref().is_none_or(|descriptor| {
                descriptor_supports_host(&descriptor.supported_hosts, host)
            })
    }) {
        return Some((name.to_owned(), None));
    }
    sorted_catalog_providers(discovery)
        .into_iter()
        .find(|provider| {
            provider.name == name && descriptor_supports_host(&provider.supported_hosts, host)
        })
        .cloned()
        .map(|provider| (provider.name.clone(), Some(provider)))
}

fn find_capability_skill_provider(
    discovery: &SkillDiscovery,
    capability: &str,
    host: &str,
    considered: &mut Vec<String>,
) -> Option<(String, Option<DiscoveredSkillProvider>)> {
    for skill in &discovery.skills {
        if skill.descriptor.as_ref().is_some_and(|descriptor| {
            descriptor
                .provides
                .iter()
                .any(|provided| provided == capability)
                && descriptor_supports_host(&descriptor.supported_hosts, host)
        }) {
            considered.push(skill.name.clone());
            return Some((skill.name.clone(), None));
        }
    }
    for provider in sorted_catalog_providers(discovery) {
        if provider
            .provides
            .iter()
            .any(|provided| provided == capability)
            && descriptor_supports_host(&provider.supported_hosts, host)
        {
            considered.push(provider.name.clone());
            return Some((provider.name.clone(), Some(provider.clone())));
        }
    }
    None
}

fn sorted_catalog_providers(discovery: &SkillDiscovery) -> Vec<&DiscoveredSkillProvider> {
    let mut providers = discovery.catalog_providers.iter().collect::<Vec<_>>();
    providers.sort_by_key(|provider| provider.origin.precedence());
    providers
}

fn descriptor_supports_host(supported_hosts: &[String], host: &str) -> bool {
    supported_hosts.is_empty() || supported_hosts.iter().any(|supported| supported == host)
}

fn bounded_canonical_path(root: &Path, path: &Path) -> Result<PathBuf, WorkspaceError> {
    let canonical_path = fs::canonicalize(path).map_err(|error| WorkspaceError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    if !canonical_path.starts_with(root) {
        return Err(WorkspaceError::PathOutsideRoot {
            path: path.to_path_buf(),
            root: root.to_path_buf(),
        });
    }
    Ok(canonical_path)
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn skill_description(source: &str) -> Option<String> {
    source.lines().find_map(|line| {
        line.strip_prefix("# ")
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(str::to_owned)
    })
}

fn unavailable_skill_sources() -> Vec<String> {
    vec![
        "user-installed-skills:not-inspected".to_owned(),
        "bundled-first-party-skills:not-configured".to_owned(),
        "generic-first-party-fallback:not-configured".to_owned(),
    ]
}

fn unavailable_skill_sources_for(
    configured_origins: &BTreeSet<SkillProviderOrigin>,
) -> Vec<String> {
    if configured_origins.is_empty() {
        return unavailable_skill_sources();
    }
    [
        SkillProviderOrigin::Workspace,
        SkillProviderOrigin::User,
        SkillProviderOrigin::Bundled,
        SkillProviderOrigin::Fallback,
    ]
    .into_iter()
    .filter(|origin| !configured_origins.contains(origin))
    .filter_map(SkillProviderOrigin::unavailable_source)
    .map(str::to_owned)
    .collect()
}

/// Reads declared DESIGN.md entry points only after manifest validation succeeds.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestUnavailable`] when the manifest has a
/// blocking diagnostic, [`WorkspaceError::PathOutsideRoot`] when a declared
/// document escapes the canonical workspace root, or [`WorkspaceError::Io`]
/// when a declared document cannot be read.
pub fn read_design_documents(workspace: &Workspace) -> Result<Vec<DesignDocument>, WorkspaceError> {
    if !workspace.manifest_validation.is_valid() {
        return Err(WorkspaceError::ManifestUnavailable);
    }
    let manifest = workspace
        .manifest()
        .ok_or(WorkspaceError::ManifestUnavailable)?;
    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    manifest
        .design
        .entry_points
        .iter()
        .map(|relative_path| {
            let path = workspace.root.join(relative_path);
            let canonical_path = fs::canonicalize(&path).map_err(|error| WorkspaceError::Io {
                path: path.clone(),
                message: error.to_string(),
            })?;
            if !canonical_path.starts_with(&canonical_root) {
                return Err(WorkspaceError::PathOutsideRoot {
                    path,
                    root: canonical_root.clone(),
                });
            }
            let source =
                fs::read_to_string(&canonical_path).map_err(|error| WorkspaceError::Io {
                    path: canonical_path.clone(),
                    message: error.to_string(),
                })?;
            Ok(DesignDocument {
                relative_path: relative_path.clone(),
                path: canonical_path,
                source,
            })
        })
        .collect()
}

/// Reads the optional manifest-declared presentation registry.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestUnavailable`] when the manifest has a
/// blocking diagnostic, [`WorkspaceError::PathOutsideRoot`] when the registry
/// escapes the canonical workspace root, or [`WorkspaceError::Io`] when the
/// registry cannot be read.
pub fn read_presentation_registry(
    workspace: &Workspace,
) -> Result<Option<RegistryDocument>, WorkspaceError> {
    if !workspace.manifest_validation.is_valid() {
        return Err(WorkspaceError::ManifestUnavailable);
    }
    let manifest = workspace
        .manifest()
        .ok_or(WorkspaceError::ManifestUnavailable)?;
    let Some(relative_path) = &manifest.design.registry else {
        return Ok(None);
    };

    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let path = workspace.root.join(relative_path);
    let canonical_path = fs::canonicalize(&path).map_err(|error| WorkspaceError::Io {
        path: path.clone(),
        message: error.to_string(),
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(WorkspaceError::PathOutsideRoot {
            path,
            root: canonical_root,
        });
    }
    let source = fs::read_to_string(&canonical_path).map_err(|error| WorkspaceError::Io {
        path: canonical_path.clone(),
        message: error.to_string(),
    })?;

    Ok(Some(RegistryDocument {
        relative_path: relative_path.clone(),
        path: canonical_path,
        source,
    }))
}

/// Reads the fixed workspace-root generated lockfile after manifest validation.
///
/// # Errors
///
/// Returns [`WorkspaceError::ManifestUnavailable`] when the manifest has a
/// blocking diagnostic, [`WorkspaceError::PathOutsideRoot`] when the fixed
/// lockfile path resolves outside the workspace root, or [`WorkspaceError::Io`]
/// when the lockfile cannot be read.
pub fn read_lockfile_document(workspace: &Workspace) -> Result<LockfileDocument, WorkspaceError> {
    if !workspace.manifest_validation.is_valid() {
        return Err(WorkspaceError::ManifestUnavailable);
    }

    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let path = workspace.root.join(LOCKFILE_FILE_NAME);
    let canonical_path = fs::canonicalize(&path).map_err(|error| WorkspaceError::Io {
        path: path.clone(),
        message: error.to_string(),
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(WorkspaceError::PathOutsideRoot {
            path,
            root: canonical_root,
        });
    }
    let source = fs::read_to_string(&canonical_path).map_err(|error| WorkspaceError::Io {
        path: canonical_path.clone(),
        message: error.to_string(),
    })?;

    Ok(LockfileDocument {
        path: canonical_path,
        source,
    })
}

/// Plans a replacement of one declared DESIGN.md document without writing it.
///
/// The runtime only reads the manifest-declared target and then delegates all
/// changeset construction and proposed-content validation to the pure core.
#[must_use]
pub fn plan_design_replace(
    workspace: &Workspace,
    request: &DesignReplaceRequest,
) -> OperationEnvelope {
    let refreshed = match refresh_workspace(workspace) {
        Ok(refreshed) => refreshed,
        Err(error) => {
            return invalid_operation(
                OperationName::Plan,
                vec![runtime_diagnostic(
                    "JACQUES-PLAN-003",
                    format!("Could not reload jacques.yaml before planning: {error}"),
                    "jacques.yaml",
                    "Planning must bind the reviewed mutation to the current valid workspace manifest.",
                    "Resolve the workspace manifest read problem and create a new plan.",
                )],
            );
        }
    };
    let Some(manifest) = valid_manifest_or_none(&refreshed) else {
        return invalid_operation(
            OperationName::Plan,
            manifest_diagnostics_for_operation(&refreshed, "jacques.yaml", OperationName::Plan),
        );
    };
    let manifest_digest = content_digest(refreshed.manifest_source.as_bytes());

    if !manifest
        .design
        .entry_points
        .iter()
        .any(|path| path == &request.path)
    {
        return plan_replace_design_document(manifest, &manifest_digest, None, request);
    }

    let source = match read_applyable_design_document(&refreshed, &request.path) {
        Ok(source) => source,
        Err(error) => {
            return invalid_operation(
                OperationName::Plan,
                vec![runtime_diagnostic(
                    "JACQUES-PLAN-004",
                    format!(
                        "Declared design entry point '{}' could not be read for planning: {error}",
                        request.path
                    ),
                    &request.path,
                    "A plan needs the exact current declared document before it can create a drift-detecting precondition.",
                    "Resolve the workspace path or document-read problem and create a new plan.",
                )],
            );
        }
    };
    let current = DesignDocumentSnapshot {
        path: request.path.clone(),
        contents: source,
    };
    plan_replace_design_document(manifest, &manifest_digest, Some(&current), request)
}

/// Applies the exact first-slice scoped design replacement described by a plan.
///
/// This is not a generic file-write entry point. It accepts only a valid,
/// one-file replacement plan for a manifest-declared DESIGN.md entry point.
/// It holds a worktree-local lock, checks source drift, writes through a
/// same-directory temporary file, and verifies the final digest.
#[must_use]
pub fn apply_design_replace(workspace: &Workspace, changeset: &ChangeSet) -> OperationEnvelope {
    let changeset_report = validate_design_replace_changeset(changeset);
    if !changeset_report.is_valid() {
        return invalid_operation(
            OperationName::Apply,
            changeset_report.diagnostics().to_vec(),
        );
    }
    #[cfg(unix)]
    {
        apply_design_replace_on_unix(workspace, changeset, None)
    }

    #[cfg(not(unix))]
    {
        let operation = &changeset.operations[0];
        invalid_operation(
            OperationName::Apply,
            vec![runtime_diagnostic(
                "JACQUES-APPLY-001",
                "This host does not yet provide descriptor-relative scoped apply support.",
                &operation.path,
                "The first mutation route must keep its workspace boundary race-resistant.",
                "Create or review the plan on a supported Unix host; cross-platform secure replacement is tracked separately.",
            )],
        )
    }
}

/// Applies a review-bound plan while rechecking its optional registry binding under the apply lock.
#[must_use]
pub fn apply_review_bound_design_replace(
    workspace: ReadOnlyWorkspace,
    changeset: &ChangeSet,
    registry: Option<&ChangePlanMaterial>,
) -> OperationEnvelope {
    let changeset_report = validate_design_replace_changeset(changeset);
    if !changeset_report.is_valid() {
        return invalid_operation(
            OperationName::Apply,
            changeset_report.diagnostics().to_vec(),
        );
    }
    #[cfg(unix)]
    {
        match workspace.into_secure_workspace() {
            Ok(workspace) => {
                apply_design_replace_with_secure_workspace(&workspace, changeset, registry)
            }
            Err(_) => invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-001",
                    "Could not upgrade the opened workspace to a safe mutation boundary.",
                    &changeset.operations[0].path,
                    "Reviewed apply must remain bound to one owned workspace descriptor.",
                    "Restore secure workspace ownership and create a fresh plan.",
                )],
            ),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = registry;
        let _ = workspace;
        invalid_operation(
            OperationName::Apply,
            vec![runtime_diagnostic(
                "JACQUES-APPLY-001",
                "This host does not provide descriptor-relative reviewed apply support.",
                &changeset.operations[0].path,
                "Reviewed apply must remain bound to one opened workspace descriptor.",
                "Create or review the plan on a supported Unix host.",
            )],
        )
    }
}

/// Persists a canonical review-bound plan only in the runtime-owned private
/// state directory. This is deliberately not a generic write API.
///
/// # Errors
///
/// Returns a sanitized failure category when the workspace cannot provide the
/// descriptor-relative private artifact store.
pub fn persist_review_bound_change_plan(
    workspace: ReadOnlyWorkspace,
    plan: &ChangePlan,
) -> Result<Artifact, String> {
    let bytes =
        serde_json::to_vec(plan).map_err(|_| "reviewed plan could not serialize".to_owned())?;
    #[cfg(unix)]
    {
        let secure_workspace = workspace
            .into_secure_workspace()
            .map_err(|_| "private reviewed plan store is unavailable".to_owned())?;
        let path = secure_workspace
            .persist_review_plan(&plan.id, &bytes)
            .map_err(|_| "private reviewed plan store is unavailable".to_owned())?;
        Ok(Artifact {
            id: plan.id.clone(),
            kind: "jacques-change-plan".to_owned(),
            path: Some(path),
            digest: Some(content_digest(&bytes)),
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (workspace, bytes);
        Err("private reviewed plan storage is unsupported on this host".to_owned())
    }
}

/// Loads only a canonical runtime-owned reviewed plan from the pinned workspace.
/// The caller-controlled path must exactly match the canonical private plan location and the
/// stored bytes must be the canonical serialization of the content-addressed plan.
///
/// # Errors
///
/// Returns a sanitized error when the path is not private and canonical, a no-follow read fails,
/// or the stored bytes do not deserialize and reserialize as the exact content-addressed plan.
pub fn load_review_bound_change_plan(
    workspace: &ReadOnlyWorkspace,
    plan_path: &str,
) -> Result<(ChangePlan, Vec<u8>), String> {
    let expected_prefix = ".jacques/plans/";
    let expected_suffix = ".json";
    let Some(file_digest) = plan_path
        .strip_prefix(expected_prefix)
        .and_then(|value| value.strip_suffix(expected_suffix))
    else {
        return Err("reviewed plan path is invalid".to_owned());
    };
    if file_digest.len() != 64 || !file_digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("reviewed plan path is invalid".to_owned());
    }
    let bytes = workspace.read_relative_bytes(plan_path, 16 * 1024 * 1024)?;
    let plan: ChangePlan =
        serde_json::from_slice(&bytes).map_err(|_| "reviewed plan is invalid".to_owned())?;
    if !validate_review_bound_change_plan(&plan).is_valid()
        || plan.id.strip_prefix("sha256:") != Some(file_digest)
        || serde_json::to_vec(&plan).map_err(|_| "reviewed plan is invalid".to_owned())? != bytes
    {
        return Err("reviewed plan is invalid".to_owned());
    }
    Ok((plan, bytes))
}

const MIGRATION_PLAN_INPUT_MAX: usize = 16 * 1024 * 1024;

/// Builds one v1.0-to-v1.1 migration plan from an already pinned workspace.
///
/// This route reads only the fixed legacy manifest and lockfile, then only the
/// registry and brand inputs declared by the caller-supplied target manifest.
/// Every live read is descriptor-relative and no-follow. The fixed source
/// manifest and lockfile plus every target-declared registry/brand input must
/// match the supplied structural inputs exactly before the pure core planner
/// is called. `sourceRegistry` is deliberately historical validation material
/// for the v1 lockfile and is not reopened from the live workspace: the
/// migration does not write a registry, so a current target registry may have
/// superseded the registry captured by the old lockfile. It never writes or
/// derives target content.
#[must_use]
pub fn build_descriptor_bound_v1_0_to_v1_1_migration_plan(
    workspace: &ReadOnlyWorkspace,
    request: &MigrationRequest,
) -> MigrationPlanValidation {
    let Some(inputs) = request.structural_v1_1.as_ref() else {
        return migration_runtime_refusal(
            "JACQUES-MIGRATION-RUNTIME-001",
            "Structural migration inputs are required for descriptor-bound planning.",
            "jacques.yaml",
        );
    };
    let Ok(source_manifest) =
        workspace.read_relative_utf8(MANIFEST_FILE_NAME, MIGRATION_PLAN_INPUT_MAX)
    else {
        return migration_runtime_refusal(
            "JACQUES-MIGRATION-RUNTIME-002",
            "The fixed source manifest could not be reopened through the workspace boundary.",
            MANIFEST_FILE_NAME,
        );
    };
    if source_manifest != inputs.source_manifest.contents
        || content_digest(source_manifest.as_bytes()) != inputs.source_manifest.expected_digest
    {
        return migration_runtime_refusal(
            "JACQUES-MIGRATION-RUNTIME-003",
            "The live source manifest does not exactly match the structural migration input.",
            MANIFEST_FILE_NAME,
        );
    }
    let Ok(source_lockfile) =
        workspace.read_relative_utf8(LOCKFILE_FILE_NAME, MIGRATION_PLAN_INPUT_MAX)
    else {
        return migration_runtime_refusal(
            "JACQUES-MIGRATION-RUNTIME-002",
            "The fixed source lockfile could not be reopened through the workspace boundary.",
            LOCKFILE_FILE_NAME,
        );
    };
    if source_lockfile != request.source
        || content_digest(source_lockfile.as_bytes()) != request.expected_input_digest
    {
        return migration_runtime_refusal(
            "JACQUES-MIGRATION-RUNTIME-004",
            "The live source lockfile does not exactly match the migration request.",
            LOCKFILE_FILE_NAME,
        );
    }
    let target = validate_manifest_yaml(&inputs.target_manifest.contents).manifest;
    if let Some(target) = target {
        if let Some(path) = target.design.registry.as_deref() {
            if !migration_auxiliary_matches(workspace, inputs.registry.as_ref(), path) {
                return migration_runtime_refusal(
                    "JACQUES-MIGRATION-RUNTIME-005",
                    "The live target-declared presentation registry does not exactly match the structural migration input.",
                    path,
                );
            }
        }
        if let Some(path) = target.design.brand_snapshot.as_deref() {
            if !migration_auxiliary_matches(workspace, inputs.brand_snapshot.as_ref(), path) {
                return migration_runtime_refusal(
                    "JACQUES-MIGRATION-RUNTIME-006",
                    "The live target-declared brand snapshot does not exactly match the structural migration input.",
                    path,
                );
            }
        }
    }
    build_v1_0_to_v1_1_migration_plan(request)
}

fn migration_auxiliary_matches(
    workspace: &ReadOnlyWorkspace,
    input: Option<&jacques_core::MigrationInputDocument>,
    declared_path: &str,
) -> bool {
    let Some(input) = input else {
        return false;
    };
    if input.path != declared_path {
        return false;
    }
    let Ok(contents) = workspace.read_relative_utf8(declared_path, MIGRATION_PLAN_INPUT_MAX) else {
        return false;
    };
    contents == input.contents && content_digest(contents.as_bytes()) == input.expected_digest
}

fn migration_runtime_refusal(code: &str, message: &str, path: &str) -> MigrationPlanValidation {
    MigrationPlanValidation {
        plan: None,
        report: ValidationReport::new(vec![Diagnostic::new(
            code,
            Severity::Error,
            message,
            Some(SourceLocation::with_path(path, 1, 1)),
        )]),
    }
}

/// Persists a validated canonical migration plan in the runtime-owned private plan store.
///
/// # Errors
///
/// Returns a sanitized failure when the plan is invalid or private storage is unavailable.
pub fn persist_v1_0_to_v1_1_migration_plan(
    workspace: ReadOnlyWorkspace,
    plan: &MigrationPlanV1_0ToV1_1,
) -> Result<Artifact, String> {
    if !validate_v1_0_to_v1_1_migration_plan(plan).is_valid() {
        return Err("migration plan is invalid".to_owned());
    }
    let bytes =
        serde_json::to_vec(plan).map_err(|_| "migration plan could not serialize".to_owned())?;
    #[cfg(unix)]
    {
        let secure_workspace = workspace
            .into_secure_workspace()
            .map_err(|_| "private migration plan store is unavailable".to_owned())?;
        let path = secure_workspace
            .persist_review_plan(&plan.id, &bytes)
            .map_err(|_| "private migration plan store is unavailable".to_owned())?;
        Ok(Artifact {
            id: plan.id.clone(),
            kind: "jacques-migration-plan-v1-0-to-v1-1".to_owned(),
            path: Some(path),
            digest: Some(content_digest(&bytes)),
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (workspace, bytes);
        Err("private migration plan storage is unsupported on this host".to_owned())
    }
}

/// Loads only an exact canonical v1.0-to-v1.1 migration plan from private runtime state.
///
/// # Errors
///
/// Returns a sanitized error for an invalid path, unsafe read, noncanonical bytes, or invalid plan.
pub fn load_v1_0_to_v1_1_migration_plan(
    workspace: &ReadOnlyWorkspace,
    plan_path: &str,
) -> Result<(MigrationPlanV1_0ToV1_1, Vec<u8>), String> {
    let file_digest = private_migration_plan_digest(plan_path)?;
    let bytes = workspace.read_relative_bytes(plan_path, MIGRATION_PLAN_INPUT_MAX)?;
    let plan: MigrationPlanV1_0ToV1_1 =
        serde_json::from_slice(&bytes).map_err(|_| "migration plan is invalid".to_owned())?;
    if !validate_v1_0_to_v1_1_migration_plan(&plan).is_valid()
        || plan.id.strip_prefix("sha256:") != Some(file_digest)
        || serde_json::to_vec(&plan).map_err(|_| "migration plan is invalid".to_owned())? != bytes
    {
        return Err("migration plan is invalid".to_owned());
    }
    Ok((plan, bytes))
}

fn private_migration_plan_digest(plan_path: &str) -> Result<&str, String> {
    let Some(digest) = plan_path
        .strip_prefix(".jacques/plans/")
        .and_then(|value| value.strip_suffix(".json"))
    else {
        return Err("migration plan path is invalid".to_owned());
    };
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("migration plan path is invalid".to_owned());
    }
    Ok(digest)
}

#[cfg(unix)]
fn apply_design_replace_on_unix(
    workspace: &Workspace,
    changeset: &ChangeSet,
    registry: Option<&ChangePlanMaterial>,
) -> OperationEnvelope {
    let operation = &changeset.operations[0];
    let secure_workspace = match SecureWorkspace::open(&workspace.root) {
        Ok(secure_workspace) => secure_workspace,
        Err(error) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-001",
                    format!("Could not open a stable workspace directory descriptor: {error}"),
                    &operation.path,
                    "Apply must bind all filesystem mutations to one workspace directory descriptor.",
                    "Resolve the workspace path or filesystem problem and create a fresh plan.",
                )],
            );
        }
    };
    apply_design_replace_with_secure_workspace(&secure_workspace, changeset, registry)
}

#[cfg(unix)]
fn apply_design_replace_with_secure_workspace(
    secure_workspace: &SecureWorkspace,
    changeset: &ChangeSet,
    registry: Option<&ChangePlanMaterial>,
) -> OperationEnvelope {
    let operation = &changeset.operations[0];
    let _lock = match secure_workspace.acquire_apply_lock() {
        Ok(lock) => lock,
        Err(error) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-003",
                    format!("Could not acquire the worktree-local apply lock: {error}"),
                    &operation.path,
                    "Only one explicit apply may modify a workspace at a time.",
                    "Wait for the other apply to finish, then create or apply a fresh plan.",
                )],
            );
        }
    };
    apply_design_replace_with_locked_secure_workspace(secure_workspace, changeset, registry)
}

/// Applies a validated replacement while the caller owns the exact workspace apply lock.
///
/// This is private to the runtime so only a pinned descriptor and its lock can reach it.
#[cfg(unix)]
fn apply_design_replace_with_locked_secure_workspace(
    secure_workspace: &SecureWorkspace,
    changeset: &ChangeSet,
    registry: Option<&ChangePlanMaterial>,
) -> OperationEnvelope {
    let operation = &changeset.operations[0];
    match secure_workspace.recovery_required() {
        Ok(true) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-009",
                    "Recovery required before another apply.",
                    &operation.path,
                    "A prior bounded apply left a durable intent journal.",
                    "Run `jacques apply recover --workspace <dir> --json` before retrying.",
                )],
            );
        }
        Err(_) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-009",
                    "Recovery required: the durable recovery state is unavailable or unsafe.",
                    &operation.path,
                    "Apply must not proceed when recovery state cannot be inspected safely.",
                    "Inspect .jacques/recovery and resolve the conflict without overwriting files.",
                )],
            );
        }
        Ok(false) => {}
    }
    let manifest = match load_bound_apply_manifest(secure_workspace, changeset) {
        Ok(value) => value,
        Err(envelope) => return *envelope,
    };
    if let Some(registry) = registry {
        if manifest.design.registry.as_deref() != Some(registry.path.as_str())
            || !secure_workspace
                .read_relative_utf8(&registry.path)
                .is_ok_and(|v| content_digest(v.as_bytes()) == registry.sha256)
        {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-002",
                    "Review-bound presentation registry drifted.",
                    &registry.path,
                    "The registry must remain bound through the locked apply critical section.",
                    "Create a new reviewed plan.",
                )],
            );
        }
    }
    let mut target = match secure_workspace.open_existing_utf8_target(&operation.path) {
        Ok(target) => target,
        Err(error) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-001",
                    format!(
                        "Changeset target '{}' is not a safe in-workspace regular document: {error}",
                        operation.path
                    ),
                    &operation.path,
                    "Apply walks each target path component from a stable workspace descriptor without following symbolic links.",
                    "Restore a regular in-workspace document and create a fresh plan.",
                )],
            );
        }
    };
    match check_apply_precondition(changeset, &mut target) {
        Ok(None) => applied_operation(changeset, "unchanged", Vec::new(), true),
        Ok(Some(current)) => {
            persist_and_verify_design_replace(secure_workspace, changeset, &target, &current)
        }
        Err(envelope) => *envelope,
    }
}

#[cfg(unix)]
fn load_bound_apply_manifest(
    secure_workspace: &SecureWorkspace,
    changeset: &ChangeSet,
) -> Result<JacquesManifest, Box<OperationEnvelope>> {
    let operation = &changeset.operations[0];
    let manifest_source = secure_workspace
        .read_manifest_source(MANIFEST_FILE_NAME)
        .map_err(|error| {
            Box::new(invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-004",
                    format!("Could not read jacques.yaml from the locked workspace: {error}"),
                    "jacques.yaml",
                    "Apply must reload the manifest from the same workspace descriptor that bounds its target write.",
                    "Restore a regular readable jacques.yaml and create a fresh plan.",
                )],
            ))
        })?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Err(Box::new(invalid_operation(
            OperationName::Apply,
            manifest_diagnostics_for_validation(
                &manifest_validation,
                "jacques.yaml",
                OperationName::Apply,
            ),
        )));
    }
    let manifest = manifest_validation
        .manifest
        .expect("a valid manifest validation must retain its manifest");
    let current_manifest_digest = content_digest(manifest_source.as_bytes());
    if changeset.manifest_digest != current_manifest_digest {
        return Err(Box::new(invalid_operation(
            OperationName::Apply,
            vec![runtime_diagnostic(
                "JACQUES-APPLY-002",
                format!(
                    "Changeset manifest precondition drifted: expected {}, found {}.",
                    changeset.manifest_digest, current_manifest_digest
                ),
                "jacques.yaml",
                "The reviewed plan must remain bound to the exact manifest that declared its scope and policy.",
                "Review the current manifest and create a fresh plan.",
            )],
        )));
    }
    if !manifest
        .design
        .entry_points
        .iter()
        .any(|path| path == &operation.path)
    {
        return Err(Box::new(invalid_operation(
            OperationName::Apply,
            vec![runtime_diagnostic(
                "JACQUES-APPLY-005",
                format!(
                    "Changeset target '{}' is not a declared design.entryPoints path.",
                    operation.path
                ),
                &operation.path,
                "Apply may mutate only the exact manifest-declared document named by the reviewed plan.",
                "Create a fresh plan for a declared DESIGN.md entry point.",
            )],
        )));
    }
    if let Some(diagnostics) = apply_content_validation_diagnostics(&manifest, changeset) {
        return Err(Box::new(invalid_operation(
            OperationName::Apply,
            diagnostics,
        )));
    }
    Ok(manifest)
}

#[cfg(unix)]
fn check_apply_precondition(
    changeset: &ChangeSet,
    target: &mut secure_apply::SecureUtf8Target,
) -> Result<Option<Vec<u8>>, Box<OperationEnvelope>> {
    let operation = &changeset.operations[0];
    let current = match target.read_current() {
        Ok(contents) => contents,
        Err(error) => {
            return Err(Box::new(invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-004",
                    format!(
                        "Changeset target '{}' could not be read during apply: {error}",
                        operation.path
                    ),
                    &operation.path,
                    "Apply must verify the current bytes immediately before writing.",
                    "Resolve the local filesystem error and create a fresh plan.",
                )],
            )));
        }
    };
    let current_digest = content_digest(&current);
    if current_digest == operation.after_digest {
        return Ok(None);
    }

    let expected_digest = match &operation.before {
        jacques_types::FileState::Digest { sha256 } => sha256,
        jacques_types::FileState::Absent => {
            return Err(Box::new(invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-005",
                    "A design replacement plan cannot apply an absent-file precondition.",
                    &operation.path,
                    "This apply contract replaces an existing declared DESIGN.md document.",
                    "Create a fresh replacement plan from the current declared document.",
                )],
            )));
        }
    };
    if current_digest != *expected_digest {
        return Err(Box::new(invalid_operation(
            OperationName::Apply,
            vec![runtime_diagnostic(
                "JACQUES-APPLY-002",
                format!(
                    "Changeset precondition drifted for '{}': expected {}, found {}.",
                    operation.path, expected_digest, current_digest
                ),
                &operation.path,
                "The design document changed after this plan was reviewed, so apply must not overwrite it.",
                "Review the current document and create a fresh plan.",
            )],
        )));
    }
    Ok(Some(current))
}

#[cfg(unix)]
#[allow(clippy::too_many_lines)] // Ordered journal/rename/reverify protocol is intentionally linear for auditability.
fn persist_and_verify_design_replace(
    secure_workspace: &SecureWorkspace,
    changeset: &ChangeSet,
    target: &secure_apply::SecureUtf8Target,
    expected: &[u8],
) -> OperationEnvelope {
    let operation = &changeset.operations[0];
    let journal = match secure_workspace.begin_recovery(
        "design-replace",
        &changeset.id,
        &operation.path,
        operation.before.clone(),
        &operation.after_digest,
    ) {
        Ok(journal) => journal,
        Err(error) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-009",
                    format!(
                        "Recovery required or recovery journal could not be published: {error}"
                    ),
                    &operation.path,
                    "The durable intent must be available before a replacement can begin.",
                    "Run explicit recovery or resolve the recovery-state problem before retrying.",
                )],
            );
        }
    };
    let durability_warning = match target.replace_utf8_with_recovery(
        &operation.contents,
        expected,
        &journal,
    ) {
        Ok(warning) => warning,
        Err(secure_apply::Utf8TargetReplaceError::Drift) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-002",
                    format!(
                        "Changeset target '{}' changed immediately before atomic replacement.",
                        operation.path
                    ),
                    &operation.path,
                    "The reviewed document must remain byte-for-byte and identity-stable through the final replacement check.",
                    "Review the current document and create a fresh plan.",
                )],
            );
        }
        Err(secure_apply::Utf8TargetReplaceError::Io(error)) => {
            return invalid_operation(
                OperationName::Apply,
                vec![runtime_diagnostic(
                    "JACQUES-APPLY-004",
                    format!(
                        "Could not atomically replace changeset target '{}': {error}",
                        operation.path
                    ),
                    &operation.path,
                    "Apply writes through a temporary file and must verify the final bytes before reporting persistence.",
                    "Resolve the local filesystem error; the original document is retained when the replacement fails before rename.",
                )],
            );
        }
    };
    let verified = match target.read_replacement() {
        Ok(contents) => contents,
        Err(error) => {
            let mut diagnostics = durability_warning_diagnostic(operation, durability_warning)
                .into_iter()
                .collect::<Vec<_>>();
            diagnostics.push(
                Diagnostic::new(
                    "JACQUES-APPLY-008",
                    Severity::Warning,
                    format!(
                        "Changeset target '{}' was renamed into place but could not be re-read for verification: {error}",
                        operation.path
                    ),
                    Some(SourceLocation::with_path(&operation.path, 1, 1)),
                )
                .with_context(
                    "/changeset",
                    "The target may have changed; the runtime cannot safely report an unmodified state after a completed rename.",
                    "Inspect the target before continuing.",
                ),
            );
            return applied_operation(changeset, "changed-unverified", diagnostics, false);
        }
    };
    if content_digest(&verified) != operation.after_digest {
        let mut diagnostics = durability_warning_diagnostic(operation, durability_warning)
            .into_iter()
            .collect::<Vec<_>>();
        diagnostics.push(Diagnostic::new(
                "JACQUES-APPLY-008",
                Severity::Warning,
                format!(
                    "Changeset target '{}' was renamed into place but post-write verification found a different digest.",
                    operation.path
                ),
                Some(SourceLocation::with_path(&operation.path, 1, 1)),
            )
            .with_context(
                "/changeset",
                "The atomic replacement completed, but another local mutation may have changed the target before verification.",
                "Inspect the target before any further apply; create a fresh plan only after reconciling its contents.",
            ));
        return applied_operation(changeset, "changed-unverified", diagnostics, false);
    }
    if durability_warning.is_some() {
        return applied_operation(
            changeset,
            "changed-unreconciled",
            durability_warning_diagnostic(operation, durability_warning)
                .into_iter()
                .collect(),
            false,
        );
    }
    if let Err(error) = secure_apply::checkpoint_postverification() {
        return applied_operation(
            changeset,
            "changed-unreconciled",
            vec![runtime_diagnostic(
                "JACQUES-APPLY-009",
                format!("Synthetic interruption after verification: {error}"),
                &operation.path,
                "The durable journal intentionally remains for explicit reconciliation.",
                "Run recovery before another apply.",
            )],
            false,
        );
    }
    if let Err(error) = journal.complete() {
        return applied_operation(
            changeset,
            "changed-unreconciled",
            vec![runtime_diagnostic(
                "JACQUES-APPLY-009",
                format!("Replacement was verified but recovery journal cleanup failed: {error}"),
                &operation.path,
                "Rename is committed; explicit recovery must reconcile the durable journal.",
                "Run `jacques apply recover --workspace <dir> --json` before another apply.",
            )],
            false,
        );
    }

    applied_operation(
        changeset,
        "changed",
        durability_warning_diagnostic(operation, durability_warning)
            .into_iter()
            .collect(),
        true,
    )
}

fn valid_manifest_or_none(workspace: &Workspace) -> Option<&JacquesManifest> {
    workspace
        .manifest_validation
        .is_valid()
        .then(|| workspace.manifest())
        .flatten()
}

fn refresh_workspace(workspace: &Workspace) -> Result<Workspace, WorkspaceError> {
    let root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let manifest_path = root.join(MANIFEST_FILE_NAME);
    let metadata = fs::symlink_metadata(&manifest_path).map_err(|error| WorkspaceError::Io {
        path: manifest_path.clone(),
        message: error.to_string(),
    })?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(WorkspaceError::Io {
            path: manifest_path,
            message: "jacques.yaml must be a regular non-symbolic-link file".to_owned(),
        });
    }
    let manifest_source =
        fs::read_to_string(&manifest_path).map_err(|error| WorkspaceError::Io {
            path: manifest_path.clone(),
            message: error.to_string(),
        })?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    Ok(Workspace {
        root,
        manifest_path,
        manifest_source,
        manifest_validation,
    })
}

fn manifest_diagnostics_for_operation(
    workspace: &Workspace,
    path: &str,
    operation: OperationName,
) -> Vec<Diagnostic> {
    manifest_diagnostics_for_validation(&workspace.manifest_validation, path, operation)
}

fn manifest_diagnostics_for_validation(
    manifest_validation: &ManifestValidation,
    path: &str,
    operation: OperationName,
) -> Vec<Diagnostic> {
    let mut diagnostics = manifest_validation.report.diagnostics().to_vec();
    for diagnostic in &mut diagnostics {
        if diagnostic.location.is_none() {
            diagnostic.location = Some(SourceLocation::with_path(path, 1, 1));
        } else if let Some(location) = &mut diagnostic.location
            && location.path.is_none()
        {
            location.path = Some(path.to_owned());
        }
    }
    if diagnostics.is_empty() {
        diagnostics.push(runtime_diagnostic(
            if operation == OperationName::Plan {
                "JACQUES-PLAN-003"
            } else {
                "JACQUES-APPLY-004"
            },
            "A valid workspace manifest is required before a design operation can run.",
            path,
            "The manifest declares the only design documents that this operation may access.",
            "Fix and validate jacques.yaml before creating or applying a plan.",
        ));
    }
    diagnostics
}

fn apply_content_validation_diagnostics(
    manifest: &JacquesManifest,
    changeset: &ChangeSet,
) -> Option<Vec<Diagnostic>> {
    let operation = &changeset.operations[0];
    let profile = match manifest.policy.profile {
        PolicyProfile::Portable => ValidationProfile::Portable,
        PolicyProfile::Jacques => ValidationProfile::Jacques,
    };
    let validation = validate_design_markdown(&operation.contents, profile);
    if validation.is_valid() {
        return None;
    }
    let mut diagnostics = validation.diagnostics().to_vec();
    for diagnostic in &mut diagnostics {
        if diagnostic.location.is_none() {
            diagnostic.location = Some(SourceLocation::with_path(&operation.path, 1, 1));
        } else if let Some(location) = &mut diagnostic.location
            && location.path.is_none()
        {
            location.path = Some(operation.path.clone());
        }
    }
    diagnostics.push(runtime_diagnostic(
        "JACQUES-APPLY-007",
        "Changeset contents fail the current manifest policy and cannot be persisted.",
        &operation.path,
        "Apply treats serialized plans as untrusted input and revalidates their exact replacement contents against the manifest profile bound to the plan.",
        "Resolve the design diagnostics and create a fresh plan.",
    ));
    Some(diagnostics)
}

fn durability_warning_diagnostic(
    operation: &jacques_types::FileOperation,
    durability_warning: Option<String>,
) -> Option<Diagnostic> {
    durability_warning.map(|error| {
        Diagnostic::new(
            "JACQUES-APPLY-006",
            Severity::Warning,
            format!(
                "Changeset target '{}' was replaced and verified, but its parent directory could not be synced: {error}",
                operation.path
            ),
            Some(SourceLocation::with_path(&operation.path, 1, 1)),
        )
        .with_context(
            "/changeset",
            "The verified file contents are present, but the runtime could not confirm directory metadata durability.",
            "Keep the workspace available until the filesystem reports healthy, then run validation again.",
        )
    })
}

fn read_applyable_design_document(
    workspace: &Workspace,
    relative_path: &str,
) -> Result<String, String> {
    let path = resolve_applyable_design_path(workspace, relative_path)?;
    fs::read_to_string(&path).map_err(|error| error.to_string())
}

fn resolve_applyable_design_path(
    workspace: &Workspace,
    relative_path: &str,
) -> Result<PathBuf, String> {
    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| error.to_string())?;
    let lexical_path = workspace.root.join(relative_path);
    reject_symlink_components(&workspace.root, Path::new(relative_path))?;
    let target_metadata = fs::symlink_metadata(&lexical_path).map_err(|error| error.to_string())?;
    if !target_metadata.file_type().is_file() {
        return Err("declared design target is not a regular file".to_owned());
    }
    let canonical_path = fs::canonicalize(&lexical_path).map_err(|error| error.to_string())?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err("resolved path is outside the canonical workspace root".to_owned());
    }
    Ok(canonical_path)
}

fn reject_symlink_components(root: &Path, relative_path: &Path) -> Result<(), String> {
    let mut path = root.to_path_buf();
    for component in relative_path.components() {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!("symbolic-link component '{}'", path.display()));
        }
    }
    Ok(())
}

fn invalid_operation(operation: OperationName, diagnostics: Vec<Diagnostic>) -> OperationEnvelope {
    OperationEnvelope::new(
        operation,
        OperationOutcome::Invalid,
        diagnostics,
        None,
        Vec::new(),
        Vec::new(),
    )
}

fn applied_operation(
    changeset: &ChangeSet,
    status: &str,
    diagnostics: Vec<Diagnostic>,
    verified: bool,
) -> OperationEnvelope {
    let operation = &changeset.operations[0];
    OperationEnvelope::new(
        OperationName::Apply,
        OperationOutcome::Applied,
        diagnostics,
        Some(changeset.clone()),
        vec![Artifact {
            id: format!("design-document:{}", operation.path),
            kind: "design-document".to_owned(),
            path: Some(operation.path.clone()),
            digest: verified.then(|| operation.after_digest.clone()),
        }],
        vec![Evidence {
            id: "design-replace-apply".to_owned(),
            kind: "deterministic-apply".to_owned(),
            subject: operation.path.clone(),
            status: status.to_owned(),
        }],
    )
}

fn runtime_diagnostic(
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

#[cfg(test)]
mod recovery_route_tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use jacques_core::DesignReplaceRequest;
    use jacques_types::OperationOutcome;

    use super::{
        ApplyRecoveryOutcome, apply_design_replace, load_workspace, plan_design_replace,
        recover_apply_path,
    };
    use crate::secure_apply::{ApplyInterruption, set_apply_interruption};

    static SEQUENCE: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn design_apply_interruption_reopens_and_reconciles_durable_intent() {
        for (point, expected) in [
            (
                ApplyInterruption::AfterJournal,
                ApplyRecoveryOutcome::NotAppliedClean,
            ),
            (
                ApplyInterruption::AfterTemporary,
                ApplyRecoveryOutcome::NotAppliedCleaned,
            ),
            (
                ApplyInterruption::FinalPreRename,
                ApplyRecoveryOutcome::NotAppliedCleaned,
            ),
            (
                ApplyInterruption::AfterRename,
                ApplyRecoveryOutcome::AppliedReconciled,
            ),
            (
                ApplyInterruption::PostVerification,
                ApplyRecoveryOutcome::AppliedReconciled,
            ),
        ] {
            let root = std::env::temp_dir().join(format!(
                "jacques-runtime-route-recovery-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&root).expect("root should create");
            fs::write(
                root.join("jacques.yaml"),
                include_str!("../../../fixtures/minimal/jacques.yaml"),
            )
            .expect("manifest should write");
            fs::write(
                root.join("DESIGN.md"),
                include_str!("../../../fixtures/minimal/DESIGN.md"),
            )
            .expect("design should write");
            let workspace = load_workspace(&root).expect("workspace should load");
            let plan = plan_design_replace(
                &workspace,
                &DesignReplaceRequest {
                    path: "DESIGN.md".to_owned(),
                    contents: format!(
                        "{}\nroute interruption\n",
                        include_str!("../../../fixtures/minimal/DESIGN.md")
                    ),
                },
            );
            let changeset = plan.changeset.expect("plan should retain changeset");
            set_apply_interruption(Some(point));
            let interrupted = apply_design_replace(&workspace, &changeset);
            assert!(matches!(
                interrupted.outcome,
                OperationOutcome::Invalid | OperationOutcome::Applied
            ));
            drop(workspace);
            assert_eq!(
                recover_apply_path(&root).expect("fresh recovery should work"),
                expected
            );
            assert!(!root.join(".jacques/recovery/active-v1.json").exists());
            let _ = fs::remove_dir_all(root);
        }
    }
}
