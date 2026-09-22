//! Pure, deterministic local lockfile generation and validation.
//!
//! This first slice intentionally resolves only the workspace that supplied
//! the manifest. It never discovers remote systems, packages, brand sources,
//! consumers, or synchronization state.

use jacques_types::{
    AdapterVersion, BrandSnapshot, CompatibleSurfaceSystemVersion, CompatibleSurfaceVersion,
    ConsumerKindV1_1, ConsumerRelationshipV1_1, ContractVersions, Diagnostic, JacquesLockfile,
    JacquesLockfileV1_0, JacquesLockfileV1_1, JacquesManifest, LOCKFILE_KIND,
    LockfileSchemaVersionV1_0, LockfileSchemaVersionV1_1, LockfileWorkspace,
    PresentationRegistryLock, ResolvedRepository, ResolvedRepositorySource,
    ResolvedRepositorySourceV1_1, ResolvedRepositoryV1_1, ResolvedSystem, ResolvedSystemSource,
    ResolvedSystemSourceV1_1, ResolvedSystemV1_1, Severity, ValidationReport,
};

use crate::{
    WorkspaceGraph, WorkspaceGraphConsumerKind, content_digest, resolve_workspace_graph,
    validate_brand_snapshot_yaml, validate_enriched_presentation_registry_yaml,
    validate_presentation_registry_yaml,
};

/// An exact presentation-registry source made available to the pure resolver.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistrySnapshot {
    /// Repository-relative registry path.
    pub path: String,
    /// Exact UTF-8 registry source.
    pub contents: String,
}

/// An exact canonical brand snapshot authorized by a v1.1 manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrandSnapshotSnapshot {
    pub path: String,
    pub contents: String,
}

/// The deterministic result of generating a local-only lockfile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LockfileGeneration {
    /// Typed lockfile when its canonical inputs were valid.
    pub lockfile: Option<JacquesLockfile>,
    /// Canonical pretty JSON, including exactly one trailing newline.
    pub canonical_json: Option<String>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl LockfileGeneration {
    /// Returns true only when a lockfile was generated without blocking diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.lockfile.is_some() && self.canonical_json.is_some() && self.report.is_valid()
    }
}

/// Generates the canonical lockfile supported by the initial local-only slice.
///
/// The caller must supply the digest of the exact validated manifest source.
/// Registry content is accepted only when it is declared by the manifest. No
/// filesystem, clock, package-manager, network, or repository synchronization
/// access occurs here.
#[must_use]
pub fn generate_local_lockfile(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
) -> LockfileGeneration {
    generate_local_lockfile_with_brand(manifest, manifest_digest, registry_snapshot, None)
}

#[must_use]
pub fn generate_local_lockfile_with_brand(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
    brand_snapshot: Option<&BrandSnapshotSnapshot>,
) -> LockfileGeneration {
    let (presentation_registry, registry_contract, brand_snapshot, diagnostics) =
        resolve_registry_and_brand(manifest, registry_snapshot, brand_snapshot);
    let mut diagnostics = diagnostics;

    let Some(manifest_digest) = normalize_sha256_digest(manifest_digest) else {
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-001",
            "A local lockfile requires a valid SHA-256 manifest digest.",
            "/workspace/manifestDigest",
            "The generated snapshot must bind to one exact manifest source.",
            "Reload and validate jacques.yaml, then provide its SHA-256 digest.",
        ));
        return LockfileGeneration {
            lockfile: None,
            canonical_json: None,
            report: ValidationReport::new(diagnostics),
        };
    };
    if !diagnostics.is_empty() {
        return LockfileGeneration {
            lockfile: None,
            canonical_json: None,
            report: ValidationReport::new(diagnostics),
        };
    }

    let graph = resolve_workspace_graph(manifest);
    diagnostics.extend(graph.report.diagnostics().iter().cloned());
    let Some(graph) = graph.graph else {
        return LockfileGeneration {
            lockfile: None,
            canonical_json: None,
            report: ValidationReport::new(diagnostics),
        };
    };
    let lockfile = if has_workspace_graph_declarations(manifest) {
        JacquesLockfile::V1_1(build_local_lockfile_v1_1(
            manifest,
            manifest_digest,
            presentation_registry,
            registry_contract,
            brand_snapshot,
            &graph,
        ))
    } else {
        JacquesLockfile::V1_0(build_local_lockfile_v1_0(
            manifest,
            manifest_digest,
            presentation_registry,
            registry_contract,
            brand_snapshot,
        ))
    };
    let canonical_json = match serialize_lockfile_json(&lockfile) {
        Ok(json) => json,
        Err(error) => {
            return LockfileGeneration {
                lockfile: None,
                canonical_json: None,
                report: ValidationReport::new(vec![diagnostic(
                    "JACQUES-LOCK-002",
                    format!("The local lockfile could not be serialized: {error}"),
                    "/",
                    "A generated lockfile must have one stable canonical representation.",
                    "Correct the supplied manifest or registry data and generate again.",
                )]),
            };
        }
    };

    LockfileGeneration {
        lockfile: Some(lockfile),
        canonical_json: Some(canonical_json),
        report: ValidationReport::new(Vec::new()),
    }
}

