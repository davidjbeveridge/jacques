//! Versioned, serializable external-process protocol for JACQUES surface adapters.
//!
//! This crate is a *protocol contract*, not an adapter host. It neither starts
//! processes nor accesses workspaces. Hosts must separately enforce declared
//! path permissions before performing any read or write.

#![forbid(unsafe_code)]

use std::fmt;

use semver::Version;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

/// Current schema version for adapter descriptors and protocol messages.
pub const ADAPTER_API_SCHEMA_VERSION: &str = "1.0";
/// Canonical adapter descriptor kind.
pub const ADAPTER_DESCRIPTOR_KIND: &str = "jacques-adapter-descriptor";
/// Canonical client-to-adapter message kind.
pub const ADAPTER_REQUEST_KIND: &str = "jacques-adapter-request";
/// Canonical adapter-to-client message kind.
pub const ADAPTER_RESPONSE_KIND: &str = "jacques-adapter-response";
/// The sole protocol revision implemented by this crate.
pub const ADAPTER_PROTOCOL_VERSION: &str = "1.0.0";
/// Exact schema version for a lock-bound semantic-presentation projection.
pub const RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION: &str = "jacques-presentation-resolution/v1";
const RESOLVED_PRESENTATION_VALUE_MAX_BYTES: usize = 16 * 1024;
const RESOLVED_PRESENTATION_VALUES_MAX: usize = 4096;
/// A projection preserves the semantic resolver's portable-ID grammar while
/// bounding externally supplied identifiers for adapter process safety.
const RESOLVED_PRESENTATION_PORTABLE_ID_MAX_BYTES: usize = 256;

/// One resolved semantic value in deterministic variable-ID order.
///
/// This is a transport value, not a claim that the value is trusted CSS, XML,
/// or native-platform source. Each adapter remains responsible for selecting a
/// target-specific encoder and escaping policy.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedPresentationValue {
    pub variable_id: String,
    pub value: String,
}

/// Adapter-neutral, lock-bound semantic-presentation projection input.
///
/// A host constructs this only from an already-validated runtime resolution.
/// It intentionally carries no workspace path, lockfile, registry provenance,
/// or adapter-specific representation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedPresentationInput {
    pub schema_version: String,
    pub surface_id: String,
    pub capability_profile_id: String,
    pub mode_id: String,
    pub values: Vec<ResolvedPresentationValue>,
}

/// SHA-256 receipt for the canonical JSON representation of a resolved input.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedPresentationReceipt {
    pub schema_version: String,
    pub sha256: String,
}

impl ResolvedPresentationInput {
    /// Constructs and validates an adapter-neutral semantic projection.
    ///
    /// # Errors
    ///
    /// Returns an error when the input is not a deterministic, bounded,
    /// transport-safe projection.
    pub fn new(
        surface_id: impl Into<String>,
        capability_profile_id: impl Into<String>,
        mode_id: impl Into<String>,
        values: Vec<ResolvedPresentationValue>,
    ) -> Result<Self, ProtocolError> {
        let input = Self {
            schema_version: RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION.to_owned(),
            surface_id: surface_id.into(),
            capability_profile_id: capability_profile_id.into(),
            mode_id: mode_id.into(),
            values,
        };
        validate_resolved_presentation_input(&input)?;
        Ok(input)
    }

    /// Serializes this validated projection to its compact canonical JSON form.
    ///
    /// # Errors
    ///
    /// Returns an error if this public value was mutated into an invalid form.
    pub fn canonical_json(&self) -> Result<String, ProtocolError> {
        validate_resolved_presentation_input(self)?;
        serde_json::to_string(self).map_err(|_| {
            ProtocolError::new(
                "JACQUES-ADAPTER-023",
                "Resolved presentation input could not be serialized.",
            )
        })
    }

    /// Produces the stable SHA-256 receipt for [`Self::canonical_json`].
    ///
    /// # Errors
    ///
    /// Returns an error if this public value was mutated into an invalid form.
    pub fn receipt(&self) -> Result<ResolvedPresentationReceipt, ProtocolError> {
        let canonical_json = self.canonical_json()?;
        let sha256 = format!("{:x}", Sha256::digest(canonical_json.as_bytes()));
        Ok(ResolvedPresentationReceipt {
            schema_version: RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION.to_owned(),
            sha256,
        })
    }
}

/// Validates an adapter-neutral semantic-presentation projection before an
/// adapter applies target-specific escaping or generation.
///
/// # Errors
///
/// Returns an error for an unsupported schema, malformed IDs, empty or
/// noncanonical values, or strings unsafe for a text protocol.
pub fn validate_resolved_presentation_input(
    input: &ResolvedPresentationInput,
) -> Result<(), ProtocolError> {
    if input.schema_version != RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-019",
            "Resolved presentation input must use schema version jacques-presentation-resolution/v1.",
        ));
    }
    for (field, value) in [("surfaceId", &input.surface_id), ("modeId", &input.mode_id)] {
        validate_presentation_identifier(value, field)?;
    }
    validate_semantic_portable_identifier(&input.capability_profile_id, "capabilityProfileId")?;
    if input.values.is_empty() || input.values.len() > RESOLVED_PRESENTATION_VALUES_MAX {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-020",
            "values must contain a bounded non-empty ordered set of resolved values.",
        ));
    }
    for value in &input.values {
        validate_semantic_portable_identifier(&value.variable_id, "values.variableId")?;
        if value.value.is_empty()
            || value.value.len() > RESOLVED_PRESENTATION_VALUE_MAX_BYTES
            || contains_terminal_control(&value.value)
        {
            return Err(ProtocolError::new(
                "JACQUES-ADAPTER-021",
                "Resolved values must be non-empty, bounded, and free of control characters.",
            ));
        }
    }
    if input
        .values
        .windows(2)
        .all(|pair| pair[0].variable_id < pair[1].variable_id)
    {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-022",
            "Resolved values must be strictly ordered and unique by variableId.",
        ))
    }
}

