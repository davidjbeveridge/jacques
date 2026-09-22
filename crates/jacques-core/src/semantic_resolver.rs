//! Pure v1.1 semantic presentation resolution.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{BrandSnapshotContract, Diagnostic, Severity, ValidationReport};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    PresentationOwnership, PresentationRecipe, PresentationUnit, PresentationVariableKind,
};

const ENRICHED_REGISTRY_SCHEMA: &str =
    include_str!("../../../schemas/jacques-presentation-registry-1.1.schema.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichedPresentationRegistry {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub version: Version,
    pub default_mode: String,
    pub modes: Vec<EnrichedMode>,
    #[serde(default)]
    pub capability_profiles: Vec<CapabilityProfile>,
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    pub variables: Vec<EnrichedPresentationVariable>,
    #[serde(default)]
    pub approved_brand_overrides: Vec<ApprovedBrandOverride>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichedMode {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityProfile {
    pub id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Surface {
    pub id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichedPresentationVariable {
    pub id: String,
    #[serde(rename = "type")]
    pub value_type: String,
    pub kind: PresentationVariableKind,
    pub ownership: PresentationOwnership,
    /// Optional upstream semantic source for brand-derived or approved
    /// application-override variables. This is declaration metadata, not an
    /// executable resolution expression. Legacy v1.1 registries may omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derives_from: Option<String>,
    pub resolution: VariableResolution,
    #[serde(default)]
    pub allowed_scopes: Vec<String>,
    #[serde(default)]
    pub constraints: Vec<EnrichedPresentationConstraint>,
    /// A closed categorical recipe selected by this enum variable. The
    /// resolver only returns its declared value; adapters own the separately
    /// tested implementation and never receive source code from a registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<PresentationRecipe>,
}

/// Closed v1.1 constraint vocabulary, including cross-variable forbidden
/// combinations. The combination form is declarative equality matching only;
/// it cannot execute expressions or transformations.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EnrichedPresentationConstraint {
    Minimum {
        value: serde_json::Number,
    },
    Maximum {
        value: serde_json::Number,
    },
    Step {
        value: serde_json::Number,
    },
    Unit {
        value: PresentationUnit,
    },
    EnumValues {
        values: Vec<String>,
    },
    References {
        ids: Vec<String>,
    },
    Modes {
        allowed: Vec<String>,
    },
    Profiles {
        allowed: Vec<String>,
    },
    Contrast {
        foreground: String,
        background: String,
        #[serde(rename = "minimumRatio")]
        minimum_ratio: serde_json::Number,
    },
    MutuallyExclusiveCombinations {
        #[serde(rename = "forbiddenCombinations")]
        forbidden_combinations: Vec<ForbiddenResolvedCombination>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForbiddenResolvedCombination {
    pub matches: Vec<ResolvedValueMatch>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedValueMatch {
    pub variable_id: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableResolution {
    pub base: ResolutionExpression,
    #[serde(default)]
    pub mode_overrides: BTreeMap<String, ResolutionExpression>,
    #[serde(default)]
    pub profile_overrides: BTreeMap<String, ResolutionExpression>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ResolutionExpression {
    Literal { value: String },
    Variable { id: String },
    BrandColor { id: String },
    BrandFontFamily { id: String },
}

/// A base-layer approved application override. Its values are expressions so
/// they can be independently type/ownership-validated without transforms.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovedBrandOverride {
    pub id: String,
    pub variable_id: String,
    pub brand_derived_value: ResolutionExpression,
    pub application_value: ResolutionExpression,
    pub reason: String,
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_record_link: Option<String>,
    pub brand_snapshot_id: String,
    pub brand_snapshot_version: Version,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SemanticResolutionContext<'a> {
    pub mode_id: &'a str,
    pub capability_profile_id: Option<&'a str>,
    pub surface_id: Option<&'a str>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionProvenance {
    pub layer: String,
    pub source: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticResolvedValue {
    pub variable_id: String,
    pub value: String,
    /// The variable's declared upstream semantic mapping, retained separately
    /// from executable layer provenance so it cannot change resolution order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derives_from: Option<String>,
    pub provenance: Vec<ResolutionProvenance>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticResolution {
    pub mode_id: String,
    pub capability_profile_id: Option<String>,
    pub surface_id: Option<String>,
    pub values: BTreeMap<String, SemanticResolvedValue>,
    pub report: ValidationReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnrichedPresentationRegistryValidation {
    pub registry: Option<EnrichedPresentationRegistry>,
    pub report: ValidationReport,
}

impl EnrichedPresentationRegistryValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.registry.is_some() && self.report.is_valid()
    }
}

/// Failure while deriving a canonical enriched v1.1 presentation-registry JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnrichedPresentationRegistryProjectionError {
    /// The authored YAML did not satisfy the enriched v1.1 registry contract.
    Validation(Box<EnrichedPresentationRegistryValidation>),
    /// The closed typed registry could not be serialized as JSON.
    Serialization(String),
}

impl std::fmt::Display for EnrichedPresentationRegistryProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(_) => {
                formatter.write_str("enriched presentation registry validation failed")
            }
            Self::Serialization(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for EnrichedPresentationRegistryProjectionError {}

/// Projects valid authored enriched v1.1 presentation-registry YAML to canonical JSON.
///
/// # Errors
///
/// Returns the enriched registry validation result for invalid YAML, or a
/// serialization failure for an unrepresentable typed registry.
pub fn project_enriched_presentation_registry_yaml(
    source: &str,
) -> Result<String, EnrichedPresentationRegistryProjectionError> {
    let validation = validate_enriched_presentation_registry_yaml(source);
    if !validation.is_valid() {
        return Err(EnrichedPresentationRegistryProjectionError::Validation(
            Box::new(validation),
        ));
    }
    let Some(registry) = validation.registry.as_ref() else {
        return Err(EnrichedPresentationRegistryProjectionError::Validation(
            Box::new(validation),
        ));
    };
    serialize_enriched_presentation_registry_json(registry).map_err(|error| {
        EnrichedPresentationRegistryProjectionError::Serialization(error.to_string())
    })
}

/// Serializes a typed enriched v1.1 presentation registry as canonical pretty JSON.
///
/// # Errors
///
/// Returns the JSON serialization error when the typed registry cannot be represented as JSON.
pub fn serialize_enriched_presentation_registry_json(
    registry: &EnrichedPresentationRegistry,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(registry)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid enriched v1.1 registry.
///
/// # Errors
///
/// Returns an error for invalid JSON, an invalid enriched registry, or bytes
/// that do not exactly match the canonical pretty projection.
pub fn parse_canonical_enriched_presentation_registry_json(
    source: &str,
) -> Result<EnrichedPresentationRegistry, String> {
    serde_json::from_str::<Value>(source).map_err(|error| {
        format!("enriched presentation registry JSON could not be parsed: {error}")
    })?;
    let validation = validate_enriched_presentation_registry_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!(
            "enriched presentation registry JSON is invalid: {messages}"
        ));
    }
    let Some(registry) = validation.registry else {
        return Err(
            "enriched presentation registry JSON validation did not produce a typed registry"
                .to_owned(),
        );
    };
    let canonical = serialize_enriched_presentation_registry_json(&registry).map_err(|error| {
        format!("enriched presentation registry JSON could not be serialized: {error}")
    })?;
    if source != canonical {
        return Err(
            "enriched presentation registry JSON is valid but is not the canonical projection"
                .to_owned(),
        );
    }
    Ok(registry)
}

#[must_use]
pub fn validate_enriched_presentation_registry_yaml(
    source: &str,
) -> EnrichedPresentationRegistryValidation {
    let raw = match crate::parse_yaml_document(source) {
        Ok(raw) => raw,
        Err(error) => {
            return EnrichedPresentationRegistryValidation {
                registry: None,
                report: ValidationReport::new(vec![diagnostic(
                    "JACQUES-SEMANTIC-001",
                    format!("Registry YAML could not be parsed: {error}"),
                )]),
            };
        }
    };
    let violations = schema_violations(&raw);
    if !violations.is_empty() {
        return EnrichedPresentationRegistryValidation {
            registry: None,
            report: ValidationReport::new(
                violations
                    .into_iter()
                    .map(|(pointer, message)| {
                        diagnostic(
                            "JACQUES-SEMANTIC-002",
                            format!(
                                "Registry violates its v1.1 JSON Schema at {pointer}: {message}"
                            ),
                        )
                    })
                    .collect(),
            ),
        };
    }
    let registry = match serde_json::from_value::<EnrichedPresentationRegistry>(raw) {
        Ok(registry) => registry,
        Err(error) => {
            return EnrichedPresentationRegistryValidation {
                registry: None,
                report: ValidationReport::new(vec![diagnostic(
                    "JACQUES-SEMANTIC-002",
                    format!("Schema-valid registry could not be decoded: {error}"),
                )]),
            };
        }
    };
    let report = ValidationReport::new(validate_registry_structure(&registry));
    EnrichedPresentationRegistryValidation {
        registry: Some(registry),
        report,
    }
}

#[must_use]
pub fn resolve_enriched_presentation_registry(
    registry: &EnrichedPresentationRegistry,
    brand: &BrandSnapshotContract,
    context: SemanticResolutionContext<'_>,
) -> SemanticResolution {
    let mut diagnostics = validate_registry_structure(registry);
    validate_context(registry, context, &mut diagnostics);
    validate_brand_bindings(registry, brand, &mut diagnostics);

    let variables = registry
        .variables
        .iter()
        .map(|variable| (variable.id.as_str(), variable))
        .collect::<BTreeMap<_, _>>();
    let overrides = registry
        .approved_brand_overrides
        .iter()
        .map(|item| (item.variable_id.as_str(), item))
        .collect::<BTreeMap<_, _>>();
    let mut cache = BTreeMap::new();
    for variable in &registry.variables {
        let mut visiting = BTreeSet::new();
        let _ = resolve_variable(
            registry,
            brand,
            context,
            variable.id.as_str(),
            &variables,
            &overrides,
            &mut cache,
            &mut visiting,
            &mut diagnostics,
        );
    }
    validate_resolved_constraints(registry, context, &cache, &mut diagnostics);
    let values = cache
        .into_iter()
        .map(|(id, value)| {
            let derives_from = variables
                .get(id.as_str())
                .and_then(|variable| variable.derives_from.clone());
            (
                id.clone(),
                SemanticResolvedValue {
                    variable_id: id,
                    value: value.value,
                    derives_from,
                    provenance: value.provenance,
                },
            )
        })
        .collect();
    SemanticResolution {
        mode_id: context.mode_id.to_owned(),
        capability_profile_id: context.capability_profile_id.map(str::to_owned),
        surface_id: context.surface_id.map(str::to_owned),
        values,
        report: ValidationReport::new(diagnostics),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExpressionLayer {
    Base,
    Mode,
    Profile,
    OverrideBrand,
    OverrideApplication,
}

#[derive(Clone, Debug)]
struct InternalResolvedValue {
    value: String,
    provenance: Vec<ResolutionProvenance>,
    references: Vec<String>,
}

fn schema_violations(raw: &Value) -> Vec<(String, String)> {
    let schema: Value = serde_json::from_str(ENRICHED_REGISTRY_SCHEMA)
        .expect("checked-in v1.1 registry schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in v1.1 registry schema must compile");
    let mut violations = validator
        .iter_errors(raw)
        .map(|error| {
            let pointer = error.instance_path().to_string();
            (
                if pointer.is_empty() {
                    "/".to_owned()
                } else {
                    pointer
                },
                error.to_string(),
            )
        })
        .collect::<Vec<_>>();
    violations.sort_unstable();
    violations
}

#[allow(clippy::too_many_lines)]
fn validate_registry_structure(registry: &EnrichedPresentationRegistry) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if registry.schema_version != "1.1" || registry.kind != "jacques-presentation-registry" {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-003",
            "Registry identity must be schemaVersion '1.1' and kind 'jacques-presentation-registry'."
                .to_owned(),
        ));
    }
    validate_id(&registry.id, "registry", &mut diagnostics);
    let modes = collect_identities(
        registry.modes.iter().map(|item| item.id.as_str()),
        "mode",
        &mut diagnostics,
    );
    let profiles = collect_identities(
        registry
            .capability_profiles
            .iter()
            .map(|item| item.id.as_str()),
        "capability profile",
        &mut diagnostics,
    );
    let surfaces = collect_identities(
        registry.surfaces.iter().map(|item| item.id.as_str()),
        "surface",
        &mut diagnostics,
    );
    if !modes.contains(registry.default_mode.as_str()) {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-004",
            format!("Default mode '{}' is not declared.", registry.default_mode),
        ));
    }
    validate_mode_graph(registry, &modes, &mut diagnostics);

    let variables = registry
        .variables
        .iter()
        .map(|variable| (variable.id.as_str(), variable))
        .collect::<BTreeMap<_, _>>();
    if variables.len() != registry.variables.len() {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-009",
            "Presentation variable identifiers must be unique.".to_owned(),
        ));
    }
    let overrides = registry
        .approved_brand_overrides
        .iter()
        .map(|item| (item.variable_id.as_str(), item))
        .collect::<BTreeMap<_, _>>();
    if overrides.len() != registry.approved_brand_overrides.len() {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-013",
            "A variable may have at most one base-layer approved application override.".to_owned(),
        ));
    }
    let mut override_ids = BTreeSet::new();
    for item in &registry.approved_brand_overrides {
        validate_id(&item.id, "approved override", &mut diagnostics);
        if !override_ids.insert(item.id.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-013",
                format!("Approved override id '{}' is duplicated.", item.id),
            ));
        }
        let Some(variable) = variables.get(item.variable_id.as_str()) else {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-013",
                format!(
                    "Approved override '{}' names missing variable '{}'.",
                    item.id, item.variable_id
                ),
            ));
            continue;
        };
        if variable.ownership != PresentationOwnership::ApplicationOverride {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-013",
                format!(
                    "Approved override '{}' requires application-override ownership.",
                    item.id
                ),
            ));
        }
        if item.reason.trim().is_empty() || !valid_date(&item.date) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-013",
                format!(
                    "Approved override '{}' requires a reason and valid YYYY-MM-DD date.",
                    item.id
                ),
            ));
        }
        validate_expression(
            variable,
            &item.brand_derived_value,
            ExpressionLayer::OverrideBrand,
            &variables,
            &mut diagnostics,
        );
        validate_expression(
            variable,
            &item.application_value,
            ExpressionLayer::OverrideApplication,
            &variables,
            &mut diagnostics,
        );
    }

    for variable in &registry.variables {
        validate_id(&variable.id, "variable", &mut diagnostics);
        validate_derivation_declaration(variable, &mut diagnostics);
        if !type_matches_kind(&variable.value_type, variable.kind) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-011",
                format!(
                    "Variable '{}' type '{}' is incompatible with kind '{}'.",
                    variable.id,
                    variable.value_type,
                    kind_name(variable.kind)
                ),
            ));
        }
        for surface in &variable.allowed_scopes {
            if !surfaces.contains(surface.as_str()) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-008",
                    format!(
                        "Variable '{}' allows undeclared surface '{surface}'.",
                        variable.id
                    ),
                ));
            }
        }
        validate_expression(
            variable,
            &variable.resolution.base,
            ExpressionLayer::Base,
            &variables,
            &mut diagnostics,
        );
        for (mode, expression) in &variable.resolution.mode_overrides {
            if !modes.contains(mode.as_str()) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-004",
                    format!(
                        "Variable '{}' overrides undeclared mode '{mode}'.",
                        variable.id
                    ),
                ));
            }
            validate_expression(
                variable,
                expression,
                ExpressionLayer::Mode,
                &variables,
                &mut diagnostics,
            );
        }
        for (profile, expression) in &variable.resolution.profile_overrides {
            if !profiles.contains(profile.as_str()) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-007",
                    format!(
                        "Variable '{}' overrides undeclared profile '{profile}'.",
                        variable.id
                    ),
                ));
            }
            validate_expression(
                variable,
                expression,
                ExpressionLayer::Profile,
                &variables,
                &mut diagnostics,
            );
        }
        validate_constraint_declarations(variable, &variables, &modes, &profiles, &mut diagnostics);
        validate_recipe_declaration(variable, &mut diagnostics);
    }
    validate_resolution_cycles(registry, &variables, &overrides, &mut diagnostics);
    diagnostics
}

