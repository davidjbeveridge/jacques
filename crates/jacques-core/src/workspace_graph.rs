//! Pure, local-only workspace graph validation and normalization.
//!
//! The graph is an authored declaration, not a repository crawler. It binds
//! explicitly named local repositories, interface systems, and compatible
//! consumer edges without opening a path, resolving packages, or contacting a
//! remote system.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    Diagnostic, JacquesManifest, RepositoryRole, RepositoryTopology, SystemKind, ValidationReport,
};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::manifest_diagnostic;

/// Stable schema identifier for the normalized local workspace graph.
pub const WORKSPACE_GRAPH_SCHEMA_VERSION: &str = "jacques-workspace-graph/v1";

/// Deterministic result of resolving an authored workspace graph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceGraphValidation {
    /// Normalized graph when every local declaration is valid.
    pub graph: Option<WorkspaceGraph>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl WorkspaceGraphValidation {
    /// Returns true only when a normalized graph was produced without errors.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.graph.is_some() && self.report.is_valid()
    }
}

/// A canonical, local-only topology projection.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceGraph {
    /// Graph projection format identifier.
    pub schema_version: String,
    /// Manifest identity that owns this graph declaration.
    pub workspace_id: String,
    /// Deterministically sorted root and explicitly declared local repositories.
    pub repositories: Vec<WorkspaceGraphRepository>,
    /// Deterministically sorted root and explicitly declared local interface systems.
    pub systems: Vec<WorkspaceGraphSystem>,
    /// Sorted system-to-system and surface-to-system compatibility edges.
    pub relationships: Vec<WorkspaceGraphRelationship>,
}

/// One resolved local repository node.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceGraphRepository {
    /// Stable repository identity.
    pub id: String,
    /// Declared ownership role.
    pub role: RepositoryRole,
    /// Declared topology.
    pub topology: RepositoryTopology,
    /// Workspace-relative root, with `.` denoting the manifest root.
    pub path: String,
    /// Whether this is the manifest root or an explicitly declared local node.
    pub source: WorkspaceGraphRepositorySource,
}

/// Resolution source for a local repository graph node.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceGraphRepositorySource {
    /// The repository containing the graph-owning manifest.
    SelfRepository,
    /// An explicitly declared path beneath that workspace.
    DeclaredWorkspace,
}

/// One resolved jacques node.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceGraphSystem {
    /// Stable system identity.
    pub id: String,
    /// Declared system kind. The manifest's implicit self system has no kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<SystemKind>,
    /// Version available to compatible consumers.
    pub version: Version,
    /// Repository node that owns this system.
    pub repository_id: String,
    /// Workspace-relative system root.
    pub path: String,
    /// Whether this is the manifest's implicit system or an explicit local declaration.
    pub source: WorkspaceGraphSystemSource,
}

/// Resolution source for an jacques graph node.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceGraphSystemSource {
    /// The system represented directly by the root manifest.
    SelfSystem,
    /// An explicitly declared local system.
    DeclaredWorkspace,
}

/// A compatible edge from a system or implementation surface to a system.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceGraphRelationship {
    /// Stable identifier of the consuming system or surface.
    pub consumer_id: String,
    /// Category of the consumer identity.
    pub consumer_kind: WorkspaceGraphConsumerKind,
    /// Stable identifier of the consumed system.
    pub system_id: String,
    /// Declared semantic-version requirement.
    pub version_requirement: String,
}

/// Kind of a workspace-graph consumer edge source.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceGraphConsumerKind {
    /// A declared local system depends on another local system.
    System,
    /// An implementation surface consumes a local system contract.
    Surface,
}

/// Serializes a normalized workspace graph as canonical, reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied graph cannot be represented
/// as JSON.
pub fn serialize_workspace_graph_json(graph: &WorkspaceGraph) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(graph)?;
    result.push('\n');
    Ok(result)
}

