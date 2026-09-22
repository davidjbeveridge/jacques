//! Stable, serializable contracts shared by JACQUES operations.
//!
//! These types are an internal provisional v1 contract while source
//! reconciliation remains open. Their shape is intentionally broad enough for
//! CLI, MCP, Studio, CI, and adapters to share one operation model.

#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The current operation-envelope schema version.
pub const OPERATION_SCHEMA_VERSION: &str = "1.0";

/// The current JACQUES manifest schema version.
pub const MANIFEST_SCHEMA_VERSION: &str = "1.0";

/// The canonical manifest kind.
pub const MANIFEST_KIND: &str = "jacques-manifest";

/// The current JACQUES lockfile schema version.
pub const LOCKFILE_SCHEMA_VERSION: &str = "1.1";

/// The original self-workspace lockfile schema version.
pub const LOCKFILE_SCHEMA_VERSION_V1_0: &str = "1.0";

/// The local workspace-graph lockfile schema version.
pub const LOCKFILE_SCHEMA_VERSION_V1_1: &str = "1.1";

/// The canonical generated lockfile kind.
pub const LOCKFILE_KIND: &str = "jacques-lockfile";

/// Original authored component-contract schema version.
pub const COMPONENT_CONTRACT_SCHEMA_VERSION_V1_0: &str = "1.0";

/// Application-policy authored component-contract schema version.
pub const COMPONENT_CONTRACT_SCHEMA_VERSION_V1_1: &str = "1.1";

/// Compatibility alias for the original authored component-contract schema version.
pub const COMPONENT_CONTRACT_SCHEMA_VERSION: &str = COMPONENT_CONTRACT_SCHEMA_VERSION_V1_0;

/// The canonical authored component-contract kind.
pub const COMPONENT_CONTRACT_KIND: &str = "jacques-component-contract";

/// The current canonical component-registry schema version.
pub const COMPONENT_REGISTRY_SCHEMA_VERSION: &str = "1.0";

/// The canonical component-registry kind.
pub const COMPONENT_REGISTRY_KIND: &str = "jacques-component-registry";

/// The current authored component-promotion request schema version.
pub const COMPONENT_PROMOTION_REQUEST_SCHEMA_VERSION: &str = "1.0";
/// Canonical component-promotion request kind.
pub const COMPONENT_PROMOTION_REQUEST_KIND: &str = "jacques-component-promotion-request";

/// Original authored UI change-packet schema version.
pub const UI_CHANGE_PACKET_SCHEMA_VERSION_V1_0: &str = "1.0";

/// Application-policy authored UI change-packet schema version.
pub const UI_CHANGE_PACKET_SCHEMA_VERSION_V1_1: &str = "1.1";

/// Compatibility alias for the original authored UI change-packet schema version.
pub const UI_CHANGE_PACKET_SCHEMA_VERSION: &str = UI_CHANGE_PACKET_SCHEMA_VERSION_V1_0;

/// The canonical authored UI change-packet kind.
pub const UI_CHANGE_PACKET_KIND: &str = "jacques-ui-change-packet";

/// The review-bound, one-document mutation-plan contract.
pub const CHANGE_PLAN_SCHEMA_VERSION: &str = "1.0";
/// Canonical review-bound mutation-plan kind.
pub const CHANGE_PLAN_KIND: &str = "jacques-change-plan";

/// The current authored review-bundle schema version.
pub const REVIEW_BUNDLE_SCHEMA_VERSION: &str = "1.0";

/// The canonical authored review-bundle kind.
pub const REVIEW_BUNDLE_KIND: &str = "jacques-review-bundle";

/// The current authored brand-snapshot schema version.
pub const BRAND_SNAPSHOT_SCHEMA_VERSION: &str = "1.0";

/// The canonical authored brand-snapshot kind.
pub const BRAND_SNAPSHOT_KIND: &str = "jacques-brand-snapshot";

/// A deterministic diagnostic severity.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The input violates a blocking requirement.
    Error,
    /// The input is usable but needs attention.
    Warning,
    /// Supplemental nonblocking information.
    Note,
}

impl Severity {
    /// Returns the stable lowercase wire representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A one-based source location with an optional repository-relative path.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceLocation {
    /// Repository-relative source path, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// One-based line number.
    pub line: usize,
    /// One-based column number.
    pub column: usize,
}

impl SourceLocation {
    /// Creates a location without an associated path.
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Self {
        Self {
            path: None,
            line,
            column,
        }
    }

    /// Creates a location with a repository-relative path.
    #[must_use]
    pub fn with_path(path: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            path: Some(path.into()),
            line,
            column,
        }
    }
}

/// A stable diagnostic produced by a JACQUES operation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// A versioned, machine-readable code.
    pub code: String,
    /// Blocking level.
    pub severity: Severity,
    /// A short, actionable explanation.
    pub message: String,
    /// An optional source location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<SourceLocation>,
    /// An optional canonical-document pointer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pointer: Option<String>,
    /// Why the requirement exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    /// A concrete next action.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl Diagnostic {
    /// Creates a diagnostic with no optional source context.
    #[must_use]
    pub fn new(
        code: impl Into<String>,
        severity: Severity,
        message: impl Into<String>,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            code: code.into(),
            severity,
            message: message.into(),
            location,
            pointer: None,
            explanation: None,
            remediation: None,
        }
    }

    /// Adds structured context to a diagnostic.
    #[must_use]
    pub fn with_context(
        mut self,
        pointer: impl Into<String>,
        explanation: impl Into<String>,
        remediation: impl Into<String>,
    ) -> Self {
        self.pointer = Some(pointer.into());
        self.explanation = Some(explanation.into());
        self.remediation = Some(remediation.into());
        self
    }

    fn location_sort_key(&self) -> (&str, usize, usize) {
        let location = self.location.as_ref();
        (
            location.and_then(|item| item.path.as_deref()).unwrap_or(""),
            location.map_or(usize::MAX, |item| item.line),
            location.map_or(usize::MAX, |item| item.column),
        )
    }
}

impl Ord for Diagnostic {
    fn cmp(&self, other: &Self) -> Ordering {
        (
            self.location_sort_key(),
            &self.code,
            self.severity,
            &self.message,
        )
            .cmp(&(
                other.location_sort_key(),
                &other.code,
                other.severity,
                &other.message,
            ))
    }
}

impl PartialOrd for Diagnostic {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The deterministic result of a nonmutating validation operation.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    diagnostics: Vec<Diagnostic>,
}

impl ValidationReport {
    /// Creates a report and normalizes diagnostic order.
    #[must_use]
    pub fn new(mut diagnostics: Vec<Diagnostic>) -> Self {
        diagnostics.sort_unstable();
        Self { diagnostics }
    }

    /// Returns diagnostics in stable order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Returns true when no errors exist.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }

    /// Returns the number of diagnostics at a severity.
    #[must_use]
    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == severity)
            .count()
    }
}

/// A JACQUES operation name.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationName {
    /// Examine canonical data without applying policy.
    Inspect,
    /// Check input against policy.
    Validate,
    /// Produce a canonical nonmutating representation.
    Normalize,
    /// Produce a proposed mutation.
    Plan,
    /// Persist a previously validated plan.
    Apply,
}

/// A JACQUES operation result category.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationOutcome {
    /// The operation found no blocking diagnostics.
    Valid,
    /// The operation found one or more blocking diagnostics.
    Invalid,
    /// The operation produced a nonpersisted changeset.
    Planned,
    /// The runtime atomically persisted a changeset.
    Applied,
}

/// The expected state of a file before a change is applied.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FileState {
    /// No file may exist at the target path.
    Absent,
    /// A file must exist and have this SHA-256 content digest.
    Digest {
        /// A digest in the `sha256:<lowercase-hex>` form.
        sha256: String,
    },
}

/// The first versioned file-operation vocabulary.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileOperationKind {
    /// Atomically replace one existing UTF-8 design document.
    ReplaceUtf8,
}

/// A file mutation described by a deterministic plan.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileOperation {
    /// Repository-relative path.
    pub path: String,
    /// The versioned mutation category.
    pub kind: FileOperationKind,
    /// File state that must hold immediately before apply.
    pub before: FileState,
    /// SHA-256 digest expected after the operation.
    pub after_digest: String,
    /// Exact UTF-8 content to atomically persist if the precondition holds.
    pub contents: String,
}