fn validate_derivation_declaration(
    variable: &EnrichedPresentationVariable,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if variable.ownership == PresentationOwnership::ApplicationOwned
        && variable.derives_from.is_some()
    {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-028",
            format!(
                "Application-owned variable '{}' must not declare derivesFrom.",
                variable.id
            ),
        ));
    }
}

fn validate_recipe_declaration(
    variable: &EnrichedPresentationVariable,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if variable.recipe.is_some() && variable.kind != PresentationVariableKind::Enum {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-027",
            format!(
                "Recipe variable '{}' must use semantic kind 'enum'.",
                variable.id
            ),
        ));
    }
}

fn validate_id(value: &str, label: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        || !value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
    {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-005",
            format!("{label} id '{value}' is not a portable identifier."),
        ));
    }
}

fn collect_identities<'a>(
    values: impl Iterator<Item = &'a str>,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let mut ids = BTreeSet::new();
    for id in values {
        validate_id(id, label, diagnostics);
        if !ids.insert(id) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-005",
                format!("Duplicate {label} id '{id}'."),
            ));
        }
    }
    ids
}

fn validate_mode_graph(
    registry: &EnrichedPresentationRegistry,
    modes: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let parents = registry
        .modes
        .iter()
        .filter_map(|mode| {
            mode.extends
                .as_deref()
                .map(|parent| (mode.id.as_str(), parent))
        })
        .collect::<BTreeMap<_, _>>();
    for (mode, parent) in &parents {
        if !modes.contains(parent) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-006",
                format!("Mode '{mode}' extends missing mode '{parent}'."),
            ));
        }
    }
    for mode in modes {
        let mut seen = BTreeSet::new();
        let mut current = *mode;
        while let Some(parent) = parents.get(current) {
            if !seen.insert(current) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-006",
                    format!("Mode inheritance cycle includes '{mode}'."),
                ));
                break;
            }
            current = parent;
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_expression(
    variable: &EnrichedPresentationVariable,
    expression: &ResolutionExpression,
    layer: ExpressionLayer,
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let ownership_ok = match expression {
        ResolutionExpression::BrandColor { .. } | ResolutionExpression::BrandFontFamily { .. } => {
            matches!(
                (variable.ownership, layer),
                (PresentationOwnership::BrandDerived, _)
                    | (
                        PresentationOwnership::ApplicationOverride,
                        ExpressionLayer::Base
                            | ExpressionLayer::Mode
                            | ExpressionLayer::Profile
                            | ExpressionLayer::OverrideBrand
                    )
            )
        }
        ResolutionExpression::Literal { .. } => matches!(
            (variable.ownership, layer),
            (PresentationOwnership::ApplicationOwned, _)
                | (
                    PresentationOwnership::ApplicationOverride,
                    ExpressionLayer::Mode
                        | ExpressionLayer::Profile
                        | ExpressionLayer::OverrideApplication
                )
        ),
        ResolutionExpression::Variable { id } => {
            variables
                .get(id.as_str())
                .is_some_and(|target| match (variable.ownership, layer) {
                    (PresentationOwnership::BrandDerived, _)
                    | (
                        PresentationOwnership::ApplicationOverride,
                        ExpressionLayer::Base | ExpressionLayer::OverrideBrand,
                    ) => target.ownership == PresentationOwnership::BrandDerived,
                    (PresentationOwnership::ApplicationOwned, _) => {
                        target.ownership == PresentationOwnership::ApplicationOwned
                    }
                    (PresentationOwnership::ApplicationOverride, _) => matches!(
                        target.ownership,
                        PresentationOwnership::ApplicationOwned
                            | PresentationOwnership::ApplicationOverride
                    ),
                })
        }
    };
    if !ownership_ok {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-012",
            format!(
                "Variable '{}' has an ownership-incompatible expression in {layer:?}.",
                variable.id
            ),
        ));
    }
    match expression {
        ResolutionExpression::BrandColor { .. } => {
            if variable.kind != PresentationVariableKind::Color {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-011",
                    format!(
                        "Variable '{}' can use brand-color only with color kind.",
                        variable.id
                    ),
                ));
            }
        }
        ResolutionExpression::BrandFontFamily { .. } => {
            if variable.kind != PresentationVariableKind::FontFamily {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-011",
                    format!(
                        "Variable '{}' can use brand-font-family only with font-family kind.",
                        variable.id
                    ),
                ));
            }
        }
        ResolutionExpression::Variable { id } => match variables.get(id.as_str()) {
            Some(target)
                if target.kind == variable.kind
                    && type_matches_kind(&target.value_type, variable.kind) => {}
            Some(_) => diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-011",
                format!(
                    "Variable '{}' references type/kind-incompatible variable '{id}'.",
                    variable.id
                ),
            )),
            None => diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-010",
                format!(
                    "Variable '{}' references missing variable '{id}'.",
                    variable.id
                ),
            )),
        },
        ResolutionExpression::Literal { value } => {
            if !literal_matches_kind(value, variable.kind) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-011",
                    format!(
                        "Variable '{}' literal '{}' does not match kind '{}'.",
                        variable.id,
                        value,
                        kind_name(variable.kind)
                    ),
                ));
            }
        }
    }
}