/// Serializes a typed lockfile as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed lockfile cannot be
/// represented as JSON.
pub fn serialize_lockfile_json(lockfile: &JacquesLockfile) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(lockfile)?;
    result.push('\n');
    Ok(result)
}

/// Parses a lockfile only when its raw JSON uses the canonical JACQUES encoding.
///
/// This verifies byte-level lockfile canonicality without regenerating against
/// current registry or brand inputs. Callers that are inspecting drift can
/// therefore use the lockfile as the expected snapshot instead of allowing a
/// changed current input to redefine that expectation.
///
/// # Errors
///
/// Returns a concise parse, serialization, or canonicality failure.
pub fn parse_canonical_lockfile_json(source: &str) -> Result<JacquesLockfile, String> {
    let lockfile = parse_lockfile_json(source)
        .map_err(|error| format!("lockfile JSON could not be parsed: {error}"))?;
    let canonical = serialize_lockfile_json(&lockfile)
        .map_err(|error| format!("lockfile JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err("lockfile JSON is valid but is not the canonical projection".to_owned());
    }
    Ok(lockfile)
}

fn parse_lockfile_json(source: &str) -> Result<JacquesLockfile, String> {
    let value =
        serde_json::from_str::<serde_json::Value>(source).map_err(|error| error.to_string())?;
    let schema_version = value
        .as_object()
        .and_then(|object| object.get("schemaVersion"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "lockfile schemaVersion is missing or not a string".to_owned())?;
    match schema_version {
        "1.0" => serde_json::from_value(value)
            .map(JacquesLockfile::V1_0)
            .map_err(|error| error.to_string()),
        "1.1" => serde_json::from_value(value)
            .map(JacquesLockfile::V1_1)
            .map_err(|error| error.to_string()),
        _ => Err(format!(
            "unsupported lockfile schemaVersion '{schema_version}'"
        )),
    }
}

/// Validates a supplied lockfile against exact local canonical inputs.
///
/// This validates only the supported self-workspace resolution shape. It
/// fails closed if a lockfile claims unsupported remote, package, brand,
/// consumer, or synchronization state.
#[must_use]
pub fn validate_local_lockfile(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
    supplied: &JacquesLockfile,
) -> ValidationReport {
    let generated = generate_local_lockfile(manifest, manifest_digest, registry_snapshot);
    let mut diagnostics = generated.report.diagnostics().to_vec();
    let Some(expected) = generated.lockfile else {
        return ValidationReport::new(diagnostics);
    };
    diagnostics.extend(validate_against_expected_local_lockfile(
        supplied, &expected,
    ));

    ValidationReport::new(diagnostics)
}

#[must_use]
pub fn validate_local_lockfile_with_brand(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
    brand_snapshot: Option<&BrandSnapshotSnapshot>,
    supplied: &JacquesLockfile,
) -> ValidationReport {
    let generated = generate_local_lockfile_with_brand(
        manifest,
        manifest_digest,
        registry_snapshot,
        brand_snapshot,
    );
    let mut diagnostics = generated.report.diagnostics().to_vec();
    let Some(expected) = generated.lockfile else {
        return ValidationReport::new(diagnostics);
    };
    diagnostics.extend(validate_against_expected_local_lockfile(
        supplied, &expected,
    ));
    ValidationReport::new(diagnostics)
}

#[must_use]
pub fn validate_local_lockfile_json_with_brand(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
    brand_snapshot: Option<&BrandSnapshotSnapshot>,
    source: &str,
) -> ValidationReport {
    let Ok(supplied) = parse_lockfile_json(source) else {
        return validate_local_lockfile_json(manifest, manifest_digest, registry_snapshot, source);
    };
    let generated = generate_local_lockfile_with_brand(
        manifest,
        manifest_digest,
        registry_snapshot,
        brand_snapshot,
    );
    let mut diagnostics = generated.report.diagnostics().to_vec();
    let Some(expected) = generated.lockfile else {
        return ValidationReport::new(diagnostics);
    };
    diagnostics.extend(validate_against_expected_local_lockfile(
        &supplied, &expected,
    ));
    if generated.canonical_json.as_deref() != Some(source) {
        diagnostics.push(diagnostic("JACQUES-LOCK-007", "Lockfile JSON is valid but is not the canonical generated representation.", "/", "A committed generated lockfile must have one byte-stable form for review and reproducible validation.", "Regenerate jacques.lock.json; do not edit it manually."));
    }
    ValidationReport::new(diagnostics)
}

/// Validates raw lockfile JSON and requires the canonical generated encoding.
///
/// Besides checking the typed local-only resolution, this rejects semantically
/// equivalent JSON whose field order, indentation, or final newline differs
/// from the canonical pretty JSON emitted by [`serialize_lockfile_json`].
#[must_use]
pub fn validate_local_lockfile_json(
    manifest: &JacquesManifest,
    manifest_digest: &str,
    registry_snapshot: Option<&RegistrySnapshot>,
    source: &str,
) -> ValidationReport {
    let supplied = match parse_lockfile_json(source) {
        Ok(lockfile) => lockfile,
        Err(error) => {
            return ValidationReport::new(vec![diagnostic(
                "JACQUES-LOCK-006",
                format!("Lockfile JSON could not be parsed: {error}"),
                "/",
                "A generated lockfile must be valid JSON before JACQUES can verify its bindings.",
                "Regenerate jacques.lock.json instead of editing it manually.",
            )]);
        }
    };
    let expected = generate_local_lockfile(manifest, manifest_digest, registry_snapshot);
    let mut diagnostics = expected.report.diagnostics().to_vec();
    let Some(lockfile) = expected.lockfile else {
        return ValidationReport::new(diagnostics);
    };
    diagnostics.extend(validate_against_expected_local_lockfile(
        &supplied, &lockfile,
    ));
    let Some(canonical_json) = expected.canonical_json else {
        return ValidationReport::new(diagnostics);
    };
    if source != canonical_json {
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-007",
            "Lockfile JSON is valid but is not the canonical generated representation.",
            "/",
            "A committed generated lockfile must have one byte-stable form for review and reproducible validation.",
            "Regenerate jacques.lock.json; do not reorder fields, alter indentation, or remove its final newline.",
        ));
    }
    ValidationReport::new(diagnostics)
}