/// A deterministic, scoped mutation plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSet {
    /// Digest-derived plan identity.
    pub id: String,
    /// SHA-256 digest of the manifest snapshot that authorized this plan.
    pub manifest_digest: String,
    /// Repository-relative paths the operation may mutate.
    pub scope: Vec<String>,
    /// Ordered file mutations.
    pub operations: Vec<FileOperation>,
}

/// A content-addressed input named by a review-bound change plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangePlanMaterial {
    pub path: String,
    pub sha256: String,
}

/// The canonical v1 review-bound plan. This is intentionally not an operation envelope.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangePlan {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub change_packet: ChangePlanMaterial,
    pub manifest: ChangePlanMaterial,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_change_plan_material"
    )]
    pub presentation_registry: Option<ChangePlanMaterial>,
    pub target: ChangePlanTarget,
    pub changeset: ChangeSet,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangePlanTarget {
    pub path: String,
    pub before_digest: String,
    pub after_digest: String,
}

/// The one supported mutation kind for a reviewed presentation-registry value plan.
///
/// This is intentionally separate from [`FileOperationKind`]. A registry value
/// replacement has additional semantic preconditions that a generic UTF-8
/// replacement cannot express safely.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresentationRegistryValueChangeOperationKind {
    /// Replace exactly one direct literal `variables[id].values[mode]` value.
    ReplacePresentationRegistryValue,
}

/// The exact source-level operation retained inside a private reviewed registry plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresentationRegistryValueChangeOperation {
    /// The separately versioned mutation category.
    pub kind: PresentationRegistryValueChangeOperationKind,
    /// The manifest-declared registry path to replace.
    pub path: String,
    /// Exact registry digest required before apply.
    pub before_digest: String,
    /// Exact registry digest expected after apply.
    pub after_digest: String,
    /// Stable semantic presentation-variable identifier.
    pub variable_id: String,
    /// Declared mode that owns the direct literal value.
    pub mode: String,
    /// The parsed literal value before replacement.
    pub before_value: String,
    /// The parsed literal value after replacement.
    pub after_value: String,
    /// Exact patched registry source. This remains private to the reviewed plan.
    pub contents: String,
}

/// The canonical review-bound plan for one presentation-registry value replacement.
///
/// It is deliberately not interchangeable with [`ChangePlan`]. The plan binds
/// a valid packet, manifest, registry source, and exactly one typed operation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresentationRegistryValueChangePlan {
    /// Plan contract version.
    pub schema_version: String,
    /// Stable plan kind.
    pub kind: String,
    /// Content-addressed plan identity.
    pub id: String,
    /// The reviewed UI change packet that authorizes the change.
    pub change_packet: ChangePlanMaterial,
    /// The manifest snapshot that declares the registry target.
    pub manifest: ChangePlanMaterial,
    /// The registry snapshot to be replaced.
    pub registry: ChangePlanMaterial,
    /// The one allowed typed mutation.
    pub operation: PresentationRegistryValueChangeOperation,
}

fn deserialize_optional_change_plan_material<'de, D>(
    deserializer: D,
) -> Result<Option<ChangePlanMaterial>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    ChangePlanMaterial::deserialize(deserializer).map(Some)
}

impl ChangeSet {
    /// Normalizes ordering for a deterministic envelope.
    pub fn normalize(&mut self) {
        self.scope.sort_unstable();
        self.scope.dedup();
        self.operations.sort_unstable();
    }
}

/// A generated or inspected artifact.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    /// Stable artifact identity.
    pub id: String,
    /// Artifact category.
    pub kind: String,
    /// Repository-relative path, if the artifact is file-backed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Canonical content digest, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

/// Evidence attached to an operation result.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    /// Stable evidence identity.
    pub id: String,
    /// Evidence category such as deterministic-test or human-review.
    pub kind: String,
    /// Subject validated by the evidence.
    pub subject: String,
    /// Evidence status such as passed, failed, observed, or untested.
    pub status: String,
}

/// A versioned result that every JACQUES surface exchanges.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationEnvelope {
    /// Operation-protocol version.
    pub schema_version: String,
    /// Requested operation.
    pub operation: OperationName,
    /// Result category.
    pub outcome: OperationOutcome,
    /// Ordered diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// Proposed or persisted changes, when the outcome permits one.
    pub changeset: Option<ChangeSet>,
    /// Ordered associated artifacts.
    pub artifacts: Vec<Artifact>,
    /// Ordered associated evidence.
    pub evidence: Vec<Evidence>,
}

impl OperationEnvelope {
    /// Creates and normalizes an operation envelope.
    #[must_use]
    pub fn new(
        operation: OperationName,
        outcome: OperationOutcome,
        mut diagnostics: Vec<Diagnostic>,
        mut changeset: Option<ChangeSet>,
        mut artifacts: Vec<Artifact>,
        mut evidence: Vec<Evidence>,
    ) -> Self {
        diagnostics.sort_unstable();
        if let Some(change_set) = &mut changeset {
            change_set.normalize();
        }
        artifacts.sort_unstable();
        evidence.sort_unstable();

        Self {
            schema_version: OPERATION_SCHEMA_VERSION.to_owned(),
            operation,
            outcome,
            diagnostics,
            changeset,
            artifacts,
            evidence,
        }
    }