/// Parses a canonical workspace-graph JSON projection.
///
/// # Errors
///
/// Returns an error when the JSON does not represent this graph schema version
/// or does not match the typed graph contract.
pub fn parse_workspace_graph_json(source: &str) -> Result<WorkspaceGraph, String> {
    let graph =
        serde_json::from_str::<WorkspaceGraph>(source).map_err(|error| error.to_string())?;
    if graph.schema_version != WORKSPACE_GRAPH_SCHEMA_VERSION {
        return Err(format!(
            "unsupported workspace graph schemaVersion '{}'",
            graph.schema_version
        ));
    }
    Ok(graph)
}

/// Resolves one authored manifest into a deterministic local workspace graph.
///
/// This is intentionally pure: locations are checked lexically only. The
/// runtime is responsible for opening the declared roots through its no-follow
/// workspace boundary before it uses this graph for any filesystem operation.
#[must_use]
#[allow(clippy::too_many_lines)] // Explicit graph invariants are clearer in one audit surface.
pub fn resolve_workspace_graph(manifest: &JacquesManifest) -> WorkspaceGraphValidation {
    let mut diagnostics = Vec::new();
    let has_graph_declarations = !manifest.repositories.is_empty()
        || !manifest.systems.is_empty()
        || manifest
            .surfaces
            .iter()
            .any(|surface| !surface.consumes.is_empty());
    if has_graph_declarations && manifest.schema_version != "1.1" {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-001",
            "Workspace graph declarations require manifest schemaVersion '1.1'.",
            "/schemaVersion",
            "The local workspace graph extends the v1.1 typed manifest contract.",
            "Use schemaVersion '1.1' after adding repositories, systems, or surface consumes edges.",
        ));
    }

    let mut repositories = BTreeMap::new();
    repositories.insert(
        manifest.id.clone(),
        RepositoryNode {
            role: manifest.repository.role,
            topology: manifest.repository.topology,
            path: ".".to_owned(),
            source: WorkspaceGraphRepositorySource::SelfRepository,
        },
    );
    let mut declared_repository_paths: Vec<(usize, &str)> = Vec::new();
    for (index, repository) in manifest.repositories.iter().enumerate() {
        let pointer = format!("/repositories/{index}");
        if !is_identifier(&repository.id) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-002",
                format!("Invalid repository identifier '{}'.", repository.id),
                format!("{pointer}/id"),
                "Repository graph identities must be stable and unambiguous.",
                "Use a lowercase hyphenated identifier with 2 to 64 characters.",
            ));
        }
        if repository.id == manifest.id || repositories.contains_key(&repository.id) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-002",
                format!("Duplicate or reserved repository id '{}'.", repository.id),
                format!("{pointer}/id"),
                "The manifest id is reserved for the root repository node.",
                "Use one unique id that differs from the manifest id.",
            ));
            continue;
        }
        if !is_workspace_path(&repository.location.path) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-003",
                format!(
                    "Repository location '{}' must be a normalized workspace-relative path.",
                    repository.location.path
                ),
                format!("{pointer}/location/path"),
                "The initial graph slice may resolve only contained local paths.",
                "Use '.' or a nonempty relative path without '.', '..', backslashes, or empty segments.",
            ));
        }
        if repository.location.path == "." {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-004",
                "A declared repository cannot alias the manifest root path '.'.",
                format!("{pointer}/location/path"),
                "The manifest already owns the root repository identity.",
                "Remove the duplicate node and reference the manifest id where the root repository is intended.",
            ));
        }
        for (previous_index, previous_path) in &declared_repository_paths {
            if paths_overlap(previous_path, &repository.location.path) {
                diagnostics.push(graph_diagnostic(
                    "JACQUES-GRAPH-004",
                    format!(
                        "Repository locations '{}' and '{}' overlap.",
                        previous_path, repository.location.path
                    ),
                    format!("{pointer}/location/path"),
                    "Local repository roots must have one unambiguous graph owner.",
                    format!("Use a path that does not overlap /repositories/{previous_index}/location/path."),
                ));
            }
        }
        declared_repository_paths.push((index, repository.location.path.as_str()));
        repositories.insert(
            repository.id.clone(),
            RepositoryNode {
                role: repository.role,
                topology: repository.topology,
                path: repository.location.path.clone(),
                source: WorkspaceGraphRepositorySource::DeclaredWorkspace,
            },
        );
    }

    let mut systems = BTreeMap::new();
    systems.insert(
        manifest.id.clone(),
        SystemNode {
            kind: None,
            version: manifest.version.clone(),
            repository_id: manifest.id.clone(),
            path: ".".to_owned(),
            source: WorkspaceGraphSystemSource::SelfSystem,
        },
    );
    let mut declared_system_paths: Vec<(usize, &str)> = Vec::new();
    for (index, system) in manifest.systems.iter().enumerate() {
        let pointer = format!("/systems/{index}");
        if !is_identifier(&system.id) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-005",
                format!("Invalid system identifier '{}'.", system.id),
                format!("{pointer}/id"),
                "Jacques graph identities must be stable and unambiguous.",
                "Use a lowercase hyphenated identifier with 2 to 64 characters.",
            ));
        }
        if system.id == manifest.id || systems.contains_key(&system.id) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-005",
                format!("Duplicate or reserved system id '{}'.", system.id),
                format!("{pointer}/id"),
                "The manifest id is reserved for the root system node.",
                "Use one unique id that differs from the manifest id.",
            ));
            continue;
        }
        if !is_identifier(&system.repository) || !repositories.contains_key(&system.repository) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-006",
                format!(
                    "System '{}' names unknown repository '{}'.",
                    system.id, system.repository
                ),
                format!("{pointer}/repository"),
                "Every local system must name one declared or root repository owner.",
                "Reference the manifest id or an id from repositories.",
            ));
        }
        if !is_workspace_path(&system.location.path) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-003",
                format!(
                    "System location '{}' must be a normalized workspace-relative path.",
                    system.location.path
                ),
                format!("{pointer}/location/path"),
                "The initial graph slice may resolve only contained local paths.",
                "Use '.' or a nonempty relative path without '.', '..', backslashes, or empty segments.",
            ));
        }
        if system.location.path == "." {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-008",
                format!(
                    "System '{}' aliases the implicit root system at workspace path '.'.",
                    system.id
                ),
                format!("{pointer}/location/path"),
                "The root manifest already owns the workspace-root system node.",
                "Give the declared system a distinct workspace-relative directory.",
            ));
        }
        if let Some(repository) = repositories.get(&system.repository)
            && !is_within(&system.location.path, &repository.path)
        {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-007",
                format!(
                    "System '{}' at '{}' is outside repository '{}' root '{}'.",
                    system.id, system.location.path, system.repository, repository.path
                ),
                format!("{pointer}/location/path"),
                "A system location must stay inside the repository node that owns it.",
                "Choose a path beneath the referenced repository location.",
            ));
        }
        for (previous_index, previous_path) in &declared_system_paths {
            if paths_overlap(previous_path, &system.location.path) {
                diagnostics.push(graph_diagnostic(
                    "JACQUES-GRAPH-008",
                    format!(
                        "System locations '{}' and '{}' overlap.",
                        previous_path, system.location.path
                    ),
                    format!("{pointer}/location/path"),
                    "A local graph node must have one unambiguous system root.",
                    format!(
                        "Use a path that does not overlap /systems/{previous_index}/location/path."
                    ),
                ));
            }
        }
        declared_system_paths.push((index, system.location.path.as_str()));
        systems.insert(
            system.id.clone(),
            SystemNode {
                kind: Some(system.kind),
                version: system.version.clone(),
                repository_id: system.repository.clone(),
                path: system.location.path.clone(),
                source: WorkspaceGraphSystemSource::DeclaredWorkspace,
            },
        );
    }

    let mut relationships = Vec::new();
    let mut dependency_adjacency = BTreeMap::<String, Vec<String>>::new();
    for (index, system) in manifest.systems.iter().enumerate() {
        let consumer_valid = systems.contains_key(&system.id);
        let mut seen = BTreeSet::new();
        for (dependency_index, dependency) in system.dependencies.iter().enumerate() {
            let pointer = format!("/systems/{index}/dependencies/{dependency_index}");
            validate_dependency(
                &system.id,
                WorkspaceGraphConsumerKind::System,
                dependency.system.as_str(),
                dependency.version.as_str(),
                &systems,
                &mut seen,
                &pointer,
                &mut relationships,
                &mut diagnostics,
            );
            if consumer_valid
                && systems.contains_key(&dependency.system)
                && dependency.system != system.id
            {
                dependency_adjacency
                    .entry(system.id.clone())
                    .or_default()
                    .push(dependency.system.clone());
            }
        }
    }
    for (index, surface) in manifest.surfaces.iter().enumerate() {
        let mut seen = BTreeSet::new();
        for (dependency_index, dependency) in surface.consumes.iter().enumerate() {
            validate_dependency(
                &surface.id,
                WorkspaceGraphConsumerKind::Surface,
                dependency.system.as_str(),
                dependency.version.as_str(),
                &systems,
                &mut seen,
                &format!("/surfaces/{index}/consumes/{dependency_index}"),
                &mut relationships,
                &mut diagnostics,
            );
        }
    }

    for dependencies in dependency_adjacency.values_mut() {
        dependencies.sort_unstable();
        dependencies.dedup();
    }
    if let Some(cycle) = find_cycle(&dependency_adjacency) {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-009",
            format!("System dependency cycle detected: {}.", cycle.join(" -> ")),
            "/systems",
            "A system graph must have an acyclic dependency order for deterministic resolution.",
            "Remove or invert one dependency edge in the reported cycle.",
        ));
    }

    relationships.sort_by(|left, right| {
        (
            left.consumer_kind,
            &left.consumer_id,
            &left.system_id,
            &left.version_requirement,
        )
            .cmp(&(
                right.consumer_kind,
                &right.consumer_id,
                &right.system_id,
                &right.version_requirement,
            ))
    });

    let report = ValidationReport::new(diagnostics);
    let graph = report.is_valid().then(|| WorkspaceGraph {
        schema_version: WORKSPACE_GRAPH_SCHEMA_VERSION.to_owned(),
        workspace_id: manifest.id.clone(),
        repositories: repositories
            .into_iter()
            .map(|(id, node)| WorkspaceGraphRepository {
                id,
                role: node.role,
                topology: node.topology,
                path: node.path,
                source: node.source,
            })
            .collect(),
        systems: systems
            .into_iter()
            .map(|(id, node)| WorkspaceGraphSystem {
                id,
                kind: node.kind,
                version: node.version,
                repository_id: node.repository_id,
                path: node.path,
                source: node.source,
            })
            .collect(),
        relationships,
    });

    WorkspaceGraphValidation { graph, report }
}