fn type_matches_kind(value_type: &str, kind: PresentationVariableKind) -> bool {
    match kind {
        PresentationVariableKind::Color => value_type == "color",
        PresentationVariableKind::Length => matches!(value_type, "length" | "dimension"),
        PresentationVariableKind::FontSize => matches!(value_type, "font-size" | "dimension"),
        PresentationVariableKind::Number => value_type == "number",
        PresentationVariableKind::FontWeight => matches!(value_type, "font-weight" | "number"),
        PresentationVariableKind::LineHeight => matches!(value_type, "line-height" | "number"),
        PresentationVariableKind::FontFamily => {
            matches!(value_type, "font-family" | "string")
        }
        PresentationVariableKind::Duration => matches!(value_type, "duration" | "time"),
        PresentationVariableKind::Easing => matches!(value_type, "easing" | "string"),
        PresentationVariableKind::Enum => matches!(value_type, "enum" | "string"),
        PresentationVariableKind::IconRole => matches!(value_type, "icon-role" | "string"),
        PresentationVariableKind::Shadow => value_type == "shadow",
        PresentationVariableKind::Boolean => value_type == "boolean",
    }
}

fn literal_matches_kind(value: &str, kind: PresentationVariableKind) -> bool {
    match kind {
        PresentationVariableKind::Color => opaque_rgb(value).is_some(),
        PresentationVariableKind::Length | PresentationVariableKind::FontSize => {
            parse_numeric_value(value).is_some_and(|(_, unit)| unit.is_some_and(is_spatial_unit))
        }
        PresentationVariableKind::Number
        | PresentationVariableKind::FontWeight
        | PresentationVariableKind::LineHeight => {
            parse_numeric_value(value).is_some_and(|(_, unit)| unit.is_none())
        }
        PresentationVariableKind::Duration => {
            parse_numeric_value(value).is_some_and(|(_, unit)| {
                matches!(unit, Some(PresentationUnit::Ms | PresentationUnit::S))
            })
        }
        PresentationVariableKind::Boolean => matches!(value, "true" | "false"),
        PresentationVariableKind::FontFamily
        | PresentationVariableKind::Easing
        | PresentationVariableKind::Shadow
        | PresentationVariableKind::Enum
        | PresentationVariableKind::IconRole => !value.trim().is_empty(),
    }
}

