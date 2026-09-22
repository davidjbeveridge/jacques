//! Pure, dry-run-only migration assessment for versioned JACQUES documents.
//!
//! This module deliberately does not write files.  A structurally different
//! document version is refused until all of the canonical inputs needed to
//! produce that version are part of the migration request.

use jacques_types::{
    Diagnostic, JacquesLockfile, JacquesLockfileV1_0, JacquesLockfileV1_1, JacquesManifest,
    LOCKFILE_KIND, Severity, ValidationReport,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yaml_serde::Value as YamlValue;

use crate::{
    BrandSnapshotSnapshot, RegistrySnapshot, content_digest, generate_local_lockfile_with_brand,
    has_workspace_graph_declarations, validate_manifest_yaml,
};

/// The only accepted explicit structural-input contract for a v1.0 to v1.1 plan.
pub const STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION: &str =
    "jacques-structural-migration-input/v1.1";

/// The canonical, reviewable plan contract for the initial structural migration.
pub const MIGRATION_PLAN_V1_0_TO_V1_1_SCHEMA_VERSION: &str = "jacques-migration-plan/v1.1";

const LOCKFILE_PATH: &str = "jacques.lock.json";
const MANIFEST_PATH: &str = "jacques.yaml";

/// The closed set of documents supported by the initial migration foundation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationDocumentKind {
    /// The authored `jacques.yaml` manifest.
    Manifest,
    /// The generated `jacques.lock.json` lockfile.
    Lockfile,
}

/// An exact, digest-bound request to assess one document migration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationRequest {
    /// The input document kind, selected by the caller rather than inferred from a path.
    pub document_kind: MigrationDocumentKind,
    /// Exact UTF-8 source to validate and assess.
    pub source: String,
    /// SHA-256 digest of `source`, including its exact whitespace and comments.
    pub expected_input_digest: String,
    /// Requested destination schema version.
    pub target_schema_version: String,
    /// Complete, caller-authored inputs for a v1.0 to v1.1 structural plan.
    ///
    /// No source, path, graph, ownership, registry, or brand state is inferred
    /// from the workspace. This is ignored for byte-preserving identity plans.
    pub structural_v1_1: Option<StructuralMigrationInputV1_1>,
}

/// One exact, digest-bound canonical document supplied to a structural plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationInputDocument {
    /// Repository-relative path declared by the target manifest when applicable.
    pub path: String,
    /// Exact UTF-8 source, including authored comments and whitespace.
    pub contents: String,
    /// SHA-256 digest of `contents`.
    pub expected_digest: String,
}

/// Complete explicit data needed to plan one v1.0 to v1.1 upgrade.
///
/// `source_manifest` binds a legacy lockfile to the exact manifest from which
/// it was generated. `target_manifest` is authored by the caller rather than
/// inferred. Registry and brand snapshots are required exactly when the target
/// manifest declares them, and their paths must match those declarations.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructuralMigrationInputV1_1 {
    /// Versioned contract identifier.
    pub schema_version: String,
    /// Exact valid v1.0 manifest before the migration.
    pub source_manifest: MigrationInputDocument,
    /// Exact valid v1.1 manifest after the migration.
    pub target_manifest: MigrationInputDocument,
    /// Exact source registry, when the v1.0 manifest declares one.
    pub source_registry: Option<MigrationInputDocument>,
    /// Exact target registry source, when `design.registry` is declared.
    pub registry: Option<MigrationInputDocument>,
    /// Exact target brand snapshot, when `design.brandSnapshot` is declared.
    pub brand_snapshot: Option<MigrationInputDocument>,
}

/// A digest binding for one target-declared generated-document dependency.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationPlanAuxiliaryBinding {
    /// Canonical repository-relative target path.
    pub path: String,
    /// Exact target-declared source, retained so independent validation can regenerate the lockfile.
    pub contents: String,
    /// SHA-256 digest of the exact target source.
    pub digest: String,
}

/// One exact replacement in a canonical migration plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationPlanOperation {
    /// The only supported canonical document paths are lockfile then manifest.
    pub path: String,
    /// Exact source contents before replacement.
    pub before_contents: String,
    /// SHA-256 digest of `before_contents`.
    pub before_digest: String,
    /// Exact planned contents after replacement.
    pub after_contents: String,
    /// SHA-256 digest of `after_contents`.
    pub after_digest: String,
    /// Deterministic, tool-free review text for this exact replacement.
    pub diff: String,
}

/// A complete pure migration plan for the fixed v1.0 to v1.1 document pair.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationPlanV1_0ToV1_1 {
    /// Versioned plan wire contract.
    pub schema_version: String,
    /// Content-addressed identifier for every reviewable field in this plan.
    pub id: String,
    /// Always `1.0` for this fixed migration.
    pub source_schema_version: String,
    /// Always `1.1` for this fixed migration.
    pub target_schema_version: String,
    /// Fixed-order replacements: lockfile first, manifest second.
    pub operations: Vec<MigrationPlanOperation>,
    /// Source-declared registry binding retained for source lockfile regeneration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_registry: Option<MigrationPlanAuxiliaryBinding>,
    /// Target-declared presentation registry digest binding, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry: Option<MigrationPlanAuxiliaryBinding>,
    /// Target-declared brand snapshot digest binding, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_snapshot: Option<MigrationPlanAuxiliaryBinding>,
}

