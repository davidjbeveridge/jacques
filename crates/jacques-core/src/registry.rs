//! Pure parsing, validation, and default-mode resolution for presentation registries.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const REGISTRY_SCHEMA_VERSION: &str = "1.0";
const REGISTRY_KIND: &str = "jacques-presentation-registry";
const REGISTRY_SCHEMA: &str =
    include_str!("../../../schemas/jacques-presentation-registry.schema.json");

/// Schema version for the shared, read-only presentation inspection result.
pub const PRESENTATION_INSPECTION_SCHEMA_VERSION: &str = "jacques-presentation-inspection/v1";

/// The reason a lossless presentation-registry value patch was refused.
///
/// This intentionally remains a small, human-readable error because callers
/// must present the exact source for review rather than attempting a fallback
/// YAML rewrite.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryValuePatchError {
    message: String,
}

/// Failure while deriving or parsing a canonical presentation-registry JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PresentationRegistryProjectionError {
    /// The authored YAML did not satisfy the existing v1 registry contract.
    Validation(Box<PresentationRegistryValidation>),
    /// The closed typed registry could not be serialized as JSON.
    Serialization(String),
}

impl std::fmt::Display for PresentationRegistryProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(_) => formatter.write_str("presentation registry validation failed"),
            Self::Serialization(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for PresentationRegistryProjectionError {}

impl RegistryValuePatchError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for RegistryValuePatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RegistryValuePatchError {}

#[derive(Default)]
struct YamlPointerIndex {
    locations: BTreeMap<String, SourceLocation>,
}

impl YamlPointerIndex {
    fn build(source: &str) -> Self {
        let mut index = Self::default();
        let mut section = None;
        let mut item_index = None;
        let mut nested = None;

        for (line_index, line) in source.lines().enumerate() {
            let line_number = line_index + 1;
            let indent = line.len() - line.trim_start().len();
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let location = SourceLocation::new(line_number, indent + 1);
            index
                .locations
                .entry("/".to_owned())
                .or_insert_with(|| location.clone());

            if indent == 0 {
                if let Some(key) = yaml_key(trimmed) {
                    let pointer = format!("/{}", pointer_escape(key));
                    index.locations.insert(pointer, location);
                    section = matches!(key, "modes" | "variables").then_some(key);
                    item_index = None;
                    nested = None;
                }
                continue;
            }

            let Some(current_section) = section else {
                continue;
            };
            if indent == 2 && trimmed.starts_with("- ") {
                let next_index = item_index.map_or(0, |value| value + 1);
                item_index = Some(next_index);
                nested = None;
                let item_pointer = format!("/{current_section}/{next_index}");
                index
                    .locations
                    .insert(item_pointer.clone(), location.clone());
                if let Some(key) = yaml_key(&trimmed[2..]) {
                    index.locations.insert(
                        format!("{item_pointer}/{}", pointer_escape(key)),
                        SourceLocation::new(line_number, indent + 3),
                    );
                }
                continue;
            }
            let Some(index_value) = item_index else {
                continue;
            };
            let item_pointer = format!("/{current_section}/{index_value}");
            if indent == 4 {
                if let Some(key) = yaml_key(trimmed) {
                    let pointer = format!("{item_pointer}/{}", pointer_escape(key));
                    index.locations.insert(pointer, location);
                    nested = matches!(key, "values" | "projections").then_some(key);
                }
            } else if indent >= 6 {
                if let Some(container) = nested {
                    if let Some(key) = yaml_key(trimmed) {
                        index.locations.insert(
                            format!("{item_pointer}/{container}/{}", pointer_escape(key)),
                            location,
                        );
                    }
                }
            }
        }
        index
    }

    fn location_for(&self, pointer: &str) -> Option<SourceLocation> {
        let mut candidate = pointer;
        loop {
            if let Some(location) = self.locations.get(candidate) {
                return Some(location.clone());
            }
            let (parent, _) = candidate.rsplit_once('/')?;
            candidate = if parent.is_empty() { "/" } else { parent };
        }
    }
}

fn yaml_key(value: &str) -> Option<&str> {
    value
        .split_once(':')
        .map(|(key, _)| key.trim().trim_matches(['\'', '"']))
}

fn pointer_escape(value: &str) -> String {
    value.replace('~', "~0").replace('/', "~1")
}

/// A parsed presentation registry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationRegistry {
    /// Registry schema compatibility version.
    pub schema_version: String,
    /// Required registry kind.
    pub kind: String,
    /// Stable registry identifier.
    pub id: String,
    /// Registry release version.
    pub version: Version,
    /// Mode used for deterministic default resolution.
    pub default_mode: String,
    /// Declared presentation modes.
    pub modes: Vec<PresentationMode>,
    /// Declared semantic variables.
    pub variables: Vec<PresentationVariable>,
    /// Preserved namespaced extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// A presentation mode, optionally inheriting from one base mode.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationMode {
    /// Stable mode identifier.
    pub id: String,
    /// Optional inherited base mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// Preserved namespaced extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// A semantic presentation variable.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationVariable {
    /// Stable variable identifier.
    pub id: String,
    /// Declared variable type.
    #[serde(rename = "type")]
    pub value_type: String,
    /// Domain-oriented category used by inspection, Studio, and adapters.
    ///
    /// This is optional only for compatibility with the original v1 registry
    /// shape. Once any semantic metadata is declared, the complete metadata
    /// set is required and validated below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<PresentationDomain>,
    /// Human-readable development label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Human-readable explanation of the variable's intent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Canonical semantic kind. `type` remains the serialized v1 value type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<PresentationVariableKind>,
    /// Ownership and derivation semantics for an enriched variable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<PresentationOwnership>,
    /// Upstream semantic source for brand-derived or approved overrides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derives_from: Option<String>,
    /// Optional declared default, retained only when it agrees with the
    /// resolved default-mode value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    /// Per-mode raw values or exact `{variable.id}` aliases.
    pub values: BTreeMap<String, String>,
    /// Whether interactive editing is allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editable: Option<bool>,
    /// Whether a safe development override may be offered by Studio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editable_in_dev: Option<bool>,
    /// Surface scopes where this variable may be selected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_scopes: Vec<String>,
    /// Registry modes where this variable may be selected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_modes: Vec<String>,
    /// Stable semantic consumers affected by a change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affects: Vec<String>,
    /// A deliberately finite constraint vocabulary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<PresentationConstraint>,
    /// One preimplemented categorical recipe. It never accepts CSS or JSX.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<PresentationRecipe>,
    /// Adapter-specific projections keyed by stable identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projections: Option<BTreeMap<String, Value>>,
    /// Preserved namespaced extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

impl PresentationVariable {
    /// The effective development-editability value across the legacy and
    /// enriched spellings. A missing declaration is intentionally locked.
    #[must_use]
    pub fn is_editable_in_dev(&self) -> bool {
        self.editable_in_dev.or(self.editable).unwrap_or(false)
    }
}

/// A finite, application-facing presentation domain.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresentationDomain {
    BrandMapping,
    Canvas,
    Surface,
    Text,
    Typography,
    Layout,
    Action,
    Control,
    Field,
    Navigation,
    Panel,
    Table,
    Status,
    Overlay,
    Motion,
    Focus,
    DataVisualization,
    Environment,
}

/// The supported semantic value kinds from JACQUES specification section 21.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresentationVariableKind {
    Color,
    Length,
    Number,
    FontFamily,
    FontSize,
    FontWeight,
    LineHeight,
    Duration,
    Easing,
    Shadow,
    Enum,
    Boolean,
    IconRole,
}