#[derive(Clone, Debug)]
struct RepositoryNode {
    role: RepositoryRole,
    topology: RepositoryTopology,
    path: String,
    source: WorkspaceGraphRepositorySource,
}

#[derive(Clone, Debug)]
struct SystemNode {
    kind: Option<SystemKind>,
    version: Version,
    repository_id: String,
    path: String,
    source: WorkspaceGraphSystemSource,
}

#[allow(clippy::too_many_arguments)] // One relationship needs all validation context at this pure boundary.
fn validate_dependency(
    consumer_id: &str,
    consumer_kind: WorkspaceGraphConsumerKind,
    system_id: &str,
    version_requirement: &str,
    systems: &BTreeMap<String, SystemNode>,
    seen: &mut BTreeSet<String>,
    pointer: &str,
    relationships: &mut Vec<WorkspaceGraphRelationship>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !is_identifier(system_id) || !systems.contains_key(system_id) {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-010",
            format!("Consumer '{consumer_id}' names unknown system '{system_id}'."),
            format!("{pointer}/system"),
            "Every compatibility edge must target one declared or root system.",
            "Reference a valid system id from systems or the root manifest id.",
        ));
    }
    if !seen.insert(system_id.to_owned()) {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-011",
            format!("Consumer '{consumer_id}' declares system '{system_id}' more than once."),
            format!("{pointer}/system"),
            "Each consumer-to-system relationship has one explicit compatibility requirement.",
            "Keep one edge for each consumed system.",
        ));
    }
    let requirement = if let Ok(requirement) = VersionReq::parse(version_requirement) {
        Some(requirement)
    } else {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-012",
            format!(
                "Consumer '{consumer_id}' has an invalid system version requirement '{version_requirement}'."
            ),
            format!("{pointer}/version"),
            "System compatibility must use a semantic-version requirement.",
            "Use a requirement such as ^1.0.",
        ));
        None
    };
    if consumer_kind == WorkspaceGraphConsumerKind::System && consumer_id == system_id {
        diagnostics.push(graph_diagnostic(
            "JACQUES-GRAPH-009",
            format!("System '{consumer_id}' cannot depend on itself."),
            format!("{pointer}/system"),
            "Self-dependencies prevent a deterministic topological resolution order.",
            "Remove the self edge or reference a distinct system.",
        ));
    }
    if let (Some(requirement), Some(system)) = (requirement, systems.get(system_id)) {
        if !requirement.matches(&system.version) {
            diagnostics.push(graph_diagnostic(
                "JACQUES-GRAPH-013",
                format!(
                    "Consumer '{consumer_id}' requires '{system_id}' at '{version_requirement}', but local version '{}' is incompatible.",
                    system.version
                ),
                format!("{pointer}/version"),
                "Local graph edges must prove compatible contract versions before runtime use.",
                "Adjust the declared requirement or resolve a compatible local system version.",
            ));
        }
    }
    if systems.contains_key(system_id) && VersionReq::parse(version_requirement).is_ok() {
        relationships.push(WorkspaceGraphRelationship {
            consumer_id: consumer_id.to_owned(),
            consumer_kind,
            system_id: system_id.to_owned(),
            version_requirement: version_requirement.to_owned(),
        });
    }
}