/// The result of constructing a complete fixed-document migration plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationPlanValidation {
    /// The plan when every source, target, and binding is valid.
    pub plan: Option<MigrationPlanV1_0ToV1_1>,
    /// Deterministically ordered construction diagnostics.
    pub report: ValidationReport,
}

impl MigrationPlanValidation {
    /// Returns true only when a complete valid plan was constructed.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.plan.is_some() && self.report.is_valid()
    }
}

/// The deterministic result of a migration assessment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationResult {
    /// The selected input document kind.
    pub document_kind: MigrationDocumentKind,
    /// The source version when a typed document was successfully decoded.
    pub source_schema_version: Option<String>,
    /// The requested destination schema version.
    pub target_schema_version: String,
    /// Digest of the exact supplied source.
    pub input_digest: String,
    /// The planned output source. It is present only for a validated identity migration.
    pub planned_contents: Option<String>,
    /// Digest of `planned_contents`, when one is available.
    pub planned_output_digest: Option<String>,
    /// Always true: this pure core operation never mutates workspace state.
    pub dry_run: bool,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl MigrationResult {
    /// Returns true only for a fully validated migration assessment.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.planned_contents.is_some() && self.report.is_valid()
    }
}

/// Assesses a digest-bound document migration without mutating any state.
///
/// Same-version migrations are byte-preserving identity plans, but only after
/// the document has passed typed validation. Structural `1.0` to `1.1` plans
/// require the complete versioned input contract and never inspect a workspace.
#[must_use]
pub fn plan_document_migration(request: &MigrationRequest) -> MigrationResult {
    let input_digest = content_digest(request.source.as_bytes());
    let mut result = MigrationResult {
        document_kind: request.document_kind,
        source_schema_version: None,
        target_schema_version: request.target_schema_version.clone(),
        input_digest: input_digest.clone(),
        planned_contents: None,
        planned_output_digest: None,
        dry_run: true,
        report: ValidationReport::default(),
    };

    if request.expected_input_digest != input_digest {
        result.report = ValidationReport::new(vec![diagnostic(
            "JACQUES-MIGRATION-001",
            "Migration input digest does not match the exact supplied source.",
            "/",
            "A migration plan must bind to one exact document before it can be reviewed or applied.",
            "Reload the document and provide content_digest(source) as expected_input_digest.",
        )]);
        return result;
    }

    let source_schema_version = match request.document_kind {
        MigrationDocumentKind::Manifest => {
            validate_manifest(&request.source).map(|manifest| manifest.schema_version)
        }
        MigrationDocumentKind::Lockfile => {
            validate_lockfile(&request.source).map(|lockfile| lockfile.schema_version().to_owned())
        }
    };
    let source_schema_version = match source_schema_version {
        Ok(version) => version,
        Err(diagnostic) => {
            result.report = ValidationReport::new(vec![diagnostic]);
            return result;
        }
    };
    result.source_schema_version = Some(source_schema_version.clone());

    if source_schema_version == request.target_schema_version {
        result.planned_contents = Some(request.source.clone());
        result.planned_output_digest = Some(input_digest);
        return result;
    }

    if source_schema_version == "1.0" && request.target_schema_version == "1.1" {
        match plan_v1_0_to_v1_1(request) {
            Ok(contents) => {
                result.planned_output_digest = Some(content_digest(contents.as_bytes()));
                result.planned_contents = Some(contents);
            }
            Err(diagnostic) => result.report = ValidationReport::new(vec![diagnostic]),
        }
        return result;
    }

    result.report = ValidationReport::new(vec![diagnostic(
        "JACQUES-MIGRATION-004",
        format!(
            "Unsupported migration target '{}' for {} schema version '{}'.",
            request.target_schema_version,
            document_name(request.document_kind),
            source_schema_version
        ),
        "/schemaVersion",
        "The initial migration foundation supports validated identity plans and explicitly scoped future upgrades only.",
        "Use the current schema version for a byte-preserving identity plan.",
    )]);
    result
}

/// Constructs the complete fixed-order v1.0 to v1.1 plan without reading or writing a workspace.
///
/// The request must select the canonical v1.0 lockfile as its source and
/// include the existing explicit structural input contract. The companion
/// manifest is supplied by that contract; no path is discovered implicitly.
#[must_use]
pub fn build_v1_0_to_v1_1_migration_plan(request: &MigrationRequest) -> MigrationPlanValidation {
    let plan = build_v1_0_to_v1_1_migration_plan_inner(request);
    match plan {
        Ok(plan) => MigrationPlanValidation {
            plan: Some(plan),
            report: ValidationReport::default(),
        },
        Err(diagnostic) => MigrationPlanValidation {
            plan: None,
            report: ValidationReport::new(vec![diagnostic]),
        },
    }
}