/// Canonical ownership of an enriched semantic variable.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresentationOwnership {
    BrandDerived,
    ApplicationOwned,
    ApplicationOverride,
}

/// Explicit categorical recipes backed by implementations, never source code.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresentationRecipe {
    PanelSeparation,
    ToolbarCompactMode,
    FieldLabelPlacement,
    NavigationCompactMode,
    TableNarrowStrategy,
}

impl PresentationRecipe {
    /// Stable registry spelling for this closed categorical recipe.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::PanelSeparation => "panel-separation",
            Self::ToolbarCompactMode => "toolbar-compact-mode",
            Self::FieldLabelPlacement => "field-label-placement",
            Self::NavigationCompactMode => "navigation-compact-mode",
            Self::TableNarrowStrategy => "table-narrow-strategy",
        }
    }

    /// The only values this recipe may select. Recipes are categorical
    /// implementation choices, never an arbitrary source-language escape hatch.
    #[must_use]
    pub const fn allowed_values(self) -> &'static [&'static str] {
        match self {
            Self::PanelSeparation => &["border", "tonal", "raised"],
            Self::ToolbarCompactMode => &["labeled", "icon", "overflow"],
            Self::FieldLabelPlacement => &["above", "inline"],
            Self::NavigationCompactMode => &["collapsed", "drawer"],
            Self::TableNarrowStrategy => &["scroll", "summarize", "prioritize"],
        }
    }
}

/// Schema-backed, finite presentation constraint vocabulary.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PresentationConstraint {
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
}

/// Units that the initial deterministic constraint evaluator understands.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PresentationUnit {
    Px,
    Rem,
    Em,
    Percent,
    Ms,
    S,
    Deg,
}

/// Deterministic validation and resolution result for a presentation registry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PresentationRegistryValidation {
    /// Typed registry when parsing and typed decoding succeeded.
    pub registry: Option<PresentationRegistry>,
    /// Resolved variable values for the declared default mode, keyed by variable id.
    pub resolved_default_values: BTreeMap<String, String>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

/// The canonical semantic presentation inspection shared by CLI, MCP, and
/// Presentation Studio.
///
/// This is intentionally a read-only projection of the validated registry:
/// it contains the typed semantic contract and deterministic default-mode
/// resolution, but no source path, raw source, or preview-session identity.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationInspection {
    /// Stable inspection schema version.
    pub schema_version: &'static str,
    /// Whether a presentation registry was present and decoded.
    pub present: bool,
    /// Whether the decoded registry and its semantic resolution are valid.
    pub valid: bool,
    /// Typed registry when parsing and typed decoding succeeded.
    pub registry: Option<PresentationInspectionRegistry>,
    /// Sanitized semantic variables; raw per-mode values and projections are
    /// intentionally excluded from this cross-surface contract.
    pub variables: Vec<PresentationInspectionVariable>,
    /// Resolved values for the registry's declared default mode.
    pub resolved_default_values: BTreeMap<String, String>,
    /// Deterministically ordered validation diagnostics.
    pub diagnostics: ValidationReport,
}

/// Registry identity and mode graph retained by the canonical inspection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationInspectionRegistry {
    /// Stable registry identifier.
    pub id: String,
    /// Registry release version.
    pub version: String,
    /// Declared default mode.
    pub default_mode: String,
    /// Declared mode graph.
    pub modes: Vec<PresentationInspectionMode>,
}

/// Sanitized mode identity retained by the canonical inspection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationInspectionMode {
    /// Stable mode identifier.
    pub id: String,
    /// Optional inherited base mode.
    pub extends: Option<String>,
}

/// Sanitized semantic variable metadata retained by the canonical inspection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationInspectionVariable {
    /// Stable variable identifier.
    pub id: String,
    /// Declared variable type.
    #[serde(rename = "type")]
    pub value_type: String,
    /// Domain-oriented category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<PresentationDomain>,
    /// Human-readable development label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Human-readable explanation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether interactive editing is allowed.
    pub editable: bool,
    /// Registry modes where this variable may be selected.
    pub allowed_modes: Vec<String>,
    /// Surface scopes where this variable may be selected.
    pub allowed_scopes: Vec<String>,
    /// Finite semantic constraints.
    pub constraints: Vec<PresentationConstraint>,
    /// Stable semantic consumers affected by a change.
    pub affects: Vec<String>,
}

impl PresentationInspection {
    /// Creates the canonical projection of a registry validation result.
    #[must_use]
    pub fn from_validation(validation: &PresentationRegistryValidation) -> Self {
        Self {
            schema_version: PRESENTATION_INSPECTION_SCHEMA_VERSION,
            present: validation.registry.is_some(),
            valid: validation.is_valid(),
            registry: validation
                .registry
                .as_ref()
                .map(|registry| PresentationInspectionRegistry {
                    id: registry.id.clone(),
                    version: registry.version.to_string(),
                    default_mode: registry.default_mode.clone(),
                    modes: registry
                        .modes
                        .iter()
                        .map(|mode| PresentationInspectionMode {
                            id: mode.id.clone(),
                            extends: mode.extends.clone(),
                        })
                        .collect(),
                }),
            variables: validation
                .registry
                .as_ref()
                .map_or_else(Vec::new, |registry| {
                    registry
                        .variables
                        .iter()
                        .map(|variable| PresentationInspectionVariable {
                            id: variable.id.clone(),
                            value_type: variable.value_type.clone(),
                            domain: variable.domain,
                            label: variable.label.clone(),
                            description: variable.description.clone(),
                            editable: variable.is_editable_in_dev(),
                            allowed_modes: variable.allowed_modes.clone(),
                            allowed_scopes: variable.allowed_scopes.clone(),
                            constraints: variable.constraints.clone(),
                            affects: variable.affects.clone(),
                        })
                        .collect()
                }),
            resolved_default_values: validation.resolved_default_values.clone(),
            diagnostics: validation.report.clone(),
        }
    }

    /// Creates the canonical absent-registry result.
    #[must_use]
    pub fn absent() -> Self {
        Self {
            schema_version: PRESENTATION_INSPECTION_SCHEMA_VERSION,
            present: false,
            valid: false,
            registry: None,
            variables: Vec::new(),
            resolved_default_values: BTreeMap::new(),
            diagnostics: ValidationReport::new(Vec::new()),
        }
    }
}

impl PresentationRegistryValidation {
    /// Returns true only when a registry was decoded and no blocking diagnostic was found.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.registry.is_some() && self.report.is_valid()
    }
}