fn is_spatial_unit(unit: PresentationUnit) -> bool {
    matches!(
        unit,
        PresentationUnit::Px
            | PresentationUnit::Rem
            | PresentationUnit::Em
            | PresentationUnit::Percent
    )
}

fn unit_allowed_for_kind(unit: PresentationUnit, kind: PresentationVariableKind) -> bool {
    match kind {
        PresentationVariableKind::Length | PresentationVariableKind::FontSize => {
            is_spatial_unit(unit)
        }
        PresentationVariableKind::Duration => {
            matches!(unit, PresentationUnit::Ms | PresentationUnit::S)
        }
        _ => false,
    }
}

fn unit_name(unit: PresentationUnit) -> &'static str {
    match unit {
        PresentationUnit::Px => "px",
        PresentationUnit::Rem => "rem",
        PresentationUnit::Em => "em",
        PresentationUnit::Percent => "percent",
        PresentationUnit::Ms => "ms",
        PresentationUnit::S => "s",
        PresentationUnit::Deg => "deg",
    }
}

fn kind_name(kind: PresentationVariableKind) -> &'static str {
    match kind {
        PresentationVariableKind::Color => "color",
        PresentationVariableKind::Length => "length",
        PresentationVariableKind::Number => "number",
        PresentationVariableKind::FontFamily => "font-family",
        PresentationVariableKind::FontSize => "font-size",
        PresentationVariableKind::FontWeight => "font-weight",
        PresentationVariableKind::LineHeight => "line-height",
        PresentationVariableKind::Duration => "duration",
        PresentationVariableKind::Easing => "easing",
        PresentationVariableKind::Shadow => "shadow",
        PresentationVariableKind::Enum => "enum",
        PresentationVariableKind::Boolean => "boolean",
        PresentationVariableKind::IconRole => "icon-role",
    }
}

fn valid_date(value: &str) -> bool {
    let parts = value
        .split('-')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>();
    let Ok(parts) = parts else { return false };
    if parts.len() != 3 || value.len() != 10 {
        return false;
    }
    let (year, month, day) = (parts[0], parts[1], parts[2]);
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=days).contains(&day)
}