/// Validates a previously serialized fixed v1.0 to v1.1 migration plan.
///
/// Validation is entirely content-addressed: it checks the fixed document
/// order, exact digests, deterministic diffs, canonical paths, and plan ID.
#[must_use]
#[allow(clippy::too_many_lines)] // Keeps the complete fixed-plan invariant auditable in one public boundary.
pub fn validate_v1_0_to_v1_1_migration_plan(plan: &MigrationPlanV1_0ToV1_1) -> ValidationReport {
    #[allow(clippy::result_large_err)] // Converted immediately into the public report.
    let result = (|| {
        if plan.schema_version != MIGRATION_PLAN_V1_0_TO_V1_1_SCHEMA_VERSION
            || plan.source_schema_version != "1.0"
            || plan.target_schema_version != "1.1"
        {
            return Err(diagnostic(
                "JACQUES-MIGRATION-014",
                "Migration plan has an unsupported schema or migration direction.",
                "/",
                "A reviewed plan must describe exactly the supported v1.0 to v1.1 transition.",
                "Rebuild the plan with build_v1_0_to_v1_1_migration_plan.",
            ));
        }
        if plan.operations.len() != 2
            || plan.operations[0].path != LOCKFILE_PATH
            || plan.operations[1].path != MANIFEST_PATH
        {
            return Err(diagnostic(
                "JACQUES-MIGRATION-015",
                "Migration plan operations must be exactly jacques.lock.json followed by jacques.yaml.",
                "/operations",
                "The initial protocol has a closed, reviewable document set and apply order.",
                "Rebuild the plan; do not add, remove, reorder, or retarget operations.",
            ));
        }
        for (index, operation) in plan.operations.iter().enumerate() {
            if !is_canonical_relative_path(&operation.path)
                || operation.before_digest != content_digest(operation.before_contents.as_bytes())
                || operation.after_digest != content_digest(operation.after_contents.as_bytes())
                || operation.diff
                    != deterministic_diff(
                        &operation.path,
                        &operation.before_contents,
                        &operation.after_contents,
                    )
            {
                return Err(diagnostic(
                    "JACQUES-MIGRATION-016",
                    "Migration plan operation contents, digests, path, or review diff are invalid.",
                    &format!("/operations/{index}"),
                    "Review output must bind exactly to the bytes that an eventual applier would inspect.",
                    "Rebuild the migration plan from exact canonical inputs.",
                ));
            }
        }
        validate_auxiliary_binding(plan.source_registry.as_ref(), "/sourceRegistry")?;
        validate_auxiliary_binding(plan.registry.as_ref(), "/registry")?;
        validate_auxiliary_binding(plan.brand_snapshot.as_ref(), "/brandSnapshot")?;
        let source_manifest = validate_manifest(&plan.operations[1].before_contents)?;
        let target_manifest = validate_manifest(&plan.operations[1].after_contents)?;
        if source_manifest.schema_version != "1.0" || target_manifest.schema_version != "1.1" {
            return Err(diagnostic(
                "JACQUES-MIGRATION-014",
                "Migration plan manifest operations do not describe the supported v1.0 to v1.1 transition.",
                "/operations/1",
                "The fixed plan must retain typed source and target manifests for its declared direction.",
                "Rebuild the migration plan from valid v1.0 and v1.1 manifests.",
            ));
        }
        if ensure_v1_1_is_additive(&source_manifest, &target_manifest).is_err() {
            return Err(diagnostic(
                "JACQUES-MIGRATION-021",
                "Migration plan target manifest changes v1.0-owned semantics.",
                "/operations/1/afterContents",
                "A v1.1 plan may add graph and brand declarations but cannot rewrite v1.0-owned manifest state.",
                "Rebuild the plan with an additive v1.1 target manifest.",
            ));
        }
        if !binding_matches_declaration(
            plan.source_registry.as_ref(),
            source_manifest.design.registry.as_deref(),
        ) || !binding_matches_declaration(
            plan.registry.as_ref(),
            target_manifest.design.registry.as_deref(),
        ) || !binding_matches_declaration(
            plan.brand_snapshot.as_ref(),
            target_manifest.design.brand_snapshot.as_deref(),
        ) {
            return Err(diagnostic(
                "JACQUES-MIGRATION-020",
                "Migration plan auxiliary bindings do not exactly match target manifest declarations.",
                "/operations/1/afterContents",
                "Registry and brand bindings must be neither inferred nor independently retargeted.",
                "Rebuild the plan from the target manifest and its exact declared auxiliary inputs.",
            ));
        }
        if !lockfile_operations_match_plan(plan, &source_manifest, &target_manifest)? {
            return Err(diagnostic(
                "JACQUES-MIGRATION-020",
                "Migration plan lockfile is not bound to its manifest and auxiliary bindings.",
                "/operations/0",
                "Both generated lockfile states must bind to the exact paired manifest and target auxiliary digests.",
                "Rebuild the plan from exact canonical lockfile, manifest, registry, and brand inputs.",
            ));
        }
        if plan.id != migration_plan_id(plan) {
            return Err(diagnostic(
                "JACQUES-MIGRATION-017",
                "Migration plan ID does not match its exact reviewable contents.",
                "/id",
                "The ID is a content address, not a caller-selected label.",
                "Rebuild the migration plan from exact inputs.",
            ));
        }
        Ok(())
    })();
    match result {
        Ok(()) => ValidationReport::default(),
        Err(diagnostic) => ValidationReport::new(vec![diagnostic]),
    }
}

/// Computes the stable content-addressed ID for a migration plan.
///
/// # Panics
///
/// Panics only if serializing a plan made exclusively of strings and vectors
/// unexpectedly fails.
#[must_use]
pub fn migration_plan_id(plan: &MigrationPlanV1_0ToV1_1) -> String {
    let mut identity = plan.clone();
    identity.id.clear();
    let bytes = serde_json::to_vec(&identity)
        .expect("MigrationPlanV1_0ToV1_1 serialization cannot fail for serializable fields");
    content_digest(&bytes)
}

