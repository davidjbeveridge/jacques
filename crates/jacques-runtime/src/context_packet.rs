//! Offline, read-only inspection of one vendor-neutral JACQUES context packet.

use std::path::Path;

use jacques_core::{
    MAX_CONTEXT_PACKET_MATERIALS, content_digest, validate_asset_intake_path,
    validate_context_packet_yaml,
};
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::Serialize;

use crate::ReadOnlyWorkspace;

const MAX_DESCRIPTOR_BYTES: usize = 256 * 1024;
const MAX_MATERIAL_BYTES: usize = 8 * 1024 * 1024;
const INSPECTION_SCHEMA_VERSION: &str = "jacques-context-packet-inspection/v1";
const INSPECTION_KIND: &str = "jacques-context-packet-inspection";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextPacketInspectionOutcome {
    Valid,
    Invalid,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPacketInspectionLimits {
    pub descriptor_bytes: usize,
    pub materials: usize,
    pub material_bytes: usize,
}
impl ContextPacketInspectionLimits {
    const fn fixed() -> Self {
        Self {
            descriptor_bytes: MAX_DESCRIPTOR_BYTES,
            materials: MAX_CONTEXT_PACKET_MATERIALS,
            material_bytes: MAX_MATERIAL_BYTES,
        }
    }
}

/// Deliberately redacted result: it identifies only controlled consumer names and counts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPacketSummary {
    pub consumer_count: usize,
    pub consumers: Vec<String>,
    pub material_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPacketInspection {
    pub schema_version: String,
    pub kind: String,
    pub outcome: ContextPacketInspectionOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptor_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<ContextPacketSummary>,
    pub limits: ContextPacketInspectionLimits,
    pub report: ValidationReport,
}
impl ContextPacketInspection {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.outcome == ContextPacketInspectionOutcome::Valid
            && self.descriptor_digest.is_some()
            && self.summary.is_some()
            && self.report.is_valid()
    }
}

/// Reads only the explicit descriptor and exactly declared repository-local materials.
/// It does not discover, evaluate, send, render, open URLs, execute tools, or write.
#[must_use]
pub fn inspect_context_packet(
    workspace_root: &Path,
    descriptor_path: &str,
) -> ContextPacketInspection {
    if !is_descriptor_path(descriptor_path) {
        return invalid(
            "JACQUES-CONTEXT-101",
            "Context packet inspection requires a strict repository-relative YAML descriptor path.",
        );
    }
    let Ok(root) = ReadOnlyWorkspace::open(workspace_root) else {
        return invalid(
            "JACQUES-CONTEXT-102",
            "Context packet workspace is unavailable through the no-follow read-only boundary.",
        );
    };
    let Ok(descriptor_bytes) = root.read_relative_bytes(descriptor_path, MAX_DESCRIPTOR_BYTES)
    else {
        return invalid(
            "JACQUES-CONTEXT-103",
            "Context packet descriptor is missing, unsafe, non-regular, or exceeds the fixed limit.",
        );
    };
    let Ok(descriptor_source) = std::str::from_utf8(&descriptor_bytes) else {
        return invalid(
            "JACQUES-CONTEXT-104",
            "Context packet descriptor must be an ASCII UTF-8 YAML document without unsafe syntax.",
        );
    };
    if descriptor_source.is_empty() || !descriptor_source.is_ascii() {
        return invalid(
            "JACQUES-CONTEXT-104",
            "Context packet descriptor must be an ASCII UTF-8 YAML document without unsafe syntax.",
        );
    }
    let validation = validate_context_packet_yaml(descriptor_source);
    if !validation.is_valid() {
        return invalid(
            "JACQUES-CONTEXT-104",
            "Context packet descriptor does not satisfy the closed v1 contract.",
        );
    }
    let Some(packet) = validation.packet else {
        return invalid(
            "JACQUES-CONTEXT-104",
            "Context packet descriptor does not satisfy the closed v1 contract.",
        );
    };
    for material in &packet.materials {
        let Ok(bytes) = root.read_relative_bytes(&material.path, MAX_MATERIAL_BYTES) else {
            return invalid(
                "JACQUES-CONTEXT-105",
                "Declared context material is missing, unsafe, non-regular, or exceeds the fixed limit.",
            );
        };
        if content_digest(&bytes) != material.sha256 {
            return invalid(
                "JACQUES-CONTEXT-106",
                "Declared context material digest does not match the exact inspected bytes.",
            );
        }
    }
    let consumers = packet
        .consumers
        .into_iter()
        .map(|consumer| {
            match consumer {
                jacques_core::ContextPacketConsumer::Stitch => "stitch",
                jacques_core::ContextPacketConsumer::Claude => "claude",
                jacques_core::ContextPacketConsumer::Codex => "codex",
                jacques_core::ContextPacketConsumer::Cursor => "cursor",
                jacques_core::ContextPacketConsumer::GithubCopilot => "github-copilot",
            }
            .to_owned()
        })
        .collect::<Vec<_>>();
    ContextPacketInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: ContextPacketInspectionOutcome::Valid,
        descriptor_digest: Some(content_digest(&descriptor_bytes)),
        summary: Some(ContextPacketSummary {
            consumer_count: consumers.len(),
            consumers,
            material_count: packet.materials.len(),
        }),
        limits: ContextPacketInspectionLimits::fixed(),
        report: ValidationReport::new(Vec::new()),
    }
}
fn is_descriptor_path(value: &str) -> bool {
    validate_asset_intake_path(value)
        && Path::new(value)
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml")
}
fn invalid(code: &str, message: &str) -> ContextPacketInspection {
    ContextPacketInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: ContextPacketInspectionOutcome::Invalid,
        descriptor_digest: None,
        summary: None,
        limits: ContextPacketInspectionLimits::fixed(),
        report: ValidationReport::new(vec![Diagnostic::new(code, Severity::Error, message, None)]),
    }
}