fn validate_against_expected_local_lockfile(
    supplied: &JacquesLockfile,
    expected: &JacquesLockfile,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    validate_lockfile_identity(supplied, expected, &mut diagnostics);
    validate_exact_local_shape(supplied, expected, &mut diagnostics);
    diagnostics
}

fn build_local_lockfile_v1_0(
    manifest: &JacquesManifest,
    manifest_digest: String,
    presentation_registry: Option<PresentationRegistryLock>,
    registry_contract: Option<String>,
    brand_snapshot: Option<BrandSnapshot>,
) -> JacquesLockfileV1_0 {
    JacquesLockfileV1_0 {
        schema_version: LockfileSchemaVersionV1_0::V1_0,
        kind: LOCKFILE_KIND.to_owned(),
        workspace: LockfileWorkspace {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            manifest_digest,
        },
        resolved_systems: vec![ResolvedSystem {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            source: ResolvedSystemSource::SelfSystem,
        }],
        resolved_repositories: vec![ResolvedRepository {
            id: manifest.id.clone(),
            role: manifest.repository.role,
            topology: manifest.repository.topology,
            source: ResolvedRepositorySource::SelfRepository,
        }],
        package_versions: Vec::new(),
        contract_versions: ContractVersions {
            manifest: manifest.schema_version.clone(),
            presentation_registry: registry_contract,
        },
        adapter_versions: adapter_versions(manifest),
        brand_snapshot,
        presentation_registry,
        consumer_relationships: Vec::new(),
        compatible_surface_versions: compatible_surface_versions(manifest),
        last_successful_synchronization: None,
    }
}