#[allow(clippy::result_large_err)] // The public boundary returns a ValidationReport.
fn build_v1_0_to_v1_1_migration_plan_inner(
    request: &MigrationRequest,
) -> Result<MigrationPlanV1_0ToV1_1, Diagnostic> {
    if request.document_kind != MigrationDocumentKind::Lockfile
        || request.target_schema_version != "1.1"
        || request.expected_input_digest != content_digest(request.source.as_bytes())
    {
        return Err(diagnostic(
            "JACQUES-MIGRATION-018",
            "A complete migration plan requires an exact v1.0 lockfile request targeting 1.1.",
            "/",
            "The fixed protocol starts from one exact generated v1.0 lockfile and never infers its source.",
            "Use MigrationDocumentKind::Lockfile, targetSchemaVersion 1.1, and content_digest(source).",
        ));
    }
    let Some(inputs) = &request.structural_v1_1 else {
        return Err(missing_structural_inputs());
    };
    ensure_structural_input_paths(inputs)?;
    let target_manifest = validate_structural_inputs(inputs)?;
    let after_lockfile = plan_v1_0_lockfile_to_v1_1(request, inputs, &target_manifest)?;
    let source_registry = binding_for_input(inputs.source_registry.as_ref());
    let registry = binding_for_input(inputs.registry.as_ref());
    let brand_snapshot = binding_for_input(inputs.brand_snapshot.as_ref());
    let mut plan = MigrationPlanV1_0ToV1_1 {
        schema_version: MIGRATION_PLAN_V1_0_TO_V1_1_SCHEMA_VERSION.to_owned(),
        id: String::new(),
        source_schema_version: "1.0".to_owned(),
        target_schema_version: "1.1".to_owned(),
        operations: vec![
            operation(LOCKFILE_PATH, &request.source, &after_lockfile),
            operation(
                MANIFEST_PATH,
                &inputs.source_manifest.contents,
                &inputs.target_manifest.contents,
            ),
        ],
        source_registry,
        registry,
        brand_snapshot,
    };
    plan.id = migration_plan_id(&plan);
    let report = validate_v1_0_to_v1_1_migration_plan(&plan);
    if report.is_valid() {
        Ok(plan)
    } else {
        Err(report.diagnostics()[0].clone())
    }
}

#[allow(clippy::result_large_err)] // The caller reports a deterministic diagnostic.
fn validate_structural_inputs(
    inputs: &StructuralMigrationInputV1_1,
) -> Result<JacquesManifest, Diagnostic> {
    if inputs.schema_version != STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION {
        return Err(diagnostic(
            "JACQUES-MIGRATION-006",
            format!(
                "Unsupported structural migration input schemaVersion '{}'.",
                inputs.schema_version
            ),
            "/structuralV1_1/schemaVersion",
            "Structural migration inputs are a versioned public contract.",
            "Use the exact supported structural migration input schemaVersion.",
        ));
    }
    ensure_input_digest(&inputs.source_manifest, "/structuralV1_1/sourceManifest")?;
    ensure_input_digest(&inputs.target_manifest, "/structuralV1_1/targetManifest")?;
    let source_manifest = validate_manifest(&inputs.source_manifest.contents)?;
    let target_manifest = validate_manifest(&inputs.target_manifest.contents)?;
    if source_manifest.schema_version != "1.0" || target_manifest.schema_version != "1.1" {
        return Err(diagnostic(
            "JACQUES-MIGRATION-007",
            "Structural migration inputs must contain a validated v1.0 source manifest and a validated v1.1 target manifest.",
            "/structuralV1_1",
            "The migration direction must be explicit before a generated document can be reviewed.",
            "Supply exact manifests with schemaVersion '1.0' and '1.1' respectively.",
        ));
    }
    snapshot_for_declared_path(
        inputs.source_registry.as_ref(),
        source_manifest.design.registry.as_deref(),
        "/structuralV1_1/sourceRegistry",
        "source presentation registry",
    )?;
    ensure_v1_1_is_additive(&source_manifest, &target_manifest)?;
    Ok(target_manifest)
}

#[allow(clippy::result_large_err)] // The caller reports a deterministic diagnostic.
fn ensure_structural_input_paths(inputs: &StructuralMigrationInputV1_1) -> Result<(), Diagnostic> {
    if inputs.source_manifest.path != MANIFEST_PATH || inputs.target_manifest.path != MANIFEST_PATH
    {
        return Err(diagnostic(
            "JACQUES-MIGRATION-019",
            "Structural sourceManifest and targetManifest must both use the canonical jacques.yaml path.",
            "/structuralV1_1",
            "The fixed migration protocol does not permit alternate or inferred manifest targets.",
            "Use jacques.yaml for both manifest input paths.",
        ));
    }
    for (input, pointer) in [
        (
            inputs.source_registry.as_ref(),
            "/structuralV1_1/sourceRegistry",
        ),
        (inputs.registry.as_ref(), "/structuralV1_1/registry"),
        (
            inputs.brand_snapshot.as_ref(),
            "/structuralV1_1/brandSnapshot",
        ),
    ] {
        if let Some(input) = input {
            if !is_canonical_relative_path(&input.path) {
                return Err(diagnostic(
                    "JACQUES-MIGRATION-019",
                    "Structural auxiliary input path is not a canonical repository-relative path.",
                    pointer,
                    "Target dependencies must be explicit, portable, and cannot escape the repository.",
                    "Use a nonempty slash-separated relative path with no . or .. segments.",
                ));
            }
        }
    }
    Ok(())
}

