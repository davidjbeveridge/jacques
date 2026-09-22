//! Pure, bounded validation for offline external-MCP design-source snapshots.
//!
//! This crate parses only authored local descriptors and captured snapshot
//! bytes. It does not establish an MCP transport, launch a process, discover
//! configuration, read the filesystem, or expose provider/source payloads.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;

use jacques_core::{content_digest, has_unsafe_yaml_constructs, validate_asset_intake_path};
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const DESCRIPTOR_SCHEMA: &str =
    include_str!("../../../schemas/jacques-mcp-design-source-intake.schema.json");
const SNAPSHOT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-mcp-design-source-snapshot.schema.json");

/// Fixed maximum descriptor bytes accepted by this local-only v1 contract.
pub const MAX_DESCRIPTOR_BYTES: usize = 256 * 1024;
/// Fixed maximum captured snapshot bytes accepted by this local-only v1 contract.
pub const MAX_SNAPSHOT_BYTES: usize = 1024 * 1024;
/// Fixed maximum decoded bytes accepted for one artifact payload.
pub const MAX_ARTIFACT_PAYLOAD_BYTES: usize = 256 * 1024;
/// Fixed maximum artifact records in one captured snapshot.
pub const MAX_ARTIFACTS: usize = 16;

/// Closed declaration of one exact, local external-MCP snapshot.
#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceDescriptor {
    /// Descriptor compatibility version.
    schema_version: String,
    /// Fixed descriptor kind.
    kind: String,
    /// Stable local descriptor identity. It is never returned by inspection.
    id: String,
    /// Explicitly unverified provenance state.
    provenance: McpDesignSourceProvenance,
    /// The one captured snapshot selected by this descriptor.
    snapshot: McpDesignSourceSnapshotReference,
}

/// A descriptor-relative content-addressed snapshot reference.
#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceSnapshotReference {
    /// Strict normalized workspace-relative snapshot path.
    path: String,
    /// Expected digest of exact captured snapshot bytes.
    sha256: String,
}

/// The only provenance state accepted by the offline v1 descriptor.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum McpDesignSourceProvenance {
    /// The descriptor asserts an external source; JACQUES does not authenticate it.
    #[serde(rename = "external-mcp-declared-unverified")]
    ExternalMcpDeclaredUnverified,
}

/// A closed captured snapshot. Its upstream fields deliberately remain private.
#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceSnapshot {
    schema_version: String,
    kind: String,
    provider: McpDesignSourceProvider,
    upstream: McpDesignSourceUpstream,
    capture: McpDesignSourceCapture,
    trust: McpDesignSourceTrust,
    artifacts: Vec<McpDesignSourceArtifact>,
    capabilities: Vec<McpDesignSourceStatus>,
    losses: Vec<McpDesignSourceStatus>,
}

/// A redacted summary derived after every snapshot check passes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpDesignSourceSummary {
    /// The bounded route only recognizes captured external data as unverified.
    pub trust: McpDesignSourceTrust,
    /// Count of accepted artifact records.
    pub artifact_count: usize,
    /// Safe per-artifact facts; no ids or payloads are returned.
    pub artifacts: Vec<McpDesignSourceArtifactSummary>,
    /// Aggregate status counts derived from the captured snapshot.
    pub capability_statuses: McpDesignSourceStatusCounts,
    /// Aggregate loss counts derived from the captured snapshot.
    pub loss_statuses: McpDesignSourceStatusCounts,
    /// Worst evidence status across all artifacts.
    pub payload_verification: McpDesignSourceEvidenceStatus,
}

/// Safe metadata for a single validated artifact.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpDesignSourceArtifactSummary {
    /// Closed artifact format classification.
    #[serde(rename = "type")]
    pub artifact_type: McpDesignSourceArtifactType,
    /// Closed media type classification.
    pub media_type: McpDesignSourceMediaType,
    /// Digest over verified payload bytes or the declared unavailable payload.
    pub digest: String,
    /// Whether payload bytes were verified or explicitly unavailable/manual.
    pub evidence_status: McpDesignSourceEvidenceStatus,
}