/// Returns whether the manifest selects the local workspace-graph lockfile v1.1 shape.
#[must_use]
pub fn has_workspace_graph_declarations(manifest: &JacquesManifest) -> bool {
    !manifest.repositories.is_empty()
        || !manifest.systems.is_empty()
        || manifest
            .surfaces
            .iter()
            .any(|surface| !surface.consumes.is_empty())
}

#[allow(clippy::too_many_lines)] // Explicit graph projection keeps the generated v1.1 shape auditable.
fn build_local_lockfile_v1_1(
    manifest: &JacquesManifest,
    manifest_digest: String,
    presentation_registry: Option<PresentationRegistryLock>,
    registry_contract: Option<String>,
    brand_snapshot: Option<BrandSnapshot>,
    graph: &WorkspaceGraph,
) -> JacquesLockfileV1_1 {
    let resolved_systems = graph
        .systems
        .iter()
        .map(|system| ResolvedSystemV1_1 {
            id: system.id.clone(),
            kind: system.kind,
            version: system.version.clone(),
            repository_id: system.repository_id.clone(),
            path: system.path.clone(),
            source: match system.source {
                crate::WorkspaceGraphSystemSource::SelfSystem => {
                    ResolvedSystemSourceV1_1::SelfSystem
                }
                crate::WorkspaceGraphSystemSource::DeclaredWorkspace => {
                    ResolvedSystemSourceV1_1::DeclaredWorkspace
                }
            },
        })
        .collect::<Vec<_>>();
    let resolved_repositories = graph
        .repositories
        .iter()
        .map(|repository| ResolvedRepositoryV1_1 {
            id: repository.id.clone(),
            role: repository.role,
            topology: repository.topology,
            path: repository.path.clone(),
            source: match repository.source {
                crate::WorkspaceGraphRepositorySource::SelfRepository => {
                    ResolvedRepositorySourceV1_1::SelfRepository
                }
                crate::WorkspaceGraphRepositorySource::DeclaredWorkspace => {
                    ResolvedRepositorySourceV1_1::DeclaredWorkspace
                }
            },
        })
        .collect::<Vec<_>>();
    let consumer_relationships = graph
        .relationships
        .iter()
        .map(|relationship| ConsumerRelationshipV1_1 {
            consumer_id: relationship.consumer_id.clone(),
            consumer_kind: match relationship.consumer_kind {
                WorkspaceGraphConsumerKind::System => ConsumerKindV1_1::System,
                WorkspaceGraphConsumerKind::Surface => ConsumerKindV1_1::Surface,
            },
            system_id: relationship.system_id.clone(),
            version_requirement: relationship.version_requirement.clone(),
        })
        .collect::<Vec<_>>();
    let mut compatible_surface_versions = graph
        .relationships
        .iter()
        .filter(|relationship| relationship.consumer_kind == WorkspaceGraphConsumerKind::Surface)
        .map(|relationship| CompatibleSurfaceSystemVersion {
            surface_id: relationship.consumer_id.clone(),
            system_id: relationship.system_id.clone(),
            version_requirement: relationship.version_requirement.clone(),
            resolved_system_version: graph
                .systems
                .iter()
                .find(|system| system.id == relationship.system_id)
                .expect("valid graph relationships name a resolved system")
                .version
                .clone(),
        })
        .collect::<Vec<_>>();
    compatible_surface_versions.sort_by(|left, right| {
        (
            &left.surface_id,
            &left.system_id,
            &left.version_requirement,
            &left.resolved_system_version,
        )
            .cmp(&(
                &right.surface_id,
                &right.system_id,
                &right.version_requirement,
                &right.resolved_system_version,
            ))
    });

    JacquesLockfileV1_1 {
        schema_version: LockfileSchemaVersionV1_1::V1_1,
        kind: LOCKFILE_KIND.to_owned(),
        workspace: LockfileWorkspace {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            manifest_digest,
        },
        resolved_systems,
        resolved_repositories,
        package_versions: Vec::new(),
        contract_versions: ContractVersions {
            manifest: manifest.schema_version.clone(),
            presentation_registry: registry_contract,
        },
        adapter_versions: adapter_versions(manifest),
        brand_snapshot,
        presentation_registry,
        consumer_relationships,
        compatible_surface_versions,
        last_successful_synchronization: None,
    }
}

