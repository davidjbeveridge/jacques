//! Pure, deterministic JACQUES document inspection and validation.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use jacques_types::{
    Diagnostic, JacquesManifest, MANIFEST_KIND, MANIFEST_SCHEMA_VERSION, PolicyProfile, Severity,
    SourceLocation, ValidationReport,
};
use semver::VersionReq;
use serde_json::{Map, Value};
use yaml_serde::Value as YamlValue;

mod asset_intake;
mod brand_snapshot;
mod check_plan;
mod component_contract;
mod component_promotion;
mod component_registry;
mod context_packet;
mod design_contract;
mod dtcg;
mod four_way_drift;
mod lockfile;
mod migration;
mod operations;
mod phase_4a_receipt;
mod presentation_registry_change;
mod registry;
mod requirements;
mod review_bundle;
mod review_evidence;
mod sarif;
mod semantic_resolver;
mod skill_descriptor;
mod skill_evaluation;
mod skill_provider_catalog;
mod strict_simple_baseline;
mod ui_change_packet;
mod workspace_graph;

pub use asset_intake::{
    AssetFormat, AssetIntakeAsset, AssetIntakeDescriptor, AssetIntakeProvenance,
    AssetIntakeValidation, validate_asset_intake_path, validate_asset_intake_yaml,
};
pub use brand_snapshot::{
    BrandSnapshotProjectionError, BrandSnapshotValidation, parse_canonical_brand_snapshot_json,
    project_brand_snapshot_yaml, serialize_brand_snapshot_json, validate_brand_snapshot_yaml,
};
pub use check_plan::{
    CHECK_PLAN_SCHEMA_VERSION, CheckId, CheckPlan, CheckPlanRequest, CheckSelectionReason,
    CheckTier, FastCheck, PlannedCheck, RuntimeFixture, UiCheck, plan_checks,
};
pub use component_contract::{
    ComponentContractProjectionError, ComponentContractValidation,
    parse_canonical_component_contract_json, project_component_contract_yaml,
    serialize_component_contract_json, validate_component_contract_yaml,
};
pub use component_promotion::{
    COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION, ComponentPromotionPlan,
    plan_component_promotion_yaml,
};
pub use component_registry::{
    ComponentRegistryProjectionError, ComponentRegistryValidation,
    parse_canonical_component_registry_json, project_component_registry_yaml,
    serialize_component_registry_json, validate_component_registry_yaml,
};
pub use context_packet::{
    ContextPacket, ContextPacketConsumer, ContextPacketMaterial, ContextPacketValidation,
    MAX_CONTEXT_PACKET_MATERIALS, validate_context_packet_yaml,
};
pub use design_contract::{
    DesignContractExport, DesignContractLoss, DesignContractValidation, ExchangeClassification,
    LayeredDesignControls, LayeredDesignFlatten, LayeredDesignInspection,
    design_frontmatter_digest, export_extended_jacques, export_strict_stitch,
    flatten_layered_design_sources, has_unsafe_yaml_constructs, inspect_layered_design_controls,
    validate_design_contract,
};
pub use dtcg::{DtcgProjection, DtcgProjectionIssue, project_dtcg_2025_10};
pub use four_way_drift::{
    FOUR_WAY_DRIFT_BINDING_SCHEMA_VERSION, FOUR_WAY_DRIFT_REPORT_SCHEMA_VERSION,
    FourWayDriftArtifact, FourWayDriftBinding, FourWayDriftBindingValidation,
    FourWayDriftDigestBinding, FourWayDriftDigestObservation, FourWayDriftReport,
    FourWayDriftState, FourWayDriftSubject, FourWayGeneratedPlatformOutputBinding,
    build_four_way_drift_report, validate_four_way_drift_binding_yaml,
};
pub use lockfile::{
    BrandSnapshotSnapshot, LockfileGeneration, RegistrySnapshot, generate_local_lockfile,
    generate_local_lockfile_with_brand, has_workspace_graph_declarations,
    parse_canonical_lockfile_json, serialize_lockfile_json, validate_local_lockfile,
    validate_local_lockfile_json, validate_local_lockfile_json_with_brand,
    validate_local_lockfile_with_brand,
};
pub use migration::{
    MIGRATION_PLAN_V1_0_TO_V1_1_SCHEMA_VERSION, MigrationDocumentKind, MigrationInputDocument,
    MigrationPlanAuxiliaryBinding, MigrationPlanOperation, MigrationPlanV1_0ToV1_1,
    MigrationPlanValidation, MigrationRequest, MigrationResult,
    STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION, StructuralMigrationInputV1_1,
    build_v1_0_to_v1_1_migration_plan, migration_plan_id, plan_document_migration,
    validate_v1_0_to_v1_1_migration_plan,
};
pub use operations::{
    DesignDocumentSnapshot, DesignReplaceRequest, change_set_id, content_digest,
    plan_replace_design_document, plan_review_bound_change, review_bound_plan_id,
    validate_design_replace_changeset, validate_review_bound_change_plan,
};
pub use phase_4a_receipt::{
    PHASE_4A_RECEIPT_SCHEMA_VERSION, Phase4aReceipt, Phase4aReceiptValidation,
    validate_phase_4a_receipt_json,
};
pub use presentation_registry_change::{
    PresentationRegistryValueChangeRequest, plan_presentation_registry_value_change,
    presentation_registry_value_change_plan_id, validate_presentation_registry_value_change_plan,
};
pub use registry::{
    PRESENTATION_INSPECTION_SCHEMA_VERSION, PresentationConstraint, PresentationDomain,
    PresentationInspection, PresentationInspectionMode, PresentationInspectionRegistry,
    PresentationInspectionVariable, PresentationMode, PresentationModeResolution,
    PresentationOwnership, PresentationRecipe, PresentationRegistry,
    PresentationRegistryProjectionError, PresentationRegistryValidation,
    PresentationResolutionContext, PresentationUnit, PresentationVariable,
    PresentationVariableKind, RegistryValuePatchError, ResolvedPresentationValue,
    parse_canonical_presentation_registry_json, patch_presentation_registry_value_yaml,
    project_presentation_registry_yaml, resolve_presentation_context, resolve_presentation_mode,
    serialize_presentation_registry_json, validate_presentation_registry_yaml,
};
pub use requirements::{
    ExtractedRequirement, NORMATIVITY_CLASSIFICATIONS_SCHEMA_VERSION, NormativityCandidate,
    NormativityTrigger, NormativityValidation, ReconciledRequirement, RequirementsInspection,
    RequirementsValidation, inspect_requirements, reconcile_normativity_candidates,
    reconcile_requirements, validate_normativity_classifications, validate_requirements,
};
pub use review_bundle::{
    ReviewBundleProjectionError, ReviewBundleValidation, parse_canonical_review_bundle_json,
    project_review_bundle_yaml, serialize_review_bundle_json, validate_review_bundle_yaml,
};
pub use review_evidence::{
    ReviewEvidenceProjectionError, ReviewEvidenceValidation, parse_canonical_review_evidence_json,
    project_review_evidence_yaml, review_bundle_materials, serialize_review_evidence_json,
    validate_review_evidence_yaml,
};
pub use sarif::project_sarif_2_1_0;
pub use semantic_resolver::{
    ApprovedBrandOverride, CapabilityProfile, EnrichedPresentationConstraint,
    EnrichedPresentationRegistry, EnrichedPresentationRegistryProjectionError,
    EnrichedPresentationRegistryValidation, EnrichedPresentationVariable,
    ForbiddenResolvedCombination, ResolutionExpression, ResolutionProvenance, ResolvedValueMatch,
    SemanticResolution, SemanticResolutionContext, SemanticResolvedValue, Surface,
    VariableResolution, parse_canonical_enriched_presentation_registry_json,
    project_enriched_presentation_registry_yaml, resolve_enriched_presentation_registry,
    serialize_enriched_presentation_registry_json, validate_enriched_presentation_registry_yaml,
};
pub use skill_descriptor::{
    SkillDescriptor, SkillDescriptorProjectionError, SkillDescriptorValidation,
    parse_canonical_skill_descriptor_json, project_skill_descriptor_yaml,
    serialize_skill_descriptor_json, validate_skill_descriptor_yaml,
};
pub use skill_evaluation::{
    SkillEvaluation, SkillEvaluationExternalBinding, SkillEvaluationRoute,
    SkillEvaluationValidation, validate_skill_evaluation_yaml,
};
pub use skill_provider_catalog::{
    SkillProviderCatalog, SkillProviderCatalogEntry, SkillProviderCatalogValidation,
    SkillProviderSource, validate_skill_provider_catalog_yaml,
};
pub use strict_simple_baseline::{
    BaselineComparison, DeclaredReactSurface, StrictSimpleBaseline, StrictSimpleDetectedFinding,
    StrictSimpleFinding, StrictSimpleSnapshot, StrictSimpleSurfaceBinding,
    build_strict_simple_baseline_proposal, compare_strict_simple_baseline,
    detect_strict_simple_runtime_css_in_js, parse_canonical_strict_simple_baseline_json,
    serialize_strict_simple_baseline_json, validate_baseline_binding_for_manifest,
    validate_baseline_binding_for_surface,
};
pub use ui_change_packet::{
    UiChangePacketProjectionError, UiChangePacketValidation, parse_canonical_ui_change_packet_json,
    project_ui_change_packet_yaml, serialize_ui_change_packet_json, validate_ui_change_packet_yaml,
};
pub use workspace_graph::{
    WORKSPACE_GRAPH_SCHEMA_VERSION, WorkspaceGraph, WorkspaceGraphConsumerKind,
    WorkspaceGraphRelationship, WorkspaceGraphRepository, WorkspaceGraphRepositorySource,
    WorkspaceGraphSystem, WorkspaceGraphSystemSource, WorkspaceGraphValidation,
    parse_workspace_graph_json, resolve_workspace_graph, serialize_workspace_graph_json,
};