/// Projects a valid authored presentation-registry YAML document to canonical JSON.
///
/// # Errors
///
/// Returns the existing registry validation result for invalid YAML, or a
/// serialization failure for an unrepresentable typed registry.
pub fn project_presentation_registry_yaml(
    source: &str,
) -> Result<String, PresentationRegistryProjectionError> {
    let validation = validate_presentation_registry_yaml(source);
    if !validation.is_valid() {
        return Err(PresentationRegistryProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(registry) = validation.registry.as_ref() else {
        return Err(PresentationRegistryProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_presentation_registry_json(registry)
        .map_err(|error| PresentationRegistryProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed presentation registry as canonical, pretty JSON.
///
/// # Errors
///
/// Returns the JSON serialization error when the typed registry cannot be
/// represented as JSON.
pub fn serialize_presentation_registry_json(
    registry: &PresentationRegistry,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(registry)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid v1 presentation registry.
///
/// # Errors
///
/// Returns an error for invalid JSON, an invalid registry, or bytes that do
/// not exactly match the canonical pretty projection.
pub fn parse_canonical_presentation_registry_json(
    source: &str,
) -> Result<PresentationRegistry, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("presentation registry JSON could not be parsed: {error}"))?;
    let validation = validate_presentation_registry_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("presentation registry JSON is invalid: {messages}"));
    }
    let Some(registry) = validation.registry else {
        return Err(
            "presentation registry JSON validation did not produce a typed registry".to_owned(),
        );
    };
    let canonical = serialize_presentation_registry_json(&registry)
        .map_err(|error| format!("presentation registry JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err(
            "presentation registry JSON is valid but is not the canonical projection".to_owned(),
        );
    }
    Ok(registry)
}

/// One resolved presentation value together with the declaration path that
/// produced it.
///
/// `alias_chain` is ordered from the requested variable through any aliases to
/// the variable that supplied the literal value. `source_mode` is the mode that
/// supplied that literal after mode inheritance was applied.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPresentationValue {
    /// The variable originally requested by the caller.
    pub variable_id: String,
    /// The final resolved literal value.
    pub value: String,
    /// The inherited mode declaration that supplied the literal value.
    pub source_mode: String,
    /// The ordered variable-alias path from request to literal.
    pub alias_chain: Vec<String>,
}

/// Deterministic resolution for one requested presentation mode.
///
/// This is deliberately a pure read model. It neither creates preview state
/// nor changes the canonical registry, so every caller (CLI, MCP, Studio, and
/// an adapter) observes the same values and provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PresentationModeResolution {
    /// The requested mode identifier.
    pub mode_id: String,
    /// Resolved values keyed by requested variable identifier.
    pub values: BTreeMap<String, ResolvedPresentationValue>,
    /// Deterministically ordered resolution diagnostics.
    pub report: ValidationReport,
}

/// Explicit selection context for semantic-variable availability checks.
///
/// `resolve_presentation_mode` intentionally remains the backwards-compatible
/// raw mode resolver. Callers that select a surface scope or capability profile
/// must use this context-aware form; it refuses unavailable variables rather
/// than silently treating profile restrictions as generated styling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PresentationResolutionContext<'a> {
    /// Declared registry mode to resolve.
    pub mode_id: &'a str,
    /// Optional declared surface scope.
    pub scope_id: Option<&'a str>,
    /// Optional declared capability profile identifier.
    pub profile_id: Option<&'a str>,
}

impl PresentationModeResolution {
    /// Returns true when the requested mode and every declared variable
    /// resolved without a blocking diagnostic.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.report.is_valid()
    }
}

/// Resolves every presentation variable for one declared mode without I/O.
///
/// Callers normally obtain `registry` from
/// [`validate_presentation_registry_yaml`]. This function remains defensive
/// for independently constructed values: an unknown mode, unresolved alias,
/// cycle, or missing raw value produces a stable diagnostic instead of a
/// partial or guessed result.
#[must_use]
pub fn resolve_presentation_mode(
    registry: &PresentationRegistry,
    mode_id: &str,
) -> PresentationModeResolution {
    let mut diagnostics = Vec::new();
    let mut values = BTreeMap::new();
    let mut modes = BTreeMap::new();
    for (index, mode) in registry.modes.iter().enumerate() {
        if modes.insert(mode.id.as_str(), mode).is_some() {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-005",
                format!("Duplicate mode id '{}'.", mode.id),
                &format!("/modes/{index}/id"),
            ));
        }
    }
    let mut variables = BTreeMap::new();
    for (index, variable) in registry.variables.iter().enumerate() {
        if variables.insert(variable.id.as_str(), variable).is_some() {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-005",
                format!("Duplicate variable id '{}'.", variable.id),
                &format!("/variables/{index}/id"),
            ));
        }
    }

    if !diagnostics.is_empty() {
        return PresentationModeResolution {
            mode_id: mode_id.to_owned(),
            values,
            report: ValidationReport::new(diagnostics),
        };
    }

    if !modes.contains_key(mode_id) {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-014",
            format!("Requested presentation mode '{mode_id}' is not declared."),
            "/modes",
        ));
        return PresentationModeResolution {
            mode_id: mode_id.to_owned(),
            values,
            report: ValidationReport::new(diagnostics),
        };
    }

    for variable in &registry.variables {
        let mut visiting = BTreeSet::new();
        if let Some(mut value) = resolve_variable_with_provenance(
            registry,
            variable.id.as_str(),
            mode_id,
            &variables,
            &modes,
            &mut visiting,
            &mut diagnostics,
        ) {
            value.variable_id.clone_from(&variable.id);
            values.insert(variable.id.clone(), value);
        }
    }

    PresentationModeResolution {
        mode_id: mode_id.to_owned(),
        values,
        report: ValidationReport::new(diagnostics),
    }
}

/// Resolves a mode and enforces the supported scope, mode, and profile
/// restrictions declared by enriched variables.
#[must_use]
pub fn resolve_presentation_context(
    registry: &PresentationRegistry,
    context: PresentationResolutionContext<'_>,
) -> PresentationModeResolution {
    let mut resolution = resolve_presentation_mode(registry, context.mode_id);
    if !resolution.is_valid() {
        return resolution;
    }
    let mut diagnostics = resolution.report.diagnostics().to_vec();
    for (index, variable) in registry.variables.iter().enumerate() {
        let pointer = format!("/variables/{index}");
        if !variable.allowed_modes.is_empty()
            && !variable.allowed_modes.contains(&context.mode_id.to_owned())
        {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-026",
                format!(
                    "Variable '{}' is not available in mode '{}'.",
                    variable.id, context.mode_id
                ),
                &format!("{pointer}/allowedModes"),
            ));
        }
        if let Some(scope_id) = context.scope_id
            && !variable.allowed_scopes.is_empty()
            && !variable.allowed_scopes.contains(&scope_id.to_owned())
        {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-026",
                format!(
                    "Variable '{}' is not available in scope '{scope_id}'.",
                    variable.id
                ),
                &format!("{pointer}/allowedScopes"),
            ));
        }
        for (constraint_index, constraint) in variable.constraints.iter().enumerate() {
            let constraint_pointer = format!("{pointer}/constraints/{constraint_index}");
            match constraint {
                PresentationConstraint::Modes { allowed }
                    if !allowed.contains(&context.mode_id.to_owned()) =>
                {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-026",
                        format!(
                            "Variable '{}' is excluded by its mode restriction in '{}'.",
                            variable.id, context.mode_id
                        ),
                        &constraint_pointer,
                    ));
                }
                PresentationConstraint::Profiles { allowed } => match context.profile_id {
                    Some(profile_id) if allowed.contains(&profile_id.to_owned()) => {}
                    Some(profile_id) => diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-026",
                        format!(
                            "Variable '{}' is not available for profile '{profile_id}'.",
                            variable.id
                        ),
                        &constraint_pointer,
                    )),
                    None => diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-026",
                        format!(
                            "Variable '{}' requires an explicit allowed profile.",
                            variable.id
                        ),
                        &constraint_pointer,
                    )),
                },
                _ => {}
            }
        }
    }
    resolution.report = ValidationReport::new(diagnostics);
    resolution
}

