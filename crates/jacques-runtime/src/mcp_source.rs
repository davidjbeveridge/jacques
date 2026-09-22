//! Offline, read-only inspection of one external-MCP design-source snapshot.
//!
//! This route reads exactly one explicit descriptor and its declared local snapshot
//! through a pinned no-follow workspace handle. It neither opens an MCP transport
//! nor launches a provider, discovers configuration, writes files, or returns
//! provider identity, source paths, artifact identities, or captured payloads.

use std::path::Path;

use jacques_core::content_digest;
use jacques_interop_mcp_source::{
    MAX_ARTIFACT_PAYLOAD_BYTES, MAX_ARTIFACTS, MAX_DESCRIPTOR_BYTES, MAX_SNAPSHOT_BYTES,
    McpDesignSourceSummary, is_mcp_design_source_descriptor_path,
    validate_mcp_design_source_descriptor_yaml, validate_mcp_design_source_snapshot_json,
};
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::Serialize;

use crate::ReadOnlyWorkspace;

const INSPECTION_SCHEMA_VERSION: &str = "jacques-mcp-design-source-inspection/v1";
const INSPECTION_KIND: &str = "jacques-mcp-design-source-inspection";

/// Deterministic status for an offline external-MCP snapshot inspection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum McpDesignSourceInspectionOutcome {
    /// Every descriptor, snapshot, digest, and bounded payload check passed.
    Valid,
    /// No untrusted metadata is returned.
    Invalid,
}

/// Fixed resource limits of the offline external-MCP snapshot route.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpDesignSourceInspectionLimits {
    /// Maximum descriptor bytes read through the no-follow workspace boundary.
    pub descriptor_bytes: usize,
    /// Maximum captured snapshot bytes read through the no-follow workspace boundary.
    pub snapshot_bytes: usize,
    /// Maximum artifact records in a captured snapshot.
    pub artifacts: usize,
    /// Maximum decoded bytes for one captured artifact payload.
    pub artifact_payload_bytes: usize,
}

impl McpDesignSourceInspectionLimits {
    const fn fixed() -> Self {
        Self {
            descriptor_bytes: MAX_DESCRIPTOR_BYTES,
            snapshot_bytes: MAX_SNAPSHOT_BYTES,
            artifacts: MAX_ARTIFACTS,
            artifact_payload_bytes: MAX_ARTIFACT_PAYLOAD_BYTES,
        }
    }
}

/// Sanitized result of inspecting one explicit local external-MCP snapshot.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpDesignSourceInspection {
    /// Fixed result schema identity.
    pub schema_version: String,
    /// Fixed result kind.
    pub kind: String,
    /// Valid only when every bounded check passed.
    pub outcome: McpDesignSourceInspectionOutcome,
    /// Digest over exact descriptor bytes, returned only after success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptor_digest: Option<String>,
    /// Digest over exact snapshot bytes, returned only after success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_digest: Option<String>,
    /// Safe aggregate result, returned only after success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<McpDesignSourceSummary>,
    /// Fixed route limits, available for both successful and refused inspections.
    pub limits: McpDesignSourceInspectionLimits,
    /// Fixed diagnostics with no source bytes, paths, or provider data.
    pub report: ValidationReport,
}

impl McpDesignSourceInspection {
    /// Returns true only when every success-only field and all checks are present.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.outcome == McpDesignSourceInspectionOutcome::Valid
            && self.descriptor_digest.is_some()
            && self.snapshot_digest.is_some()
            && self.summary.is_some()
            && self.report.is_valid()
    }
}