/// Counts for the only supported limitation statuses.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpDesignSourceStatusCounts {
    /// Records that require a human/manual step.
    pub manual: usize,
    /// Records unavailable through this captured snapshot.
    pub unavailable: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceProvider {
    id: String,
    version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceUpstream {
    source_ref_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceCapture {
    method: McpDesignSourceCaptureMethod,
    protocol_revision: String,
    captured_at: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum McpDesignSourceCaptureMethod {
    Resource,
    ToolResult,
}

/// Trust state exposed only through a redacted inspection summary.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum McpDesignSourceTrust {
    /// The local snapshot is not authenticated, fresh, or protocol-verified.
    #[serde(rename = "external-unverified")]
    ExternalUnverified,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceArtifact {
    id: String,
    #[serde(rename = "type")]
    artifact_type: McpDesignSourceArtifactType,
    media_type: McpDesignSourceMediaType,
    sha256: String,
    evidence: McpDesignSourceEvidence,
}

/// Closed artifact format classifications that can be summarized safely.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpDesignSourceArtifactType {
    /// A DESIGN.md document.
    DesignMd,
    /// A DTCG token document.
    Dtcg,
    /// An HTML capture.
    Html,
    /// A PNG or JPEG image.
    Image,
    /// An SVG document.
    Svg,
    /// A PDF document.
    Pdf,
    /// A closed structured JSON document.
    StructuredJson,
}

/// Closed media types that can be summarized safely.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum McpDesignSourceMediaType {
    /// `text/markdown`.
    #[serde(rename = "text/markdown")]
    TextMarkdown,
    /// `application/json`.
    #[serde(rename = "application/json")]
    ApplicationJson,
    /// `text/html`.
    #[serde(rename = "text/html")]
    TextHtml,
    /// `image/png`.
    #[serde(rename = "image/png")]
    ImagePng,
    /// `image/jpeg`.
    #[serde(rename = "image/jpeg")]
    ImageJpeg,
    /// `image/svg+xml`.
    #[serde(rename = "image/svg+xml")]
    ImageSvgXml,
    /// `application/pdf`.
    #[serde(rename = "application/pdf")]
    ApplicationPdf,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum McpDesignSourceEvidence {
    Base64 {
        payload: String,
    },
    MetadataOnly {
        loss_status: McpDesignSourceStatusKind,
    },
}

/// A safe evidence result derived after validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum McpDesignSourceEvidenceStatus {
    /// Exact base64 bytes matched the declared digest.
    Verified,
    /// The source declares a manual step and contains no payload bytes.
    Manual,
    /// The source declares the artifact unavailable and contains no payload bytes.
    Unavailable,
}

impl McpDesignSourceEvidenceStatus {
    /// Returns the stable lowercase wire value used by safe inspection summaries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Manual => "manual",
            Self::Unavailable => "unavailable",
        }
    }
}

impl fmt::Display for McpDesignSourceEvidenceStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpDesignSourceStatus {
    id: String,
    status: McpDesignSourceStatusKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum McpDesignSourceStatusKind {
    Manual,
    Unavailable,
}

/// Deterministic result of parsing a closed local descriptor.
#[derive(Clone, Eq, PartialEq)]
pub struct McpDesignSourceDescriptorValidation {
    /// Typed declaration only when it satisfies the v1 contract.
    descriptor: Option<McpDesignSourceDescriptor>,
    /// Fixed diagnostics that never include source text.
    pub report: ValidationReport,
}

impl McpDesignSourceDescriptorValidation {
    /// Returns true only for a typed descriptor with no diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.descriptor.is_some() && self.report.is_valid()
    }

    /// Returns the declared local snapshot reference only after validation succeeds.
    #[must_use]
    pub fn snapshot_reference(&self) -> Option<(&str, &str)> {
        let descriptor = self.descriptor.as_ref()?;
        self.report.is_valid().then_some((
            descriptor.snapshot.path.as_str(),
            descriptor.snapshot.sha256.as_str(),
        ))
    }
}