/// A lexical workspace-relative path that cannot traverse outside its root.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct WorkspacePath(String);

impl WorkspacePath {
    /// Parses a portable, normalized workspace-relative path.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is absolute, non-normalized, or can traverse
    /// outside a workspace root.
    pub fn parse(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let value = value.into();
        if value.is_empty()
            || value.starts_with('/')
            || value.starts_with('\\')
            || value.contains('\\')
            || value.contains(':')
            || value.ends_with('/')
        {
            return Err(ProtocolError::invalid_path(&value));
        }
        if value.split('/').any(|part| {
            part.is_empty() || matches!(part, "." | "..") || part.chars().any(char::is_control)
        }) {
            return Err(ProtocolError::invalid_path(&value));
        }
        Ok(Self(value))
    }

    /// Returns the normalized portable representation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WorkspacePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for WorkspacePath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

/// Stable adapter identity.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterIdentity {
    /// Collision-resistant provider/name identifier, e.g. `acme/react`.
    pub id: String,
    /// Semantic version of the adapter implementation.
    pub version: String,
}

/// Explicit surface-adapter capability.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterCapability {
    Detect,
    Inspect,
    IndexComponents,
    GeneratePresentationBindings,
    InstallDevBridge,
    ValidateStaticStructure,
    BuildFixturePlan,
    CapturePlan,
    TestPlan,
}

/// A known framework or native surface family.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceFamily {
    React,
    Vue,
    Solid,
    Svelte,
    ReactNative,
    SwiftUi,
    Compose,
    Tauri,
    Generic,
}

/// An executable a host must make available before launching an adapter.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequiredExecutable {
    /// Bare executable name, not a shell fragment or a path.
    pub name: String,
    /// Optional semantic-version requirement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_requirement: Option<String>,
}

/// Read and write roots declared by an adapter. These are capabilities, not authority.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathPermissions {
    /// Roots from which the adapter may request a host read.
    pub read: Vec<WorkspacePath>,
    /// Roots to which the adapter may propose a host write.
    pub write: Vec<WorkspacePath>,
}

/// Discovery status of an unverified adapter descriptor.
///
/// This is deliberately not a conformance claim. Adapter conformance requires
/// separate execution evidence through the future conformance suite.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DescriptorDiscoveryStatus {
    Declared,
    UnverifiedDiscovery,
}

/// A versioned, closed descriptor for an external surface adapter.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterDescriptor {
    pub schema_version: String,
    pub kind: String,
    pub adapter: AdapterIdentity,
    /// Supported protocol revisions in deterministic ascending order.
    pub protocol_versions: Vec<String>,
    /// Capabilities in stable enum order.
    pub capabilities: Vec<AdapterCapability>,
    /// Surface families in stable enum order.
    pub surfaces: Vec<SurfaceFamily>,
    #[serde(default)]
    pub required_executables: Vec<RequiredExecutable>,
    pub paths: PathPermissions,
    pub discovery_status: DescriptorDiscoveryStatus,
}

/// Failure while deriving or parsing a canonical adapter-descriptor JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdapterDescriptorProjectionError {
    /// The YAML source could not be decoded into a JSON-compatible value.
    Input(String),
    /// The closed typed descriptor or its semantic ordering rules were invalid.
    Validation(ProtocolError),
    /// The typed descriptor could not be serialized as JSON.
    Serialization(String),
}

impl fmt::Display for AdapterDescriptorProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(message) | Self::Serialization(message) => formatter.write_str(message),
            Self::Validation(error) => {
                write!(formatter, "adapter descriptor validation failed: {error}")
            }
        }
    }
}

impl std::error::Error for AdapterDescriptorProjectionError {}

/// Projects valid authored adapter-descriptor YAML to canonical JSON.
///
/// This is an in-memory protocol-contract operation. It does not discover,
/// launch, or communicate with an adapter. Omitted `requiredExecutables`
/// normalizes to an empty array through the descriptor's typed default; an
/// omitted optional executable version requirement remains omitted.
///
/// # Errors
///
/// Returns an input, validation, or serialization error.
pub fn project_adapter_descriptor_yaml(
    source: &str,
) -> Result<String, AdapterDescriptorProjectionError> {
    let value = yaml_serde::from_str(source).map_err(|error| {
        AdapterDescriptorProjectionError::Input(format!(
            "adapter descriptor YAML could not be parsed: {error}"
        ))
    })?;
    let descriptor = serde_json::from_value(value).map_err(|error| {
        AdapterDescriptorProjectionError::Input(format!(
            "adapter descriptor YAML could not be decoded: {error}"
        ))
    })?;
    validate_descriptor(&descriptor).map_err(AdapterDescriptorProjectionError::Validation)?;
    serialize_adapter_descriptor_json(&descriptor)
        .map_err(|error| AdapterDescriptorProjectionError::Serialization(error.to_string()))
}

/// Serializes a valid typed descriptor as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns a validation error for a public value mutated out of conformance, or
/// a serialization error if the value cannot be represented as JSON.
pub fn serialize_adapter_descriptor_json(
    descriptor: &AdapterDescriptor,
) -> Result<String, AdapterDescriptorProjectionError> {
    validate_descriptor(descriptor).map_err(AdapterDescriptorProjectionError::Validation)?;
    let mut result = serde_json::to_string_pretty(descriptor)
        .map_err(|error| AdapterDescriptorProjectionError::Serialization(error.to_string()))?;
    result.push('\n');
    Ok(result)
}