fn find_cycle(adjacency: &BTreeMap<String, Vec<String>>) -> Option<Vec<String>> {
    let mut states = BTreeMap::<String, VisitState>::new();
    let mut stack = Vec::new();
    for node in adjacency.keys() {
        if states.get(node).copied().unwrap_or(VisitState::Unvisited) == VisitState::Unvisited
            && let Some(cycle) = visit_for_cycle(node, adjacency, &mut states, &mut stack)
        {
            return Some(cycle);
        }
    }
    None
}

fn visit_for_cycle(
    node: &str,
    adjacency: &BTreeMap<String, Vec<String>>,
    states: &mut BTreeMap<String, VisitState>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    states.insert(node.to_owned(), VisitState::Visiting);
    stack.push(node.to_owned());
    if let Some(dependencies) = adjacency.get(node) {
        for dependency in dependencies {
            match states
                .get(dependency)
                .copied()
                .unwrap_or(VisitState::Unvisited)
            {
                VisitState::Unvisited => {
                    if let Some(cycle) = visit_for_cycle(dependency, adjacency, states, stack) {
                        return Some(cycle);
                    }
                }
                VisitState::Visiting => {
                    let start = stack
                        .iter()
                        .position(|candidate| candidate == dependency)
                        .expect("a visiting dependency must occur in the DFS stack");
                    let mut cycle = stack[start..].to_vec();
                    cycle.push(dependency.clone());
                    return Some(cycle);
                }
                VisitState::Visited => {}
            }
        }
    }
    stack.pop();
    states.insert(node.to_owned(), VisitState::Visited);
    None
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum VisitState {
    Unvisited,
    Visiting,
    Visited,
}

fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_workspace_path(path: &str) -> bool {
    path == "."
        || (!path.is_empty()
            && !path.starts_with('/')
            && !path.starts_with('\\')
            && !path.contains('\\')
            && path.as_bytes().get(1).is_none_or(|byte| *byte != b':')
            && path
                .split('/')
                .all(|segment| !segment.is_empty() && segment != "." && segment != ".."))
}

fn paths_overlap(left: &str, right: &str) -> bool {
    left == right || is_within(left, right) || is_within(right, left)
}

fn is_within(path: &str, parent: &str) -> bool {
    parent == "."
        || path == parent
        || path
            .strip_prefix(parent)
            .is_some_and(|remainder| remainder.starts_with('/'))
}

fn graph_diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    pointer: impl Into<String>,
    explanation: impl Into<String>,
    remediation: impl Into<String>,
) -> Diagnostic {
    manifest_diagnostic(code, message, pointer, explanation, remediation)
}