#[allow(clippy::too_many_lines)]
fn validate_constraint_declarations(
    variable: &EnrichedPresentationVariable,
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    modes: &BTreeSet<&str>,
    profiles: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut minimum = None;
    let mut maximum = None;
    let mut scalar_kinds = BTreeSet::new();
    for constraint in &variable.constraints {
        if let Some(kind) = scalar_constraint_kind(constraint)
            && !scalar_kinds.insert(kind)
        {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-022",
                format!(
                    "Variable '{}' declares duplicate '{kind}' constraints.",
                    variable.id
                ),
            ));
        }
        match constraint {
            EnrichedPresentationConstraint::Minimum { value } => {
                let parsed = value.as_f64();
                if minimum.is_none() {
                    minimum = parsed;
                }
                validate_numeric_constraint(variable, "minimum", parsed, diagnostics);
            }
            EnrichedPresentationConstraint::Maximum { value } => {
                let parsed = value.as_f64();
                if maximum.is_none() {
                    maximum = parsed;
                }
                validate_numeric_constraint(variable, "maximum", parsed, diagnostics);
            }
            EnrichedPresentationConstraint::Step { value } => {
                let step = value.as_f64();
                validate_numeric_constraint(variable, "step", step, diagnostics);
                if step.is_none_or(|value| !value.is_finite() || value <= 0.0) {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-022",
                        format!(
                            "Variable '{}' step must be finite and greater than zero.",
                            variable.id
                        ),
                    ));
                }
            }
            EnrichedPresentationConstraint::Unit { value } => {
                if !unit_allowed_for_kind(*value, variable.kind) {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-022",
                        format!(
                            "Variable '{}' unit '{}' is incompatible with kind '{}'.",
                            variable.id,
                            unit_name(*value),
                            kind_name(variable.kind)
                        ),
                    ));
                }
            }
            EnrichedPresentationConstraint::EnumValues { values } => {
                if variable.kind != PresentationVariableKind::Enum
                    || values.is_empty()
                    || values.iter().any(String::is_empty)
                    || values.iter().collect::<BTreeSet<_>>().len() != values.len()
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-022",
                        format!(
                            "Variable '{}' has a malformed enum-values constraint.",
                            variable.id
                        ),
                    ));
                }
            }
            EnrichedPresentationConstraint::References { ids } => {
                if ids.is_empty() {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-023",
                        format!(
                            "Variable '{}' references constraint cannot be empty.",
                            variable.id
                        ),
                    ));
                }
                for id in ids {
                    match variables.get(id.as_str()) {
                        Some(target) if target.kind == variable.kind => {}
                        Some(_) => diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-023",
                            format!(
                                "Variable '{}' allows incompatible reference '{id}'.",
                                variable.id
                            ),
                        )),
                        None => diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-023",
                            format!(
                                "Variable '{}' allows missing reference '{id}'.",
                                variable.id
                            ),
                        )),
                    }
                }
            }
            EnrichedPresentationConstraint::Modes { allowed } => {
                validate_allowed_ids(variable, "mode", allowed, modes, diagnostics);
            }
            EnrichedPresentationConstraint::Profiles { allowed } => {
                validate_allowed_ids(variable, "profile", allowed, profiles, diagnostics);
            }
            EnrichedPresentationConstraint::Contrast {
                foreground,
                background,
                minimum_ratio,
            } => {
                let color = |id: &str| {
                    variables
                        .get(id)
                        .is_some_and(|target| target.kind == PresentationVariableKind::Color)
                };
                if !color(foreground)
                    || !color(background)
                    || minimum_ratio
                        .as_f64()
                        .is_none_or(|ratio| !ratio.is_finite() || ratio < 1.0)
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-024",
                        format!(
                            "Variable '{}' has a malformed or missing contrast target.",
                            variable.id
                        ),
                    ));
                }
            }
            EnrichedPresentationConstraint::MutuallyExclusiveCombinations {
                forbidden_combinations,
            } => validate_forbidden_combinations(
                variable,
                forbidden_combinations,
                variables,
                diagnostics,
            ),
        }
    }
    if minimum.zip(maximum).is_some_and(|(min, max)| min > max) {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-022",
            format!("Variable '{}' minimum exceeds maximum.", variable.id),
        ));
    }
}

fn scalar_constraint_kind(constraint: &EnrichedPresentationConstraint) -> Option<&'static str> {
    match constraint {
        EnrichedPresentationConstraint::Minimum { .. } => Some("minimum"),
        EnrichedPresentationConstraint::Maximum { .. } => Some("maximum"),
        EnrichedPresentationConstraint::Step { .. } => Some("step"),
        EnrichedPresentationConstraint::Unit { .. } => Some("unit"),
        _ => None,
    }
}

fn validate_forbidden_combinations(
    variable: &EnrichedPresentationVariable,
    combinations: &[ForbiddenResolvedCombination],
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut canonical = BTreeSet::new();
    if combinations.is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-026",
            format!("Variable '{}' has no forbidden combinations.", variable.id),
        ));
    }
    for combination in combinations {
        let mut ids = BTreeSet::new();
        let mut entries = combination
            .matches
            .iter()
            .map(|item| (item.variable_id.as_str(), item.value.as_str()))
            .collect::<Vec<_>>();
        entries.sort_unstable();
        if combination.matches.len() < 2
            || combination.matches.iter().any(|item| {
                !ids.insert(item.variable_id.as_str())
                    || variables
                        .get(item.variable_id.as_str())
                        .is_none_or(|target| !literal_matches_kind(&item.value, target.kind))
            })
            || !canonical.insert(entries)
        {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-026",
                format!(
                    "Variable '{}' has a malformed, duplicate, or missing-variable forbidden combination.",
                    variable.id
                ),
            ));
        }
    }
}

fn validate_numeric_constraint(
    variable: &EnrichedPresentationVariable,
    name: &str,
    value: Option<f64>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !is_numeric_kind(variable.kind) || value.is_none_or(|value| !value.is_finite()) {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-022",
            format!(
                "Variable '{}' {name} requires a finite numeric value and numeric kind.",
                variable.id
            ),
        ));
    }
}

fn validate_allowed_ids(
    variable: &EnrichedPresentationVariable,
    label: &str,
    allowed: &[String],
    declared: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if allowed.is_empty()
        || allowed
            .iter()
            .any(|value| !declared.contains(value.as_str()))
    {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-022",
            format!(
                "Variable '{}' has malformed or undeclared {label} constraints.",
                variable.id
            ),
        ));
    }
}

fn validate_context(
    registry: &EnrichedPresentationRegistry,
    context: SemanticResolutionContext<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !registry.modes.iter().any(|mode| mode.id == context.mode_id) {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-004",
            format!("Requested mode '{}' is not declared.", context.mode_id),
        ));
    }
    if let Some(profile) = context.capability_profile_id
        && !registry
            .capability_profiles
            .iter()
            .any(|item| item.id == profile)
    {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-007",
            format!("Requested capability profile '{profile}' is not declared."),
        ));
    }
    if let Some(surface) = context.surface_id
        && !registry.surfaces.iter().any(|item| item.id == surface)
    {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-008",
            format!("Requested surface '{surface}' is not declared."),
        ));
    }
    for variable in &registry.variables {
        if variable.allowed_scopes.is_empty() {
            continue;
        }
        match context.surface_id {
            Some(surface) if variable.allowed_scopes.iter().any(|item| item == surface) => {}
            Some(surface) => diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-019",
                format!(
                    "Variable '{}' is unavailable on surface '{surface}'.",
                    variable.id
                ),
            )),
            None => diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-019",
                format!(
                    "Variable '{}' requires an explicit surface context.",
                    variable.id
                ),
            )),
        }
    }
}