fn operation(path: &str, before_contents: &str, after_contents: &str) -> MigrationPlanOperation {
    MigrationPlanOperation {
        path: path.to_owned(),
        before_contents: before_contents.to_owned(),
        before_digest: content_digest(before_contents.as_bytes()),
        after_contents: after_contents.to_owned(),
        after_digest: content_digest(after_contents.as_bytes()),
        diff: deterministic_diff(path, before_contents, after_contents),
    }
}

fn binding_for_input(
    input: Option<&MigrationInputDocument>,
) -> Option<MigrationPlanAuxiliaryBinding> {
    input.map(|input| MigrationPlanAuxiliaryBinding {
        path: input.path.clone(),
        contents: input.contents.clone(),
        digest: content_digest(input.contents.as_bytes()),
    })
}

#[allow(clippy::result_large_err)] // The public validation boundary converts this to a report.
fn validate_auxiliary_binding(
    binding: Option<&MigrationPlanAuxiliaryBinding>,
    pointer: &str,
) -> Result<(), Diagnostic> {
    if binding.is_none_or(|binding| {
        is_canonical_relative_path(&binding.path)
            && is_sha256_digest(&binding.digest)
            && binding.digest == content_digest(binding.contents.as_bytes())
    }) {
        return Ok(());
    }
    Err(diagnostic(
        "JACQUES-MIGRATION-016",
        "Migration plan auxiliary binding has an invalid path or digest.",
        pointer,
        "Auxiliary bindings must be canonical and content-addressed.",
        "Rebuild the migration plan from exact target-declared inputs.",
    ))
}

fn binding_matches_declaration(
    binding: Option<&MigrationPlanAuxiliaryBinding>,
    declared_path: Option<&str>,
) -> bool {
    match (binding, declared_path) {
        (None, None) => true,
        (Some(binding), Some(path)) => binding.path == path,
        _ => false,
    }
}

#[allow(clippy::result_large_err)] // The public validation boundary converts this to a report.
fn lockfile_operations_match_plan(
    plan: &MigrationPlanV1_0ToV1_1,
    source_manifest: &JacquesManifest,
    target_manifest: &JacquesManifest,
) -> Result<bool, Diagnostic> {
    let source_registry = registry_snapshot_from_binding(plan.source_registry.as_ref());
    let target_registry = registry_snapshot_from_binding(plan.registry.as_ref());
    let target_brand = brand_snapshot_from_binding(plan.brand_snapshot.as_ref());
    let expected_before = generate_canonical_lockfile(
        source_manifest,
        &plan.operations[1].before_contents,
        source_registry.as_ref(),
        None,
    )?;
    let expected_after = generate_canonical_lockfile(
        target_manifest,
        &plan.operations[1].after_contents,
        target_registry.as_ref(),
        target_brand.as_ref(),
    )?;
    Ok(plan.operations[0].before_contents == expected_before
        && plan.operations[0].after_contents == expected_after)
}

fn registry_snapshot_from_binding(
    binding: Option<&MigrationPlanAuxiliaryBinding>,
) -> Option<RegistrySnapshot> {
    binding.map(|binding| RegistrySnapshot {
        path: binding.path.clone(),
        contents: binding.contents.clone(),
    })
}

fn brand_snapshot_from_binding(
    binding: Option<&MigrationPlanAuxiliaryBinding>,
) -> Option<BrandSnapshotSnapshot> {
    binding.map(|binding| BrandSnapshotSnapshot {
        path: binding.path.clone(),
        contents: binding.contents.clone(),
    })
}

#[allow(clippy::result_large_err)] // The public validation boundary converts this to a report.
fn generate_canonical_lockfile(
    manifest: &JacquesManifest,
    manifest_contents: &str,
    registry: Option<&RegistrySnapshot>,
    brand: Option<&BrandSnapshotSnapshot>,
) -> Result<String, Diagnostic> {
    let generated = generate_local_lockfile_with_brand(
        manifest,
        &content_digest(manifest_contents.as_bytes()),
        registry,
        brand,
    );
    if !generated.is_valid() {
        return Err(diagnostic(
            "JACQUES-MIGRATION-011",
            "Migration plan inputs cannot regenerate a valid canonical lockfile.",
            "/operations/0",
            "A serialized plan remains independently reviewable only when both lockfile states regenerate exactly.",
            "Rebuild the plan from exact valid manifest and auxiliary contents.",
        ));
    }
    generated.canonical_json.ok_or_else(|| {
        diagnostic(
            "JACQUES-MIGRATION-011",
            "Migration plan inputs did not regenerate canonical lockfile contents.",
            "/operations/0",
            "A serialized plan must retain one canonical generated representation.",
            "Rebuild the plan from exact inputs.",
        )
    })
}

fn is_canonical_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value.as_bytes()[7..].iter().all(u8::is_ascii_hexdigit)
        && value.as_bytes()[7..]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