    /// Builds a validate operation envelope from a report.
    #[must_use]
    pub fn from_validation(report: &ValidationReport) -> Self {
        let outcome = if report.is_valid() {
            OperationOutcome::Valid
        } else {
            OperationOutcome::Invalid
        };
        Self::new(
            OperationName::Validate,
            outcome,
            report.diagnostics.clone(),
            None,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Validates operation-envelope invariants without side effects.
    #[must_use]
    pub fn invariant_report(&self) -> ValidationReport {
        let has_error = self
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error);
        let mut diagnostics = Vec::new();

        match self.outcome {
            OperationOutcome::Valid | OperationOutcome::Planned | OperationOutcome::Applied
                if has_error =>
            {
                diagnostics.push(Diagnostic::new(
                    "JACQUES-OP-002",
                    Severity::Error,
                    "A valid, planned, or applied operation outcome cannot include error diagnostics.",
                    None,
                ));
            }
            OperationOutcome::Invalid if !has_error => diagnostics.push(Diagnostic::new(
                "JACQUES-OP-002",
                Severity::Error,
                "An invalid operation outcome requires at least one error diagnostic.",
                None,
            )),
            OperationOutcome::Valid | OperationOutcome::Invalid if self.changeset.is_some() => {
                diagnostics.push(Diagnostic::new(
                    "JACQUES-OP-003",
                    Severity::Error,
                    "Valid and invalid outcomes must not include a changeset.",
                    None,
                ));
            }
            OperationOutcome::Planned | OperationOutcome::Applied if self.changeset.is_none() => {
                diagnostics.push(Diagnostic::new(
                    "JACQUES-OP-003",
                    Severity::Error,
                    "Planned and applied outcomes require a changeset.",
                    None,
                ));
            }
            _ => {}
        }

        ValidationReport::new(diagnostics)
    }
}

/// A parsed JACQUES workspace manifest.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JacquesManifest {
    /// Manifest schema compatibility version.
    pub schema_version: String,
    /// Required manifest kind.
    pub kind: String,
    /// Stable system identifier.
    pub id: String,
    /// Release version of this interface system.
    pub version: Version,
    /// Repository ownership and topology declaration.
    pub repository: RepositoryDeclaration,
    /// Explicit local repository nodes participating in the workspace graph.
    #[serde(default)]
    pub repositories: Vec<RepositoryReference>,
    /// Explicit local jacques nodes participating in the workspace graph.
    #[serde(default)]
    pub systems: Vec<SystemDeclaration>,
    /// Applicable design inputs.
    pub design: DesignInputs,
    /// Policy profile and release channel.
    pub policy: PolicyDeclaration,
    /// Declared implementation surfaces.
    pub surfaces: Vec<SurfaceDeclaration>,
    /// Optional capability-to-skill bindings declared by this repository.
    #[serde(default)]
    pub skills: SkillBindings,
    /// Generated output roots.
    #[serde(default)]
    pub generated: Vec<GeneratedRoot>,
    /// Declared validation command metadata.
    #[serde(default)]
    pub validation: ValidationDeclaration,
    /// JACQUES-owned extension data.
    #[serde(default, rename = "x-jacques")]
    pub jacques_extensions: BTreeMap<String, Value>,
    /// Preserved third-party extension data at the manifest root.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Repository-local skill binding declarations.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillBindings {
    /// Candidates keyed by capability, in declared preference order.
    #[serde(default)]
    pub bindings: BTreeMap<String, SkillBinding>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Candidate skills for one capability.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillBinding {
    /// Preferred providers, considered in source order.
    #[serde(default)]
    pub prefer: Vec<String>,
    /// Fallback providers, considered only after preferred providers.
    #[serde(default)]
    pub fallback: Vec<String>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Repository ownership and topology.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryDeclaration {
    /// Repository role.
    pub role: RepositoryRole,
    /// Repository topology.
    pub topology: RepositoryTopology,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Repository role.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RepositoryRole {
    /// An application with an embedded or referenced system.
    ApplicationSystem,
    /// A dedicated shared design-system repository.
    DesignSystem,
    /// A single-surface repository.
    Surface,
    /// A repository with multiple roles.
    Mixed,
}

/// Repository topology.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RepositoryTopology {
    /// The system lives inside an application repository.
    Embedded,
    /// Multiple packages and applications share one workspace.
    Monorepo,
    /// The system is released independently of consumers.
    SeparateSystem,
    /// Each surface has an independent repository.
    SeparateSurface,
    /// The repository mixes supported shapes.
    Mixed,
    /// A host and independent remotes share a semantic presentation contract.
    Microfrontend,
}

/// A locally declared repository node in a workspace graph.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryReference {
    /// Stable repository identifier.
    pub id: String,
    /// Declared repository role.
    pub role: RepositoryRole,
    /// Declared repository topology.
    pub topology: RepositoryTopology,
    /// Bounded local location of this repository node.
    pub location: WorkspaceLocation,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// One local-only path location used by the initial workspace-graph slice.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLocation {
    /// The supported local resolution mode.
    #[serde(rename = "type")]
    pub location_type: WorkspaceLocationType,
    /// Workspace-relative root for the declared node.
    pub path: String,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Resolution source declared for a workspace-graph location.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceLocationType {
    /// A path contained by this workspace. Remote and package resolution remain unavailable.
    Workspace,
}

/// An explicitly versioned jacques node.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDeclaration {
    /// Stable jacques identifier.
    pub id: String,
    /// Narrow kind of canonical system artifact.
    pub kind: SystemKind,
    /// Published contract version available to local consumers.
    pub version: Version,
    /// Repository that owns the system node; the manifest id names the root repository.
    pub repository: String,
    /// Workspace-local root for the system node.
    pub location: WorkspaceLocation,
    /// Other declared systems consumed by this system.
    #[serde(default)]
    pub dependencies: Vec<SystemDependency>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Canonical kind for a declared jacques node.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SystemKind {
    /// A system that owns reusable design-system implementation and contracts.
    DesignSystem,
    /// A contract-only system shared without implementation code.
    DesignContract,
}

/// A versioned edge to one declared interface system.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDependency {
    /// Referenced declared system identifier.
    pub system: String,
    /// Semantic-version requirement accepted by this consumer.
    pub version: String,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// DESIGN.md and optional registry inputs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignInputs {
    /// Layered DESIGN.md entry points.
    pub entry_points: Vec<String>,
    /// Optional surface-specific design entry point declarations.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub surface_contracts: BTreeMap<String, String>,
    /// Optional presentation-registry path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry: Option<String>,
    /// Optional canonical brand-snapshot path required by enriched presentation registries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_snapshot: Option<String>,
    /// Optional content-addressed four-way drift binding.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drift_binding: Option<FourWayDriftBindingReference>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// A manifest-pinned descriptor for four-way drift inspection.
///
/// The lockfile's existing manifest digest transitively pins this reference.
/// The descriptor itself supplies the DESIGN frontmatter and generated-output
/// expectations; registry and brand expectations remain lockfile-owned.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FourWayDriftBindingReference {
    /// Fixed descriptor schema identity.
    pub schema_version: String,
    /// Repository-relative descriptor path.
    pub path: String,
    /// SHA-256 digest of the exact descriptor bytes.
    pub sha256: String,
}

/// Policy defaults.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyDeclaration {
    /// Validation profile selection.
    pub profile: PolicyProfile,
    /// Stability channel for this system.
    pub release_channel: ReleaseChannel,
    /// Explicit, review-visible exceptions to the selected JACQUES policy profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deviations: Option<PolicyDeviations>,
    /// Optional reviewed legacy baseline for the strict-simple policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<PolicyBaselineBinding>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Immutable binding to the strict-simple legacy finding baseline.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyBaselineBinding {
    pub schema_version: String,
    pub policy_id: String,
    pub path: String,
    pub sha256: String,
}

/// Versioned declaration of narrowly scoped strict-simple policy deviations.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyDeviations {
    pub schema_version: String,
    pub policy_id: String,
    pub items: Vec<PolicyDeviation>,
}

/// One documented exception to a strict-simple policy rule.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyDeviation {
    pub id: String,
    pub rule_id: String,
    pub surface_ids: Vec<String>,
    pub reason: String,
}

/// Design policy profile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolicyProfile {
    /// Portable base profile.
    Portable,
    /// Full JACQUES profile.
    Jacques,
}

/// System release channel.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseChannel {
    /// Local or experimental work.
    Development,
    /// Pre-release work shared for feedback.
    Preview,
    /// Stable compatible contract.
    Stable,
}

/// A declared implementation surface.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceDeclaration {
    /// Stable surface identifier.
    pub id: String,
    /// Repository-relative surface root.
    pub path: String,
    /// Adapter declaration.
    pub adapter: AdapterDeclaration,
    /// Capability profile identity.
    pub capability_profile: String,
    /// Versioned jacques contracts consumed by this surface.
    #[serde(default)]
    pub consumes: Vec<SystemDependency>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Adapter selected by a surface.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterDeclaration {
    /// Namespaced adapter identity.
    pub id: String,
    /// Version requirement declared by the system.
    pub version: String,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// An output root generated by JACQUES.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedRoot {
    /// Repository-relative generated root.
    pub path: String,
    /// Declared surface identifier that owns this generated root.
    pub owner: String,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Declarative validation metadata. It is not executable by the pure core.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationDeclaration {
    /// Structured commands, never shell strings.
    #[serde(default)]
    pub commands: Vec<ValidationCommand>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// A declared validation command.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationCommand {
    /// Stable command identifier.
    pub id: String,
    /// Structured command and arguments.
    pub argv: Vec<String>,
    /// Preserved vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// A generated, resolved snapshot of one JACQUES workspace.
///
/// The lockfile is generated from canonical inputs and is intended to be
/// committed. It is not a user-authored configuration document.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum JacquesLockfile {
    /// The original local self-workspace snapshot.
    V1_0(JacquesLockfileV1_0),
    /// A deterministic snapshot of an explicitly declared local workspace graph.
    V1_1(JacquesLockfileV1_1),
}

impl JacquesLockfile {
    /// Returns the serialized lockfile schema version.
    #[must_use]
    pub const fn schema_version(&self) -> &'static str {
        match self {
            Self::V1_0(_) => LOCKFILE_SCHEMA_VERSION_V1_0,
            Self::V1_1(_) => LOCKFILE_SCHEMA_VERSION_V1_1,
        }
    }
}