/// Parses only the exact canonical JSON projection of a valid descriptor.
///
/// The closed serde type and existing descriptor semantic validation are both
/// enforced before byte-for-byte canonicality is accepted.
///
/// # Errors
///
/// Returns an input, validation, serialization, or canonicality error.
pub fn parse_canonical_adapter_descriptor_json(
    source: &str,
) -> Result<AdapterDescriptor, AdapterDescriptorProjectionError> {
    let descriptor = serde_json::from_str(source).map_err(|error| {
        AdapterDescriptorProjectionError::Input(format!(
            "adapter descriptor JSON could not be parsed: {error}"
        ))
    })?;
    validate_descriptor(&descriptor).map_err(AdapterDescriptorProjectionError::Validation)?;
    let canonical = serialize_adapter_descriptor_json(&descriptor)?;
    if source != canonical {
        return Err(AdapterDescriptorProjectionError::Input(
            "adapter descriptor JSON is valid but is not the canonical projection".to_owned(),
        ));
    }
    Ok(descriptor)
}

/// Explicit protocol negotiation, sent before requests.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProtocolHello {
    pub schema_version: String,
    pub kind: String,
    pub protocol_versions: Vec<String>,
}

/// Deterministic negotiation result.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProtocolHelloResult {
    pub schema_version: String,
    pub kind: String,
    pub protocol_version: String,
    pub adapter: AdapterIdentity,
    pub capabilities: Vec<AdapterCapability>,
}

/// An immutable capability context established by a successful hello exchange.
///
/// A host must retain this exact value for one external-process session and use
/// [`validate_session_request`] and [`validate_session_response`] before any I/O.
/// It is intentionally not a wire message and contains no process handle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterSession {
    adapter: AdapterIdentity,
    protocol_version: String,
    capabilities: Vec<AdapterCapability>,
    paths: PathPermissions,
}

impl AdapterSession {
    /// Returns the identity fixed during negotiation.
    #[must_use]
    pub fn adapter(&self) -> &AdapterIdentity {
        &self.adapter
    }

    /// Returns the sole protocol revision allowed for this session.
    #[must_use]
    pub fn protocol_version(&self) -> &str {
        &self.protocol_version
    }
}

/// A surface reference that contains no host-specific absolute path.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurfaceReference {
    pub id: String,
    pub root: WorkspacePath,
}

/// Closed operation set corresponding to the conceptual `SurfaceAdapter` contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AdapterOperation {
    Detect {
        evidence_root: WorkspacePath,
    },
    Inspect {
        surface: SurfaceReference,
    },
    IndexComponents {
        surface: SurfaceReference,
    },
    GeneratePresentationBindings {
        profile_id: String,
        output_root: WorkspacePath,
    },
    InstallDevBridge {
        surface: SurfaceReference,
        output_root: WorkspacePath,
    },
    ValidateStaticStructure {
        surface: SurfaceReference,
    },
    BuildFixturePlan {
        component_id: String,
        contract_path: WorkspacePath,
        output_root: WorkspacePath,
    },
    CapturePlan {
        surface: SurfaceReference,
        target_id: String,
        output_root: WorkspacePath,
    },
    TestPlan {
        surface: SurfaceReference,
        output_root: WorkspacePath,
    },
}

impl AdapterOperation {
    /// Required descriptor capability for this operation.
    #[must_use]
    pub const fn required_capability(&self) -> AdapterCapability {
        match self {
            Self::Detect { .. } => AdapterCapability::Detect,
            Self::Inspect { .. } => AdapterCapability::Inspect,
            Self::IndexComponents { .. } => AdapterCapability::IndexComponents,
            Self::GeneratePresentationBindings { .. } => {
                AdapterCapability::GeneratePresentationBindings
            }
            Self::InstallDevBridge { .. } => AdapterCapability::InstallDevBridge,
            Self::ValidateStaticStructure { .. } => AdapterCapability::ValidateStaticStructure,
            Self::BuildFixturePlan { .. } => AdapterCapability::BuildFixturePlan,
            Self::CapturePlan { .. } => AdapterCapability::CapturePlan,
            Self::TestPlan { .. } => AdapterCapability::TestPlan,
        }
    }
}

/// A request after successful protocol negotiation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterRequest {
    pub schema_version: String,
    pub kind: String,
    pub request_id: String,
    pub protocol_version: String,
    pub operation: AdapterOperation,
}

/// A deterministic artifact reference. It names an output but carries no executable content.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactReference {
    pub path: WorkspacePath,
    pub sha256: String,
}

/// Stable structured issue for a completed adapter operation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterDiagnostic {
    pub code: String,
    pub severity: AdapterDiagnosticSeverity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<WorkspacePath>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AdapterDiagnosticSeverity {
    Error,
    Warning,
    Note,
}

/// Closed success result set. Plans name requested work; they never carry a command to execute.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "camelCase", deny_unknown_fields)]
pub enum AdapterResult {
    Detection {
        detected: bool,
        evidence: Vec<ArtifactReference>,
    },
    Inspection {
        surface: SurfaceReference,
        facts: Vec<String>,
    },
    ComponentIndex {
        components: Vec<ArtifactReference>,
    },
    GeneratedArtifacts {
        artifacts: Vec<ArtifactReference>,
    },
    PatchPlan {
        artifacts: Vec<ArtifactReference>,
    },
    Validation {
        diagnostics: Vec<AdapterDiagnostic>,
    },
    FixturePlan {
        fixtures: Vec<ArtifactReference>,
    },
    CapturePlan {
        captures: Vec<ArtifactReference>,
    },
    TestPlan {
        tests: Vec<ArtifactReference>,
    },
}