/// Parses, validates, and resolves an in-memory presentation registry without side effects.
#[must_use]
#[allow(clippy::too_many_lines)] // Coordinates schema, typed decode, graph validation, and constraint evaluation.
pub fn validate_presentation_registry_yaml(source: &str) -> PresentationRegistryValidation {
    let locations = YamlPointerIndex::build(source);
    let raw = match super::parse_yaml_document(source) {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-REGISTRY-001",
                format!("Registry YAML could not be parsed: {error}"),
                "/",
                &locations,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-REGISTRY-002",
            "The presentation registry root must be a mapping.".to_owned(),
            "/",
            &locations,
        );
    };
    let schema_violations = registry_schema_violations(&raw);
    let mut diagnostics = Vec::new();
    validate_object_keys(
        root,
        &[
            "schemaVersion",
            "kind",
            "id",
            "version",
            "defaultMode",
            "modes",
            "variables",
        ],
        "/",
        &mut diagnostics,
    );
    validate_nested_object_keys(root, &mut diagnostics);
    let registry = match serde_json::from_value::<PresentationRegistry>(raw) {
        Ok(registry) => registry,
        Err(error) => {
            return invalid(
                "JACQUES-REGISTRY-002",
                format!("Registry fields do not match the v1 contract: {error}"),
                "/",
                &locations,
            );
        }
    };

    if registry.schema_version != REGISTRY_SCHEMA_VERSION {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-003",
            format!("Registry schemaVersion must be '{REGISTRY_SCHEMA_VERSION}'."),
            "/schemaVersion",
        ));
    }
    if registry.kind != REGISTRY_KIND {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-003",
            format!("Registry kind must be '{REGISTRY_KIND}'."),
            "/kind",
        ));
    }
    validate_identifier(&registry.id, "registry", "/id", &mut diagnostics);

    let modes = validate_modes(&registry, &mut diagnostics);
    let variables = validate_variables(&registry, &modes, &mut diagnostics);
    let mut resolved_default_values = BTreeMap::new();
    for mode in &registry.modes {
        for variable in &registry.variables {
            let mut visiting = BTreeSet::new();
            if let Some(value) = resolve_variable_with_provenance(
                &registry,
                variable.id.as_str(),
                mode.id.as_str(),
                &variables,
                &modes,
                &mut visiting,
                &mut diagnostics,
            ) {
                if mode.id == registry.default_mode {
                    resolved_default_values.insert(variable.id.clone(), value.value);
                }
            }
        }
    }

    // Constraint evaluation operates only after the underlying graph has
    // resolved. That prevents a missing alias from being misreported as a
    // failed minimum, unit, or contrast check.
    if diagnostics.is_empty() {
        validate_semantic_variables(&registry, &variables, &modes, &mut diagnostics);
    }

    if diagnostics.is_empty() {
        for (pointer, message) in schema_violations {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-013",
                format!("Registry violates its v1 JSON Schema: {message}"),
                &pointer,
            ));
        }
    }

    attach_locations(&mut diagnostics, &locations);
    PresentationRegistryValidation {
        registry: Some(registry),
        resolved_default_values,
        report: ValidationReport::new(diagnostics),
    }
}

/// Losslessly replaces one direct `variables[id].values[mode]` scalar.
///
/// The source must already be a valid registry, the named variable must be
/// explicitly editable, and the named mode must be declared directly on that
/// variable (rather than inherited). The patcher deliberately accepts only
/// the conservative block-YAML spelling it can identify byte-for-byte. It
/// never serializes the document, so comments and extensions outside the one
/// scalar remain untouched.
///
/// # Errors
///
/// Returns an error when the registry is invalid, the variable is locked or
/// missing, the value is inherited or ambiguous, the target line uses an
/// unsupported YAML construct, or the replacement would not validate.
pub fn patch_presentation_registry_value_yaml(
    source: &str,
    variable_id: &str,
    mode_id: &str,
    proposed_value: &str,
) -> Result<String, RegistryValuePatchError> {
    let validation = validate_presentation_registry_yaml(source);
    if !validation.is_valid() {
        return Err(RegistryValuePatchError::new(
            "presentation registry must validate before a lossless value patch",
        ));
    }
    let registry = validation.registry.as_ref().ok_or_else(|| {
        RegistryValuePatchError::new("presentation registry decoding was unavailable")
    })?;
    let variable = registry
        .variables
        .iter()
        .find(|variable| variable.id == variable_id)
        .ok_or_else(|| RegistryValuePatchError::new("presentation variable was not found"))?;
    if !variable.is_editable_in_dev() {
        return Err(RegistryValuePatchError::new(
            "presentation variable is not editable in development",
        ));
    }
    if !registry.modes.iter().any(|mode| mode.id == mode_id) {
        return Err(RegistryValuePatchError::new(
            "presentation mode was not declared by the registry",
        ));
    }
    if !variable.allowed_modes.is_empty()
        && !variable
            .allowed_modes
            .iter()
            .any(|allowed| allowed == mode_id)
    {
        return Err(RegistryValuePatchError::new(
            "presentation variable is not available in the requested mode",
        ));
    }
    if variable.constraints.iter().any(|constraint| {
        matches!(constraint, PresentationConstraint::Modes { allowed } if !allowed.iter().any(|allowed| allowed == mode_id))
    }) {
        return Err(RegistryValuePatchError::new(
            "presentation variable is excluded by its mode constraint",
        ));
    }
    if !variable.values.contains_key(mode_id) {
        return Err(RegistryValuePatchError::new(
            "presentation value is inherited; only a direct mode value can be patched",
        ));
    }
    if proposed_value.is_empty() || proposed_value.contains(['\n', '\r']) {
        return Err(RegistryValuePatchError::new(
            "presentation value must be a nonempty single-line scalar",
        ));
    }

    let target = locate_direct_value_scalar(source, variable_id, mode_id)?;
    let encoded = serde_json::to_string(proposed_value).map_err(|_| {
        RegistryValuePatchError::new("presentation value could not encode as a quoted YAML scalar")
    })?;
    let mut patched = String::with_capacity(source.len() + encoded.len());
    patched.push_str(&source[..target.value_start]);
    patched.push_str(&encoded);
    patched.push_str(&source[target.value_end..]);

    let patched_validation = validate_presentation_registry_yaml(&patched);
    let patched_variable = patched_validation
        .registry
        .as_ref()
        .and_then(|registry| registry.variables.iter().find(|v| v.id == variable_id));
    if !patched_validation.is_valid()
        || patched_variable.and_then(|variable| variable.values.get(mode_id))
            != Some(&proposed_value.to_owned())
    {
        return Err(RegistryValuePatchError::new(
            "replacement did not produce a valid registry with the requested direct value",
        ));
    }
    Ok(patched)
}

struct DirectScalarRange {
    value_start: usize,
    value_end: usize,
}