fn parse_yaml_document(source: &str) -> Result<Value, String> {
    let yaml = yaml_serde::from_str::<YamlValue>(source).map_err(|error| error.to_string())?;
    serde_json::to_value(yaml).map_err(|error| error.to_string())
}

/// A validation policy for the initial DESIGN.md contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationProfile {
    /// Checks the portable minimum: a nonempty document with one H1 title.
    Portable,
    /// Checks the initial JACQUES constitution requirements.
    Jacques,
}

/// The result of parsing and validating an in-memory JACQUES manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifestValidation {
    /// Typed manifest, if YAML parsing and typed decoding succeeded.
    pub manifest: Option<JacquesManifest>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl ManifestValidation {
    /// Returns true when a typed manifest exists and no blocking diagnostic was found.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.manifest.is_some() && self.report.is_valid()
    }
}

/// Failure while deriving a canonical JACQUES manifest JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManifestProjectionError {
    /// The authored YAML did not satisfy the existing manifest contract.
    Validation(Box<ManifestValidation>),
    /// The closed typed contract could not be serialized as JSON.
    Serialization(String),
}

/// Projects a valid authored JACQUES manifest YAML document to canonical JSON.
///
/// The authored YAML remains authoritative. This pure projection preserves list
/// order, uses the typed contract's deterministic extension-map order, and
/// always ends in exactly one trailing newline.
///
/// # Errors
///
/// Returns the existing manifest validation result when the authored YAML is
/// invalid. It does not write or otherwise persist the derived JSON.
pub fn project_manifest_yaml(source: &str) -> Result<String, ManifestProjectionError> {
    let validation = validate_manifest_yaml(source);
    if !validation.is_valid() {
        return Err(ManifestProjectionError::Validation(Box::new(validation)));
    }
    let Some(manifest) = validation.manifest.as_ref() else {
        return Err(ManifestProjectionError::Validation(Box::new(validation)));
    };
    serialize_manifest_json(manifest)
        .map_err(|error| ManifestProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed JACQUES manifest as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed manifest cannot be
/// represented as JSON.
pub fn serialize_manifest_json(manifest: &JacquesManifest) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(manifest)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid JACQUES manifest.
///
/// This rejects non-JSON input, invalid typed/schema/semantic contracts, and
/// JSON whose bytes differ from the canonical pretty projection. It deliberately
/// reuses the authored-contract validation path rather than creating a second
/// validation vocabulary for the derived form.
///
/// # Errors
///
/// Returns a concise parse, validation, or canonicality error.
pub fn parse_canonical_manifest_json(source: &str) -> Result<JacquesManifest, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("Manifest JSON could not be parsed: {error}"))?;
    let validation = validate_manifest_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("Manifest JSON is invalid: {messages}"));
    }
    let Some(manifest) = validation.manifest else {
        return Err("Manifest JSON validation did not produce a typed manifest".to_owned());
    };
    let canonical = serialize_manifest_json(&manifest)
        .map_err(|error| format!("Manifest JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err("Manifest JSON is valid but is not the canonical projection".to_owned());
    }
    Ok(manifest)
}