/// Inspects one explicit offline external-MCP design-source snapshot.
///
/// The descriptor and its declared snapshot are read through one pinned, no-follow
/// workspace root. This function intentionally does not contact an MCP server,
/// resolve a URL, inspect a manifest, or discover any neighboring file.
#[must_use]
pub fn inspect_mcp_design_source(
    workspace_root: &Path,
    descriptor_path: &str,
) -> McpDesignSourceInspection {
    if !is_mcp_design_source_descriptor_path(descriptor_path) {
        return invalid(
            "JACQUES-MCP-SOURCE-101",
            "MCP design-source inspection requires a strict repository-relative YAML descriptor path.",
        );
    }
    let Ok(root) = ReadOnlyWorkspace::open(workspace_root) else {
        return invalid(
            "JACQUES-MCP-SOURCE-102",
            "MCP design-source workspace is unavailable through the no-follow read-only boundary.",
        );
    };
    let Ok(descriptor_bytes) = root.read_relative_bytes(descriptor_path, MAX_DESCRIPTOR_BYTES)
    else {
        return invalid(
            "JACQUES-MCP-SOURCE-103",
            "MCP design-source descriptor is missing, unsafe, non-regular, or exceeds the fixed limit.",
        );
    };
    let Ok(descriptor_source) = std::str::from_utf8(&descriptor_bytes) else {
        return invalid(
            "JACQUES-MCP-SOURCE-104",
            "MCP design-source descriptor must be an ASCII UTF-8 YAML document without unsafe syntax.",
        );
    };
    let descriptor_validation = validate_mcp_design_source_descriptor_yaml(descriptor_source);
    if !descriptor_validation.is_valid() {
        return invalid(
            "JACQUES-MCP-SOURCE-104",
            "MCP design-source descriptor does not satisfy the closed v1 contract.",
        );
    }
    let Some((snapshot_path, expected_snapshot_digest)) =
        descriptor_validation.snapshot_reference()
    else {
        return invalid(
            "JACQUES-MCP-SOURCE-104",
            "MCP design-source descriptor does not satisfy the closed v1 contract.",
        );
    };
    let Ok(snapshot_bytes) = root.read_relative_bytes(snapshot_path, MAX_SNAPSHOT_BYTES) else {
        return invalid(
            "JACQUES-MCP-SOURCE-105",
            "Declared MCP design-source snapshot is missing, unsafe, non-regular, or exceeds the fixed limit.",
        );
    };
    let snapshot_digest = content_digest(&snapshot_bytes);
    if snapshot_digest != expected_snapshot_digest {
        return invalid(
            "JACQUES-MCP-SOURCE-106",
            "Declared MCP design-source snapshot digest does not match the exact inspected bytes.",
        );
    }
    let Ok(snapshot_source) = std::str::from_utf8(&snapshot_bytes) else {
        return invalid(
            "JACQUES-MCP-SOURCE-107",
            "MCP design-source snapshot must be a bounded ASCII JSON document.",
        );
    };
    let snapshot_validation = validate_mcp_design_source_snapshot_json(snapshot_source);
    if !snapshot_validation.is_valid() {
        return invalid(
            "JACQUES-MCP-SOURCE-107",
            "MCP design-source snapshot does not satisfy the closed v1 contract.",
        );
    }
    let Some(summary) = snapshot_validation.summary() else {
        return invalid(
            "JACQUES-MCP-SOURCE-107",
            "MCP design-source snapshot does not satisfy the closed v1 contract.",
        );
    };

    McpDesignSourceInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: McpDesignSourceInspectionOutcome::Valid,
        descriptor_digest: Some(content_digest(&descriptor_bytes)),
        snapshot_digest: Some(snapshot_digest),
        summary: Some(summary),
        limits: McpDesignSourceInspectionLimits::fixed(),
        report: ValidationReport::new(Vec::new()),
    }
}

fn invalid(code: &str, message: &str) -> McpDesignSourceInspection {
    McpDesignSourceInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: McpDesignSourceInspectionOutcome::Invalid,
        descriptor_digest: None,
        snapshot_digest: None,
        summary: None,
        limits: McpDesignSourceInspectionLimits::fixed(),
        report: ValidationReport::new(vec![Diagnostic::new(code, Severity::Error, message, None)]),
    }
}