/// Deterministic result of parsing a closed local snapshot.
#[derive(Clone, Eq, PartialEq)]
pub struct McpDesignSourceSnapshotValidation {
    /// Typed snapshot only when all structure and exact payload checks pass.
    snapshot: Option<McpDesignSourceSnapshot>,
    /// Fixed diagnostics that never include snapshot content.
    pub report: ValidationReport,
}

impl McpDesignSourceSnapshotValidation {
    /// Returns true only for a typed snapshot with no diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.snapshot.is_some() && self.report.is_valid()
    }

    /// Returns a redacted summary only after every snapshot check succeeds.
    #[must_use]
    pub fn summary(&self) -> Option<McpDesignSourceSummary> {
        let snapshot = self.snapshot.as_ref()?;
        self.report.is_valid().then(|| snapshot.summary())
    }
}

impl fmt::Debug for McpDesignSourceDescriptorValidation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("McpDesignSourceDescriptorValidation")
            .field("is_valid", &self.is_valid())
            .field("has_descriptor", &self.descriptor.is_some())
            .field("report", &self.report)
            .finish()
    }
}

impl fmt::Debug for McpDesignSourceSnapshotValidation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("McpDesignSourceSnapshotValidation")
            .field("is_valid", &self.is_valid())
            .field("has_snapshot", &self.snapshot.is_some())
            .field("report", &self.report)
            .finish()
    }
}

impl McpDesignSourceSnapshot {
    /// Derives the fixed redacted output projection after validation succeeds.
    #[must_use]
    pub fn summary(&self) -> McpDesignSourceSummary {
        let artifacts = self
            .artifacts
            .iter()
            .map(|artifact| McpDesignSourceArtifactSummary {
                artifact_type: artifact.artifact_type,
                media_type: artifact.media_type,
                digest: artifact.sha256.clone(),
                evidence_status: evidence_status(&artifact.evidence),
            })
            .collect::<Vec<_>>();
        McpDesignSourceSummary {
            trust: self.trust,
            artifact_count: artifacts.len(),
            artifacts,
            capability_statuses: status_counts(&self.capabilities),
            loss_statuses: status_counts(&self.losses),
            payload_verification: payload_verification(&self.artifacts),
        }
    }
}

/// Parses and validates an authored descriptor without filesystem access.
///
/// The function rejects unsafe YAML, duplicate keys, non-ASCII source, and
/// non-canonical multi-document forms before it performs closed-schema checks.
#[must_use]
pub fn validate_mcp_design_source_descriptor_yaml(
    source: &str,
) -> McpDesignSourceDescriptorValidation {
    if descriptor_preflight_rejects(source) {
        return invalid_descriptor(
            "JACQUES-MCP-SOURCE-001",
            "MCP design-source descriptor must be a bounded ASCII UTF-8 YAML document without unsafe syntax.",
        );
    }
    let Ok(raw) = parse_descriptor_yaml(source) else {
        return invalid_descriptor(
            "JACQUES-MCP-SOURCE-001",
            "MCP design-source descriptor must be a bounded ASCII UTF-8 YAML document without unsafe syntax.",
        );
    };
    if !raw.is_object() {
        return invalid_descriptor(
            "JACQUES-MCP-SOURCE-002",
            "MCP design-source descriptor root must be a mapping.",
        );
    }
    let mut diagnostics = Vec::new();
    if !schema_valid(DESCRIPTOR_SCHEMA, &raw) {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-003",
            "MCP design-source descriptor does not satisfy the closed v1 contract.",
        ));
    }
    let descriptor =
        if let Ok(descriptor) = serde_json::from_value::<McpDesignSourceDescriptor>(raw) {
            Some(descriptor)
        } else {
            diagnostics.push(diagnostic(
                "JACQUES-MCP-SOURCE-003",
                "MCP design-source descriptor does not satisfy the closed v1 contract.",
            ));
            None
        };
    if let Some(descriptor) = &descriptor {
        validate_descriptor_semantics(descriptor, &mut diagnostics);
    }
    let report = ValidationReport::new(diagnostics);
    McpDesignSourceDescriptorValidation {
        descriptor: report.is_valid().then_some(descriptor).flatten(),
        report,
    }
}