/// Parses and validates a JACQUES manifest from YAML without filesystem access.
#[must_use]
pub fn validate_manifest_yaml(source: &str) -> ManifestValidation {
    let raw = match parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return ManifestValidation {
                manifest: None,
                report: ValidationReport::new(vec![Diagnostic::new(
                    "JACQUES-MANIFEST-001",
                    Severity::Error,
                    format!("Manifest YAML could not be parsed: {error}"),
                    None,
                )]),
            };
        }
    };

    let Some(root) = raw.as_object() else {
        return ManifestValidation {
            manifest: None,
            report: ValidationReport::new(vec![manifest_diagnostic(
                "JACQUES-MANIFEST-002",
                "The manifest root must be a mapping.",
                "/",
                "JACQUES manifest fields are named keys at the document root.",
                "Wrap the manifest fields in a YAML mapping.",
            )]),
        };
    };

    let mut diagnostics = Vec::new();
    validate_manifest_root(root, &mut diagnostics);
    validate_secret_like_keys(&raw, "", &mut diagnostics);
    validate_nested_object_keys(root, &mut diagnostics);

    let manifest = match serde_json::from_value::<JacquesManifest>(raw) {
        Ok(manifest) => {
            validate_manifest_semantics(&manifest, &mut diagnostics);
            Some(manifest)
        }
        Err(error) => {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-006",
                format!("Manifest fields do not match the provisional v1 contract: {error}"),
                "/",
                "Typed declarations make adapter, repository, and policy behavior deterministic.",
                "Correct the reported field type, identifier, enum, or semantic version.",
            ));
            None
        }
    };

    ManifestValidation {
        manifest,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_manifest_root(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    let required = [
        "schemaVersion",
        "kind",
        "id",
        "version",
        "repository",
        "design",
        "policy",
        "surfaces",
    ];
    for key in required {
        if !root.contains_key(key) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-005",
                format!("Manifest requires a '{key}' field."),
                format!("/{key}"),
                "JACQUES needs explicit identity, policy, design inputs, and implementation surfaces.",
                format!("Add a '{key}' field using the provisional v1 manifest format."),
            ));
        }
    }
    validate_object_keys(
        root,
        &[
            "schemaVersion",
            "kind",
            "id",
            "version",
            "repository",
            "repositories",
            "systems",
            "design",
            "policy",
            "skills",
            "surfaces",
            "generated",
            "validation",
            "x-jacques",
        ],
        "/",
        diagnostics,
    );
}

#[allow(clippy::too_many_lines)]
fn validate_nested_object_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    validate_named_object_keys(root, "repository", &["role", "topology"], diagnostics);
    validate_named_object_keys(
        root,
        "design",
        &[
            "entryPoints",
            "surfaceContracts",
            "registry",
            "brandSnapshot",
            "driftBinding",
        ],
        diagnostics,
    );
    validate_named_object_keys(
        root,
        "policy",
        &["profile", "releaseChannel", "deviations", "baseline"],
        diagnostics,
    );
    if let Some(deviations) = root
        .get("policy")
        .and_then(Value::as_object)
        .and_then(|policy| policy.get("deviations"))
        .and_then(Value::as_object)
    {
        validate_object_keys(
            deviations,
            &["schemaVersion", "policyId", "items"],
            "/policy/deviations",
            diagnostics,
        );
        if let Some(items) = deviations.get("items").and_then(Value::as_array) {
            for (index, item) in items.iter().enumerate() {
                if let Some(item) = item.as_object() {
                    validate_object_keys(
                        item,
                        &["id", "ruleId", "surfaceIds", "reason"],
                        &format!("/policy/deviations/items/{index}"),
                        diagnostics,
                    );
                }
            }
        }
    }
    if let Some(baseline) = root
        .get("policy")
        .and_then(Value::as_object)
        .and_then(|policy| policy.get("baseline"))
        .and_then(Value::as_object)
    {
        validate_object_keys(
            baseline,
            &["schemaVersion", "policyId", "path", "sha256"],
            "/policy/baseline",
            diagnostics,
        );
    }
    validate_named_object_keys(root, "skills", &["bindings"], diagnostics);
    validate_named_object_keys(root, "validation", &["commands"], diagnostics);

    if let Some(surfaces) = root.get("surfaces").and_then(Value::as_array) {
        for (index, surface) in surfaces.iter().enumerate() {
            let pointer = format!("/surfaces/{index}");
            if let Some(object) = surface.as_object() {
                validate_object_keys(
                    object,
                    &["id", "path", "adapter", "capabilityProfile", "consumes"],
                    &pointer,
                    diagnostics,
                );
                if let Some(adapter) = object.get("adapter").and_then(Value::as_object) {
                    validate_object_keys(
                        adapter,
                        &["id", "version"],
                        &format!("{pointer}/adapter"),
                        diagnostics,
                    );
                }
                if let Some(consumes) = object.get("consumes").and_then(Value::as_array) {
                    for (dependency_index, dependency) in consumes.iter().enumerate() {
                        if let Some(dependency) = dependency.as_object() {
                            validate_object_keys(
                                dependency,
                                &["system", "version"],
                                &format!("{pointer}/consumes/{dependency_index}"),
                                diagnostics,
                            );
                        }
                    }
                }
            }
        }
    }

    validate_workspace_graph_object_keys(root, diagnostics);

    if let Some(generated) = root.get("generated").and_then(Value::as_array) {
        for (index, entry) in generated.iter().enumerate() {
            if let Some(object) = entry.as_object() {
                validate_object_keys(
                    object,
                    &["path", "owner"],
                    &format!("/generated/{index}"),
                    diagnostics,
                );
            }
        }
    }

    if let Some(commands) = root
        .get("validation")
        .and_then(Value::as_object)
        .and_then(|validation| validation.get("commands"))
        .and_then(Value::as_array)
    {
        for (index, command) in commands.iter().enumerate() {
            if let Some(object) = command.as_object() {
                validate_object_keys(
                    object,
                    &["id", "argv"],
                    &format!("/validation/commands/{index}"),
                    diagnostics,
                );
            }
        }
    }

    if let Some(bindings) = root
        .get("skills")
        .and_then(Value::as_object)
        .and_then(|skills| skills.get("bindings"))
        .and_then(Value::as_object)
    {
        for (capability, binding) in bindings {
            if let Some(object) = binding.as_object() {
                validate_object_keys(
                    object,
                    &["prefer", "fallback"],
                    &format!("/skills/bindings/{capability}"),
                    diagnostics,
                );
            }
        }
    }
}