/// Closed protocol-level failure code.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterErrorCode {
    InvalidRequest,
    UnsupportedProtocol,
    UnsupportedOperation,
    CapabilityUnavailable,
    SurfaceNotFound,
    Failed,
}

/// Structured failure with no executable payload.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterError {
    pub code: AdapterErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

/// A deterministic request result envelope.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterResponse {
    pub schema_version: String,
    pub kind: String,
    pub request_id: String,
    pub protocol_version: String,
    pub outcome: AdapterOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub enum AdapterOutcome {
    Success { result: AdapterResult },
    Failure { error: AdapterError },
}

/// Validation failure for protocol data before a host takes action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtocolError {
    pub code: &'static str,
    pub message: String,
}

impl ProtocolError {
    fn invalid_path(_value: &str) -> Self {
        Self {
            code: "JACQUES-ADAPTER-001",
            // `WorkspacePath` is a public protocol boundary. Do not reflect an
            // invalid value here: it may contain terminal control sequences.
            message: "Workspace path must be normalized, relative, and traversal-free.".into(),
        }
    }
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ProtocolError {}

/// Validates a descriptor and its deterministic ordering rules.
///
/// # Errors
///
/// Returns an error for an invalid descriptor, unsafe path, unsupported schema,
/// malformed version, or noncanonical collection order.
pub fn validate_descriptor(descriptor: &AdapterDescriptor) -> Result<(), ProtocolError> {
    require_schema(
        &descriptor.schema_version,
        ADAPTER_DESCRIPTOR_KIND,
        &descriptor.kind,
    )?;
    validate_identity(&descriptor.adapter)?;
    nonempty_ordered_versions(&descriptor.protocol_versions, "protocolVersions")?;
    ordered_unique(&descriptor.capabilities, "capabilities")?;
    ordered_unique(&descriptor.surfaces, "surfaces")?;
    ordered_paths(&descriptor.paths.read, "paths.read")?;
    ordered_paths(&descriptor.paths.write, "paths.write")?;
    for executable in &descriptor.required_executables {
        validate_executable(executable)?;
    }
    ordered_unique_executables(&descriptor.required_executables)?;
    Ok(())
}

/// Validates a hello offer and returns the mutually supported protocol revision.
///
/// # Errors
///
/// Returns an error for invalid inputs or when there is no mutually supported revision.
pub fn negotiate(
    hello: &ProtocolHello,
    descriptor: &AdapterDescriptor,
) -> Result<ProtocolHelloResult, ProtocolError> {
    require_schema(&hello.schema_version, "jacques-adapter-hello", &hello.kind)?;
    validate_descriptor(descriptor)?;
    nonempty_ordered_versions(&hello.protocol_versions, "protocolVersions")?;
    let protocol_version = hello
        .protocol_versions
        .iter()
        .rev()
        .find(|version| descriptor.protocol_versions.binary_search(version).is_ok())
        .cloned()
        .ok_or_else(|| {
            ProtocolError::new(
                "JACQUES-ADAPTER-007",
                "No mutually supported adapter protocol version.",
            )
        })?;
    Ok(ProtocolHelloResult {
        schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
        kind: "jacques-adapter-hello-result".to_owned(),
        protocol_version,
        adapter: descriptor.adapter.clone(),
        capabilities: descriptor.capabilities.clone(),
    })
}

/// Establishes an immutable protocol and path-permission session.
///
/// # Errors
///
/// Returns an error when the descriptor or hello offer is invalid, or they do
/// not share a protocol revision.
pub fn establish_session(
    hello: &ProtocolHello,
    descriptor: &AdapterDescriptor,
) -> Result<AdapterSession, ProtocolError> {
    let negotiated = negotiate(hello, descriptor)?;
    Ok(AdapterSession {
        adapter: negotiated.adapter,
        protocol_version: negotiated.protocol_version,
        capabilities: descriptor.capabilities.clone(),
        paths: descriptor.paths.clone(),
    })
}

/// Validates that a request uses the negotiated revision and advertised capability.
///
/// # Errors
///
/// Returns an error for an invalid request, unadvertised revision, or unavailable capability.
pub fn validate_request(
    request: &AdapterRequest,
    descriptor: &AdapterDescriptor,
) -> Result<(), ProtocolError> {
    require_schema(&request.schema_version, ADAPTER_REQUEST_KIND, &request.kind)?;
    validate_descriptor(descriptor)?;
    validate_id(&request.request_id, "requestId")?;
    validate_version(&request.protocol_version, "protocolVersion")?;
    if descriptor
        .protocol_versions
        .binary_search(&request.protocol_version)
        .is_err()
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-008",
            "Request protocolVersion is not advertised by the adapter.",
        ));
    }
    if !descriptor
        .capabilities
        .contains(&request.operation.required_capability())
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-009",
            "Request operation is not advertised by the adapter.",
        ));
    }
    validate_operation(&request.operation)
}