fn adapter_versions(manifest: &JacquesManifest) -> Vec<AdapterVersion> {
    let mut values = manifest
        .surfaces
        .iter()
        .map(|surface| AdapterVersion {
            surface_id: surface.id.clone(),
            adapter_id: surface.adapter.id.clone(),
            version_requirement: surface.adapter.version.clone(),
        })
        .collect::<Vec<_>>();
    values.sort_by(|left, right| {
        (
            &left.surface_id,
            &left.adapter_id,
            &left.version_requirement,
        )
            .cmp(&(
                &right.surface_id,
                &right.adapter_id,
                &right.version_requirement,
            ))
    });
    values
}

fn compatible_surface_versions(manifest: &JacquesManifest) -> Vec<CompatibleSurfaceVersion> {
    let mut values = manifest
        .surfaces
        .iter()
        .map(|surface| CompatibleSurfaceVersion {
            surface_id: surface.id.clone(),
            version_requirement: format!("={}", manifest.version),
        })
        .collect::<Vec<_>>();
    values.sort_by(|left, right| {
        (&left.surface_id, &left.version_requirement)
            .cmp(&(&right.surface_id, &right.version_requirement))
    });
    values
}

fn validate_lockfile_identity(
    supplied: &JacquesLockfile,
    expected: &JacquesLockfile,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if supplied.schema_version() != expected.schema_version() {
        diagnostics.push(diagnostic(
            if matches!(expected, JacquesLockfile::V1_1(_)) {
                "JACQUES-LOCK-009"
            } else {
                "JACQUES-LOCK-003"
            },
            format!(
                "Lockfile schemaVersion must be '{}', found '{}'.",
                expected.schema_version(),
                supplied.schema_version()
            ),
            "/schemaVersion",
            "A validator must know the exact generated lockfile contract selected by the manifest.",
            "Regenerate jacques.lock.json with this JACQUES version.",
        ));
    }
    let (kind, workspace) = match supplied {
        JacquesLockfile::V1_0(lockfile) => (&lockfile.kind, &lockfile.workspace),
        JacquesLockfile::V1_1(lockfile) => (&lockfile.kind, &lockfile.workspace),
    };
    if kind != LOCKFILE_KIND {
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-003",
            format!("Lockfile kind must be '{LOCKFILE_KIND}', found '{kind}'."),
            "/kind",
            "A lockfile must declare its canonical artifact kind.",
            "Regenerate jacques.lock.json with this JACQUES version.",
        ));
    }
    if !is_sha256_hex_digest(&workspace.manifest_digest) {
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-001",
            "Lockfile workspace.manifestDigest must be 64 lowercase SHA-256 hexadecimal characters.",
            "/workspace/manifestDigest",
            "The lockfile must bind to exact canonical input bytes.",
            "Regenerate the lockfile from the current manifest.",
        ));
    }
}