fn validate_workspace_graph_object_keys(
    root: &Map<String, Value>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(repositories) = root.get("repositories").and_then(Value::as_array) {
        for (index, repository) in repositories.iter().enumerate() {
            let pointer = format!("/repositories/{index}");
            if let Some(repository) = repository.as_object() {
                validate_object_keys(
                    repository,
                    &["id", "role", "topology", "location"],
                    &pointer,
                    diagnostics,
                );
                if let Some(location) = repository.get("location").and_then(Value::as_object) {
                    validate_object_keys(
                        location,
                        &["type", "path"],
                        &format!("{pointer}/location"),
                        diagnostics,
                    );
                }
            }
        }
    }

    if let Some(systems) = root.get("systems").and_then(Value::as_array) {
        for (index, system) in systems.iter().enumerate() {
            let pointer = format!("/systems/{index}");
            if let Some(system) = system.as_object() {
                validate_object_keys(
                    system,
                    &[
                        "id",
                        "kind",
                        "version",
                        "repository",
                        "location",
                        "dependencies",
                    ],
                    &pointer,
                    diagnostics,
                );
                if let Some(location) = system.get("location").and_then(Value::as_object) {
                    validate_object_keys(
                        location,
                        &["type", "path"],
                        &format!("{pointer}/location"),
                        diagnostics,
                    );
                }
                if let Some(dependencies) = system.get("dependencies").and_then(Value::as_array) {
                    for (dependency_index, dependency) in dependencies.iter().enumerate() {
                        if let Some(dependency) = dependency.as_object() {
                            validate_object_keys(
                                dependency,
                                &["system", "version"],
                                &format!("{pointer}/dependencies/{dependency_index}"),
                                diagnostics,
                            );
                        }
                    }
                }
            }
        }
    }
}

fn validate_named_object_keys(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(object) = root.get(name).and_then(Value::as_object) {
        validate_object_keys(object, allowed, &format!("/{name}"), diagnostics);
    }
}

fn validate_object_keys(
    object: &Map<String, Value>,
    allowed: &[&str],
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) && !is_extension_key(key) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-007",
                format!("Unknown ordinary key '{key}'."),
                join_pointer(pointer, key),
                "Unknown ordinary keys make manifest semantics ambiguous across JACQUES surfaces.",
                "Use a documented field or preserve vendor metadata beneath a valid x- extension key.",
            ));
        }
    }
}

fn validate_secret_like_keys(value: &Value, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                let child_pointer = join_pointer(pointer, key);
                if is_secret_like_key(key) {
                    diagnostics.push(manifest_diagnostic(
                        "JACQUES-MANIFEST-011",
                        format!("Secret-like key '{key}' is prohibited in jacques.yaml."),
                        &child_pointer,
                        "JACQUES manifests are versioned project metadata and must remain safe to review and commit.",
                        "Move credentials to an approved runtime secret store and retain only a nonsecret reference.",
                    ));
                }
                validate_secret_like_keys(child, &child_pointer, diagnostics);
            }
        }
        Value::Array(values) => {
            for (index, child) in values.iter().enumerate() {
                validate_secret_like_keys(child, &format!("{pointer}/{index}"), diagnostics);
            }
        }
        _ => {}
    }
}

fn validate_manifest_semantics(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    validate_manifest_identity(manifest, diagnostics);
    validate_design_inputs(manifest, diagnostics);
    validate_surfaces(manifest, diagnostics);
    diagnostics.extend(
        resolve_workspace_graph(manifest)
            .report
            .diagnostics()
            .iter()
            .cloned(),
    );
    validate_surface_contracts(manifest, diagnostics);
    validate_generated_roots(manifest, diagnostics);
    validate_validation_declaration(manifest, diagnostics);
    validate_skill_bindings(manifest, diagnostics);
    validate_policy_deviations(manifest, diagnostics);
    validate_policy_baseline(manifest, diagnostics);
}

fn validate_policy_baseline(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    let Some(binding) = manifest.policy.baseline.as_ref() else {
        return;
    };
    let valid_digest = binding.sha256.len() == 71
        && binding.sha256.starts_with("sha256:")
        && binding.sha256[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if manifest.policy.profile != PolicyProfile::Jacques
        || binding.schema_version != "jacques-policy-baseline-binding/v1"
        || binding.policy_id != "strict-simple"
        || binding.path != ".jacques/policy/strict-simple-baseline.json"
        || !valid_digest
    {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-016",
            "policy.baseline must be the strict-simple v1 binding and is available only when policy.profile is 'jacques'.",
            "/policy/baseline",
            "A baseline is a content-addressed review binding, not a policy permission.",
            "Use the fixed strict-simple baseline envelope or remove policy.baseline.",
        ));
    }
}