/// Validates a request against its previously negotiated immutable session.
///
/// This is the pure host-side boundary that binds the request to one selected
/// protocol version and constrains every operation input to declared read/write
/// roots. It does not perform I/O.
///
/// # Errors
///
/// Returns an error if the request does not match the session, asks for an
/// unavailable capability, or references a path outside its declared roots.
pub fn validate_session_request(
    session: &AdapterSession,
    request: &AdapterRequest,
) -> Result<(), ProtocolError> {
    require_schema(&request.schema_version, ADAPTER_REQUEST_KIND, &request.kind)?;
    validate_id(&request.request_id, "requestId")?;
    validate_version(&request.protocol_version, "protocolVersion")?;
    if request.protocol_version != session.protocol_version {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-014",
            "Request protocolVersion does not match the negotiated session version.",
        ));
    }
    if !session
        .capabilities
        .contains(&request.operation.required_capability())
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-009",
            "Request operation is not available in the negotiated session.",
        ));
    }
    validate_operation(&request.operation)?;
    for path in operation_read_paths(&request.operation) {
        require_under_roots(path, &session.paths.read, "read")?;
    }
    for path in operation_write_paths(&request.operation) {
        require_under_roots(path, &session.paths.write, "write")?;
    }
    Ok(())
}

/// Validates a response independently of any external process.
///
/// # Errors
///
/// Returns an error for an invalid envelope or non-deterministically ordered output.
pub fn validate_response(response: &AdapterResponse) -> Result<(), ProtocolError> {
    require_schema(
        &response.schema_version,
        ADAPTER_RESPONSE_KIND,
        &response.kind,
    )?;
    validate_id(&response.request_id, "requestId")?;
    validate_version(&response.protocol_version, "protocolVersion")?;
    match &response.outcome {
        AdapterOutcome::Success { result } => validate_result(result),
        AdapterOutcome::Failure { error } => {
            if error.message.trim().is_empty() || contains_terminal_control(&error.message) {
                Err(ProtocolError::new(
                    "JACQUES-ADAPTER-010",
                    "Error messages cannot be blank or contain terminal control characters.",
                ))
            } else if error
                .remediation
                .as_ref()
                .is_some_and(|value| contains_terminal_control(value))
            {
                Err(ProtocolError::new(
                    "JACQUES-ADAPTER-010",
                    "Error remediation cannot contain terminal control characters.",
                ))
            } else {
                Ok(())
            }
        }
    }
}

/// Validates a response against both the negotiated session and its request.
///
/// In addition to envelope validation, this binds request ID and protocol
/// revision, checks that the result corresponds to the requested operation,
/// and constrains every result artifact, patch, and diagnostic path to both
/// the applicable descriptor roots and the operation's requested root. The
/// operation-root policy is deliberately lexical and has no fallback to
/// another declared root: detection evidence uses `evidence_root`;
/// inspection, component indexes, and validation diagnostics use
/// `surface.root`; and emitted artifacts use their explicit `output_root`.
/// Inspection additionally requires the returned surface reference to exactly
/// equal the requested surface reference.
///
/// # Errors
///
/// Returns an error if the response is not for the active session/request, is
/// not the result of the requested operation, or exceeds declared paths.
pub fn validate_session_response(
    session: &AdapterSession,
    request: &AdapterRequest,
    response: &AdapterResponse,
) -> Result<(), ProtocolError> {
    validate_session_request(session, request)?;
    validate_response(response)?;
    if response.request_id != request.request_id {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-015",
            "Response requestId does not match the active request.",
        ));
    }
    if response.protocol_version != session.protocol_version {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-014",
            "Response protocolVersion does not match the negotiated session version.",
        ));
    }
    let AdapterOutcome::Success { result } = &response.outcome else {
        return Ok(());
    };
    if !result_matches_operation(&request.operation, result) {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-016",
            "Response result does not correspond to the requested operation.",
        ));
    }
    for path in result_read_paths(result) {
        require_under_roots(path, &session.paths.read, "read")?;
    }
    for path in result_write_paths(result) {
        require_under_roots(path, &session.paths.write, "write")?;
    }
    let root = operation_result_root(&request.operation);
    for path in result_paths(result) {
        require_under_roots(path, std::slice::from_ref(root), "requested operation")?;
    }
    if let (
        AdapterOperation::Inspect {
            surface: requested_surface,
        },
        AdapterResult::Inspection {
            surface: returned_surface,
            ..
        },
    ) = (&request.operation, result)
    {
        if returned_surface != requested_surface {
            return Err(ProtocolError::new(
                "JACQUES-ADAPTER-018",
                "Inspection result surface must exactly match the requested surface.",
            ));
        }
    }
    Ok(())
}