fn validate_exact_local_shape(
    supplied: &JacquesLockfile,
    expected: &JacquesLockfile,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match (supplied, expected) {
        (JacquesLockfile::V1_0(supplied), JacquesLockfile::V1_0(expected)) => {
            compare_v1_0_lockfile(supplied, expected, diagnostics);
        }
        (JacquesLockfile::V1_1(supplied), JacquesLockfile::V1_1(expected)) => {
            compare_v1_1_lockfile(supplied, expected, diagnostics);
        }
        _ => {}
    }
}

fn compare_v1_0_lockfile(
    supplied: &JacquesLockfileV1_0,
    expected: &JacquesLockfileV1_0,
    diagnostics: &mut Vec<Diagnostic>,
) {
    compare(
        "/workspace",
        &supplied.workspace,
        &expected.workspace,
        diagnostics,
    );
    compare(
        "/resolvedSystems",
        &supplied.resolved_systems,
        &expected.resolved_systems,
        diagnostics,
    );
    compare(
        "/resolvedRepositories",
        &supplied.resolved_repositories,
        &expected.resolved_repositories,
        diagnostics,
    );
    compare(
        "/packageVersions",
        &supplied.package_versions,
        &expected.package_versions,
        diagnostics,
    );
    compare(
        "/contractVersions",
        &supplied.contract_versions,
        &expected.contract_versions,
        diagnostics,
    );
    compare(
        "/adapterVersions",
        &supplied.adapter_versions,
        &expected.adapter_versions,
        diagnostics,
    );
    compare(
        "/brandSnapshot",
        &supplied.brand_snapshot,
        &expected.brand_snapshot,
        diagnostics,
    );
    compare(
        "/presentationRegistry",
        &supplied.presentation_registry,
        &expected.presentation_registry,
        diagnostics,
    );
    compare(
        "/consumerRelationships",
        &supplied.consumer_relationships,
        &expected.consumer_relationships,
        diagnostics,
    );
    compare(
        "/compatibleSurfaceVersions",
        &supplied.compatible_surface_versions,
        &expected.compatible_surface_versions,
        diagnostics,
    );
    compare(
        "/lastSuccessfulSynchronization",
        &supplied.last_successful_synchronization,
        &expected.last_successful_synchronization,
        diagnostics,
    );
}

fn compare_v1_1_lockfile(
    supplied: &JacquesLockfileV1_1,
    expected: &JacquesLockfileV1_1,
    diagnostics: &mut Vec<Diagnostic>,
) {
    compare(
        "/workspace",
        &supplied.workspace,
        &expected.workspace,
        diagnostics,
    );
    compare(
        "/resolvedSystems",
        &supplied.resolved_systems,
        &expected.resolved_systems,
        diagnostics,
    );
    compare(
        "/resolvedRepositories",
        &supplied.resolved_repositories,
        &expected.resolved_repositories,
        diagnostics,
    );
    compare(
        "/packageVersions",
        &supplied.package_versions,
        &expected.package_versions,
        diagnostics,
    );
    compare(
        "/contractVersions",
        &supplied.contract_versions,
        &expected.contract_versions,
        diagnostics,
    );
    compare(
        "/adapterVersions",
        &supplied.adapter_versions,
        &expected.adapter_versions,
        diagnostics,
    );
    compare(
        "/brandSnapshot",
        &supplied.brand_snapshot,
        &expected.brand_snapshot,
        diagnostics,
    );
    compare(
        "/presentationRegistry",
        &supplied.presentation_registry,
        &expected.presentation_registry,
        diagnostics,
    );
    compare(
        "/consumerRelationships",
        &supplied.consumer_relationships,
        &expected.consumer_relationships,
        diagnostics,
    );
    compare(
        "/compatibleSurfaceVersions",
        &supplied.compatible_surface_versions,
        &expected.compatible_surface_versions,
        diagnostics,
    );
    compare(
        "/lastSuccessfulSynchronization",
        &supplied.last_successful_synchronization,
        &expected.last_successful_synchronization,
        diagnostics,
    );
}