const STRICT_SIMPLE_RULE_IDS: &[&str] = &[
    "strict-simple.tailwind",
    "strict-simple.shadcn-ui",
    "strict-simple.panda-css",
    "strict-simple.park-ui",
    "strict-simple.mantine",
    "strict-simple.material-ui-public-architecture",
    "strict-simple.chakra-ui",
    "strict-simple.ant-design",
    "strict-simple.prime-react",
    "strict-simple.fluent-ui-public-architecture",
    "strict-simple.runtime-css-in-js",
    "strict-simple.sx-props",
    "strict-simple.utility-class-strings",
    "strict-simple.generic-style-prop-systems",
    "strict-simple.generic-box-components",
    "strict-simple.generalized-theme-engines",
    "strict-simple.direct-private-library-imports",
    "strict-simple.arbitrary-polymorphic-component-props",
];

fn validate_policy_deviations(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    let Some(deviations) = manifest.policy.deviations.as_ref() else {
        return;
    };
    if manifest.policy.profile != PolicyProfile::Jacques {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-015",
            "policy.deviations is available only when policy.profile is 'jacques'.",
            "/policy/deviations",
            "Policy deviations are exceptions to the first-party JACQUES strict-simple policy.",
            "Use policy.profile 'jacques' or remove policy.deviations.",
        ));
    }
    if deviations.schema_version != "jacques-policy-deviations/v1"
        || deviations.policy_id != "strict-simple"
    {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-015",
            "policy.deviations must declare schemaVersion 'jacques-policy-deviations/v1' and policyId 'strict-simple'.",
            "/policy/deviations",
            "Review-visible exceptions need one stable contract and policy identity.",
            "Use the strict-simple v1 policy-deviations envelope.",
        ));
    }
    if deviations.items.is_empty() {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-015",
            "policy.deviations.items must contain at least one item.",
            "/policy/deviations/items",
            "An empty exception declaration does not communicate a review-visible deviation.",
            "Remove policy.deviations or declare one documented item.",
        ));
    }
    let known_surfaces = manifest
        .surfaces
        .iter()
        .map(|surface| surface.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut ids = BTreeSet::new();
    for (index, item) in deviations.items.iter().enumerate() {
        let pointer = format!("/policy/deviations/items/{index}");
        if !is_identifier(&item.id) || !ids.insert(&item.id) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-015",
                format!(
                    "Policy deviation id '{}' must be a unique canonical identifier.",
                    item.id
                ),
                format!("{pointer}/id"),
                "Deviation ids are stable review handles.",
                "Use a unique lowercase hyphenated identifier.",
            ));
        }
        if !STRICT_SIMPLE_RULE_IDS.contains(&item.rule_id.as_str()) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-015",
                format!(
                    "Policy deviation ruleId '{}' is not a strict-simple prohibition.",
                    item.rule_id
                ),
                format!("{pointer}/ruleId"),
                "Only the published strict-simple prohibitions can be explicitly deviated from.",
                "Use one supported strict-simple ruleId.",
            ));
        }
        let mut surfaces = BTreeSet::new();
        if item.surface_ids.is_empty()
            || item.surface_ids.iter().any(|id| !surfaces.insert(id))
            || item
                .surface_ids
                .iter()
                .any(|id| !known_surfaces.contains(id.as_str()))
        {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-015",
                "Policy deviation surfaceIds must be nonempty, unique manifest surface ids.",
                format!("{pointer}/surfaceIds"),
                "A deviation must be scoped to known implementation surfaces.",
                "List each affected manifest surface id exactly once.",
            ));
        }
        if item.reason.trim().is_empty()
            || item.reason != item.reason.trim()
            || item.reason.chars().count() > 1000
        {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-015",
                "Policy deviation reason must be trimmed, nonempty, and at most 1000 characters.",
                format!("{pointer}/reason"),
                "Reviewers need a bounded, readable rationale for each exception.",
                "Provide a concise trimmed reason.",
            ));
        }
    }
}

fn validate_skill_bindings(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    for (capability, binding) in &manifest.skills.bindings {
        if !is_capability_identifier(capability) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-012",
                format!("Skill binding capability '{capability}' must contain at least one dot-separated identifier segment."),
                format!("/skills/bindings/{capability}"),
                "Capabilities are stable cross-skill contracts.",
                "Use lowercase hyphenated segments such as 'review.novice-usability'.",
            ));
        }
        if binding.prefer.is_empty() && binding.fallback.is_empty() {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-012",
                format!("Skill binding '{capability}' must declare prefer or fallback candidates."),
                format!("/skills/bindings/{capability}"),
                "An empty binding cannot resolve a provider deterministically.",
                "Add at least one repository-local skill name.",
            ));
        }
        let mut names = BTreeSet::new();
        for name in binding.prefer.iter().chain(&binding.fallback) {
            if !is_identifier(name) || !names.insert(name) {
                diagnostics.push(manifest_diagnostic(
                    "JACQUES-MANIFEST-013",
                    format!("Skill binding '{capability}' contains invalid or duplicate candidate '{name}'."),
                    format!("/skills/bindings/{capability}"),
                    "Candidate lists must resolve in one stable order.",
                    "Use unique lowercase hyphenated skill names.",
                ));
            }
        }
    }
}

fn validate_manifest_identity(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION && manifest.schema_version != "1.1" {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-003",
            format!(
                "Unsupported schemaVersion '{}'; JACQUES supports '{}' and '1.1'.",
                manifest.schema_version, MANIFEST_SCHEMA_VERSION
            ),
            "/schemaVersion",
            "Schema compatibility must be explicit so every JACQUES surface resolves a document identically.",
            format!("Use schemaVersion '{MANIFEST_SCHEMA_VERSION}' or '1.1'."),
        ));
    }
    if manifest.kind != MANIFEST_KIND {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-004",
            format!("Manifest kind must be '{MANIFEST_KIND}'."),
            "/kind",
            "The kind disambiguates JACQUES documents from other YAML files.",
            format!("Set kind to '{MANIFEST_KIND}'."),
        ));
    }
    validate_identifier(&manifest.id, "/id", "system", diagnostics);
}