fn locate_direct_value_scalar(
    source: &str,
    variable_id: &str,
    mode_id: &str,
) -> Result<DirectScalarRange, RegistryValuePatchError> {
    let lines = source_line_ranges(source);
    let mut variables_sections = 0_usize;
    let mut target_variable = None;

    for (index, line) in lines.iter().enumerate() {
        if line.contents == "variables:" || line.contents.starts_with("variables: #") {
            variables_sections += 1;
            if variables_sections > 1 {
                return Err(RegistryValuePatchError::new(
                    "multiple block variables sections are unsupported",
                ));
            }
            let mut cursor = index + 1;
            while cursor < lines.len() {
                let candidate = &lines[cursor];
                if yaml_indent(candidate.contents) == 0 && !candidate.contents.trim().is_empty() {
                    break;
                }
                if yaml_indent(candidate.contents) == 2
                    && let Some(id) = candidate.contents.strip_prefix("  - id: ")
                    && id.trim() == variable_id
                    && target_variable.replace(cursor).is_some()
                {
                    return Err(RegistryValuePatchError::new(
                        "multiple direct variable declarations are unsupported",
                    ));
                }
                cursor += 1;
            }
        }
    }

    let variable_line = target_variable.ok_or_else(|| {
        RegistryValuePatchError::new(
            "target variable must use the conservative '  - id: value' block spelling",
        )
    })?;
    let mut values_line = None;
    let mut cursor = variable_line + 1;
    while cursor < lines.len() {
        let candidate = &lines[cursor];
        let indent = yaml_indent(candidate.contents);
        if indent <= 2 && !candidate.contents.trim().is_empty() {
            break;
        }
        if indent == 4
            && (candidate.contents == "    values:"
                || candidate.contents.starts_with("    values: #"))
            && values_line.replace(cursor).is_some()
        {
            return Err(RegistryValuePatchError::new(
                "multiple values mappings are unsupported",
            ));
        }
        cursor += 1;
    }
    let values_line = values_line.ok_or_else(|| {
        RegistryValuePatchError::new("target variable must use a block values mapping")
    })?;

    let mut target = None;
    cursor = values_line + 1;
    while cursor < lines.len() {
        let candidate = &lines[cursor];
        let indent = yaml_indent(candidate.contents);
        if indent <= 4 && !candidate.contents.trim().is_empty() {
            break;
        }
        if indent == 6 {
            if let Some((key, scalar_start)) =
                direct_mapping_scalar(candidate.contents, candidate.start)
            {
                if key == mode_id && target.replace((cursor, scalar_start)).is_some() {
                    return Err(RegistryValuePatchError::new(
                        "multiple direct values for the requested mode are unsupported",
                    ));
                }
            }
        }
        cursor += 1;
    }
    let (line_index, value_start) = target.ok_or_else(|| {
        RegistryValuePatchError::new("target mode must use a direct block scalar value")
    })?;
    let line = &lines[line_index];
    let value_end = scalar_value_end(&source[value_start..line.end]).ok_or_else(|| {
        RegistryValuePatchError::new("target value uses an unsupported YAML scalar")
    })?;
    Ok(DirectScalarRange {
        value_start,
        value_end: value_start + value_end,
    })
}

struct SourceLine<'a> {
    contents: &'a str,
    start: usize,
    end: usize,
}

fn source_line_ranges(source: &str) -> Vec<SourceLine<'_>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for segment in source.split_inclusive('\n') {
        let contents = segment.trim_end_matches(['\n', '\r']);
        lines.push(SourceLine {
            contents,
            start,
            end: start + contents.len(),
        });
        start += segment.len();
    }
    if start < source.len() || source.is_empty() {
        lines.push(SourceLine {
            contents: &source[start..],
            start,
            end: source.len(),
        });
    }
    lines
}

fn yaml_indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn direct_mapping_scalar(line: &str, line_start: usize) -> Option<(&str, usize)> {
    let body = line.strip_prefix("      ")?;
    let (key, remainder) = body.split_once(':')?;
    if key.is_empty() || key.contains([' ', '\t', '\'', '"']) {
        return None;
    }
    let whitespace = remainder.len() - remainder.trim_start_matches(' ').len();
    (whitespace > 0).then_some((key, line_start + 6 + key.len() + 1 + whitespace))
}

fn scalar_value_end(value_and_suffix: &str) -> Option<usize> {
    let comment_start = yaml_comment_start(value_and_suffix).unwrap_or(value_and_suffix.len());
    let value = value_and_suffix[..comment_start].trim_end();
    if value.is_empty()
        || value.starts_with(['|', '>', '&', '*', '!', '[', '{'])
        || value.contains('\t')
    {
        return None;
    }
    Some(value.len())
}

fn yaml_comment_start(value: &str) -> Option<usize> {
    let mut quoted = None;
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match (quoted, bytes[index]) {
            (None, b'\'') => quoted = Some(b'\''),
            (None, b'"') => quoted = Some(b'"'),
            (None, b'#') if index == 0 || bytes[index - 1].is_ascii_whitespace() => {
                return Some(index);
            }
            (Some(b'\''), b'\'') if bytes.get(index + 1) == Some(&b'\'') => index += 1,
            (Some(delimiter), current) if delimiter == current => quoted = None,
            _ => {}
        }
        index += 1;
    }
    quoted.is_none().then_some(value.len())
}

fn registry_schema_violations(raw: &Value) -> Vec<(String, String)> {
    let schema: Value = serde_json::from_str(REGISTRY_SCHEMA)
        .expect("the checked-in presentation registry schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in presentation registry schema must compile");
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

fn invalid(
    code: &str,
    message: String,
    pointer: &str,
    locations: &YamlPointerIndex,
) -> PresentationRegistryValidation {
    let mut diagnostic = registry_diagnostic(code, message, pointer);
    diagnostic.location = locations.location_for(pointer);
    PresentationRegistryValidation {
        registry: None,
        resolved_default_values: BTreeMap::new(),
        report: ValidationReport::new(vec![diagnostic]),
    }
}

fn validate_modes<'a>(
    registry: &'a PresentationRegistry,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<&'a str, &'a PresentationMode> {
    let mut modes = BTreeMap::new();
    for (index, mode) in registry.modes.iter().enumerate() {
        validate_identifier(&mode.id, "mode", &format!("/modes/{index}/id"), diagnostics);
        if modes.insert(mode.id.as_str(), mode).is_some() {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-005",
                format!("Duplicate mode id '{}'.", mode.id),
                &format!("/modes/{index}/id"),
            ));
        }
    }
    if !modes.contains_key(registry.default_mode.as_str()) {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-006",
            format!(
                "defaultMode '{}' is not a declared mode.",
                registry.default_mode
            ),
            "/defaultMode",
        ));
    }
    for (index, mode) in registry.modes.iter().enumerate() {
        if let Some(base) = &mode.extends {
            if !modes.contains_key(base.as_str()) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-006",
                    format!("Mode '{}' extends missing mode '{}'.", mode.id, base),
                    &format!("/modes/{index}/extends"),
                ));
            }
        }
    }
    for mode in modes.keys() {
        let mut seen = BTreeSet::new();
        let mut current = *mode;
        while let Some(base) = modes.get(current).and_then(|item| item.extends.as_deref()) {
            if !seen.insert(current) || !seen.insert(base) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-006",
                    format!("Mode inheritance contains a cycle involving '{mode}'."),
                    &mode_pointer(registry, mode, "extends"),
                ));
                break;
            }
            let Some(_) = modes.get(base) else { break };
            current = base;
        }
    }
    modes
}