fn deterministic_diff(path: &str, before: &str, after: &str) -> String {
    let before_lines = before.lines().collect::<Vec<_>>();
    let after_lines = after.lines().collect::<Vec<_>>();
    let mut diff = format!("--- a/{path}\n+++ b/{path}\n");
    diff.push_str("@@ -1,");
    diff.push_str(&before_lines.len().to_string());
    diff.push_str(" +1,");
    diff.push_str(&after_lines.len().to_string());
    diff.push_str(" @@\n");
    for line in before_lines {
        diff.push('-');
        diff.push_str(line);
        diff.push('\n');
    }
    for line in after_lines {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    if before.ends_with('\n') != after.ends_with('\n') {
        diff.push_str("\\ No newline at end of file\n");
    }
    diff
}

#[allow(clippy::result_large_err)] // The diagnostic is immediately collected into one ValidationReport.
fn validate_manifest(source: &str) -> Result<JacquesManifest, Diagnostic> {
    let yaml = yaml_serde::from_str::<YamlValue>(source).map_err(|_| {
        diagnostic(
            "JACQUES-MIGRATION-002",
            "Manifest source could not be parsed and typed-validated for migration.",
            "/",
            "Identity migration is safe only after the authored manifest satisfies its typed contract.",
            "Correct the manifest validation diagnostics before requesting migration.",
        )
    })?;
    let raw = serde_json::to_value(yaml).map_err(|_| {
            diagnostic(
                "JACQUES-MIGRATION-002",
                "Manifest source could not be parsed and typed-validated for migration.",
                "/",
                "Identity migration is safe only after the authored manifest satisfies its typed contract.",
                "Correct the manifest validation diagnostics before requesting migration.",
            )
        })?;
    let schema_version = raw
        .as_object()
        .and_then(|object| object.get("schemaVersion"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            diagnostic(
                "JACQUES-MIGRATION-002",
                "Manifest schemaVersion is missing or is not a string.",
                "/schemaVersion",
                "Migration dispatch requires an explicit, typed source schema version.",
                "Correct the manifest validation diagnostics before requesting migration.",
            )
        })?;
    if schema_version != "1.0" && schema_version != "1.1" {
        return Err(diagnostic(
            "JACQUES-MIGRATION-003",
            format!("Unsupported manifest schemaVersion '{schema_version}'."),
            "/schemaVersion",
            "Migration dispatch supports only declared JACQUES schema versions.",
            "Use a supported manifest schema version before requesting migration.",
        ));
    }
    let validation = validate_manifest_yaml(source);
    let Some(manifest) = validation.manifest else {
        return Err(diagnostic(
            "JACQUES-MIGRATION-002",
            "Manifest source could not be parsed and typed-validated for migration.",
            "/",
            "Identity migration is safe only after the authored manifest satisfies its typed contract.",
            "Correct the manifest validation diagnostics before requesting migration.",
        ));
    };
    if !validation.report.is_valid() {
        return Err(diagnostic(
            "JACQUES-MIGRATION-002",
            "Manifest source failed typed validation for migration.",
            "/",
            "Identity migration is safe only after the authored manifest satisfies its typed contract.",
            "Correct the manifest validation diagnostics before requesting migration.",
        ));
    }
    Ok(manifest)
}

#[allow(clippy::result_large_err)] // The diagnostic is immediately collected into one ValidationReport.
fn validate_lockfile(source: &str) -> Result<JacquesLockfile, Diagnostic> {
    let value = serde_json::from_str::<Value>(source).map_err(|_| {
        diagnostic(
            "JACQUES-MIGRATION-002",
            "Lockfile source could not be parsed and typed-validated for migration.",
            "/",
            "Identity migration is safe only after the generated lockfile satisfies its typed contract.",
            "Regenerate a valid lockfile before requesting migration.",
        )
    })?;
    let schema_version = value
        .as_object()
        .and_then(|object| object.get("schemaVersion"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            diagnostic(
                "JACQUES-MIGRATION-002",
                "Lockfile schemaVersion is missing or is not a string.",
                "/schemaVersion",
                "Migration dispatch requires an explicit, typed source schema version.",
                "Regenerate a valid lockfile before requesting migration.",
            )
        })?;
    match schema_version {
        "1.0" => {
            let lockfile = serde_json::from_value::<JacquesLockfileV1_0>(value).map_err(|_| {
                diagnostic(
                    "JACQUES-MIGRATION-002",
                    "Lockfile source could not be typed-validated for migration.",
                    "/",
                    "Identity migration is safe only after the generated lockfile satisfies its typed contract.",
                    "Regenerate a valid lockfile before requesting migration.",
                )
            })?;
            if lockfile.kind != LOCKFILE_KIND {
                return Err(diagnostic(
                    "JACQUES-MIGRATION-002",
                    "Lockfile kind is not the canonical JACQUES lockfile kind.",
                    "/kind",
                    "Migration must not accept a differently typed JSON document as a JACQUES lockfile.",
                    "Regenerate a valid JACQUES lockfile before requesting migration.",
                ));
            }
            ensure_canonical_lockfile(
                source,
                crate::serialize_lockfile_json(&JacquesLockfile::V1_0(lockfile.clone())),
            )?;
            Ok(JacquesLockfile::V1_0(lockfile))
        }
        "1.1" => {
            let lockfile = serde_json::from_value::<JacquesLockfileV1_1>(value).map_err(|_| {
                diagnostic(
                    "JACQUES-MIGRATION-002",
                    "Lockfile source could not be typed-validated for migration.",
                    "/",
                    "Identity migration is safe only after the generated lockfile satisfies its typed contract.",
                    "Regenerate a valid lockfile before requesting migration.",
                )
            })?;
            if lockfile.kind != LOCKFILE_KIND {
                return Err(diagnostic(
                    "JACQUES-MIGRATION-002",
                    "Lockfile kind is not the canonical JACQUES lockfile kind.",
                    "/kind",
                    "Migration must not accept a differently typed JSON document as a JACQUES lockfile.",
                    "Regenerate a valid JACQUES lockfile before requesting migration.",
                ));
            }
            ensure_canonical_lockfile(
                source,
                crate::serialize_lockfile_json(&JacquesLockfile::V1_1(lockfile.clone())),
            )?;
            Ok(JacquesLockfile::V1_1(lockfile))
        }
        _ => Err(diagnostic(
            "JACQUES-MIGRATION-003",
            format!("Unsupported lockfile schemaVersion '{schema_version}'."),
            "/schemaVersion",
            "Migration dispatch supports only declared JACQUES schema versions.",
            "Use a supported lockfile schema version before requesting migration.",
        )),
    }
}

#[allow(clippy::result_large_err)] // The diagnostic is immediately collected into one ValidationReport.
fn ensure_canonical_lockfile(
    source: &str,
    canonical: Result<String, serde_json::Error>,
) -> Result<(), Diagnostic> {
    let canonical = canonical.map_err(|_| {
        diagnostic(
            "JACQUES-MIGRATION-002",
            "Lockfile source could not be serialized for canonical migration validation.",
            "/",
            "Identity migration is safe only when the generated lockfile has one stable representation.",
            "Regenerate a valid lockfile before requesting migration.",
        )
    })?;
    if source != canonical {
        return Err(diagnostic(
            "JACQUES-MIGRATION-002",
            "Lockfile source is not in its canonical generated representation.",
            "/",
            "Identity migration must not normalize or conceal a manually edited generated lockfile.",
            "Regenerate a valid lockfile before requesting migration.",
        ));
    }
    Ok(())
}

#[allow(clippy::result_large_err)] // The caller collects one migration diagnostic into the report.
fn plan_v1_0_to_v1_1(request: &MigrationRequest) -> Result<String, Diagnostic> {
    let Some(inputs) = &request.structural_v1_1 else {
        return Err(missing_structural_inputs());
    };
    ensure_structural_input_paths(inputs)?;
    let target_manifest = validate_structural_inputs(inputs)?;
    if request.document_kind == MigrationDocumentKind::Manifest
        && inputs.source_manifest.contents != request.source
    {
        return Err(diagnostic(
            "JACQUES-MIGRATION-008",
            "Structural sourceManifest contents do not exactly match the migration request source.",
            "/structuralV1_1/sourceManifest",
            "A manifest migration must bind one exact source document.",
            "Copy the request source byte-for-byte into structuralV1_1.sourceManifest.",
        ));
    }
    match request.document_kind {
        MigrationDocumentKind::Manifest => Ok(inputs.target_manifest.contents.clone()),
        MigrationDocumentKind::Lockfile => {
            plan_v1_0_lockfile_to_v1_1(request, inputs, &target_manifest)
        }
    }
}

#[allow(clippy::result_large_err)] // The caller collects one migration diagnostic into the report.
fn plan_v1_0_lockfile_to_v1_1(
    request: &MigrationRequest,
    inputs: &StructuralMigrationInputV1_1,
    target_manifest: &JacquesManifest,
) -> Result<String, Diagnostic> {
    let JacquesLockfile::V1_0(source_lockfile) = validate_lockfile(&request.source)? else {
        return Err(diagnostic(
            "JACQUES-MIGRATION-007",
            "A v1.0 to v1.1 lockfile plan requires a v1.0 lockfile source.",
            "/schemaVersion",
            "The requested migration direction and supplied generated document must agree.",
            "Provide a canonical v1.0 lockfile source.",
        ));
    };
    let source_manifest_digest = content_digest(inputs.source_manifest.contents.as_bytes());
    let source_manifest_digest = source_manifest_digest
        .strip_prefix("sha256:")
        .expect("content_digest always prefixes SHA-256 digests");
    if source_lockfile.workspace.manifest_digest != source_manifest_digest {
        return Err(diagnostic(
            "JACQUES-MIGRATION-009",
            "The source lockfile is not bound to structuralV1_1.sourceManifest.",
            "/structuralV1_1/sourceManifest",
            "A lockfile migration must preserve the audited relationship to its exact source manifest.",
            "Supply the v1.0 manifest whose digest is recorded in the source lockfile.",
        ));
    }
    if !has_workspace_graph_declarations(target_manifest) {
        return Err(diagnostic(
            "JACQUES-MIGRATION-010",
            "A v1.1 lockfile migration requires explicit target workspace graph declarations.",
            "/structuralV1_1/targetManifest",
            "Lockfile v1.1 records explicit local graph paths, ownership, and consumer relationships.",
            "Declare the target repositories, systems, or surface consumes edges explicitly.",
        ));
    }
    let registry = snapshot_for_declared_path(
        inputs.registry.as_ref(),
        target_manifest.design.registry.as_deref(),
        "/structuralV1_1/registry",
        "presentation registry",
    )?;
    let brand = snapshot_for_declared_path(
        inputs.brand_snapshot.as_ref(),
        target_manifest.design.brand_snapshot.as_deref(),
        "/structuralV1_1/brandSnapshot",
        "brand snapshot",
    )?;
    let registry_snapshot = registry.map(|input| RegistrySnapshot {
        path: input.path.clone(),
        contents: input.contents.clone(),
    });
    let brand_snapshot = brand.map(|input| BrandSnapshotSnapshot {
        path: input.path.clone(),
        contents: input.contents.clone(),
    });
    let generated = generate_local_lockfile_with_brand(
        target_manifest,
        &content_digest(inputs.target_manifest.contents.as_bytes()),
        registry_snapshot.as_ref(),
        brand_snapshot.as_ref(),
    );
    if !generated.is_valid() {
        let detail = generated
            .report
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(diagnostic(
            "JACQUES-MIGRATION-011",
            format!(
                "The explicit v1.1 target inputs cannot generate a valid canonical lockfile ({detail})."
            ),
            "/structuralV1_1",
            "A structural migration may only plan a lockfile that the deterministic generator independently validates.",
            "Correct the target manifest, graph, registry, or brand snapshot inputs before retrying.",
        ));
    }
    generated.canonical_json.ok_or_else(|| {
        diagnostic(
            "JACQUES-MIGRATION-011",
            "The explicit v1.1 target inputs did not produce canonical lockfile contents.",
            "/structuralV1_1",
            "A reviewable generated lockfile must have one canonical representation.",
            "Correct the target migration inputs before retrying.",
        )
    })
}

#[allow(clippy::result_large_err)] // The caller collects one migration diagnostic into the report.
fn snapshot_for_declared_path<'a>(
    supplied: Option<&'a MigrationInputDocument>,
    declared_path: Option<&str>,
    pointer: &str,
    name: &str,
) -> Result<Option<&'a MigrationInputDocument>, Diagnostic> {
    match (supplied, declared_path) {
        (None, None) => Ok(None),
        (Some(input), Some(path)) => {
            ensure_input_digest(input, pointer)?;
            if input.path != path {
                return Err(diagnostic(
                    "JACQUES-MIGRATION-012",
                    format!(
                        "The supplied {name} path '{}' does not match target manifest declaration '{path}'.",
                        input.path
                    ),
                    pointer,
                    "Generated lockfile inputs must match their declared canonical paths exactly.",
                    "Use the repository-relative path declared by targetManifest.",
                ));
            }
            Ok(Some(input))
        }
        (None, Some(_)) => Err(diagnostic(
            "JACQUES-MIGRATION-012",
            format!(
                "The target manifest declares a {name}, but no exact structural input was supplied."
            ),
            pointer,
            "The generator must not read undeclared workspace state during migration planning.",
            "Supply the declared document contents and digest explicitly.",
        )),
        (Some(_), None) => Err(diagnostic(
            "JACQUES-MIGRATION-012",
            format!("A {name} input was supplied but targetManifest does not declare it."),
            pointer,
            "Structural inputs must have one declared canonical owner.",
            "Remove the unused input or declare its path in targetManifest.",
        )),
    }
}