fn require_schema(version: &str, expected_kind: &str, kind: &str) -> Result<(), ProtocolError> {
    if version != ADAPTER_API_SCHEMA_VERSION || kind != expected_kind {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-002",
            format!("Expected {expected_kind} schema version {ADAPTER_API_SCHEMA_VERSION}."),
        ));
    }
    Ok(())
}
fn validate_identity(identity: &AdapterIdentity) -> Result<(), ProtocolError> {
    let (namespace, name, extra) = (
        identity.id.split('/').next(),
        identity.id.split('/').nth(1),
        identity.id.split('/').nth(2),
    );
    if extra.is_some() || !namespace.is_some_and(valid_id_part) || !name.is_some_and(valid_id_part)
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-003",
            "adapter.id must be a lowercase namespace/name identifier.",
        ));
    }
    validate_version(&identity.version, "adapter.version")
}
fn valid_id_part(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}
fn validate_presentation_identifier(value: &str, field: &str) -> Result<(), ProtocolError> {
    let bytes = value.as_bytes();
    if !(2..=64).contains(&bytes.len())
        || !bytes.first().is_some_and(u8::is_ascii_lowercase)
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-019",
            format!("{field} must be a 2–64 character lowercase identifier."),
        ));
    }
    Ok(())
}
fn validate_semantic_portable_identifier(value: &str, field: &str) -> Result<(), ProtocolError> {
    let bytes = value.as_bytes();
    if bytes.is_empty()
        || bytes.len() > RESOLVED_PRESENTATION_PORTABLE_ID_MAX_BYTES
        || !bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-019",
            format!(
                "{field} must be a bounded portable semantic identifier beginning with an ASCII alphanumeric character."
            ),
        ));
    }
    Ok(())
}
fn validate_id(value: &str, field: &str) -> Result<(), ProtocolError> {
    if value.is_empty() || value.len() > 128 || contains_terminal_control(value) {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-004",
            format!("{field} must be a non-empty, control-character-free identifier."),
        ));
    }
    Ok(())
}
fn validate_version(value: &str, field: &str) -> Result<(), ProtocolError> {
    Version::parse(value).map(|_| ()).map_err(|_| {
        ProtocolError::new(
            "JACQUES-ADAPTER-005",
            format!("{field} must be a semantic version."),
        )
    })
}
fn validate_executable(executable: &RequiredExecutable) -> Result<(), ProtocolError> {
    if !valid_id_part(&executable.name) {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-006",
            "requiredExecutables.name must be a bare lowercase executable identifier.",
        ));
    }
    if let Some(requirement) = &executable.version_requirement {
        semver::VersionReq::parse(requirement).map_err(|_| {
            ProtocolError::new(
                "JACQUES-ADAPTER-005",
                "requiredExecutables.versionRequirement must be a semantic-version requirement.",
            )
        })?;
    }
    Ok(())
}
fn ordered_unique_executables(values: &[RequiredExecutable]) -> Result<(), ProtocolError> {
    // An executable name identifies one host dependency. Its optional version
    // requirement refines that one dependency rather than introducing a
    // second identity, so ordering and uniqueness are both by name.
    if values.windows(2).all(|pair| pair[0].name < pair[1].name) {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-011",
            "requiredExecutables must be strictly ordered and unique by name for deterministic exchange.",
        ))
    }
}
fn ordered_unique<T: Ord>(values: &[T], field: &str) -> Result<(), ProtocolError> {
    if values.windows(2).all(|pair| pair[0] < pair[1]) {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-011",
            format!("{field} must be strictly ordered and unique for deterministic exchange."),
        ))
    }
}
fn nonempty_ordered_versions(values: &[String], field: &str) -> Result<(), ProtocolError> {
    if values.is_empty() {
        return Err(ProtocolError::new(
            "JACQUES-ADAPTER-017",
            format!("{field} must contain at least one semantic version."),
        ));
    }
    for value in values {
        validate_version(value, field)?;
    }
    let parsed = values
        .iter()
        .map(|value| Version::parse(value).expect("validated semantic version"))
        .collect::<Vec<_>>();
    ordered_unique(&parsed, field)
}
fn ordered_paths(values: &[WorkspacePath], field: &str) -> Result<(), ProtocolError> {
    ordered_unique(values, field)
}

fn operation_read_paths(operation: &AdapterOperation) -> Vec<&WorkspacePath> {
    match operation {
        AdapterOperation::Detect { evidence_root } => vec![evidence_root],
        AdapterOperation::GeneratePresentationBindings { .. } => vec![],
        AdapterOperation::Inspect { surface }
        | AdapterOperation::IndexComponents { surface }
        | AdapterOperation::ValidateStaticStructure { surface }
        | AdapterOperation::InstallDevBridge { surface, .. }
        | AdapterOperation::CapturePlan { surface, .. }
        | AdapterOperation::TestPlan { surface, .. } => vec![&surface.root],
        AdapterOperation::BuildFixturePlan { contract_path, .. } => vec![contract_path],
    }
}

fn operation_write_paths(operation: &AdapterOperation) -> Vec<&WorkspacePath> {
    match operation {
        AdapterOperation::GeneratePresentationBindings { output_root, .. }
        | AdapterOperation::InstallDevBridge { output_root, .. }
        | AdapterOperation::BuildFixturePlan { output_root, .. }
        | AdapterOperation::CapturePlan { output_root, .. }
        | AdapterOperation::TestPlan { output_root, .. } => vec![output_root],
        _ => vec![],
    }
}

fn result_read_paths(result: &AdapterResult) -> Vec<&WorkspacePath> {
    match result {
        AdapterResult::Detection { evidence, .. }
        | AdapterResult::ComponentIndex {
            components: evidence,
        } => evidence.iter().map(|artifact| &artifact.path).collect(),
        AdapterResult::Inspection { surface, .. } => vec![&surface.root],
        AdapterResult::Validation { diagnostics } => diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.path.as_ref())
            .collect(),
        AdapterResult::GeneratedArtifacts { .. }
        | AdapterResult::PatchPlan { .. }
        | AdapterResult::FixturePlan { .. }
        | AdapterResult::CapturePlan { .. }
        | AdapterResult::TestPlan { .. } => vec![],
    }
}

fn result_write_paths(result: &AdapterResult) -> Vec<&WorkspacePath> {
    let artifacts = match result {
        AdapterResult::GeneratedArtifacts { artifacts }
        | AdapterResult::PatchPlan { artifacts } => Some(artifacts),
        AdapterResult::FixturePlan { fixtures } => Some(fixtures),
        AdapterResult::CapturePlan { captures } => Some(captures),
        AdapterResult::TestPlan { tests } => Some(tests),
        AdapterResult::Detection { .. }
        | AdapterResult::Inspection { .. }
        | AdapterResult::ComponentIndex { .. }
        | AdapterResult::Validation { .. } => None,
    };
    artifacts
        .into_iter()
        .flatten()
        .map(|artifact| &artifact.path)
        .collect()
}