fn validate_variables<'a>(
    registry: &'a PresentationRegistry,
    modes: &BTreeMap<&str, &PresentationMode>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<&'a str, &'a PresentationVariable> {
    let mut variables = BTreeMap::new();
    for (index, variable) in registry.variables.iter().enumerate() {
        validate_variable_identifier(&variable.id, &format!("/variables/{index}/id"), diagnostics);
        if variable.value_type.trim().is_empty() {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-004",
                format!("Variable '{}' must have a nonempty type.", variable.id),
                &format!("/variables/{index}/type"),
            ));
        }
        validate_variable_metadata(variable, index, modes, diagnostics);
        if variables.insert(variable.id.as_str(), variable).is_some() {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-005",
                format!("Duplicate variable id '{}'.", variable.id),
                &format!("/variables/{index}/id"),
            ));
        }
        for (mode, value) in &variable.values {
            if !modes.contains_key(mode.as_str()) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-007",
                    format!(
                        "Variable '{}' declares unknown mode '{}'.",
                        variable.id, mode
                    ),
                    &format!("/variables/{index}/values/{mode}"),
                ));
            }
            if !is_alias(value) && value.trim().is_empty() {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-010",
                    format!(
                        "Variable '{}' has an empty raw value for mode '{}'.",
                        variable.id, mode
                    ),
                    &format!("/variables/{index}/values/{mode}"),
                ));
            }
            if value.contains(['{', '}']) && !is_alias(value) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-009",
                    format!(
                        "Variable '{}' has malformed alias syntax for mode '{}'.",
                        variable.id, mode
                    ),
                    &format!("/variables/{index}/values/{mode}"),
                ));
            }
        }
        if let Some(projections) = &variable.projections {
            for projection in projections.keys() {
                if !is_identifier(projection) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-011",
                        format!(
                            "Variable '{}' has invalid projection key '{}'.",
                            variable.id, projection
                        ),
                        &format!("/variables/{index}/projections/{projection}"),
                    ));
                }
            }
        }
    }
    variables
}

#[allow(clippy::too_many_lines)] // Keeps enriched-field completeness and compatibility decisions together.
fn validate_variable_metadata(
    variable: &PresentationVariable,
    index: usize,
    modes: &BTreeMap<&str, &PresentationMode>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let pointer = format!("/variables/{index}");
    let enriched = variable.domain.is_some()
        || variable.label.is_some()
        || variable.description.is_some()
        || variable.kind.is_some()
        || variable.ownership.is_some()
        || variable.derives_from.is_some()
        || variable.default_value.is_some()
        || variable.editable_in_dev.is_some()
        || !variable.allowed_scopes.is_empty()
        || !variable.allowed_modes.is_empty()
        || !variable.affects.is_empty()
        || !variable.constraints.is_empty()
        || variable.recipe.is_some();
    if !enriched {
        return;
    }

    for (field, present) in [
        ("domain", variable.domain.is_some()),
        ("label", variable.label.is_some()),
        ("description", variable.description.is_some()),
        ("kind", variable.kind.is_some()),
        ("ownership", variable.ownership.is_some()),
        ("editableInDev", variable.editable_in_dev.is_some()),
        ("allowedScopes", !variable.allowed_scopes.is_empty()),
        ("allowedModes", !variable.allowed_modes.is_empty()),
    ] {
        if !present {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-015",
                format!(
                    "Variable '{}' declares semantic metadata, so it must also declare '{field}'.",
                    variable.id
                ),
                &format!("{pointer}/{field}"),
            ));
        }
    }
    if variable.editable.is_some() && variable.editable != variable.editable_in_dev {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-016",
            format!(
                "Variable '{}' declares conflicting legacy editable and editableInDev values.",
                variable.id
            ),
            &format!("{pointer}/editableInDev"),
        ));
    }
    if let Some(kind) = variable.kind {
        if !type_matches_kind(&variable.value_type, kind) {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-017",
                format!(
                    "Variable '{}' has type '{}' which is incompatible with semantic kind '{}'.",
                    variable.id,
                    variable.value_type,
                    kind_name(kind)
                ),
                &format!("{pointer}/type"),
            ));
        }
    }
    match variable.ownership {
        Some(PresentationOwnership::BrandDerived | PresentationOwnership::ApplicationOverride)
            if variable.derives_from.is_none() =>
        {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-018",
                format!(
                    "Variable '{}' must declare derivesFrom for its ownership class.",
                    variable.id
                ),
                &format!("{pointer}/derivesFrom"),
            ));
        }
        Some(PresentationOwnership::ApplicationOwned) if variable.derives_from.is_some() => {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-018",
                format!(
                    "Application-owned variable '{}' must not declare derivesFrom.",
                    variable.id
                ),
                &format!("{pointer}/derivesFrom"),
            ));
        }
        _ => {}
    }
    for (field, values) in [
        ("allowedScopes", &variable.allowed_scopes),
        ("allowedModes", &variable.allowed_modes),
    ] {
        for value in values {
            if !is_identifier(value) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-004",
                    format!(
                        "Variable '{}' has invalid {field} identifier '{value}'.",
                        variable.id
                    ),
                    &format!("{pointer}/{field}"),
                ));
            }
        }
    }
    for mode in &variable.allowed_modes {
        if !modes.contains_key(mode.as_str()) {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-019",
                format!(
                    "Variable '{}' allows undeclared mode '{mode}'.",
                    variable.id
                ),
                &format!("{pointer}/allowedModes"),
            ));
        }
    }
    for affect in &variable.affects {
        if !affect.split('.').all(is_identifier) {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-004",
                format!(
                    "Variable '{}' has invalid affects identifier '{affect}'.",
                    variable.id
                ),
                &format!("{pointer}/affects"),
            ));
        }
    }
}

fn type_matches_kind(value_type: &str, kind: PresentationVariableKind) -> bool {
    matches!(
        (value_type, kind),
        ("color", PresentationVariableKind::Color)
            | ("length" | "dimension", PresentationVariableKind::Length)
            | ("number", PresentationVariableKind::Number)
            | (
                "font-family" | "fontFamily",
                PresentationVariableKind::FontFamily
            )
            | ("font-size" | "fontSize", PresentationVariableKind::FontSize)
            | (
                "font-weight" | "fontWeight",
                PresentationVariableKind::FontWeight
            )
            | (
                "line-height" | "lineHeight",
                PresentationVariableKind::LineHeight
            )
            | ("duration", PresentationVariableKind::Duration)
            | ("easing", PresentationVariableKind::Easing)
            | ("shadow", PresentationVariableKind::Shadow)
            | ("enum", PresentationVariableKind::Enum)
            | ("boolean", PresentationVariableKind::Boolean)
            | ("icon-role" | "iconRole", PresentationVariableKind::IconRole)
    )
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

fn validate_semantic_variables(
    registry: &PresentationRegistry,
    variables: &BTreeMap<&str, &PresentationVariable>,
    modes: &BTreeMap<&str, &PresentationMode>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (index, variable) in registry.variables.iter().enumerate() {
        let pointer = format!("/variables/{index}");
        if let Some(default_value) = &variable.default_value {
            let resolved = resolve_presentation_mode(registry, &registry.default_mode);
            if resolved.values.get(&variable.id).map(|value| &value.value) != Some(default_value) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-020",
                    format!(
                        "Variable '{}' defaultValue must equal the resolved default-mode value.",
                        variable.id
                    ),
                    &format!("{pointer}/defaultValue"),
                ));
            }
        }
        validate_constraint_declarations(variable, index, variables, modes, diagnostics);
        if let Some(recipe) = variable.recipe {
            if variable.kind != Some(PresentationVariableKind::Enum) {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-021",
                    format!(
                        "Recipe variable '{}' must use semantic kind 'enum'.",
                        variable.id
                    ),
                    &format!("{pointer}/kind"),
                ));
            }
            for mode in &registry.modes {
                let resolved = resolve_presentation_mode(registry, &mode.id);
                if let Some(value) = resolved.values.get(&variable.id)
                    && !recipe_values(recipe).contains(&value.value.as_str())
                {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-021",
                        format!(
                            "Recipe '{}' does not support value '{}' for variable '{}' in mode '{}'.",
                            recipe_name(recipe), value.value, variable.id, mode.id
                        ),
                        &format!("{pointer}/values"),
                    ));
                }
            }
        }
    }

    for mode in &registry.modes {
        let resolution = resolve_presentation_mode(registry, &mode.id);
        for (index, variable) in registry.variables.iter().enumerate() {
            let Some(value) = resolution.values.get(&variable.id) else {
                continue;
            };
            validate_resolved_constraints(
                registry,
                variable,
                index,
                &mode.id,
                value,
                &resolution.values,
                diagnostics,
            );
        }
    }
}