/// Parses and validates exact captured snapshot bytes without filesystem access.
///
/// This validates only a bounded local capture, not MCP server identity,
/// authorization, freshness, live protocol conformance, or import semantics.
#[must_use]
pub fn validate_mcp_design_source_snapshot_json(source: &str) -> McpDesignSourceSnapshotValidation {
    if source.is_empty() || source.len() > MAX_SNAPSHOT_BYTES || !source.is_ascii() {
        return invalid_snapshot(
            "JACQUES-MCP-SOURCE-011",
            "MCP design-source snapshot must be a bounded ASCII JSON document.",
        );
    }
    if serde_json::from_str::<DuplicateFreeJson>(source).is_err() {
        return invalid_snapshot(
            "JACQUES-MCP-SOURCE-011",
            "MCP design-source snapshot must be duplicate-free JSON.",
        );
    }
    let Ok(raw) = serde_json::from_str::<Value>(source) else {
        return invalid_snapshot(
            "JACQUES-MCP-SOURCE-011",
            "MCP design-source snapshot must be duplicate-free JSON.",
        );
    };
    if !raw.is_object() {
        return invalid_snapshot(
            "JACQUES-MCP-SOURCE-012",
            "MCP design-source snapshot root must be an object.",
        );
    }
    let mut diagnostics = Vec::new();
    if !schema_valid(SNAPSHOT_SCHEMA, &raw) {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-013",
            "MCP design-source snapshot does not satisfy the closed v1 contract.",
        ));
    }
    let snapshot = if let Ok(snapshot) = serde_json::from_value::<McpDesignSourceSnapshot>(raw) {
        Some(snapshot)
    } else {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-013",
            "MCP design-source snapshot does not satisfy the closed v1 contract.",
        ));
        None
    };
    if let Some(snapshot) = &snapshot {
        validate_snapshot_semantics(snapshot, &mut diagnostics);
    }
    let report = ValidationReport::new(diagnostics);
    McpDesignSourceSnapshotValidation {
        snapshot: report.is_valid().then_some(snapshot).flatten(),
        report,
    }
}

/// Returns whether a caller-supplied descriptor path is a strict YAML path.
#[must_use]
pub fn is_mcp_design_source_descriptor_path(value: &str) -> bool {
    validate_asset_intake_path(value)
        && value
            .rsplit_once('.')
            .is_some_and(|(_, extension)| matches!(extension, "yaml" | "yml"))
}

fn descriptor_preflight_rejects(source: &str) -> bool {
    if source.is_empty()
        || source.len() > MAX_DESCRIPTOR_BYTES
        || !source.is_ascii()
        || source
            .as_bytes()
            .iter()
            .enumerate()
            .any(|(index, byte)| *byte == b'\r' && source.as_bytes().get(index + 1) != Some(&b'\n'))
        || source.ends_with('\r')
        || has_unsafe_yaml_constructs(source)
    {
        return true;
    }
    source.lines().any(|line| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let line = line.trim_start_matches([' ', '\t']);
        is_yaml_document_marker(line) || line.starts_with('%')
    })
}

fn is_yaml_document_marker(line: &str) -> bool {
    ["---", "..."].iter().any(|marker| {
        line.strip_prefix(marker)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with([' ', '\t']))
    })
}

fn parse_descriptor_yaml(source: &str) -> Result<Value, ()> {
    let yaml = yaml_serde::from_str::<yaml_serde::Value>(source).map_err(|_| ())?;
    serde_json::to_value(yaml).map_err(|_| ())
}