fn validate_design_inputs(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    if manifest.schema_version == "1.0" && manifest.design.brand_snapshot.is_some() {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-014",
            "design.brandSnapshot is supported only by schemaVersion '1.1'.",
            "/design/brandSnapshot",
            "v1.0 lockfiles do not bind a brand snapshot path.",
            "Use schemaVersion '1.1' for brand-bound semantic presentation resolution.",
        ));
    }
    if manifest.schema_version == "1.0" && manifest.design.drift_binding.is_some() {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-017",
            "design.driftBinding is supported only by schemaVersion '1.1'.",
            "/design/driftBinding",
            "Four-way drift inspection requires the v1.1 brand-bound design contract.",
            "Use schemaVersion '1.1' or remove design.driftBinding.",
        ));
    }
    if manifest.schema_version == "1.1" {
        if manifest.design.registry.is_none() {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-014",
                "schemaVersion '1.1' requires design.registry.",
                "/design/registry",
                "Semantic presentation resolution needs an explicit enriched registry.",
                "Declare the repository-relative v1.1 presentation registry path.",
            ));
        }
        if manifest.design.brand_snapshot.is_none() {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-014",
                "schemaVersion '1.1' requires design.brandSnapshot.",
                "/design/brandSnapshot",
                "Semantic presentation resolution must bind its canonical brand input.",
                "Declare the repository-relative brand snapshot path.",
            ));
        }
    }
    if manifest.design.entry_points.is_empty() {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-005",
            "design.entryPoints must contain at least one DESIGN.md path.",
            "/design/entryPoints",
            "A workspace cannot resolve its design constitution without an entry point.",
            "Declare at least one repository-relative DESIGN.md path.",
        ));
    }
    for (index, path) in manifest.design.entry_points.iter().enumerate() {
        validate_path(path, &format!("/design/entryPoints/{index}"), diagnostics);
        if !has_extension(path, "md") {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-008",
                "A design entry point must end in '.md'.",
                format!("/design/entryPoints/{index}"),
                "DESIGN.md files are human/agent design entry points.",
                "Use a repository-relative Markdown path such as DESIGN.md.",
            ));
        }
        if manifest.design.entry_points[..index]
            .iter()
            .any(|previous| previous == path)
        {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!("design.entryPoints path '{path}' must be declared exactly once."),
                format!("/design/entryPoints/{index}"),
                "Layered design resolution requires one unambiguous declaration for every readable input.",
                "Remove the duplicate design entry point.",
            ));
        }
    }
    if let Some(path) = &manifest.design.registry {
        validate_path(path, "/design/registry", diagnostics);
        if !has_extension(path, "yaml") && !has_extension(path, "yml") {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-008",
                "design.registry must be a YAML path.",
                "/design/registry",
                "The provisional registry format is YAML.",
                "Use a repository-relative path ending in .yaml or .yml.",
            ));
        }
    }
    if let Some(path) = &manifest.design.brand_snapshot {
        validate_path(path, "/design/brandSnapshot", diagnostics);
        if !has_extension(path, "yaml") && !has_extension(path, "yml") {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-008",
                "design.brandSnapshot must be a YAML path.",
                "/design/brandSnapshot",
                "The canonical brand snapshot is a YAML contract.",
                "Use a repository-relative path ending in .yaml or .yml.",
            ));
        }
    }
    if let Some(binding) = &manifest.design.drift_binding {
        validate_drift_binding_reference(binding, diagnostics);
    }
}

fn validate_drift_binding_reference(
    binding: &jacques_types::FourWayDriftBindingReference,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if binding.schema_version != "jacques-four-way-drift-binding/v1"
        || !is_normalized_relative_path(&binding.path)
        || !is_sha256_digest(&binding.sha256)
    {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-017",
            "design.driftBinding must be a v1 content-addressed repository-relative binding.",
            "/design/driftBinding",
            "A four-way drift descriptor must be pinned by the manifest, and therefore by the generated lockfile.",
            "Use schemaVersion 'jacques-four-way-drift-binding/v1', a normalized relative path, and a lowercase SHA-256 digest.",
        ));
    }
}

fn validate_surfaces(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    if manifest.surfaces.is_empty() {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-005",
            "Manifest requires at least one surface.",
            "/surfaces",
            "JACQUES needs declared implementation targets to scope adapters and generated output.",
            "Add at least one surface declaration.",
        ));
    }

    let mut identifiers = BTreeSet::new();
    let mut surface_paths = Vec::new();
    for (index, surface) in manifest.surfaces.iter().enumerate() {
        let pointer = format!("/surfaces/{index}");
        validate_identifier(
            &surface.id,
            &format!("{pointer}/id"),
            "surface",
            diagnostics,
        );
        if !identifiers.insert(surface.id.clone()) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!("Duplicate surface id '{}'.", surface.id),
                format!("{pointer}/id"),
                "Surface identity must be unique for deterministic adapter and capability resolution.",
                "Give each surface a unique lowercase identifier.",
            ));
        }
        validate_surface_path(&surface.path, &format!("{pointer}/path"), diagnostics);
        validate_adapter_identifier(
            &surface.adapter.id,
            &format!("{pointer}/adapter/id"),
            diagnostics,
        );
        if VersionReq::parse(&surface.adapter.version).is_err() {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-010",
                "adapter.version must be a semantic-version requirement.",
                format!("{pointer}/adapter/version"),
                "Adapter compatibility is declared separately from lockfile resolution.",
                "Use a version requirement such as ^1.0.",
            ));
        }
        validate_identifier(
            &surface.capability_profile,
            &format!("{pointer}/capabilityProfile"),
            "capability profile",
            diagnostics,
        );
        surface_paths.push((index, surface.path.as_str()));
    }
    for (left_index, left_path) in &surface_paths {
        for (right_index, right_path) in &surface_paths {
            if left_index < right_index && paths_overlap(left_path, right_path) {
                diagnostics.push(manifest_diagnostic(
                    "JACQUES-MANIFEST-009",
                    format!("Surface paths '{left_path}' and '{right_path}' overlap."),
                    format!("/surfaces/{right_index}/path"),
                    "Each implementation surface needs an unambiguous repository root.",
                    "Use nonoverlapping surface paths.",
                ));
            }
        }
    }
}