#[allow(clippy::result_large_err)] // The caller collects one migration diagnostic into the report.
fn ensure_input_digest(input: &MigrationInputDocument, pointer: &str) -> Result<(), Diagnostic> {
    if input.expected_digest == content_digest(input.contents.as_bytes()) {
        return Ok(());
    }
    Err(diagnostic(
        "JACQUES-MIGRATION-001",
        "Structural migration input digest does not match the exact supplied contents.",
        pointer,
        "Every auxiliary input must bind to one exact reviewed document.",
        "Reload the input and provide content_digest(contents) as expected_digest.",
    ))
}

#[allow(clippy::result_large_err)] // The caller collects one migration diagnostic into the report.
fn ensure_v1_1_is_additive(
    source: &JacquesManifest,
    target: &JacquesManifest,
) -> Result<(), Diagnostic> {
    let mut projection = target.clone();
    projection.schema_version.clear();
    projection.schema_version.push_str("1.0");
    projection.repositories.clear();
    projection.systems.clear();
    projection.design.brand_snapshot = None;
    for surface in &mut projection.surfaces {
        surface.consumes.clear();
    }
    if &projection == source {
        return Ok(());
    }
    Err(diagnostic(
        "JACQUES-MIGRATION-013",
        "The v1.1 target manifest changes v1.0-owned manifest semantics.",
        "/structuralV1_1/targetManifest",
        "Structural migration may add only v1.1 graph and brand declarations; existing v1.0 semantics must remain reviewably stable.",
        "Keep all v1.0 fields unchanged and place new state only in v1.1 declarations.",
    ))
}

fn missing_structural_inputs() -> Diagnostic {
    diagnostic(
        "JACQUES-MIGRATION-005",
        "A v1.0 to v1.1 migration requires the versioned structuralV1_1 input contract.",
        "/structuralV1_1",
        "Version 1.1 graph, ownership, registry, and brand state must be supplied explicitly rather than inferred.",
        "Provide exact source and target manifests plus every target-declared registry and brand snapshot.",
    )
}

fn document_name(kind: MigrationDocumentKind) -> &'static str {
    match kind {
        MigrationDocumentKind::Manifest => "manifest",
        MigrationDocumentKind::Lockfile => "lockfile",
    }
}

fn diagnostic(
    code: &str,
    message: impl Into<String>,
    pointer: &str,
    explanation: &str,
    remediation: &str,
) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        explanation,
        remediation,
    )
}