fn validate_constraint_declarations(
    variable: &PresentationVariable,
    index: usize,
    variables: &BTreeMap<&str, &PresentationVariable>,
    modes: &BTreeMap<&str, &PresentationMode>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (constraint_index, constraint) in variable.constraints.iter().enumerate() {
        let pointer = format!("/variables/{index}/constraints/{constraint_index}");
        match constraint {
            PresentationConstraint::Minimum { .. }
            | PresentationConstraint::Maximum { .. }
            | PresentationConstraint::Step { .. }
            | PresentationConstraint::Unit { .. } => {
                if !is_numeric_kind(variable.kind) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-022",
                        format!(
                            "Constraint '{}' is only supported for numeric semantic kinds; '{}' is not numeric.",
                            constraint_name(constraint), variable.id
                        ),
                        &pointer,
                    ));
                }
            }
            PresentationConstraint::EnumValues { .. } => {
                if variable.kind != Some(PresentationVariableKind::Enum) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-022",
                        format!(
                            "enum-values requires semantic kind 'enum' for '{}'.",
                            variable.id
                        ),
                        &pointer,
                    ));
                }
            }
            PresentationConstraint::References { ids } => {
                for id in ids {
                    let Some(reference) = variables.get(id.as_str()) else {
                        diagnostics.push(registry_diagnostic(
                            "JACQUES-REGISTRY-023",
                            format!(
                                "Variable '{}' allows missing reference '{}'.",
                                variable.id, id
                            ),
                            &format!("{pointer}/ids"),
                        ));
                        continue;
                    };
                    if variable.kind.is_some() && variable.kind != reference.kind {
                        diagnostics.push(registry_diagnostic(
                            "JACQUES-REGISTRY-023",
                            format!(
                                "Variable '{}' reference '{}' has an incompatible semantic kind.",
                                variable.id, id
                            ),
                            &format!("{pointer}/ids"),
                        ));
                    }
                }
            }
            PresentationConstraint::Modes { allowed } => {
                for mode in allowed {
                    if !modes.contains_key(mode.as_str()) {
                        diagnostics.push(registry_diagnostic(
                            "JACQUES-REGISTRY-019",
                            format!(
                                "Variable '{}' restricts to undeclared mode '{mode}'.",
                                variable.id
                            ),
                            &format!("{pointer}/allowed"),
                        ));
                    }
                }
            }
            PresentationConstraint::Profiles { .. } => {}
            PresentationConstraint::Contrast {
                foreground,
                background,
                minimum_ratio,
            } => {
                let valid_target = |id: &str| {
                    variables.get(id).is_some_and(|candidate| {
                        candidate.kind == Some(PresentationVariableKind::Color)
                    })
                };
                if !valid_target(foreground) || !valid_target(background) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-024",
                        "Contrast constraints require declared color foreground and background variables."
                            .to_owned(),
                        &pointer,
                    ));
                }
                if minimum_ratio.as_f64().is_none_or(|ratio| ratio < 1.0) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-024",
                        "Contrast minimumRatio must be a finite number of at least 1.".to_owned(),
                        &format!("{pointer}/minimumRatio"),
                    ));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn validate_resolved_constraints(
    _registry: &PresentationRegistry,
    variable: &PresentationVariable,
    index: usize,
    mode: &str,
    value: &ResolvedPresentationValue,
    values: &BTreeMap<String, ResolvedPresentationValue>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut minimum = None;
    let mut maximum = None;
    let mut step = None;
    let mut unit = None;
    for (constraint_index, constraint) in variable.constraints.iter().enumerate() {
        let pointer = format!("/variables/{index}/constraints/{constraint_index}");
        match constraint {
            PresentationConstraint::Minimum { value } => minimum = value.as_f64(),
            PresentationConstraint::Maximum { value } => maximum = value.as_f64(),
            PresentationConstraint::Step { value } => step = value.as_f64(),
            PresentationConstraint::Unit { value } => unit = Some(*value),
            PresentationConstraint::EnumValues { values: allowed } => {
                if !allowed.contains(&value.value) {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-025",
                        format!(
                            "Variable '{}' value '{}' is not permitted by enum-values in mode '{mode}'.",
                            variable.id, value.value
                        ),
                        &format!("/variables/{index}/values"),
                    ));
                }
            }
            PresentationConstraint::References { ids } => {
                if value.alias_chain.len() > 1
                    && value
                        .alias_chain
                        .last()
                        .is_some_and(|target| !ids.contains(target))
                {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-023",
                        format!(
                            "Variable '{}' resolves through unapproved reference '{}' in mode '{mode}'.",
                            variable.id,
                            value.alias_chain.last().expect("alias chain has a last item")
                        ),
                        &format!("/variables/{index}/values"),
                    ));
                }
            }
            PresentationConstraint::Modes { allowed } => {
                if !allowed.contains(&mode.to_owned()) {
                    // The value remains resolvable for backwards compatibility;
                    // contextual resolution rejects its selection instead.
                }
            }
            PresentationConstraint::Profiles { .. } => {}
            PresentationConstraint::Contrast {
                foreground: foreground_id,
                background: background_id,
                minimum_ratio,
            } => {
                let Some(foreground) = values.get(foreground_id) else {
                    continue;
                };
                let Some(background) = values.get(background_id) else {
                    continue;
                };
                let (Some(foreground), Some(background), Some(minimum_ratio)) = (
                    opaque_rgb(&foreground.value),
                    opaque_rgb(&background.value),
                    minimum_ratio.as_f64(),
                ) else {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-024",
                        "Contrast evaluation supports only opaque #RGB or #RRGGBB resolved color values."
                            .to_owned(),
                        &pointer,
                    ));
                    continue;
                };
                if contrast_ratio(foreground, background) + f64::EPSILON < minimum_ratio {
                    diagnostics.push(registry_diagnostic(
                        "JACQUES-REGISTRY-024",
                        format!("Contrast ratio for '{foreground_id}' and '{background_id}' in mode '{mode}' is below minimumRatio {minimum_ratio}."),
                        &pointer,
                    ));
                }
            }
        }
    }
    if minimum.is_some() || maximum.is_some() || step.is_some() || unit.is_some() {
        let Some((numeric, actual_unit)) = parse_numeric_value(&value.value) else {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-025",
                format!(
                    "Variable '{}' has nonnumeric resolved value '{}' in mode '{mode}'.",
                    variable.id, value.value
                ),
                &format!("/variables/{index}/values"),
            ));
            return;
        };
        if let Some(expected_unit) = unit
            && actual_unit != Some(expected_unit)
        {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-025",
                format!(
                    "Variable '{}' must resolve with unit '{}' in mode '{mode}'.",
                    variable.id,
                    unit_name(expected_unit)
                ),
                &format!("/variables/{index}/values"),
            ));
        }
        if minimum.is_some_and(|minimum| numeric < minimum)
            || maximum.is_some_and(|maximum| numeric > maximum)
        {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-025",
                format!(
                    "Variable '{}' violates its numeric range in mode '{mode}'.",
                    variable.id
                ),
                &format!("/variables/{index}/values"),
            ));
        }
        if let Some(step) = step
            && step > 0.0
        {
            let origin = minimum.unwrap_or(0.0);
            let remainder = ((numeric - origin) / step).round();
            if ((numeric - origin) / step - remainder).abs() > 1e-9 {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-025",
                    format!(
                        "Variable '{}' violates its step in mode '{mode}'.",
                        variable.id
                    ),
                    &format!("/variables/{index}/values"),
                ));
            }
        }
    }
}