fn validate_surface_contracts(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    for (surface_id, entry_point) in &manifest.design.surface_contracts {
        let surface_count = manifest
            .surfaces
            .iter()
            .filter(|surface| surface.id == *surface_id)
            .count();
        if surface_count != 1 {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!(
                    "design.surfaceContracts key '{surface_id}' must name exactly one declared surface."
                ),
                format!("/design/surfaceContracts/{surface_id}"),
                "A surface contract must bind to one unambiguous implementation surface.",
                "Use the id of one uniquely declared surface.",
            ));
        }

        let entry_point_count = manifest
            .design
            .entry_points
            .iter()
            .filter(|path| *path == entry_point)
            .count();
        if entry_point_count != 1 {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!(
                    "design.surfaceContracts value '{entry_point}' for surface '{surface_id}' must occur exactly once in design.entryPoints."
                ),
                format!("/design/surfaceContracts/{surface_id}"),
                "A surface contract must resolve to one declared design entry point.",
                "Reference one entry point that appears exactly once in design.entryPoints.",
            ));
        }
        let binding_count = manifest
            .design
            .surface_contracts
            .values()
            .filter(|bound| *bound == entry_point)
            .count();
        if binding_count != 1 {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!(
                    "design.surfaceContracts entry point '{entry_point}' must bind to exactly one surface."
                ),
                format!("/design/surfaceContracts/{surface_id}"),
                "A leaf DESIGN.md must have one unambiguous surface owner.",
                "Bind each surface to a distinct declared design entry point.",
            ));
        }
    }
}

fn validate_generated_roots(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    let mut generated_paths = Vec::new();
    for (index, generated) in manifest.generated.iter().enumerate() {
        let pointer = format!("/generated/{index}");
        validate_path(&generated.path, &format!("{pointer}/path"), diagnostics);
        validate_identifier(
            &generated.owner,
            &format!("{pointer}/owner"),
            "generator owner",
            diagnostics,
        );
        let containing_surface = manifest
            .surfaces
            .iter()
            .find(|surface| is_within(&generated.path, &surface.path));
        if containing_surface.is_none() {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!(
                    "Generated root '{}' is not inside a declared surface path.",
                    generated.path
                ),
                format!("{pointer}/path"),
                "Generated output must have one clear surface owner.",
                "Move the generated root beneath a declared surface path.",
            ));
        }
        if containing_surface.is_none_or(|surface| surface.id != generated.owner) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!(
                    "Generated root owner '{}' must identify its containing surface.",
                    generated.owner
                ),
                format!("{pointer}/owner"),
                "Generated roots need one unambiguous surface owner for plan, apply, and conformance work.",
                "Set owner to the id of the declared surface containing this generated root.",
            ));
        }
        generated_paths.push((index, generated.path.as_str()));
    }
    for (left_index, left_path) in &generated_paths {
        for (right_index, right_path) in &generated_paths {
            if left_index < right_index && paths_overlap(left_path, right_path) {
                diagnostics.push(manifest_diagnostic(
                    "JACQUES-MANIFEST-009",
                    format!("Generated roots '{left_path}' and '{right_path}' overlap."),
                    format!("/generated/{right_index}/path"),
                    "Generated roots need unambiguous ownership.",
                    "Use nonoverlapping generated roots.",
                ));
            }
        }
    }
}

fn validate_validation_declaration(manifest: &JacquesManifest, diagnostics: &mut Vec<Diagnostic>) {
    let mut command_ids = BTreeSet::new();
    for (index, command) in manifest.validation.commands.iter().enumerate() {
        let pointer = format!("/validation/commands/{index}");
        validate_identifier(
            &command.id,
            &format!("{pointer}/id"),
            "validation command",
            diagnostics,
        );
        if !command_ids.insert(command.id.clone()) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-009",
                format!("Duplicate validation command id '{}'.", command.id),
                format!("{pointer}/id"),
                "Validation declarations must have stable identity.",
                "Use a unique command id.",
            ));
        }
        if command.argv.is_empty() || command.argv.iter().any(String::is_empty) {
            diagnostics.push(manifest_diagnostic(
                "JACQUES-MANIFEST-010",
                "validation.commands argv must be a nonempty list of nonempty argument strings.",
                format!("{pointer}/argv"),
                "JACQUES records structured command metadata, not shell text.",
                "Provide an argv array with a command followed by explicit arguments.",
            ));
        }
    }
}

fn validate_identifier(value: &str, pointer: &str, label: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_identifier(value) {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-006",
            format!("Invalid {label} identifier '{value}'."),
            pointer,
            "JACQUES identifiers are stable lowercase keys used across adapters, plans, and evidence.",
            "Use 2 to 64 lowercase letters, digits, and hyphens, starting with a letter.",
        ));
    }
}

fn validate_adapter_identifier(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    let Some((namespace, name)) = value.split_once('/') else {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-010",
            "adapter.id must use a namespace/name identifier.",
            pointer,
            "Namespaced adapters prevent collisions across first-party and third-party providers.",
            "Use an identifier such as jacques/react-css-modules.",
        ));
        return;
    };
    if !is_identifier(namespace) || !is_identifier(name) || value.matches('/').count() != 1 {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-010",
            format!("Invalid adapter id '{value}'."),
            pointer,
            "Adapter identifiers must have one valid namespace and one valid name.",
            "Use an identifier such as jacques/react-css-modules.",
        ));
    }
}

fn validate_path(path: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_normalized_relative_path(path) {
        diagnostics.push(manifest_diagnostic(
            "JACQUES-MANIFEST-008",
            format!("Path '{path}' must be normalized and repository-relative."),
            pointer,
            "JACQUES scopes operations through portable POSIX-style repository paths.",
            "Use a nonempty relative path without backslashes, '.', '..', or an absolute root.",
        ));
    }
}

fn validate_surface_path(path: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if path != "." {
        validate_path(path, pointer, diagnostics);
    }
}

fn has_extension(path: &str, expected: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension == expected)
}

fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_capability_identifier(value: &str) -> bool {
    let segments = value.split('.').collect::<Vec<_>>();
    segments.len() >= 2 && segments.into_iter().all(is_identifier)
}

fn is_extension_key(value: &str) -> bool {
    let Some(remainder) = value.strip_prefix("x-") else {
        return false;
    };
    let bytes = remainder.as_bytes();
    !bytes.is_empty()
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_secret_like_key(value: &str) -> bool {
    let normalized = value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect::<String>();
    [
        "token",
        "secret",
        "password",
        "privatekey",
        "apikey",
        "credential",
        "authorization",
        "authheader",
        "accesskey",
        "clientkey",
        "bearer",
    ]
    .iter()
    .any(|fragment| normalized.contains(fragment))
}

fn is_normalized_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains('\\')
        && path.as_bytes().get(1).is_none_or(|byte| *byte != b':')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value.as_bytes()[7..]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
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

fn join_pointer(parent: &str, key: &str) -> String {
    let escaped = key.replace('~', "~0").replace('/', "~1");
    if parent.is_empty() || parent == "/" {
        format!("/{escaped}")
    } else {
        format!("{parent}/{escaped}")
    }
}

fn manifest_diagnostic(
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

/// A parsed heading made available to every UI surface.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Heading {
    /// Heading level, with 1 indicating the document title.
    pub level: u8,
    /// The visible heading text.
    pub text: String,
    /// Source location of the opening hash.
    pub location: SourceLocation,
}

/// A deterministic inspection result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignInspection {
    /// The H1 document title, if one was found.
    pub title: Option<String>,
    /// All Markdown ATX headings in source order.
    pub headings: Vec<Heading>,
}

impl DesignInspection {
    /// Returns the level-two section names in source order.
    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.headings
            .iter()
            .filter(|heading| heading.level == 2)
            .map(|heading| heading.text.as_str())
    }
}

/// Inspects ATX headings without filesystem or environment access.
#[must_use]
pub fn inspect_design_markdown(markdown: &str) -> DesignInspection {
    let headings = headings_outside_frontmatter_and_fences(markdown);
    let title = leading_title(markdown).map(|heading| heading.text);

    DesignInspection { title, headings }
}

/// Validates an in-memory DESIGN.md document.
#[must_use]
pub fn validate_design_markdown(markdown: &str, profile: ValidationProfile) -> ValidationReport {
    let inspection = inspect_design_markdown(markdown);
    let title = leading_title(markdown);
    let mut diagnostics = Vec::new();

    if markdown.trim().is_empty() {
        diagnostics.push(Diagnostic::new(
            "JACQUES-DESIGN-001",
            Severity::Error,
            "DESIGN.md must not be empty.",
            None,
        ));
        return ValidationReport::new(diagnostics);
    }

    if title.is_none() {
        diagnostics.push(Diagnostic::new(
            "JACQUES-DESIGN-002",
            Severity::Error,
            "DESIGN.md must begin with a level-one title after optional YAML frontmatter.",
            None,
        ));
    }

    if profile == ValidationProfile::Jacques {
        for required_section in JACQUES_REQUIRED_SECTIONS {
            if !inspection
                .sections()
                .any(|section| section.eq_ignore_ascii_case(required_section))
            {
                diagnostics.push(Diagnostic::new(
                    "JACQUES-DESIGN-003",
                    Severity::Error,
                    format!("JACQUES profile requires a '{required_section}' section."),
                    title.as_ref().map(|heading| heading.location.clone()),
                ));
            }
        }
    }

    ValidationReport::new(diagnostics)
}

const JACQUES_REQUIRED_SECTIONS: &[&str] = &[
    "Overview",
    "Brand expression",
    "Colors and typography",
    "Layout, spacing, surfaces, elevation, and shapes",
    "Motion and icons",
    "Components",
    "Content and language",
    "Interaction and state",
    "Responsive and platform behavior",
    "Accessibility",
    "Data-heavy and consequential interfaces",
    "Do's and don'ts",
    "Source-of-truth references",
];

fn headings_outside_frontmatter_and_fences(markdown: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut in_frontmatter = markdown
        .lines()
        .next()
        .is_some_and(|line| line.trim() == "---");
    let mut fence_marker = None;

    for (index, line) in markdown.lines().enumerate() {
        if in_frontmatter {
            if index > 0 && matches!(line.trim(), "---" | "...") {
                in_frontmatter = false;
            }
            continue;
        }

        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker {
            if is_fence(trimmed, marker) {
                fence_marker = None;
            }
            continue;
        }
        if let Some(marker) = fence_start(trimmed) {
            fence_marker = Some(marker);
            continue;
        }
        if let Some(heading) = parse_heading(index + 1, line) {
            headings.push(heading);
        }
    }

    headings
}

fn leading_title(markdown: &str) -> Option<Heading> {
    let mut in_frontmatter = markdown
        .lines()
        .next()
        .is_some_and(|line| line.trim() == "---");

    for (index, line) in markdown.lines().enumerate() {
        if in_frontmatter {
            if index > 0 && matches!(line.trim(), "---" | "...") {
                in_frontmatter = false;
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        return parse_heading(index + 1, line).filter(|heading| heading.level == 1);
    }

    None
}

fn fence_start(line: &str) -> Option<char> {
    let marker = line.chars().next()?;
    if matches!(marker, '\u{60}' | '~') && is_fence(line, marker) {
        Some(marker)
    } else {
        None
    }
}

fn is_fence(line: &str, marker: char) -> bool {
    line.chars()
        .take_while(|character| *character == marker)
        .count()
        >= 3
}

fn parse_heading(line_number: usize, line: &str) -> Option<Heading> {
    let hash_count = line.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&hash_count)
        || !line
            .as_bytes()
            .get(hash_count)
            .is_some_and(u8::is_ascii_whitespace)
    {
        return None;
    }

    let text = line[hash_count..].trim().trim_end_matches('#').trim();
    if text.is_empty() {
        return None;
    }

    let level = u8::try_from(hash_count).expect("heading level was validated as one through six");
    Some(Heading {
        level,
        text: text.to_owned(),
        location: SourceLocation::new(line_number, 1),
    })
}