fn schema_valid(schema_source: &str, candidate: &Value) -> bool {
    let schema = serde_json::from_str::<Value>(schema_source)
        .expect("checked-in MCP design-source schema must be JSON");
    jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in MCP design-source schema must compile")
        .is_valid(candidate)
}

fn validate_descriptor_semantics(
    descriptor: &McpDesignSourceDescriptor,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if descriptor.schema_version != "1" || descriptor.kind != "jacques-mcp-design-source-intake" {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-004",
            "MCP design-source descriptor must use schemaVersion '1' and the v1 kind.",
        ));
    }
    if !is_ascii_identifier(&descriptor.id)
        || !validate_asset_intake_path(&descriptor.snapshot.path)
        || !is_sha256_digest(&descriptor.snapshot.sha256)
    {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-004",
            "MCP design-source descriptor contains an invalid id, path, or digest.",
        ));
    }
}

fn validate_snapshot_semantics(
    snapshot: &McpDesignSourceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if snapshot.schema_version != "1"
        || snapshot.kind != "jacques-mcp-design-source-snapshot"
        || !is_ascii_identifier(&snapshot.provider.id)
        || !is_version(&snapshot.provider.version)
        || !is_sha256_digest(&snapshot.upstream.source_ref_sha256)
        || !is_version(&snapshot.capture.protocol_revision)
        || !is_utc_timestamp(&snapshot.capture.captured_at)
    {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-014",
            "MCP design-source snapshot contains invalid fixed metadata.",
        ));
    }
    if snapshot.artifacts.is_empty() || snapshot.artifacts.len() > MAX_ARTIFACTS {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-014",
            "MCP design-source snapshot contains an invalid artifact count.",
        ));
    }
    if !unique_ids(
        snapshot
            .artifacts
            .iter()
            .map(|artifact| artifact.id.as_str()),
    ) || !unique_ids(
        snapshot
            .capabilities
            .iter()
            .map(|status| status.id.as_str()),
    ) || !unique_ids(snapshot.losses.iter().map(|status| status.id.as_str()))
    {
        diagnostics.push(diagnostic(
            "JACQUES-MCP-SOURCE-015",
            "MCP design-source snapshot record identifiers must be unique within each list.",
        ));
    }
    for artifact in &snapshot.artifacts {
        if !is_ascii_identifier(&artifact.id)
            || !is_sha256_digest(&artifact.sha256)
            || !media_type_matches(artifact.artifact_type, artifact.media_type)
        {
            diagnostics.push(diagnostic(
                "JACQUES-MCP-SOURCE-016",
                "MCP design-source artifact metadata is inconsistent with the closed v1 contract.",
            ));
            continue;
        }
        match &artifact.evidence {
            McpDesignSourceEvidence::Base64 { payload } => {
                let Ok(bytes) = decode_base64(payload) else {
                    diagnostics.push(diagnostic(
                        "JACQUES-MCP-SOURCE-017",
                        "MCP design-source artifact payload is not bounded canonical base64.",
                    ));
                    continue;
                };
                if content_digest(&bytes) != artifact.sha256 {
                    diagnostics.push(diagnostic(
                        "JACQUES-MCP-SOURCE-018",
                        "MCP design-source artifact digest does not match exact captured bytes.",
                    ));
                }
            }
            McpDesignSourceEvidence::MetadataOnly { loss_status } => {
                if !snapshot
                    .losses
                    .iter()
                    .any(|loss| loss.id == artifact.id && loss.status == *loss_status)
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-MCP-SOURCE-019",
                        "Metadata-only MCP design-source artifacts require a matching declared loss.",
                    ));
                }
            }
        }
    }
}

fn evidence_status(evidence: &McpDesignSourceEvidence) -> McpDesignSourceEvidenceStatus {
    match evidence {
        McpDesignSourceEvidence::Base64 { .. } => McpDesignSourceEvidenceStatus::Verified,
        McpDesignSourceEvidence::MetadataOnly {
            loss_status: McpDesignSourceStatusKind::Manual,
        } => McpDesignSourceEvidenceStatus::Manual,
        McpDesignSourceEvidence::MetadataOnly {
            loss_status: McpDesignSourceStatusKind::Unavailable,
        } => McpDesignSourceEvidenceStatus::Unavailable,
    }
}