fn validate_brand_bindings(
    registry: &EnrichedPresentationRegistry,
    brand: &BrandSnapshotContract,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for item in &registry.approved_brand_overrides {
        if item.brand_snapshot_id != brand.id {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-014",
                format!(
                    "Approved override '{}' binds a different brand snapshot id.",
                    item.id
                ),
            ));
        }
        if item.brand_snapshot_version != brand.version {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-015",
                format!(
                    "Approved override '{}' binds stale brand snapshot version {}.",
                    item.id, item.brand_snapshot_version
                ),
            ));
        }
    }
    let mut expressions = Vec::new();
    for variable in &registry.variables {
        expressions.push(&variable.resolution.base);
        expressions.extend(variable.resolution.mode_overrides.values());
        expressions.extend(variable.resolution.profile_overrides.values());
    }
    for item in &registry.approved_brand_overrides {
        expressions.push(&item.brand_derived_value);
        expressions.push(&item.application_value);
    }
    for expression in expressions {
        match expression {
            ResolutionExpression::BrandColor { id }
                if !brand.colors.iter().any(|color| color.id == *id) =>
            {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-014",
                    format!(
                        "Brand color '{id}' is not present in snapshot '{}'.",
                        brand.id
                    ),
                ));
            }
            ResolutionExpression::BrandFontFamily { id }
                if !brand
                    .typography
                    .families
                    .iter()
                    .any(|family| family.id == *id) =>
            {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-014",
                    format!(
                        "Brand font family '{id}' is not present in snapshot '{}'.",
                        brand.id
                    ),
                ));
            }
            _ => {}
        }
    }
}

fn validate_resolution_cycles(
    registry: &EnrichedPresentationRegistry,
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    overrides: &BTreeMap<&str, &ApprovedBrandOverride>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut reported_layers = BTreeSet::new();
    for variable in &registry.variables {
        for (layer, use_overrides) in [("base", false), ("approved-override", true)] {
            let mut visiting = BTreeSet::new();
            if has_layer_cycle(
                variable.id.as_str(),
                variables,
                overrides,
                use_overrides,
                &mut visiting,
            ) && reported_layers.insert((variable.id.as_str(), layer))
            {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-010",
                    format!(
                        "Resolution cycle for variable '{}' in {layer} layer.",
                        variable.id
                    ),
                ));
            }
        }
    }
    let profiles = std::iter::once(None).chain(
        registry
            .capability_profiles
            .iter()
            .map(|profile| Some(profile.id.as_str())),
    );
    let contexts = registry
        .modes
        .iter()
        .flat_map(|mode| {
            profiles
                .clone()
                .map(move |profile| (mode.id.as_str(), profile))
        })
        .collect::<Vec<_>>();
    let mut reported = BTreeSet::new();
    for (mode, profile) in contexts {
        for variable in &registry.variables {
            let mut visiting = BTreeSet::new();
            if has_resolution_cycle(
                registry,
                variable.id.as_str(),
                mode,
                profile,
                variables,
                overrides,
                &mut visiting,
            ) && reported.insert((variable.id.as_str(), mode, profile))
            {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-010",
                    format!(
                        "Resolution cycle for variable '{}' in mode '{mode}' and profile '{}'.",
                        variable.id,
                        profile.unwrap_or("<none>")
                    ),
                ));
            }
        }
    }
}

fn has_layer_cycle<'a>(
    variable_id: &'a str,
    variables: &BTreeMap<&'a str, &'a EnrichedPresentationVariable>,
    overrides: &BTreeMap<&'a str, &'a ApprovedBrandOverride>,
    use_overrides: bool,
    visiting: &mut BTreeSet<&'a str>,
) -> bool {
    if !visiting.insert(variable_id) {
        return true;
    }
    let result = variables.get(variable_id).is_some_and(|variable| {
        let expression = if use_overrides {
            overrides
                .get(variable_id)
                .map_or(&variable.resolution.base, |item| &item.application_value)
        } else {
            &variable.resolution.base
        };
        matches!(expression, ResolutionExpression::Variable { id } if variables.contains_key(id.as_str()) && has_layer_cycle(id, variables, overrides, use_overrides, visiting))
    });
    visiting.remove(variable_id);
    result
}

fn has_resolution_cycle<'a>(
    registry: &'a EnrichedPresentationRegistry,
    variable_id: &'a str,
    mode: &str,
    profile: Option<&str>,
    variables: &BTreeMap<&'a str, &'a EnrichedPresentationVariable>,
    overrides: &BTreeMap<&'a str, &'a ApprovedBrandOverride>,
    visiting: &mut BTreeSet<&'a str>,
) -> bool {
    if !visiting.insert(variable_id) {
        return true;
    }
    let result = variables.get(variable_id).is_some_and(|variable| {
        let (expression, _, _) = selected_expression(registry, variable, mode, profile, overrides);
        matches!(expression, ResolutionExpression::Variable { id } if variables.contains_key(id.as_str()) && has_resolution_cycle(registry, id, mode, profile, variables, overrides, visiting))
    });
    visiting.remove(variable_id);
    result
}

fn selected_expression<'a>(
    registry: &'a EnrichedPresentationRegistry,
    variable: &'a EnrichedPresentationVariable,
    mode: &str,
    profile: Option<&str>,
    overrides: &BTreeMap<&str, &'a ApprovedBrandOverride>,
) -> (&'a ResolutionExpression, ExpressionLayer, String) {
    let mut selected = (
        &variable.resolution.base,
        ExpressionLayer::Base,
        format!("variable:{}:base", variable.id),
    );
    if let Some(item) = overrides.get(variable.id.as_str()) {
        selected = (
            &item.application_value,
            ExpressionLayer::OverrideApplication,
            format!("approved-override:{}", item.id),
        );
    }
    if let Some((declaring_mode, expression)) = inherited_mode_override(registry, variable, mode) {
        selected = (
            expression,
            ExpressionLayer::Mode,
            format!("mode:{declaring_mode}"),
        );
    }
    if let Some(profile) = profile
        && let Some(expression) = variable.resolution.profile_overrides.get(profile)
    {
        selected = (
            expression,
            ExpressionLayer::Profile,
            format!("profile:{profile}"),
        );
    }
    selected
}