fn is_numeric_kind(kind: Option<PresentationVariableKind>) -> bool {
    matches!(
        kind,
        Some(
            PresentationVariableKind::Length
                | PresentationVariableKind::Number
                | PresentationVariableKind::FontSize
                | PresentationVariableKind::FontWeight
                | PresentationVariableKind::LineHeight
                | PresentationVariableKind::Duration
        )
    )
}

fn constraint_name(constraint: &PresentationConstraint) -> &'static str {
    match constraint {
        PresentationConstraint::Minimum { .. } => "minimum",
        PresentationConstraint::Maximum { .. } => "maximum",
        PresentationConstraint::Step { .. } => "step",
        PresentationConstraint::Unit { .. } => "unit",
        PresentationConstraint::EnumValues { .. } => "enum-values",
        PresentationConstraint::References { .. } => "references",
        PresentationConstraint::Modes { .. } => "modes",
        PresentationConstraint::Profiles { .. } => "profiles",
        PresentationConstraint::Contrast { .. } => "contrast",
    }
}

fn recipe_name(recipe: PresentationRecipe) -> &'static str {
    recipe.id()
}

fn recipe_values(recipe: PresentationRecipe) -> &'static [&'static str] {
    recipe.allowed_values()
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
            return number
                .trim()
                .parse::<f64>()
                .ok()
                .map(|number| (number, Some(unit)));
        }
    }
    value
        .trim()
        .parse::<f64>()
        .ok()
        .map(|number| (number, None))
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

fn resolve_variable_with_provenance(
    registry: &PresentationRegistry,
    variable_id: &str,
    mode_id: &str,
    variables: &BTreeMap<&str, &PresentationVariable>,
    modes: &BTreeMap<&str, &PresentationMode>,
    visiting: &mut BTreeSet<(String, String)>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ResolvedPresentationValue> {
    let key = (variable_id.to_owned(), mode_id.to_owned());
    if !visiting.insert(key.clone()) {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-009",
            format!("Variable alias cycle includes '{variable_id}' in mode '{mode_id}'."),
            &variable_pointer(registry, variable_id, "values"),
        ));
        return None;
    }
    let Some(variable) = variables.get(variable_id) else {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-009",
            format!("Alias references missing variable '{variable_id}' in mode '{mode_id}'."),
            "/variables",
        ));
        visiting.remove(&key);
        return None;
    };
    let value = effective_value(variable, mode_id, modes);
    let result = if let Some((source_mode, value)) = value {
        match alias_target(value) {
            Some(alias) if !variables.contains_key(alias) => {
                diagnostics.push(registry_diagnostic(
                    "JACQUES-REGISTRY-009",
                    format!("Variable '{variable_id}' aliases missing variable '{alias}'."),
                    &variable_pointer(registry, variable_id, &format!("values/{source_mode}")),
                ));
                None
            }
            Some(alias) => resolve_variable_with_provenance(
                registry,
                alias,
                mode_id,
                variables,
                modes,
                visiting,
                diagnostics,
            )
            .map(|mut resolved| {
                resolved.alias_chain.insert(0, variable_id.to_owned());
                resolved
            }),
            None if value.trim().is_empty() => None,
            None => Some(ResolvedPresentationValue {
                variable_id: variable_id.to_owned(),
                value: value.to_owned(),
                source_mode,
                alias_chain: vec![variable_id.to_owned()],
            }),
        }
    } else {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-008",
            format!("Variable '{variable_id}' does not resolve in mode '{mode_id}'."),
            &variable_pointer(registry, variable_id, "values"),
        ));
        None
    };
    visiting.remove(&key);
    result
}

fn effective_value<'a>(
    variable: &'a PresentationVariable,
    mode_id: &str,
    modes: &BTreeMap<&str, &PresentationMode>,
) -> Option<(String, &'a str)> {
    let mut current = mode_id;
    let mut seen = BTreeSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        if let Some(value) = variable.values.get(current) {
            return Some((current.to_owned(), value));
        }
        current = modes.get(current)?.extends.as_deref()?;
    }
}

fn alias_target(value: &str) -> Option<&str> {
    value
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
}

fn is_alias(value: &str) -> bool {
    alias_target(value).is_some()
}

fn validate_nested_object_keys(
    root: &serde_json::Map<String, Value>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(modes) = root.get("modes").and_then(Value::as_array) {
        for (index, mode) in modes.iter().enumerate() {
            if let Some(object) = mode.as_object() {
                validate_object_keys(
                    object,
                    &["id", "extends"],
                    &format!("/modes/{index}"),
                    diagnostics,
                );
            }
        }
    }
    if let Some(variables) = root.get("variables").and_then(Value::as_array) {
        for (index, variable) in variables.iter().enumerate() {
            if let Some(object) = variable.as_object() {
                validate_object_keys(
                    object,
                    &[
                        "id",
                        "type",
                        "domain",
                        "label",
                        "description",
                        "kind",
                        "ownership",
                        "derivesFrom",
                        "defaultValue",
                        "values",
                        "editable",
                        "editableInDev",
                        "allowedScopes",
                        "allowedModes",
                        "affects",
                        "constraints",
                        "recipe",
                        "projections",
                    ],
                    &format!("/variables/{index}"),
                    diagnostics,
                );
            }
        }
    }
}

fn validate_object_keys(
    object: &serde_json::Map<String, Value>,
    allowed: &[&str],
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) && !is_extension_key(key) {
            diagnostics.push(registry_diagnostic(
                "JACQUES-REGISTRY-012",
                format!("Unknown ordinary registry key '{key}'."),
                &format!("{pointer}/{key}"),
            ));
        }
    }
}

fn validate_identifier(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_identifier(value) {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-004",
            format!("Invalid {label} identifier '{value}'."),
            pointer,
        ));
    }
}

fn validate_variable_identifier(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !value.split('.').all(is_identifier) {
        diagnostics.push(registry_diagnostic(
            "JACQUES-REGISTRY-004",
            format!("Invalid variable identifier '{value}'."),
            pointer,
        ));
    }
}

fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_extension_key(value: &str) -> bool {
    let Some(suffix) = value.strip_prefix("x-") else {
        return false;
    };
    let bytes = suffix.as_bytes();
    !bytes.is_empty()
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn mode_pointer(registry: &PresentationRegistry, id: &str, field: &str) -> String {
    registry
        .modes
        .iter()
        .position(|mode| mode.id == id)
        .map_or_else(
            || "/modes".to_owned(),
            |index| format!("/modes/{index}/{field}"),
        )
}

fn variable_pointer(registry: &PresentationRegistry, id: &str, field: &str) -> String {
    registry
        .variables
        .iter()
        .position(|variable| variable.id == id)
        .map_or_else(
            || "/variables".to_owned(),
            |index| format!("/variables/{index}/{field}"),
        )
}

fn attach_locations(diagnostics: &mut [Diagnostic], locations: &YamlPointerIndex) {
    for diagnostic in diagnostics {
        if let Some(pointer) = diagnostic.pointer.as_deref() {
            diagnostic.location = locations.location_for(pointer);
        }
    }
}

fn registry_diagnostic(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "Presentation registry declarations must be unambiguous and resolvable across declared modes.",
        "Correct the value at this JSON pointer and validate the registry again.",
    )
}