/// The original generated lockfile snapshot.
///
/// This type and its wire form remain frozen for graph-free workspaces.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct JacquesLockfileV1_0 {
    /// Lockfile schema compatibility version.
    pub schema_version: LockfileSchemaVersionV1_0,
    /// Required generated lockfile kind.
    pub kind: String,
    /// The workspace from which this snapshot was resolved.
    pub workspace: LockfileWorkspace,
    /// Interface systems resolved by this workspace.
    pub resolved_systems: Vec<ResolvedSystem>,
    /// Repository references resolved by this workspace.
    pub resolved_repositories: Vec<ResolvedRepository>,
    /// Resolved package versions, in deterministic generation order.
    pub package_versions: Vec<PackageVersion>,
    /// Versions of canonical JACQUES contracts used by this snapshot.
    pub contract_versions: ContractVersions,
    /// Adapter requirements resolved for each declared surface.
    pub adapter_versions: Vec<AdapterVersion>,
    /// The resolved brand snapshot, when a brand source is configured.
    pub brand_snapshot: Option<BrandSnapshot>,
    /// The resolved presentation registry, when one is configured.
    pub presentation_registry: Option<PresentationRegistryLock>,
    /// Known consumer-to-system version relationships.
    pub consumer_relationships: Vec<ConsumerRelationship>,
    /// System versions compatible with each declared implementation surface.
    pub compatible_surface_versions: Vec<CompatibleSurfaceVersion>,
    /// The most recent successful cross-repository synchronization, if any.
    pub last_successful_synchronization: Option<SynchronizationRecord>,
}

/// The generated lockfile snapshot that binds an explicit local workspace graph.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct JacquesLockfileV1_1 {
    /// Lockfile schema compatibility version.
    pub schema_version: LockfileSchemaVersionV1_1,
    /// Required generated lockfile kind.
    pub kind: String,
    /// The workspace from which this snapshot was resolved.
    pub workspace: LockfileWorkspace,
    /// Interface systems resolved by this workspace graph.
    pub resolved_systems: Vec<ResolvedSystemV1_1>,
    /// Repository references resolved by this workspace graph.
    pub resolved_repositories: Vec<ResolvedRepositoryV1_1>,
    /// Resolved package versions. Local graph resolution records no packages.
    pub package_versions: Vec<PackageVersion>,
    /// Versions of canonical JACQUES contracts used by this snapshot.
    pub contract_versions: ContractVersions,
    /// Adapter requirements resolved for each declared surface.
    pub adapter_versions: Vec<AdapterVersion>,
    /// The resolved brand snapshot, when a brand source is configured.
    pub brand_snapshot: Option<BrandSnapshot>,
    /// The resolved presentation registry, when one is configured.
    pub presentation_registry: Option<PresentationRegistryLock>,
    /// Known system and surface consumer relationships.
    pub consumer_relationships: Vec<ConsumerRelationshipV1_1>,
    /// Exact local system versions compatible with declared implementation surfaces.
    pub compatible_surface_versions: Vec<CompatibleSurfaceSystemVersion>,
    /// The most recent successful cross-repository synchronization, if any.
    pub last_successful_synchronization: Option<SynchronizationRecord>,
}

/// The only schema-version literal accepted by a v1.0 lockfile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LockfileSchemaVersionV1_0 {
    /// Version 1.0.
    #[serde(rename = "1.0")]
    V1_0,
}

/// The only schema-version literal accepted by a v1.1 lockfile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LockfileSchemaVersionV1_1 {
    /// Version 1.1.
    #[serde(rename = "1.1")]
    V1_1,
}

/// The workspace identity and manifest input pinned by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockfileWorkspace {
    /// Stable workspace/system identifier.
    pub id: String,
    /// Version of the workspace/system being resolved.
    pub version: Version,
    /// SHA-256 digest of the canonical workspace manifest.
    pub manifest_digest: String,
}

/// A system resolved by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSystem {
    /// Stable system identifier.
    pub id: String,
    /// Resolved system version.
    pub version: Version,
    /// How this system was resolved.
    pub source: ResolvedSystemSource,
}

/// The resolution source for a system.
///
/// The initial local-only lockfile slice supports the workspace itself. Future
/// versions can add explicitly versioned external resolution sources.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolvedSystemSource {
    /// The workspace's own interface system.
    SelfSystem,
}

/// A repository reference resolved by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedRepository {
    /// Stable repository/system identifier.
    pub id: String,
    /// Declared repository role.
    pub role: RepositoryRole,
    /// Declared repository topology.
    pub topology: RepositoryTopology,
    /// How this repository was resolved.
    pub source: ResolvedRepositorySource,
}

/// The resolution source for a repository.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolvedRepositorySource {
    /// The repository that contains the workspace manifest.
    SelfRepository,
}

/// A repository resolved from an explicit local workspace graph declaration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedRepositoryV1_1 {
    /// Stable repository identifier.
    pub id: String,
    /// Declared repository role.
    pub role: RepositoryRole,
    /// Declared repository topology.
    pub topology: RepositoryTopology,
    /// Workspace-relative repository root.
    pub path: String,
    /// How this repository was resolved.
    pub source: ResolvedRepositorySourceV1_1,
}

/// The only local repository origins supported by lockfile v1.1.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolvedRepositorySourceV1_1 {
    /// The repository containing the workspace manifest.
    SelfRepository,
    /// An explicit repository declaration rooted within the workspace.
    DeclaredWorkspace,
}

/// A system resolved from an explicit local workspace graph declaration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSystemV1_1 {
    /// Stable system identifier.
    pub id: String,
    /// Explicit kind for declared systems; the implicit root has no separate kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<SystemKind>,
    /// Resolved system version.
    pub version: Version,
    /// Repository node that owns this system.
    pub repository_id: String,
    /// Workspace-relative system root.
    pub path: String,
    /// How this system was resolved.
    pub source: ResolvedSystemSourceV1_1,
}

/// The only local system origins supported by lockfile v1.1.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolvedSystemSourceV1_1 {
    /// The system represented by the root manifest.
    SelfSystem,
    /// An explicitly declared system rooted within the workspace.
    DeclaredWorkspace,
}

/// A resolved package version.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageVersion {
    /// Package identity in its native package ecosystem.
    pub name: String,
    /// Fully resolved package version.
    pub version: String,
}

/// Versions of canonical JACQUES document contracts used by the lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractVersions {
    /// `jacques.yaml` manifest contract version.
    pub manifest: String,
    /// Presentation-registry contract version when a registry is configured.
    pub presentation_registry: Option<String>,
}

/// An adapter version requirement resolved for one surface.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterVersion {
    /// Surface that declares this adapter.
    pub surface_id: String,
    /// Namespaced adapter identity.
    pub adapter_id: String,
    /// Adapter version requirement declared by the manifest.
    pub version_requirement: String,
}

/// A content-addressed brand snapshot used by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandSnapshot {
    /// Repository-relative brand snapshot path.
    pub path: String,
    /// SHA-256 digest of the resolved canonical brand snapshot.
    pub hash: String,
}

/// A content-addressed presentation registry used by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationRegistryLock {
    /// Repository-relative registry path.
    pub path: String,
    /// Registry contract version.
    pub schema_version: String,
    /// SHA-256 digest of the registry source.
    pub digest: String,
}

/// A consumer's compatible relationship to an interface system version.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumerRelationship {
    /// Stable consumer identifier.
    pub consumer_id: String,
    /// Stable jacques identifier consumed.
    pub system_id: String,
    /// Compatible jacques version requirement.
    pub version_requirement: String,
}

/// A compatible system version for a declared implementation surface.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibleSurfaceVersion {
    /// Declared surface identifier.
    pub surface_id: String,
    /// Compatible jacques version requirement.
    pub version_requirement: String,
}

/// A versioned surface-to-system compatibility binding in a v1.1 lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibleSurfaceSystemVersion {
    /// Declared surface identifier.
    pub surface_id: String,
    /// Locally resolved system consumed by this surface.
    pub system_id: String,
    /// Compatible jacques version requirement.
    pub version_requirement: String,
    /// Exact local system version that satisfies the requirement.
    pub resolved_system_version: Version,
}

/// A v1.1 relationship from a system or implementation surface to a system.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumerRelationshipV1_1 {
    /// Stable consumer identifier.
    pub consumer_id: String,
    /// Whether this edge originates from a system or implementation surface.
    pub consumer_kind: ConsumerKindV1_1,
    /// Stable jacques identifier consumed.
    pub system_id: String,
    /// Compatible jacques version requirement.
    pub version_requirement: String,
}

/// The supported v1.1 consumer categories.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConsumerKindV1_1 {
    /// A declared interface system consumes another system.
    System,
    /// A declared implementation surface consumes a system.
    Surface,
}

/// Evidence of a successful synchronization recorded by a lockfile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynchronizationRecord {
    /// RFC 3339 timestamp supplied by the synchronization operation.
    pub synchronized_at: String,
    /// SHA-256 digest of the manifest synchronized successfully.
    pub manifest_digest: String,
}