fn payload_verification(artifacts: &[McpDesignSourceArtifact]) -> McpDesignSourceEvidenceStatus {
    if artifacts.iter().any(|artifact| {
        evidence_status(&artifact.evidence) == McpDesignSourceEvidenceStatus::Unavailable
    }) {
        McpDesignSourceEvidenceStatus::Unavailable
    } else if artifacts.iter().any(|artifact| {
        evidence_status(&artifact.evidence) == McpDesignSourceEvidenceStatus::Manual
    }) {
        McpDesignSourceEvidenceStatus::Manual
    } else {
        McpDesignSourceEvidenceStatus::Verified
    }
}

fn status_counts(statuses: &[McpDesignSourceStatus]) -> McpDesignSourceStatusCounts {
    McpDesignSourceStatusCounts {
        manual: statuses
            .iter()
            .filter(|status| status.status == McpDesignSourceStatusKind::Manual)
            .count(),
        unavailable: statuses
            .iter()
            .filter(|status| status.status == McpDesignSourceStatusKind::Unavailable)
            .count(),
    }
}

fn media_type_matches(
    artifact_type: McpDesignSourceArtifactType,
    media_type: McpDesignSourceMediaType,
) -> bool {
    matches!(
        (artifact_type, media_type),
        (
            McpDesignSourceArtifactType::DesignMd,
            McpDesignSourceMediaType::TextMarkdown
        ) | (
            McpDesignSourceArtifactType::Dtcg | McpDesignSourceArtifactType::StructuredJson,
            McpDesignSourceMediaType::ApplicationJson
        ) | (
            McpDesignSourceArtifactType::Html,
            McpDesignSourceMediaType::TextHtml
        ) | (
            McpDesignSourceArtifactType::Image,
            McpDesignSourceMediaType::ImagePng | McpDesignSourceMediaType::ImageJpeg
        ) | (
            McpDesignSourceArtifactType::Svg,
            McpDesignSourceMediaType::ImageSvgXml
        ) | (
            McpDesignSourceArtifactType::Pdf,
            McpDesignSourceMediaType::ApplicationPdf
        )
    )
}

fn unique_ids<'a>(mut ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    ids.all(|id| seen.insert(id))
}

fn is_ascii_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_version(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-'))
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

fn is_utc_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return false;
    }
    let Some(year) = decimal(&bytes[0..4]) else {
        return false;
    };
    let Some(month) = decimal(&bytes[5..7]) else {
        return false;
    };
    let Some(day) = decimal(&bytes[8..10]) else {
        return false;
    };
    let Some(hour) = decimal(&bytes[11..13]) else {
        return false;
    };
    let Some(minute) = decimal(&bytes[14..16]) else {
        return false;
    };
    let Some(second) = decimal(&bytes[17..19]) else {
        return false;
    };
    year > 0
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60
}

fn decimal(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0_u32, |value, byte| {
        byte.is_ascii_digit().then_some(
            value
                .saturating_mul(10)
                .saturating_add(u32::from(*byte - b'0')),
        )
    })
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => 0,
    }
}