#[allow(clippy::too_many_lines)] // v1.0 and v1.1 lock dispatch deliberately share one closed gate.
fn resolve_registry_and_brand(
    manifest: &JacquesManifest,
    registry_snapshot: Option<&RegistrySnapshot>,
    brand_snapshot: Option<&BrandSnapshotSnapshot>,
) -> (
    Option<PresentationRegistryLock>,
    Option<String>,
    Option<BrandSnapshot>,
    Vec<Diagnostic>,
) {
    let enriched = match manifest.schema_version.as_str() {
        "1.0" => false,
        "1.1" => true,
        _ => {
            return (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "The manifest schemaVersion is unsupported for local lockfile resolution.",
                    "/schemaVersion",
                    "Lockfile generation must dispatch only explicitly supported manifest contracts.",
                    "Use schemaVersion 1.0 or 1.1 and validate the manifest before generating a lockfile.",
                )],
            );
        }
    };
    if !enriched && (manifest.design.brand_snapshot.is_some() || brand_snapshot.is_some()) {
        return (
            None,
            None,
            None,
            vec![diagnostic(
                "JACQUES-LOCK-004",
                "v1.0 manifests must not declare or supply a brand snapshot binding.",
                "/design/brandSnapshot",
                "Brand-bound semantic resolution is a v1.1 contract.",
                "Use schemaVersion 1.1 or remove the brand snapshot input.",
            )],
        );
    }
    let Some(declared_path) = manifest.design.registry.as_deref() else {
        return match registry_snapshot {
            Some(_) => (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "A registry snapshot was supplied but design.registry is not declared.",
                    "/design/registry",
                    "Local generation may bind only inputs authorized by the manifest.",
                    "Remove the registry input or declare its repository-relative path in jacques.yaml.",
                )],
            ),
            None if !enriched => (None, None, None, Vec::new()),
            None => (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "An enriched manifest requires design.registry.",
                    "/design/registry",
                    "Semantic resolution requires an explicit registry.",
                    "Declare the enriched presentation registry path.",
                )],
            ),
        };
    };
    let Some(snapshot) = registry_snapshot else {
        return (
            None,
            None,
            None,
            vec![diagnostic(
                "JACQUES-LOCK-004",
                "A declared design.registry requires its exact source snapshot.",
                "/design/registry",
                "The lockfile must bind a declared registry to its exact resolved source.",
                "Read the declared registry and generate a fresh lockfile.",
            )],
        );
    };
    if snapshot.path != declared_path {
        return (
            None,
            None,
            None,
            vec![diagnostic(
                "JACQUES-LOCK-004",
                format!(
                    "Registry snapshot path '{}' does not match declared design.registry '{declared_path}'.",
                    snapshot.path
                ),
                "/design/registry",
                "The lockfile must bind the precise registry path authorized by the manifest.",
                "Read the declared registry path and generate a fresh lockfile.",
            )],
        );
    }
    if enriched {
        let Some(declared_brand_path) = manifest.design.brand_snapshot.as_deref() else {
            return (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "An enriched manifest requires design.brandSnapshot.",
                    "/design/brandSnapshot",
                    "Semantic resolution must bind its brand input.",
                    "Declare the canonical brand snapshot path.",
                )],
            );
        };
        let Some(brand) = brand_snapshot else {
            return (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "An enriched manifest requires the exact declared brand snapshot.",
                    "/design/brandSnapshot",
                    "The lockfile must bind all semantic inputs.",
                    "Read the declared brand snapshot and generate again.",
                )],
            );
        };
        if brand.path != declared_brand_path {
            return (
                None,
                None,
                None,
                vec![diagnostic(
                    "JACQUES-LOCK-004",
                    "Brand snapshot path does not match design.brandSnapshot.",
                    "/design/brandSnapshot",
                    "The lockfile must bind the authorized path.",
                    "Read the declared brand snapshot path and generate again.",
                )],
            );
        }
        let registry_validation = validate_enriched_presentation_registry_yaml(&snapshot.contents);
        let brand_validation = validate_brand_snapshot_yaml(&brand.contents);
        if !registry_validation.is_valid() || !brand_validation.is_valid() {
            let mut diagnostics = registry_validation.report.diagnostics().to_vec();
            diagnostics.extend(brand_validation.report.diagnostics().iter().cloned());
            diagnostics.push(diagnostic(
                "JACQUES-LOCK-004",
                "The enriched registry or brand snapshot is invalid for lockfile resolution.",
                "/design",
                "A lockfile cannot pin invalid semantic inputs.",
                "Resolve validation diagnostics and generate again.",
            ));
            return (None, None, None, diagnostics);
        }
        let schema_version = registry_validation
            .registry
            .expect("valid registry")
            .schema_version;
        return (
            Some(PresentationRegistryLock {
                path: snapshot.path.clone(),
                schema_version: schema_version.clone(),
                digest: sha256_hex(snapshot.contents.as_bytes()),
            }),
            Some(schema_version),
            Some(BrandSnapshot {
                path: brand.path.clone(),
                hash: sha256_hex(brand.contents.as_bytes()),
            }),
            Vec::new(),
        );
    }
    let validation = validate_presentation_registry_yaml(&snapshot.contents);
    if !validation.is_valid() {
        let mut diagnostics = validation.report.diagnostics().to_vec();
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-004",
            "The declared presentation registry is not valid for lockfile resolution.",
            "/design/registry",
            "A lockfile cannot pin an invalid canonical registry.",
            "Resolve the presentation registry validation diagnostics and generate again.",
        ));
        return (None, None, None, diagnostics);
    }
    let schema_version = validation.registry.expect("valid registry").schema_version;
    (
        Some(PresentationRegistryLock {
            path: snapshot.path.clone(),
            schema_version: schema_version.clone(),
            digest: sha256_hex(snapshot.contents.as_bytes()),
        }),
        Some(schema_version),
        None,
        Vec::new(),
    )
}

fn compare<T: Eq>(pointer: &str, supplied: &T, expected: &T, diagnostics: &mut Vec<Diagnostic>) {
    if supplied != expected {
        diagnostics.push(diagnostic(
            "JACQUES-LOCK-005",
            "Lockfile value does not match the deterministic local-only resolution.",
            pointer,
            "A generated lockfile must reflect exactly the canonical manifest and declared registry inputs.",
            "Regenerate jacques.lock.json; remote, package, brand, consumer, and synchronization state are not supported by this slice.",
        ));
    }
}

fn sha256_hex(contents: &[u8]) -> String {
    content_digest(contents)
        .strip_prefix("sha256:")
        .expect("content_digest always returns a sha256-prefixed digest")
        .to_owned()
}

fn normalize_sha256_digest(value: &str) -> Option<String> {
    let value = value.strip_prefix("sha256:").unwrap_or(value);
    is_sha256_hex_digest(value).then(|| value.to_owned())
}

fn is_sha256_hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .as_bytes()
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

fn diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    pointer: impl Into<String>,
    explanation: impl Into<String>,
    remediation: impl Into<String>,
) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        explanation,
        remediation,
    )
}