/// An authored, framework-independent contract for one UI component.
///
/// This describes user-facing semantics and behavior. It deliberately does
/// not provide raw-record, arbitrary-style, or render-element escape hatches.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentContract {
    /// Component-contract schema compatibility version.
    pub schema_version: String,
    /// Required component-contract kind.
    pub kind: String,
    /// Stable component identifier.
    pub id: String,
    /// Contract release version.
    pub version: Version,
    /// Human-readable semantic component name.
    pub semantic_name: String,
    /// Accountable owner of this component contract.
    pub ownership: ComponentOwnership,
    /// Position in the JACQUES component hierarchy.
    pub layer: ComponentLayer,
    /// Concise statement of the user-facing purpose.
    pub purpose: String,
    /// Closed authored policy declarations introduced by schema v1.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_policy: Option<ComponentApplicationPolicy>,
    /// Human-readable content slots accepted by the component.
    pub content_slots: Vec<ComponentContentSlot>,
    /// Narrow semantic behavior API.
    pub behavior: ComponentBehavior,
    /// User-observable component states.
    pub states: Vec<ComponentState>,
    /// Intent-level events emitted by the component.
    pub events: Vec<ComponentEvent>,
    /// Accessibility requirements the implementation must satisfy.
    pub accessibility: AccessibilityIntent,
    /// Meaning-preserving responsive behavior.
    pub responsive: ResponsiveIntent,
    /// Platform-specific semantic behavior, without implementation APIs.
    pub platform_behavior: Vec<PlatformBehavior>,
    /// Required fixture and stress coverage.
    pub fixtures: Vec<ComponentFixture>,
    /// Semantic presentation variables consumed by this component.
    pub presentation_variables: Vec<String>,
    /// Declarative implementation coverage by surface.
    pub implementations: Vec<ComponentImplementation>,
    /// Declared consumers of the contract.
    pub consumers: Vec<ComponentConsumer>,
    /// Deprecation lifecycle information.
    pub deprecation: ComponentDeprecation,
    /// JACQUES-owned constrained metadata; never styling, rendering, or content API.
    #[serde(default, rename = "x-jacques")]
    pub jacques_extensions: BTreeMap<String, ExtensionMetadata>,
    /// Preserved constrained vendor metadata; never styling, rendering, or content API.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Closed authored application-policy declarations for a component contract.