fn decode_base64(value: &str) -> Result<Vec<u8>, ()> {
    let bytes = value.as_bytes();
    if bytes.len() < 4 || bytes.len() > 349_528 || bytes.len() % 4 != 0 || !value.is_ascii() {
        return Err(());
    }
    let padding = if value.ends_with("==") {
        2
    } else {
        usize::from(value.ends_with('='))
    };
    let useful = bytes.len().checked_sub(padding).ok_or(())?;
    if useful == 0
        || !bytes[..useful]
            .iter()
            .all(|byte| base64_value(*byte).is_some())
        || !bytes[useful..].iter().all(|byte| *byte == b'=')
        || (padding == 1 && useful % 4 != 3)
        || (padding == 2 && useful % 4 != 2)
        || (padding == 0 && useful % 4 != 0)
    {
        return Err(());
    }
    let decoded_len = bytes
        .len()
        .checked_div(4)
        .and_then(|groups| groups.checked_mul(3))
        .and_then(|length| length.checked_sub(padding))
        .ok_or(())?;
    if decoded_len > MAX_ARTIFACT_PAYLOAD_BYTES {
        return Err(());
    }
    let mut decoded = Vec::with_capacity(decoded_len);
    for (index, chunk) in bytes.chunks_exact(4).enumerate() {
        let final_group = index + 1 == bytes.len() / 4;
        let a = base64_value(chunk[0]).ok_or(())?;
        let b = base64_value(chunk[1]).ok_or(())?;
        if !final_group && (chunk[2] == b'=' || chunk[3] == b'=') {
            return Err(());
        }
        decoded.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if !final_group || chunk[3] != b'=' || b & 0b0000_1111 != 0 {
                return Err(());
            }
            continue;
        }
        let c = base64_value(chunk[2]).ok_or(())?;
        decoded.push((b << 4) | (c >> 2));
        if chunk[3] == b'=' {
            if !final_group || c & 0b0000_0011 != 0 {
                return Err(());
            }
            continue;
        }
        let d = base64_value(chunk[3]).ok_or(())?;
        decoded.push((c << 6) | d);
    }
    (decoded.len() == decoded_len).then_some(decoded).ok_or(())
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn invalid_descriptor(code: &str, message: &str) -> McpDesignSourceDescriptorValidation {
    McpDesignSourceDescriptorValidation {
        descriptor: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn invalid_snapshot(code: &str, message: &str) -> McpDesignSourceSnapshotValidation {
    McpDesignSourceSnapshotValidation {
        snapshot: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}

struct DuplicateFreeJson;

impl<'de> Deserialize<'de> for DuplicateFreeJson {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(DuplicateFreeJsonVisitor)
    }
}

struct DuplicateFreeJsonVisitor;

impl<'de> Visitor<'de> for DuplicateFreeJsonVisitor {
    type Value = DuplicateFreeJson;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON without duplicate object keys")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_i64<E>(self, _value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_u64<E>(self, _value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_f64<E>(self, _value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_string<E>(self, _value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while sequence.next_element::<DuplicateFreeJson>()?.is_some() {}
        Ok(DuplicateFreeJson)
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate JSON object key"));
            }
            map.next_value::<DuplicateFreeJson>()?;
        }
        Ok(DuplicateFreeJson)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTOR: &str = "schemaVersion: \"1\"\nkind: jacques-mcp-design-source-intake\nid: example-source\nprovenance: external-mcp-declared-unverified\nsnapshot:\n  path: design/mcp/snapshot.json\n  sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n";

    fn snapshot(payload: &str, digest: &str) -> String {
        format!(
            "{{\"schemaVersion\":\"1\",\"kind\":\"jacques-mcp-design-source-snapshot\",\"provider\":{{\"id\":\"sample-provider\",\"version\":\"1.0\"}},\"upstream\":{{\"sourceRefSha256\":\"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}},\"capture\":{{\"method\":\"resource\",\"protocolRevision\":\"2025-01\",\"capturedAt\":\"2026-08-27T12:34:56Z\"}},\"trust\":\"external-unverified\",\"artifacts\":[{{\"id\":\"design-document\",\"type\":\"design-md\",\"mediaType\":\"text/markdown\",\"sha256\":\"{digest}\",\"evidence\":{{\"kind\":\"base64\",\"payload\":\"{payload}\"}}}}],\"capabilities\":[{{\"id\":\"read-design\",\"status\":\"manual\"}}],\"losses\":[]}}"
        )
    }

    #[test]
    fn validates_closed_descriptor_and_snapshot_and_derives_redacted_summary() {
        let descriptor = validate_mcp_design_source_descriptor_yaml(DESCRIPTOR);
        assert!(
            descriptor.is_valid(),
            "{:?}",
            descriptor.report.diagnostics()
        );
        let snapshot = validate_mcp_design_source_snapshot_json(&snapshot(
            "aGVsbG8=",
            &content_digest(b"hello"),
        ));
        assert!(snapshot.is_valid(), "{:?}", snapshot.report.diagnostics());
        let summary = snapshot.summary().expect("redacted summary");
        assert_eq!(summary.artifact_count, 1);
        assert_eq!(
            summary.payload_verification,
            McpDesignSourceEvidenceStatus::Verified
        );
        let encoded = serde_json::to_string(&summary).expect("summary serializes");
        assert!(!encoded.contains("sample-provider"));
        assert!(!encoded.contains("design-document"));
        assert!(!encoded.contains("aGVsbG8="));
    }

    #[test]
    fn rejects_unsafe_or_duplicate_descriptor_yaml() {
        assert!(
            !validate_mcp_design_source_descriptor_yaml("---\n".to_owned().as_str()).is_valid()
        );
        let duplicate = DESCRIPTOR.replacen("id: example-source", "id: first\nid: second", 1);
        let checked = validate_mcp_design_source_descriptor_yaml(&duplicate);
        assert!(!checked.is_valid());
        assert!(checked.snapshot_reference().is_none());
    }

    #[test]
    fn rejects_duplicate_json_and_invalid_base64_or_digest() {
        let valid = snapshot("aGVsbG8=", &content_digest(b"hello"));
        let duplicate = valid.replacen("\"provider\":{", "\"provider\":{\"id\":\"duplicate\",", 1);
        assert!(!validate_mcp_design_source_snapshot_json(&duplicate).is_valid());
        let bad_base64 = valid.replace("aGVsbG8=", "A===");
        assert!(!validate_mcp_design_source_snapshot_json(&bad_base64).is_valid());
        let wrong_digest = valid.replace(
            &content_digest(b"hello"),
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        );
        let checked = validate_mcp_design_source_snapshot_json(&wrong_digest);
        assert!(!checked.is_valid());
        assert!(checked.summary().is_none());
        let rendered = format!("{checked:?}");
        assert!(!rendered.contains("sample-provider"));
        assert!(!rendered.contains("aGVsbG8="));
    }

    #[test]
    fn rejects_inconsistent_artifacts_and_invalid_timestamp() {
        let valid = snapshot("aGVsbG8=", &content_digest(b"hello"));
        assert!(
            !validate_mcp_design_source_snapshot_json(
                &valid.replace("text/markdown", "application/json")
            )
            .is_valid()
        );
        assert!(
            !validate_mcp_design_source_snapshot_json(
                &valid.replace("2026-08-27T12:34:56Z", "2026-19-27T12:34:56Z")
            )
            .is_valid()
        );
    }

    #[test]
    fn metadata_only_artifact_requires_matching_loss_and_allows_empty_losses_for_verified_capture()
    {
        let valid = snapshot("aGVsbG8=", &content_digest(b"hello"));
        assert!(validate_mcp_design_source_snapshot_json(&valid).is_valid());
        let metadata = valid.replace(
            "{\"kind\":\"base64\",\"payload\":\"aGVsbG8=\"}",
            "{\"kind\":\"metadata-only\",\"lossStatus\":\"manual\"}",
        );
        assert!(!validate_mcp_design_source_snapshot_json(&metadata).is_valid());
        let with_loss = metadata.replace(
            "\"losses\":[]",
            "\"losses\":[{\"id\":\"design-document\",\"status\":\"manual\"}]",
        );
        let checked = validate_mcp_design_source_snapshot_json(&with_loss);
        assert!(checked.is_valid(), "{:?}", checked.report.diagnostics());
        assert_eq!(
            checked
                .summary()
                .expect("redacted summary")
                .payload_verification,
            McpDesignSourceEvidenceStatus::Manual
        );
    }
}