fn inherited_mode_override<'a>(
    registry: &'a EnrichedPresentationRegistry,
    variable: &'a EnrichedPresentationVariable,
    mode: &str,
) -> Option<(String, &'a ResolutionExpression)> {
    let mut current = mode;
    let mut seen = BTreeSet::new();
    while seen.insert(current) {
        if let Some(expression) = variable.resolution.mode_overrides.get(current) {
            return Some((current.to_owned(), expression));
        }
        let Some(parent) = registry
            .modes
            .iter()
            .find(|item| item.id == current)
            .and_then(|item| item.extends.as_deref())
        else {
            break;
        };
        current = parent;
    }
    None
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn resolve_variable(
    registry: &EnrichedPresentationRegistry,
    brand: &BrandSnapshotContract,
    context: SemanticResolutionContext<'_>,
    variable_id: &str,
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    overrides: &BTreeMap<&str, &ApprovedBrandOverride>,
    cache: &mut BTreeMap<String, InternalResolvedValue>,
    visiting: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<InternalResolvedValue> {
    if let Some(value) = cache.get(variable_id) {
        return Some(value.clone());
    }
    if !visiting.insert(variable_id.to_owned()) {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-010",
            format!("Resolution cycle reached variable '{variable_id}'."),
        ));
        return None;
    }
    let Some(variable) = variables.get(variable_id).copied() else {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-010",
            format!("Resolution references missing variable '{variable_id}'."),
        ));
        visiting.remove(variable_id);
        return None;
    };

    let mut value = evaluate_expression(
        registry,
        brand,
        context,
        variable,
        &variable.resolution.base,
        ExpressionLayer::Base,
        format!("variable:{}:base", variable.id),
        variables,
        overrides,
        cache,
        visiting,
        diagnostics,
    );
    if let Some(item) = overrides.get(variable_id) {
        let recorded_brand = evaluate_expression(
            registry,
            brand,
            context,
            variable,
            &item.brand_derived_value,
            ExpressionLayer::OverrideBrand,
            format!("approved-override:{}:brand-derived", item.id),
            variables,
            overrides,
            cache,
            visiting,
            diagnostics,
        );
        if value.as_ref().map(|item| &item.value) != recorded_brand.as_ref().map(|item| &item.value)
        {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-013",
                format!("Approved override '{}' brandDerivedValue does not equal the resolved base brand value.", item.id),
            ));
        }
        value = replace_layer(
            value,
            evaluate_expression(
                registry,
                brand,
                context,
                variable,
                &item.application_value,
                ExpressionLayer::OverrideApplication,
                format!("approved-override:{}", item.id),
                variables,
                overrides,
                cache,
                visiting,
                diagnostics,
            ),
        );
    }
    if let Some((mode, expression)) = inherited_mode_override(registry, variable, context.mode_id) {
        value = replace_layer(
            value,
            evaluate_expression(
                registry,
                brand,
                context,
                variable,
                expression,
                ExpressionLayer::Mode,
                format!("mode:{mode}"),
                variables,
                overrides,
                cache,
                visiting,
                diagnostics,
            ),
        );
    }
    if let Some(profile) = context.capability_profile_id
        && let Some(expression) = variable.resolution.profile_overrides.get(profile)
    {
        value = replace_layer(
            value,
            evaluate_expression(
                registry,
                brand,
                context,
                variable,
                expression,
                ExpressionLayer::Profile,
                format!("profile:{profile}"),
                variables,
                overrides,
                cache,
                visiting,
                diagnostics,
            ),
        );
    }
    visiting.remove(variable_id);
    if let Some(value) = value {
        if !literal_matches_kind(&value.value, variable.kind) {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-011",
                format!(
                    "Variable '{}' resolved value '{}' is incompatible with kind '{}'.",
                    variable.id,
                    value.value,
                    kind_name(variable.kind)
                ),
            ));
        }
        cache.insert(variable_id.to_owned(), value.clone());
        Some(value)
    } else {
        None
    }
}