///
/// These declarations are reviewable contract obligations. They do not prove a
/// source implementation, rendered result, or runtime accessibility behavior.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentApplicationPolicy {
    pub rule_set: String,
    pub control: ComponentControlPolicy,
    pub content: ComponentContentPolicy,
    pub form: ComponentFormPolicy,
    pub visual: ComponentVisualPolicy,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentControlPolicy {
    pub applicability: PolicyApplicability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ComponentControlRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<ControlBoundary>,
    pub icon: IconUsage,
    pub visible_text: PolicyRequirement,
    pub accessible_name: PolicyRequirement,
    pub pointer_tooltip: PolicyRequirement,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolicyApplicability {
    Applicable,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentControlRole {
    Button,
    Link,
    TextField,
    TextAreaField,
    SelectField,
    ComboboxField,
    Checkbox,
    RadioGroup,
    Switch,
    Dialog,
    AlertDialog,
    Menu,
    Popover,
    Tooltip,
    Tabs,
    Toast,
    Disclosure,
    Status,
    TechnicalDetails,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlBoundary {
    NativeFirst,
    PrivateHeadlessWrapper,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IconUsage {
    None,
    Supplemental,
    IconOnly,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolicyRequirement {
    Required,
    NotApplicable,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentContentPolicy {
    pub source: ContentSourcePolicy,
    pub ordinary_raw_output: ProhibitedPolicy,
    pub essential_css_generated_text: ProhibitedPolicy,
    #[serde(default)]
    pub technical_detail_slot_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContentSourcePolicy {
    SemanticModel,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProhibitedPolicy {
    Forbidden,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentFormPolicy {
    pub applicability: FormApplicability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_slot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_slot_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FormApplicability {
    NotApplicable,
    Field,
    Group,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentVisualPolicy {
    pub motion: MotionPolicy,
    pub color_status: ColorStatusPolicy,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MotionPolicy {
    None,
    Meaningful,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorStatusPolicy {
    NotStatus,
    NonColorCueRequired,
}

/// A canonical index of component contracts. This is an authored reference
/// artifact; it does not grant promotion or mutation authority.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRegistry {
    /// Registry schema compatibility version.
    pub schema_version: String,
    /// Required registry kind.
    pub kind: String,
    /// Stable registry identifier.
    pub id: String,
    /// Registry release version.
    pub version: Version,
    /// Canonical component entries.
    pub components: Vec<ComponentRegistryEntry>,
}

/// One versioned component-contract reference in the canonical registry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRegistryEntry {
    /// Stable component identifier, matching the referenced contract.
    pub id: String,
    /// Repository-relative path to the authored component contract.
    pub contract_path: String,
    /// Version expected at the referenced path.
    pub contract_version: Version,
    /// Registry lifecycle state.
    pub status: ComponentRegistryStatus,
    /// Accountable owner copied from the component contract.
    pub ownership: ComponentOwnership,
    /// Component hierarchy layer copied from the component contract.
    pub layer: ComponentLayer,
    /// Declared consumers and their compatible contract ranges.
    pub consumers: Vec<ComponentRegistryConsumer>,
    /// Semantic roots whose changes may affect this component's consumers.
    pub impact_roots: Vec<String>,
}

/// Lifecycle state of a registry entry.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentRegistryStatus {
    Planned,
    Active,
    Deprecated,
    Retired,
}

/// A consumer/version impact declaration for a registry entry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRegistryConsumer {
    /// Stable consumer identifier.
    pub id: String,
    /// Semver requirement for the component contract.
    pub version_requirement: String,
}

/// An evidence-bound, read-only request to assess component promotion.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionRequest {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub candidate: ComponentPromotionCandidate,
    pub contribution_target: ComponentPromotionTarget,
    pub inputs: ComponentPromotionInputs,
    pub declared_uses: Vec<ComponentPromotionUse>,
    pub search_evidence: Vec<ComponentPromotionEvidence>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionCandidate {
    pub id: String,
    pub contract_path: String,
    pub contract_digest: String,
}

/// Explicit target selection; `unspecified` deliberately means no target is inferred.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentPromotionTarget {
    Embedded,
    External,
    Unspecified,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionInputs {
    pub registry: ComponentPromotionInput,
    pub change_packet: ComponentPromotionInput,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionInput {
    pub path: String,
    pub digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionUse {
    pub consumer_id: String,
    pub evidence_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPromotionEvidence {
    pub id: String,
    pub path: String,
    pub digest: String,
    pub status: String,
    pub coverage: String,
}

/// The only promotion-planning outcomes available in v1. No variant applies a change.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ComponentPromotionOutcome {
    Planned,
    Blocked,
    Invalid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentPromotionProposal {
    pub schema_version: String,
    pub outcome: ComponentPromotionOutcome,
    pub candidate_id: String,
    pub contribution_target: ComponentPromotionTarget,
    pub declared_consumer_ids: Vec<String>,
    pub evidence_coverage: String,
    pub recommendations: Vec<String>,
    pub limitations: Vec<String>,
}

/// Closed descriptive metadata preserved under a namespaced `x-*` key.
///
/// Extensions may annotate a contract but cannot introduce rendering, styling, content, or
/// behavior APIs. This fixed shape keeps extension preservation deterministic.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtensionMetadata {
    /// Human-readable purpose of this metadata.
    pub note: String,
    /// Stable external references, such as issue or design-source identifiers.
    #[serde(default)]
    pub references: Vec<String>,
    /// Closed-form labels for filtering or provenance.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// An authored, versioned record of intrinsic brand values.
///
/// This preserves source-provided brand information. It intentionally does
/// not define application presentation mappings, overrides, DTCG exports, or
/// runtime resolution behavior.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandSnapshotContract {
    /// Brand-snapshot schema compatibility version.
    pub schema_version: String,
    /// Required brand-snapshot kind.
    pub kind: String,
    /// Stable brand snapshot identifier.
    pub id: String,
    /// Snapshot release version.
    pub version: Version,
    /// Evidence identifying the source from which this snapshot was retained.
    pub provenance: BrandProvenance,
    /// Intrinsic brand colors.
    pub colors: Vec<BrandColor>,
    /// Intrinsic type families and their intended brand roles.
    pub typography: BrandTypography,
    /// Brand-owned assets and their safe local references, when available.
    pub assets: Vec<BrandAsset>,
    /// Brand guidance for iconography, motion, illustration, and photography.
    pub character: BrandCharacter,
    /// Brand guidance for written voice and situational tone.
    pub voice_tone: BrandVoiceTone,
    /// Cross-media semantic roles retained by the snapshot.
    pub semantic_roles: Vec<BrandSemanticRole>,
    /// JACQUES-owned constrained descriptive metadata.
    #[serde(default, rename = "x-jacques")]
    pub jacques_extensions: BTreeMap<String, ExtensionMetadata>,
    /// Vendor-owned constrained descriptive metadata.
    #[serde(default, rename = "x-vendor")]
    pub vendor_extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Source evidence retained with a brand snapshot.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandProvenance {
    /// Stable identity of the source material.
    pub source_id: String,
    /// Whether the source was authored locally or imported.
    pub source_kind: BrandSourceKind,
    /// Source-system revision when one was supplied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_revision: Option<String>,
    /// Unprefixed lowercase SHA-256 digest of the retained source content.
    pub content_hash: String,
}

/// The origin class of retained brand material.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BrandSourceKind {
    Local,
    Imported,
}

/// One intrinsic brand color.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandColor {
    /// Stable color identifier within this snapshot.
    pub id: String,
    /// Source-provided color value, retained without application mapping.
    pub value: String,
    /// Optional source-provided human-readable color name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional source-provided explanation of the color's brand meaning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Brand type families and their intended roles.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandTypography {
    /// Type families retained from the brand source.
    pub families: Vec<BrandTypeface>,
    /// Optional source-provided typography guidance.
    #[serde(default)]
    pub guidance: Vec<BrandGuidance>,
}

/// One intrinsic type family.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandTypeface {
    /// Stable family identifier within this snapshot.
    pub id: String,
    /// Source-provided type family name.
    pub family: String,
    /// Optional source-provided intended role, such as display or body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

/// A brand-owned source asset.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandAsset {
    /// Stable asset identifier within this snapshot.
    pub id: String,
    /// Broad intrinsic asset class.
    pub kind: BrandAssetKind,
    /// Repository-relative path when the asset is retained locally.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Optional source-provided description of the asset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The broad class of a brand asset.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrandAssetKind {
    Logo,
    Icon,
    Illustration,
    Photograph,
    Other,
}

/// Source-provided guidance that does not expose a rendering API.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandGuidance {
    /// Stable guidance identifier within its containing collection.
    pub id: String,
    /// Human-readable brand guidance.
    pub guidance: String,
}

/// Visual character guidance retained from the brand source.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandCharacter {
    /// Icon character guidance.
    pub icon: Vec<BrandGuidance>,
    /// Motion character guidance.
    pub motion: Vec<BrandGuidance>,
    /// Illustration character guidance.
    pub illustration: Vec<BrandGuidance>,
    /// Photography character guidance.
    pub photography: Vec<BrandGuidance>,
}

/// Written voice and situational tone guidance retained from the brand source.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandVoiceTone {
    /// Enduring voice guidance.
    pub voice: Vec<BrandGuidance>,
    /// Context-dependent tone guidance.
    pub tone: Vec<BrandGuidance>,
}

/// A semantic role shared across one or more brand media.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrandSemanticRole {
    /// Stable semantic-role identifier within this snapshot.
    pub id: String,
    /// Human-readable meaning retained from the brand source.
    pub description: String,
    /// Brand media to which this intrinsic role applies.
    pub applies_to: Vec<BrandMedium>,
}

/// A brand medium addressed by a cross-media semantic role.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrandMedium {
    Color,
    Typography,
    Asset,
    Icon,
    Motion,
    Illustration,
    Photography,
    Voice,
    Tone,
}

/// Accountable ownership category for a component.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentOwnership {
    /// Shared across products or surfaces under a shared contract.
    Shared,
    /// Reused within one application.
    Application,
    /// Owned by a domain feature.
    Feature,
}

/// Position in the JACQUES component hierarchy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentLayer {
    /// Foundational design vocabulary.
    Foundation,
    /// Generic layout primitive.
    LayoutPrimitive,
    /// Application-agnostic interactive primitive.
    InteractivePrimitive,
    /// Reusable application arrangement.
    ApplicationPattern,
    /// Domain or feature component.
    FeatureComponent,
}

/// A human-readable slot in a component content model.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentContentSlot {
    /// Stable slot identifier.
    pub id: String,
    /// Semantic kind of human-readable content.
    pub semantic_kind: ContentSemanticKind,
    /// Whether callers must provide this slot.
    pub required: bool,
    /// Explicit policy for dynamic content that exceeds its intended space.
    pub overflow_policy: OverflowPolicy,
    /// Required positive line limit only for `truncate-lines`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<u16>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Human-readable content categories allowed in component contracts.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContentSemanticKind {
    /// A concise label.
    Label,
    /// A heading or title.
    Title,
    /// Supporting explanatory text.
    Description,
    /// A formatted user-facing value.
    FormattedValue,
    /// A unit associated with a formatted value.
    Unit,
    /// Human-readable current status.
    StatusText,
    /// Human-readable error explanation.
    ErrorExplanation,
    /// Semantic importance communicated to the user.
    SemanticImportance,
    /// Semantic consequence communicated to the user.
    SemanticConsequence,
    /// Semantic state communicated to the user.
    SemanticStatus,
}

/// Approved dynamic-text overflow handling.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverflowPolicy {
    /// Wrap within the intended layout.
    Wrap,
    /// Truncate to a defined number of lines.
    TruncateLines,
    /// Scroll inside an intentional data surface.
    Scroll,
    /// Expand to show additional content.
    Expand,
    /// Collapse into summary and detail.
    CollapseSummaryDetail,
}

/// Narrow semantic behavior API for a component.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentBehavior {
    /// Approved semantic variants.
    pub variants: Vec<SemanticVariant>,
    /// Approved semantic size vocabulary.
    pub sizes: Vec<ComponentSize>,
    /// Generic render-element polymorphism is prohibited.
    pub polymorphism: PolymorphismPolicy,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Approved semantic component variants.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SemanticVariant {
    /// Primary action or emphasis.
    Primary,
    /// Secondary action or emphasis.
    Secondary,
    /// Quiet, low-emphasis treatment.
    Quiet,
    /// Destructive or dangerous action.
    Danger,
}

/// Approved component sizes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentSize {
    /// Space-efficient control size.
    Compact,
    /// Standard control size.
    Default,
    /// Large control size.
    Large,
}

/// Render-element polymorphism policy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolymorphismPolicy {
    /// Generic `as`, `asChild`, and `component` APIs are prohibited.
    Forbidden,
}

/// A named, user-observable state in a component contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentState {
    /// Stable state identifier.
    pub id: String,
    /// State category.
    pub kind: ComponentStateKind,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Applicable asynchronous and interaction state categories.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentStateKind {
    Initial,
    Loading,
    BackgroundRefresh,
    Empty,
    FilteredEmpty,
    Ready,
    Submitting,
    Success,
    RecoverableError,
    TerminalError,
    PartialData,
    StaleData,
    Offline,
    Reconnecting,
    Retrying,
    Disabled,
    PermissionDenied,
    Cancelled,
}