/// Returns the one operation-scoped root that may contain successful-result
/// paths. Every result that names a path has an explicit corresponding root.
fn operation_result_root(operation: &AdapterOperation) -> &WorkspacePath {
    match operation {
        AdapterOperation::Detect { evidence_root } => evidence_root,
        AdapterOperation::Inspect { surface }
        | AdapterOperation::IndexComponents { surface }
        | AdapterOperation::ValidateStaticStructure { surface } => &surface.root,
        AdapterOperation::GeneratePresentationBindings { output_root, .. }
        | AdapterOperation::InstallDevBridge { output_root, .. }
        | AdapterOperation::BuildFixturePlan { output_root, .. }
        | AdapterOperation::CapturePlan { output_root, .. }
        | AdapterOperation::TestPlan { output_root, .. } => output_root,
    }
}

/// Paths emitted by a successful result which must remain inside the
/// operation-scoped root. Their declared read/write classification is checked
/// separately above.
fn result_paths(result: &AdapterResult) -> Vec<&WorkspacePath> {
    match result {
        AdapterResult::Detection { evidence, .. }
        | AdapterResult::ComponentIndex {
            components: evidence,
        }
        | AdapterResult::GeneratedArtifacts {
            artifacts: evidence,
        }
        | AdapterResult::PatchPlan {
            artifacts: evidence,
        }
        | AdapterResult::FixturePlan { fixtures: evidence }
        | AdapterResult::CapturePlan { captures: evidence }
        | AdapterResult::TestPlan { tests: evidence } => {
            evidence.iter().map(|artifact| &artifact.path).collect()
        }
        AdapterResult::Inspection { surface, .. } => vec![&surface.root],
        AdapterResult::Validation { diagnostics } => diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.path.as_ref())
            .collect(),
    }
}

fn result_matches_operation(operation: &AdapterOperation, result: &AdapterResult) -> bool {
    matches!(
        (operation, result),
        (
            AdapterOperation::Detect { .. },
            AdapterResult::Detection { .. }
        ) | (
            AdapterOperation::Inspect { .. },
            AdapterResult::Inspection { .. }
        ) | (
            AdapterOperation::IndexComponents { .. },
            AdapterResult::ComponentIndex { .. }
        ) | (
            AdapterOperation::GeneratePresentationBindings { .. },
            AdapterResult::GeneratedArtifacts { .. }
        ) | (
            AdapterOperation::InstallDevBridge { .. },
            AdapterResult::PatchPlan { .. }
        ) | (
            AdapterOperation::ValidateStaticStructure { .. },
            AdapterResult::Validation { .. }
        ) | (
            AdapterOperation::BuildFixturePlan { .. },
            AdapterResult::FixturePlan { .. }
        ) | (
            AdapterOperation::CapturePlan { .. },
            AdapterResult::CapturePlan { .. }
        ) | (
            AdapterOperation::TestPlan { .. },
            AdapterResult::TestPlan { .. }
        )
    )
}

fn require_under_roots(
    path: &WorkspacePath,
    roots: &[WorkspacePath],
    access: &str,
) -> Result<(), ProtocolError> {
    if roots.iter().any(|root| path_is_under(path, root)) {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-018",
            format!("Path '{path}' is outside all declared {access} roots."),
        ))
    }
}

fn path_is_under(path: &WorkspacePath, root: &WorkspacePath) -> bool {
    path == root
        || path
            .as_str()
            .strip_prefix(root.as_str())
            .is_some_and(|suffix| suffix.starts_with('/'))
}
fn validate_operation(operation: &AdapterOperation) -> Result<(), ProtocolError> {
    match operation {
        AdapterOperation::Detect { .. } => Ok(()),
        AdapterOperation::Inspect { surface }
        | AdapterOperation::IndexComponents { surface }
        | AdapterOperation::ValidateStaticStructure { surface }
        | AdapterOperation::InstallDevBridge { surface, .. }
        | AdapterOperation::TestPlan { surface, .. } => validate_surface(surface),
        AdapterOperation::GeneratePresentationBindings {
            profile_id,
            output_root,
        } => {
            validate_id(profile_id, "profileId")?;
            let _ = output_root;
            Ok(())
        }
        AdapterOperation::BuildFixturePlan {
            component_id,
            contract_path,
            output_root,
        } => {
            validate_id(component_id, "componentId")?;
            let _ = contract_path;
            let _ = output_root;
            Ok(())
        }
        AdapterOperation::CapturePlan {
            surface, target_id, ..
        } => {
            validate_surface(surface)?;
            validate_id(target_id, "targetId")
        }
    }
}
fn validate_surface(surface: &SurfaceReference) -> Result<(), ProtocolError> {
    validate_id(&surface.id, "surface.id")
}
fn validate_result(result: &AdapterResult) -> Result<(), ProtocolError> {
    match result {
        AdapterResult::Detection { evidence, .. } => ordered_artifacts(evidence),
        AdapterResult::Inspection { surface, facts } => {
            validate_surface(surface)?;
            ordered_strings(facts, "facts")
        }
        AdapterResult::ComponentIndex { components } => ordered_artifacts(components),
        AdapterResult::GeneratedArtifacts { artifacts }
        | AdapterResult::PatchPlan { artifacts } => ordered_artifacts(artifacts),
        AdapterResult::Validation { diagnostics } => ordered_diagnostics(diagnostics),
        AdapterResult::FixturePlan { fixtures } => ordered_artifacts(fixtures),
        AdapterResult::CapturePlan { captures } => ordered_artifacts(captures),
        AdapterResult::TestPlan { tests } => ordered_artifacts(tests),
    }
}
fn ordered_artifacts(values: &[ArtifactReference]) -> Result<(), ProtocolError> {
    if values.iter().all(|value| valid_sha256(&value.sha256))
        && values.windows(2).all(|pair| pair[0].path < pair[1].path)
    {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-012",
            "Artifact paths must be strictly ordered and sha256 must be a lowercase SHA-256 digest.",
        ))
    }
}
fn ordered_diagnostics(values: &[AdapterDiagnostic]) -> Result<(), ProtocolError> {
    let ordered = values
        .windows(2)
        .all(|pair| diagnostic_key(&pair[0]) < diagnostic_key(&pair[1]));
    if values.iter().any(|diagnostic| {
        diagnostic.code.is_empty()
            || diagnostic.message.trim().is_empty()
            || contains_terminal_control(&diagnostic.code)
            || contains_terminal_control(&diagnostic.message)
    }) || !ordered
    {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-013",
            "Diagnostics must have content and be strictly ordered by path, code, severity, and message.",
        ))
    } else {
        Ok(())
    }
}
fn diagnostic_key(value: &AdapterDiagnostic) -> (&str, &str, AdapterDiagnosticSeverity, &str) {
    (
        value.path.as_ref().map_or("", WorkspacePath::as_str),
        &value.code,
        value.severity,
        &value.message,
    )
}
fn ordered_strings(values: &[String], field: &str) -> Result<(), ProtocolError> {
    if values.windows(2).all(|pair| pair[0] < pair[1])
        && values
            .iter()
            .all(|value| !value.trim().is_empty() && !contains_terminal_control(value))
    {
        Ok(())
    } else {
        Err(ProtocolError::new(
            "JACQUES-ADAPTER-011",
            format!("{field} must be non-empty, strictly ordered, and unique."),
        ))
    }
}