fn replace_layer(
    previous: Option<InternalResolvedValue>,
    next: Option<InternalResolvedValue>,
) -> Option<InternalResolvedValue> {
    match (previous, next) {
        (Some(mut previous), Some(mut next)) => {
            previous.provenance.append(&mut next.provenance);
            next.provenance = previous.provenance;
            Some(next)
        }
        (_, next) => next,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_expression(
    registry: &EnrichedPresentationRegistry,
    brand: &BrandSnapshotContract,
    context: SemanticResolutionContext<'_>,
    variable: &EnrichedPresentationVariable,
    expression: &ResolutionExpression,
    layer: ExpressionLayer,
    source: String,
    variables: &BTreeMap<&str, &EnrichedPresentationVariable>,
    overrides: &BTreeMap<&str, &ApprovedBrandOverride>,
    cache: &mut BTreeMap<String, InternalResolvedValue>,
    visiting: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<InternalResolvedValue> {
    let provenance = ResolutionProvenance {
        layer: layer_name(layer).to_owned(),
        source,
    };
    match expression {
        ResolutionExpression::Literal { value } => Some(InternalResolvedValue {
            value: value.clone(),
            provenance: vec![provenance],
            references: Vec::new(),
        }),
        ResolutionExpression::BrandColor { id } => brand
            .colors
            .iter()
            .find(|item| item.id == *id)
            .map(|item| InternalResolvedValue {
                value: item.value.clone(),
                provenance: vec![provenance],
                references: Vec::new(),
            }),
        ResolutionExpression::BrandFontFamily { id } => brand
            .typography
            .families
            .iter()
            .find(|item| item.id == *id)
            .map(|item| InternalResolvedValue {
                value: item.family.clone(),
                provenance: vec![provenance],
                references: Vec::new(),
            }),
        ResolutionExpression::Variable { id } => {
            let mut value = resolve_variable(
                registry,
                brand,
                context,
                id,
                variables,
                overrides,
                cache,
                visiting,
                diagnostics,
            )?;
            value.provenance.insert(0, provenance);
            value.references.insert(0, id.clone());
            Some(value)
        }
    }
    .or_else(|| {
        diagnostics.push(diagnostic(
            "JACQUES-SEMANTIC-014",
            format!(
                "Variable '{}' expression could not resolve its brand or variable reference.",
                variable.id
            ),
        ));
        None
    })
}

fn layer_name(layer: ExpressionLayer) -> &'static str {
    match layer {
        ExpressionLayer::Base => "base",
        ExpressionLayer::Mode => "mode",
        ExpressionLayer::Profile => "profile",
        ExpressionLayer::OverrideBrand => "approved-override-brand-derived",
        ExpressionLayer::OverrideApplication => "approved-application-override",
    }
}

#[allow(clippy::too_many_lines)]
fn validate_resolved_constraints(
    registry: &EnrichedPresentationRegistry,
    context: SemanticResolutionContext<'_>,
    values: &BTreeMap<String, InternalResolvedValue>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for variable in &registry.variables {
        let Some(resolved) = values.get(&variable.id) else {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-025",
                format!(
                    "Variable '{}' did not resolve, so its constraints cannot be proven.",
                    variable.id
                ),
            ));
            continue;
        };
        let mut minimum = None;
        let mut maximum = None;
        let mut step = None;
        let mut unit = None;
        for constraint in &variable.constraints {
            match constraint {
                EnrichedPresentationConstraint::Minimum { value } => {
                    if minimum.is_none() {
                        minimum = value.as_f64();
                    }
                }
                EnrichedPresentationConstraint::Maximum { value } => {
                    if maximum.is_none() {
                        maximum = value.as_f64();
                    }
                }
                EnrichedPresentationConstraint::Step { value } => {
                    if step.is_none() {
                        step = value.as_f64();
                    }
                }
                EnrichedPresentationConstraint::Unit { value } => {
                    if unit.is_none() {
                        unit = Some(*value);
                    }
                }
                EnrichedPresentationConstraint::EnumValues { values: allowed } => {
                    if !allowed.contains(&resolved.value) {
                        diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-025",
                            format!(
                                "Variable '{}' resolved value '{}' is not an allowed enum value.",
                                variable.id, resolved.value
                            ),
                        ));
                    }
                }
                EnrichedPresentationConstraint::References { ids } => {
                    if resolved.references.is_empty()
                        || resolved.references.iter().any(|id| !ids.contains(id))
                    {
                        diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-023",
                            format!("Variable '{}' did not resolve exclusively through its allowed references.", variable.id),
                        ));
                    }
                }
                EnrichedPresentationConstraint::Modes { allowed } => {
                    if !allowed.iter().any(|mode| mode == context.mode_id) {
                        diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-025",
                            format!(
                                "Variable '{}' is not allowed in mode '{}'.",
                                variable.id, context.mode_id
                            ),
                        ));
                    }
                }
                EnrichedPresentationConstraint::Profiles { allowed } => {
                    if context
                        .capability_profile_id
                        .is_none_or(|profile| !allowed.iter().any(|item| item == profile))
                    {
                        diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-025",
                            format!(
                                "Variable '{}' is not allowed in the selected capability profile.",
                                variable.id
                            ),
                        ));
                    }
                }
                EnrichedPresentationConstraint::Contrast {
                    foreground,
                    background,
                    minimum_ratio,
                } => {
                    let evaluated = values.get(foreground).zip(values.get(background)).and_then(
                        |(foreground, background)| {
                            Some((
                                opaque_rgb(&foreground.value)?,
                                opaque_rgb(&background.value)?,
                                minimum_ratio.as_f64()?,
                            ))
                        },
                    );
                    match evaluated {
                        Some((foreground_value, background_value, ratio))
                            if contrast_ratio(foreground_value, background_value)
                                + f64::EPSILON
                                >= ratio => {}
                        Some(_) => diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-024",
                            format!("Variable '{}' contrast requirement is not met in the resolved context.", variable.id),
                        )),
                        None => diagnostics.push(diagnostic(
                            "JACQUES-SEMANTIC-024",
                            format!("Variable '{}' contrast requirement cannot be evaluated from opaque colors.", variable.id),
                        )),
                    }
                }
                EnrichedPresentationConstraint::MutuallyExclusiveCombinations {
                    forbidden_combinations,
                } => {
                    for combination in forbidden_combinations {
                        if combination.matches.iter().all(|item| {
                            values
                                .get(&item.variable_id)
                                .is_some_and(|resolved| resolved.value == item.value)
                        }) {
                            diagnostics.push(diagnostic(
                                "JACQUES-SEMANTIC-026",
                                format!(
                                    "Variable '{}' resolved a forbidden mutually-exclusive combination.",
                                    variable.id
                                ),
                            ));
                        }
                    }
                }
            }
        }
        if let Some(recipe) = variable.recipe
            && !recipe.allowed_values().contains(&resolved.value.as_str())
        {
            diagnostics.push(diagnostic(
                "JACQUES-SEMANTIC-027",
                format!(
                    "Recipe '{}' does not support resolved value '{}' for variable '{}'.",
                    recipe.id(),
                    resolved.value,
                    variable.id
                ),
            ));
        }
        if minimum.is_some() || maximum.is_some() || step.is_some() || unit.is_some() {
            let Some((numeric, actual_unit)) = parse_numeric_value(&resolved.value) else {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-025",
                    format!(
                        "Variable '{}' has a nonnumeric constrained value '{}'.",
                        variable.id, resolved.value
                    ),
                ));
                continue;
            };
            if unit.is_some_and(|expected| actual_unit != Some(expected)) {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-025",
                    format!(
                        "Variable '{}' resolved with the wrong or missing unit.",
                        variable.id
                    ),
                ));
            }
            if minimum.is_some_and(|min| numeric < min) || maximum.is_some_and(|max| numeric > max)
            {
                diagnostics.push(diagnostic(
                    "JACQUES-SEMANTIC-022",
                    format!(
                        "Variable '{}' violates its resolved numeric range.",
                        variable.id
                    ),
                ));
            }
            if let Some(step) = step
                && step.is_finite()
                && step > 0.0
            {
                let origin = minimum.unwrap_or(0.0);
                let quotient = (numeric - origin) / step;
                if (quotient - quotient.round()).abs() > 1e-9 {
                    diagnostics.push(diagnostic(
                        "JACQUES-SEMANTIC-022",
                        format!("Variable '{}' violates its resolved step.", variable.id),
                    ));
                }
            }
        }
    }
}

fn is_numeric_kind(kind: PresentationVariableKind) -> bool {
    matches!(
        kind,
        PresentationVariableKind::Length
            | PresentationVariableKind::Number
            | PresentationVariableKind::FontSize
            | PresentationVariableKind::FontWeight
            | PresentationVariableKind::LineHeight
            | PresentationVariableKind::Duration
    )
}

fn parse_numeric_value(value: &str) -> Option<(f64, Option<PresentationUnit>)> {
    for (suffix, unit) in [
        ("percent", PresentationUnit::Percent),
        ("rem", PresentationUnit::Rem),
        ("px", PresentationUnit::Px),
        ("em", PresentationUnit::Em),
        ("ms", PresentationUnit::Ms),
        ("deg", PresentationUnit::Deg),
        ("s", PresentationUnit::S),
        ("%", PresentationUnit::Percent),
    ] {
        if let Some(number) = value.strip_suffix(suffix) {
            let parsed = number.trim().parse::<f64>().ok()?;
            return parsed.is_finite().then_some((parsed, Some(unit)));
        }
    }
    let parsed = value.trim().parse::<f64>().ok()?;
    parsed.is_finite().then_some((parsed, None))
}

fn opaque_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let value = value.strip_prefix('#')?;
    let expanded = match value.len() {
        3 => value
            .chars()
            .flat_map(|character| [character, character])
            .collect::<String>(),
        6 => value.to_owned(),
        _ => return None,
    };
    if !expanded.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u8::from_str_radix(&expanded[0..2], 16).ok()?,
        u8::from_str_radix(&expanded[2..4], 16).ok()?,
        u8::from_str_radix(&expanded[4..6], 16).ok()?,
    ))
}

fn contrast_ratio(foreground: (u8, u8, u8), background: (u8, u8, u8)) -> f64 {
    let luminance = |(red, green, blue): (u8, u8, u8)| {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    };
    let (first, second) = (luminance(foreground), luminance(background));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn diagnostic(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}