/// An intent-level event emitted by a component.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentEvent {
    /// Stable event identifier.
    pub id: String,
    /// User-facing semantic intent of the event.
    pub intent: String,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Accessibility requirements for a component.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessibilityIntent {
    /// Required accessibility behaviors.
    pub requirements: Vec<AccessibilityRequirement>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Closed vocabulary of accessibility requirements.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessibilityRequirement {
    KeyboardNavigation,
    VisibleFocus,
    CorrectSemantics,
    ProgrammaticLabels,
    AccessibleErrors,
    AccessibleIconButtonNames,
    DialogFocusManagement,
    FocusRestoration,
    EscapeAndDismissal,
    ReducedMotion,
    SufficientContrast,
    NonColorStatusCommunication,
    ZoomAndTextResizing,
    PracticalHitAreas,
    ScreenReaderAnnouncements,
    LogicalHeadingOrder,
    LogicalTabOrder,
    AccessibleTables,
    AccessibleDisclosures,
}

/// Meaning-preserving responsive contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponsiveIntent {
    /// Capability profiles in which the component is supported.
    pub capability_profiles: Vec<CapabilityProfile>,
    /// Ordered, approved responsive reductions.
    pub collapse_order: Vec<CollapseStep>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// JACQUES capability profile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CapabilityProfile {
    Authoring,
    Compact,
    Companion,
}

/// Approved order for responsive collapse decisions.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CollapseStep {
    RemoveDecoration,
    ReduceNonessentialMetadata,
    UseApprovedShortLabels,
    MoveInfrequentActionsToOverflow,
    RecomposeMultiColumnLayouts,
    ReduceDensityWithinApprovedLimits,
    PreservePrimaryContent,
    PreserveCriticalContext,
    PreservePrimaryAction,
    PreserveAccessibleNames,
}

/// Semantic platform behavior for one supported platform family.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformBehavior {
    /// Platform family.
    pub platform: Platform,
    /// Approved semantic behaviors that differ on this platform.
    #[serde(default)]
    pub behaviors: Vec<PlatformBehaviorKind>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Supported platform families.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    Web,
    ReactNative,
    SwiftUi,
    Compose,
}

/// Platform behavior categories expressed without implementation APIs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlatformBehaviorKind {
    NativeFocus,
    NativeDismissal,
    NativeTextScaling,
    NativeSizeClass,
    NativeAccessibility,
}

/// Required fixture coverage for a component.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentFixture {
    /// Stable fixture identifier.
    pub id: String,
    /// Required stress conditions.
    pub stress_modes: Vec<StressMode>,
    /// Component states exercised by this fixture.
    #[serde(default)]
    pub states: Vec<String>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Required dynamic-content stress fixtures.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StressMode {
    Empty,
    Normal,
    Long,
    UnbrokenLong,
    Missing,
    LargePositive,
    LargeNegative,
    Zero,
    LongDecimal,
    PseudoLocalized,
    UnusualPunctuation,
    LongWord,
}

/// A declarative implementation of the component on one JACQUES surface.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentImplementation {
    /// Declared surface identifier.
    pub surface_id: String,
    /// Declarative implementation maturity.
    pub status: ImplementationStatus,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Implementation lifecycle status.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImplementationStatus {
    Planned,
    Implemented,
    Deprecated,
}

/// A declared consumer of a component contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentConsumer {
    /// Stable consumer identifier.
    pub id: String,
    /// Compatible component-contract version requirement.
    pub version_requirement: String,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Deprecation lifecycle information.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDeprecation {
    /// Current deprecation status.
    pub status: DeprecationStatus,
    /// Replacement component identifier when deprecated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
    /// User-facing migration explanation when deprecated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Preserved namespaced vendor extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Component deprecation status.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeprecationStatus {
    Active,
    Deprecated,
}

/// An authored, framework-independent description of a UI feature or flow change.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacket {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub version: Version,
    pub title: String,
    pub workflow_stage: UiChangeWorkflowStage,
    pub approval_status: UiChangeApprovalStatus,
    pub desired_outcome: String,
    pub audience: Vec<String>,
    pub current_problem: String,
    /// Closed authored policy declarations introduced by schema v1.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_policy: Option<UiChangePacketApplicationPolicy>,
    pub information_hierarchy: Vec<UiChangeInformationHierarchyEntry>,
    pub content_requirements: Vec<UiChangeContentRequirement>,
    pub states: Vec<UiChangeState>,
    pub interactions: Vec<UiChangeInteraction>,
    pub flow: UiChangeFlow,
    pub responsive: UiChangeResponsive,
    pub accessibility: UiChangeAccessibility,
    pub data_requirements: Vec<UiChangeDataRequirement>,
    pub existing_components: Vec<UiChangeExistingComponent>,
    pub new_component_candidates: Vec<UiChangeNewComponentCandidate>,
    pub presentation_changes: Vec<UiChangePresentationChange>,
    pub affected_surfaces: Vec<UiChangeAffectedSurface>,
    pub risks: Vec<UiChangeRisk>,
    pub fixture_requirements: Vec<UiChangeFixtureRequirement>,
    pub acceptance_criteria: Vec<UiChangeAcceptanceCriterion>,
    /// JACQUES-owned constrained packet metadata.
    #[serde(default, rename = "x-jacques")]
    pub jacques_extensions: BTreeMap<String, ExtensionMetadata>,
    /// Vendor-owned constrained packet metadata.
    #[serde(default, rename = "x-vendor")]
    pub vendor_extensions: BTreeMap<String, ExtensionMetadata>,
}

/// An authored, nonmutating index of material presented for UI-change review.
///
/// References are declarations only: JACQUES v1 does not capture, generate, read,
/// hash, or attest to the referenced review material.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewBundle {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub version: Version,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_manifest: Option<ReviewArtifactReference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy_deviations: Option<PolicyDeviations>,
    pub change_packet: ReviewArtifactReference,
    pub implementation_plan: ReviewArtifactReference,
    pub code_diff: ReviewArtifactReference,
    pub presentation_diff: ReviewArtifactReference,
    pub component_contract_diff: ReviewArtifactReference,
    pub before_screenshots: Vec<ReviewScreenshotReference>,
    pub after_screenshots: Vec<ReviewScreenshotReference>,
    pub visual_diffs: Vec<ReviewVisualDiffReference>,
    pub accessibility_report: ReviewArtifactReference,
    pub overflow_report: ReviewArtifactReference,
    pub content_quality_report: ReviewArtifactReference,
    pub responsive_report: ReviewArtifactReference,
    pub consumer_impact_report: ReviewArtifactReference,
    pub external_skill_findings: Vec<ReviewArtifactReference>,
    pub final_verdict: ReviewFinalVerdict,
    #[serde(default, rename = "x-jacques")]
    pub jacques_extensions: BTreeMap<String, ExtensionMetadata>,
    #[serde(default, rename = "x-vendor")]
    pub vendor_extensions: BTreeMap<String, ExtensionMetadata>,
}

/// Separate read-only, content-addressed material selection for a review bundle.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewEvidenceDescriptor {
    pub schema_version: String,
    pub kind: String,
    pub bundle: ReviewEvidenceMaterial,
    pub materials: Vec<ReviewEvidenceMaterial>,
}

/// One declared local file and digest. No file contents belong in this contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewEvidenceMaterial {
    pub id: String,
    pub path: String,
    pub sha256: String,
}

/// Metadata pointing at one authored review artifact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewArtifactReference {
    pub id: String,
    pub path: String,
    pub description: String,
}

/// Metadata for one before/after screenshot reference.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewScreenshotReference {
    pub id: String,
    pub comparison_id: String,
    pub path: String,
    pub description: String,
}

/// Metadata for a visual diff declared to compare one before/after pair.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewVisualDiffReference {
    pub id: String,
    pub before_screenshot_id: String,
    pub after_screenshot_id: String,
    pub path: String,
    pub description: String,
}

/// The reviewer-declared outcome. It is not an evidence attestation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewFinalVerdict {
    pub status: ReviewVerdictStatus,
    pub rationale: String,
}

/// Closed set of declared review outcomes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewVerdictStatus {
    Pending,
    Accepted,
    ChangesRequested,
}

/// The lifecycle stage in which a change packet currently resides.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeWorkflowStage {
    Uninitialized,
    Audit,
    Design,
    Plan,
    Implement,
    Review,
    Revise,
    Validate,
    Complete,
}

/// The approval state of a UI change packet.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeApprovalStatus {
    Draft,
    Proposed,
    Approved,
    Rejected,
    Superseded,
}

/// Closed authored application-policy declarations for a UI change packet.
///
/// These declarations make the intended application policy reviewable. They
/// do not prove source implementation, rendered behavior, or runtime state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketApplicationPolicy {
    pub rule_set: String,
    pub content: UiChangePacketContentPolicy,
    pub copy: UiChangePacketCopyPolicy,
    pub regions: Vec<UiChangePacketPolicyRegion>,
    pub form: UiChangePacketFormPolicy,
    pub visual: UiChangePacketVisualPolicy,
}