/// C0 and C1 controls, including ESC, are unsafe in protocol text because
/// callers commonly render diagnostics and facts in terminals or logs.
fn contains_terminal_control(value: &str) -> bool {
    value.chars().any(char::is_control)
}
fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod resolved_presentation_tests {
    use super::{
        RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION, ResolvedPresentationInput,
        ResolvedPresentationValue, validate_resolved_presentation_input,
    };

    fn valid_input() -> ResolvedPresentationInput {
        ResolvedPresentationInput::new(
            "web",
            "Desktop.profile_v1",
            "dark",
            vec![
                ResolvedPresentationValue {
                    variable_id: "color.accent_primary".to_owned(),
                    value: "#112233".to_owned(),
                },
                ResolvedPresentationValue {
                    variable_id: "space-md".to_owned(),
                    value: "16px".to_owned(),
                },
            ],
        )
        .expect("valid resolved presentation input")
    }

    #[test]
    fn resolved_presentation_canonical_json_and_receipt_are_deterministic() {
        let input = valid_input();
        let expected = r##"{"schemaVersion":"jacques-presentation-resolution/v1","surfaceId":"web","capabilityProfileId":"Desktop.profile_v1","modeId":"dark","values":[{"variableId":"color.accent_primary","value":"#112233"},{"variableId":"space-md","value":"16px"}]}"##;
        assert_eq!(input.canonical_json().expect("JSON"), expected);
        assert_eq!(
            input.receipt().expect("receipt"),
            input.receipt().expect("receipt")
        );
        assert_eq!(
            input.receipt().expect("receipt").schema_version,
            RESOLVED_PRESENTATION_INPUT_SCHEMA_VERSION
        );
    }

    #[test]
    fn resolved_presentation_rejects_schema_ids_values_and_controls() {
        let mut input = valid_input();
        input.schema_version = "jacques-presentation-resolution/v2".to_owned();
        assert!(validate_resolved_presentation_input(&input).is_err());

        for invalid_id in [
            "a",
            "UPPER",
            "has.dot",
            "has_under",
            "1leading",
            &"a".repeat(65),
        ] {
            assert!(
                ResolvedPresentationInput::new(
                    invalid_id,
                    "Desktop.profile_v1",
                    "dark",
                    valid_input().values,
                )
                .is_err(),
                "{invalid_id}"
            );
        }

        for invalid_portable_id in [".profile", "_profile", "-profile", "profile\u{001b}"] {
            assert!(
                ResolvedPresentationInput::new(
                    "web",
                    invalid_portable_id,
                    "dark",
                    valid_input().values,
                )
                .is_err(),
                "{invalid_portable_id}"
            );
            assert!(
                ResolvedPresentationInput::new(
                    "web",
                    "Desktop.profile_v1",
                    "dark",
                    vec![ResolvedPresentationValue {
                        variable_id: invalid_portable_id.to_owned(),
                        value: "16px".to_owned(),
                    }],
                )
                .is_err(),
                "{invalid_portable_id}"
            );
        }

        assert!(
            ResolvedPresentationInput::new("web", "Desktop.profile_v1", "dark", vec![]).is_err()
        );
        assert!(
            ResolvedPresentationInput::new(
                "web",
                "Desktop.profile_v1",
                "dark",
                vec![ResolvedPresentationValue {
                    variable_id: "color.accent_primary".to_owned(),
                    value: "bad\u{001b}[2J".to_owned(),
                }],
            )
            .is_err()
        );
    }

    #[test]
    fn resolved_presentation_rejects_noncanonical_value_order() {
        assert!(
            ResolvedPresentationInput::new(
                "web",
                "Desktop.profile_v1",
                "dark",
                vec![
                    ResolvedPresentationValue {
                        variable_id: "space-md".to_owned(),
                        value: "16px".to_owned(),
                    },
                    ResolvedPresentationValue {
                        variable_id: "color.accent_primary".to_owned(),
                        value: "#112233".to_owned(),
                    },
                ],
            )
            .is_err()
        );
    }
}