/// The authored content boundary for a UI change.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketContentPolicy {
    pub source: ContentSourcePolicy,
    pub ordinary_raw_output: ProhibitedPolicy,
    pub essential_css_generated_text: ProhibitedPolicy,
    pub technical_detail_ids: Vec<String>,
}

/// The copy obligations to apply to the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketCopyPolicy {
    pub user_vocabulary: PolicyRequirement,
    pub sentence_case: PolicyRequirement,
    pub action_verbs: PolicyRequirement,
    pub success_claims: UiChangeSuccessClaimsPolicy,
    pub error_guidance: PolicyRequirement,
}

/// Closed success-message standard for application copy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeSuccessClaimsPolicy {
    AcknowledgedOnly,
}

/// A policy-governed region in the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketPolicyRegion {
    pub id: String,
    pub location: UiChangePolicyRegionLocation,
    pub capability_profiles: Vec<CapabilityProfile>,
    pub controls: Vec<UiChangePacketPolicyControl>,
    pub advanced_options: UiChangeAdvancedOptionsPolicy,
    pub destructive_actions: UiChangeDestructiveActionsPolicy,
}

/// Closed locations with application-level action-density rules.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangePolicyRegionLocation {
    PageHeader,
    PanelHeader,
    TableRow,
    FormFooter,
    EmptyState,
    ErrorState,
    Toolbar,
}

/// One user control in a policy-governed region.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketPolicyControl {
    pub id: String,
    pub interaction_id: String,
    pub component_id: String,
    pub role: ComponentControlRole,
    pub boundary: ControlBoundary,
    pub purpose: UiChangeControlPurpose,
    pub importance: UiChangeControlImportance,
    pub placement: UiChangeControlPlacement,
    pub visible_text: PolicyRequirement,
    pub accessible_name: PolicyRequirement,
    pub icons: UiChangePacketIconPolicy,
}

/// The user-facing purpose of a control in a packet region.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeControlPurpose {
    Action,
    Navigation,
    Selection,
    Disclosure,
    Status,
    TechnicalDetails,
}

/// Action importance for a control density declaration.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeControlImportance {
    Primary,
    Secondary,
    Destructive,
    Bulk,
}

/// Presentation placement for a declared control.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeControlPlacement {
    Visible,
    Overflow,
}

/// Icon policy for a packet control.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketIconPolicy {
    pub usage: IconUsage,
    pub pointer_tooltip: PolicyRequirement,
}

/// Whether advanced options remain collapsed in a normal application flow.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeAdvancedOptionsPolicy {
    Collapsed,
    NotApplicable,
}

/// Whether destructive actions remain visually and structurally separated.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeDestructiveActionsPolicy {
    Separated,
    NotApplicable,
}

/// Authored obligations for a user-facing form in the packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketFormPolicy {
    pub applicability: UiChangePacketFormApplicability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_content_requirement_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_content_requirement_id: Option<String>,
}

/// Whether the packet changes an applicable user-facing form.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangePacketFormApplicability {
    NotApplicable,
    Applicable,
}

/// Closed visual obligations for a UI change packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePacketVisualPolicy {
    pub presentation: UiChangePresentationPolicy,
    pub spacing: UiChangeSpacingPolicy,
    pub typography: UiChangeTypographyPolicy,
    pub color_meaning: ColorStatusPolicy,
    pub motion: MotionPolicy,
    pub max_emphasis_levels: u8,
}

/// Presentation-variable boundary for authored packet policies.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangePresentationPolicy {
    SemanticVariablesOnly,
}

/// Spacing boundary for authored packet policies.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeSpacingPolicy {
    ParentOwnedSemantic,
}

/// Typography boundary for authored packet policies.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeTypographyPolicy {
    SemanticRolesOnly,
}

/// One explicitly ordered item in the user-facing information hierarchy.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeInformationHierarchyEntry {
    pub id: String,
    pub label: String,
    pub level: UiChangeInformationLevel,
    pub content_requirement_ids: Vec<String>,
}

/// The closed semantic level of an item in the information hierarchy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeInformationLevel {
    Primary,
    Secondary,
    Supporting,
}

/// A content obligation for the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeContentRequirement {
    pub id: String,
    pub semantic_kind: ContentSemanticKind,
    pub requirement: String,
}

/// A user-observable state required by the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeState {
    pub id: String,
    pub kind: ComponentStateKind,
    pub description: String,
}

/// An intended user interaction and its observable outcome.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeInteraction {
    pub id: String,
    pub intent: String,
    pub from_state: String,
    pub to_state: String,
}

/// The ordered user flow through a changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeFlow {
    pub start_state: String,
    pub steps: Vec<UiChangeFlowStep>,
}

/// One ordered step in a UI change flow.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeFlowStep {
    pub id: String,
    pub interaction_id: String,
    pub from_state: String,
    pub to_state: String,
}

/// Responsive obligations for a UI change packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeResponsive {
    pub capability_profiles: Vec<CapabilityProfile>,
    pub collapse_order: Vec<CollapseStep>,
}

/// Accessibility obligations for a UI change packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeAccessibility {
    pub requirements: Vec<AccessibilityRequirement>,
}

/// One data or state obligation for the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeDataRequirement {
    pub id: String,
    pub kind: UiChangeDataRequirementKind,
    pub owner: UiChangeDataOwner,
    pub requirement: String,
}

/// The kind of data or state obligation represented by a packet requirement.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeDataRequirementKind {
    DomainData,
    ServerCache,
    RouteState,
    FormDraft,
    WorkflowState,
    UiState,
    UserPreference,
    Presentation,
}

/// The accountable owner of a packet data requirement.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeDataOwner {
    ServerDomain,
    ExistingQueryLayer,
    Router,
    FormController,
    ReducerOrStateMachine,
    LocalComponent,
    ApprovedPreferenceStore,
    PresentationRegistry,
    DevelopmentOverrideStore,
    PresentationStudio,
    BuildOutput,
}

/// An existing component reused or changed by the packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeExistingComponent {
    pub component_id: String,
    pub r#use: UiChangeComponentUse,
    pub rationale: String,
}

/// The intended relationship to an existing component.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeComponentUse {
    Reuse,
    Modify,
    Deprecate,
}

/// A proposed component that may need its own component contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeNewComponentCandidate {
    pub id: String,
    pub semantic_name: String,
    pub purpose: String,
    pub ownership: ComponentOwnership,
}

/// A semantic presentation-variable change requested by the packet.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangePresentationChange {
    pub variable: String,
    pub disposition: UiChangePresentationDisposition,
    pub rationale: String,
}

/// The requested disposition of a semantic presentation variable.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangePresentationDisposition {
    Add,
    Modify,
    Remove,
}

/// A surface affected by the UI change.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeAffectedSurface {
    pub surface_id: String,
    pub impact: UiChangeSurfaceImpact,
    pub notes: String,
}

/// The expected magnitude of change on a surface.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeSurfaceImpact {
    Primary,
    Secondary,
    None,
}

/// A known risk and its mitigation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeRisk {
    pub id: String,
    pub description: String,
    pub severity: UiChangeRiskSeverity,
    pub mitigation: String,
}

/// The assessed severity of a UI change risk.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UiChangeRiskSeverity {
    Low,
    Medium,
    High,
}

/// Required fixture coverage for the changed experience.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeFixtureRequirement {
    pub id: String,
    pub surface_id: String,
    pub viewport: UiChangeViewport,
    pub stress_modes: Vec<StressMode>,
    pub state_ids: Vec<String>,
}

/// The viewport class required for a fixture.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeViewport {
    Narrow,
    Wide,
}

/// A reviewable acceptance condition and its required category.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiChangeAcceptanceCriterion {
    pub id: String,
    pub category: UiChangeAcceptanceCategory,
    pub requirement: String,
}

/// The review dimension covered by an acceptance criterion.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiChangeAcceptanceCategory {
    Content,
    Flow,
    State,
    Responsive,
    Accessibility,
    Data,
    Component,
    Presentation,
}
