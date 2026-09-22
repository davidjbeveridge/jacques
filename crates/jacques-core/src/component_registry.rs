//! Pure validation for the authored component-contract registry.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    COMPONENT_REGISTRY_KIND, COMPONENT_REGISTRY_SCHEMA_VERSION, ComponentLayer, ComponentOwnership,
    ComponentRegistry, ComponentRegistryStatus, Diagnostic, Severity, SourceLocation,
    ValidationReport,
};
use semver::VersionReq;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-component-registry.schema.json");

/// Failure while deriving or parsing a canonical component-registry JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComponentRegistryProjectionError {
    /// The authored YAML did not satisfy the existing v1 registry contract.
    Validation(Box<ComponentRegistryValidation>),
    /// The closed typed registry could not be serialized as JSON.
    Serialization(String),
}

impl std::fmt::Display for ComponentRegistryProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(_) => formatter.write_str("component registry validation failed"),
            Self::Serialization(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ComponentRegistryProjectionError {}

/// Source locations for the deliberately small, closed v1 registry shape.
///
/// This is intentionally a pointer index rather than a "find the last key"
/// heuristic: component registries contain repeated keys and list values, so a
/// key-only lookup can point an error at a different component. The index is
/// used only for diagnostics and never parses files or follows references.
#[derive(Default)]
struct ComponentRegistryPointerIndex {
    locations: BTreeMap<String, SourceLocation>,
}

impl ComponentRegistryPointerIndex {
    #[allow(clippy::too_many_lines)]
    fn build(source: &str) -> Self {
        let mut index = Self::default();
        let mut component_index = None;
        let mut consumer_index = None;
        let mut impact_root_index = None;
        let mut in_consumers = false;
        let mut in_impact_roots = false;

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
                    index
                        .locations
                        .insert(format!("/{}", pointer_escape(key)), location);
                    if key == "components" {
                        component_index = None;
                    }
                }
                continue;
            }

            if indent == 2 && trimmed.starts_with("- ") {
                let next = component_index.map_or(0, |value| value + 1);
                component_index = Some(next);
                consumer_index = None;
                impact_root_index = None;
                in_consumers = false;
                in_impact_roots = false;
                let pointer = format!("/components/{next}");
                index.locations.insert(pointer.clone(), location.clone());
                if let Some(key) = yaml_key(&trimmed[2..]) {
                    index.locations.insert(
                        format!("{pointer}/{}", pointer_escape(key)),
                        SourceLocation::new(line_number, indent + 3),
                    );
                }
                continue;
            }

            let Some(component) = component_index else {
                continue;
            };
            let component_pointer = format!("/components/{component}");
            if indent == 4 {
                if let Some(key) = yaml_key(trimmed) {
                    index.locations.insert(
                        format!("{component_pointer}/{}", pointer_escape(key)),
                        location,
                    );
                    in_consumers = key == "consumers";
                    in_impact_roots = key == "impactRoots";
                    if in_consumers {
                        consumer_index = None;
                    }
                    if in_impact_roots {
                        impact_root_index = None;
                    }
                }
                continue;
            }
            if in_consumers && indent == 6 && trimmed.starts_with("- ") {
                let next = consumer_index.map_or(0, |value| value + 1);
                consumer_index = Some(next);
                let pointer = format!("{component_pointer}/consumers/{next}");
                index.locations.insert(pointer.clone(), location.clone());
                if let Some(key) = yaml_key(&trimmed[2..]) {
                    index.locations.insert(
                        format!("{pointer}/{}", pointer_escape(key)),
                        SourceLocation::new(line_number, indent + 3),
                    );
                }
                continue;
            }
            if in_consumers && indent == 8 {
                if let (Some(consumer), Some(key)) = (consumer_index, yaml_key(trimmed)) {
                    index.locations.insert(
                        format!(
                            "{component_pointer}/consumers/{consumer}/{}",
                            pointer_escape(key)
                        ),
                        location,
                    );
                }
                continue;
            }
            if in_impact_roots && indent == 6 && trimmed.starts_with("- ") {
                let next = impact_root_index.map_or(0, |value| value + 1);
                impact_root_index = Some(next);
                index
                    .locations
                    .insert(format!("{component_pointer}/impactRoots/{next}"), location);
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

    fn schema_location_for(&self, pointer: &str, message: &str) -> Option<SourceLocation> {
        let unexpected = message
            .split("('")
            .nth(1)
            .and_then(|value| value.split("' was unexpected)").next());
        if let Some(key) = unexpected {
            let prefix = pointer.trim_end_matches('/');
            let candidate = format!("{prefix}/{}", pointer_escape(key));
            if let Some(location) = self.locations.get(&candidate) {
                return Some(location.clone());
            }
        }
        self.location_for(pointer)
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

/// Result of validating a component registry without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentRegistryValidation {
    /// Typed registry when decoding succeeded.
    pub registry: Option<ComponentRegistry>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl ComponentRegistryValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.registry.is_some() && self.report.is_valid()
    }
}

/// Projects a valid authored component-registry YAML document to canonical JSON.
///
/// The registry projection is source-free: external component-contract content
/// remains outside this artifact's closed contract and is not opened here.
///
/// # Errors
///
/// Returns the existing registry validation result for invalid YAML, or a
/// serialization failure for an unrepresentable typed registry.
pub fn project_component_registry_yaml(
    source: &str,
) -> Result<String, ComponentRegistryProjectionError> {
    let validation = validate_component_registry_yaml(source, &BTreeMap::new());
    if !validation.is_valid() {
        return Err(ComponentRegistryProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(registry) = validation.registry.as_ref() else {
        return Err(ComponentRegistryProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_component_registry_json(registry)
        .map_err(|error| ComponentRegistryProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed component registry as canonical, pretty JSON.
///
/// # Errors
///
/// Returns the JSON serialization error when the typed registry cannot be
/// represented as JSON.
pub fn serialize_component_registry_json(
    registry: &ComponentRegistry,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(registry)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid v1 component registry.
///
/// # Errors
///
/// Returns an error for invalid JSON, an invalid registry, or bytes that do
/// not exactly match the canonical pretty projection.
pub fn parse_canonical_component_registry_json(source: &str) -> Result<ComponentRegistry, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("component registry JSON could not be parsed: {error}"))?;
    let validation = validate_component_registry_yaml(source, &BTreeMap::new());
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("component registry JSON is invalid: {messages}"));
    }
    let Some(registry) = validation.registry else {
        return Err(
            "component registry JSON validation did not produce a typed registry".to_owned(),
        );
    };
    let canonical = serialize_component_registry_json(&registry)
        .map_err(|error| format!("component registry JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err(
            "component registry JSON is valid but is not the canonical projection".to_owned(),
        );
    }
    Ok(registry)
}

/// Parses and validates an authored registry. Optional contract sources are
/// supplied by the caller; this function never opens paths or crawls a repo.
///
/// # Panics
///
/// Panics only if the checked-in registry schema is malformed, which is a
/// repository invariant covered by schema tests.
#[must_use]
pub fn validate_component_registry_yaml(
    source: &str,
    contract_sources: &BTreeMap<String, String>,
) -> ComponentRegistryValidation {
    let locations = ComponentRegistryPointerIndex::build(source);
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(
                "JACQUES-COMPONENT-REGISTRY-001",
                format!("Registry YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let mut diagnostics = Vec::new();
    let schema =
        serde_json::from_str::<Value>(SCHEMA).expect("component registry schema is valid JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("component registry schema compiles");
    for error in validator.iter_errors(&raw) {
        let pointer = if error.instance_path().to_string().is_empty() {
            "/".to_owned()
        } else {
            error.instance_path().to_string()
        };
        let message = format!("Registry does not satisfy the v1 structural contract: {error}");
        let mut diagnostic = diag("JACQUES-COMPONENT-REGISTRY-002", &message, &pointer);
        diagnostic.location = locations.schema_location_for(&pointer, &message);
        diagnostics.push(diagnostic);
    }
    let registry = match serde_json::from_value::<ComponentRegistry>(raw) {
        Ok(registry) => {
            semantics(&registry, contract_sources, &mut diagnostics);
            Some(registry)
        }
        Err(error) => {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-REGISTRY-002",
                format!("Registry fields do not match the v1 contract: {error}"),
                "/",
            ));
            None
        }
    };
    attach_locations(&mut diagnostics, &locations);
    ComponentRegistryValidation {
        registry,
        report: ValidationReport::new(diagnostics),
    }
}

#[allow(clippy::too_many_lines)]
fn semantics(
    registry: &ComponentRegistry,
    sources: &BTreeMap<String, String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if registry.schema_version != COMPONENT_REGISTRY_SCHEMA_VERSION {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-REGISTRY-003",
            "Registry schemaVersion must be 1.0.",
            "/schemaVersion",
        ));
    }
    if registry.kind != COMPONENT_REGISTRY_KIND {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-REGISTRY-003",
            "Registry kind must be jacques-component-registry.",
            "/kind",
        ));
    }
    identifier(&registry.id, "/id", diagnostics);
    if registry.components.is_empty() {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-REGISTRY-004",
            "Registry must contain at least one component.",
            "/components",
        ));
    }

    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for (index, entry) in registry.components.iter().enumerate() {
        let pointer = format!("/components/{index}");
        identifier(&entry.id, &format!("{pointer}/id"), diagnostics);
        if !ids.insert(entry.id.as_str()) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-REGISTRY-005",
                format!("Duplicate component id '{}'.", entry.id),
                &format!("{pointer}/id"),
            ));
        }
        if !safe_relative_path(&entry.contract_path) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-REGISTRY-006",
                format!("Unsafe contractPath '{}'.", entry.contract_path),
                &format!("{pointer}/contractPath"),
            ));
        }
        if !paths.insert(entry.contract_path.as_str()) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-REGISTRY-007",
                format!("Duplicate contractPath '{}'.", entry.contract_path),
                &format!("{pointer}/contractPath"),
            ));
        }
        let mut consumer_ids = BTreeSet::new();
        for (consumer_index, consumer) in entry.consumers.iter().enumerate() {
            identifier(
                &consumer.id,
                &format!("{pointer}/consumers/{consumer_index}/id"),
                diagnostics,
            );
            if !consumer_ids.insert(consumer.id.as_str()) {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-REGISTRY-008",
                    format!(
                        "Duplicate consumer id '{}' for '{}'.",
                        consumer.id, entry.id
                    ),
                    &format!("{pointer}/consumers/{consumer_index}/id"),
                ));
            }
            if VersionReq::parse(&consumer.version_requirement).is_err() {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-REGISTRY-009",
                    format!(
                        "Consumer '{}' has an invalid version requirement.",
                        consumer.id
                    ),
                    &format!("{pointer}/consumers/{consumer_index}/versionRequirement"),
                ));
            }
        }
        let mut roots = BTreeSet::new();
        for (root_index, root) in entry.impact_roots.iter().enumerate() {
            if !semantic_reference(root) {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-REGISTRY-010",
                    format!("Invalid impact root '{root}'."),
                    &format!("{pointer}/impactRoots/{root_index}"),
                ));
            }
            if !roots.insert(root.as_str()) {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-REGISTRY-011",
                    format!("Duplicate impact root '{}' for '{}'.", root, entry.id),
                    &format!("{pointer}/impactRoots/{root_index}"),
                ));
            }
        }
        if let Some(contract_source) = sources.get(&entry.contract_path) {
            let contract = crate::validate_component_contract_yaml(contract_source);
            if !contract.is_valid() {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-REGISTRY-012",
                    format!("Referenced contract '{}' is invalid.", entry.contract_path),
                    &format!("{pointer}/contractPath"),
                ));
            }
            if let Some(contract) = contract.contract {
                if contract.id != entry.id {
                    diagnostics.push(diag(
                        "JACQUES-COMPONENT-REGISTRY-013",
                        format!(
                            "Entry '{}' does not match referenced contract id '{}'.",
                            entry.id, contract.id
                        ),
                        &format!("{pointer}/id"),
                    ));
                }
                if contract.version != entry.contract_version {
                    diagnostics.push(diag(
                        "JACQUES-COMPONENT-REGISTRY-014",
                        format!(
                            "Entry '{}' contractVersion does not match referenced contract.",
                            entry.id
                        ),
                        &format!("{pointer}/contractVersion"),
                    ));
                }
                if contract.ownership != entry.ownership {
                    diagnostics.push(diag(
                        "JACQUES-COMPONENT-REGISTRY-015",
                        format!(
                            "Entry '{}' ownership does not match referenced contract.",
                            entry.id
                        ),
                        &format!("{pointer}/ownership"),
                    ));
                }
                if contract.layer != entry.layer {
                    diagnostics.push(diag(
                        "JACQUES-COMPONENT-REGISTRY-016",
                        format!(
                            "Entry '{}' layer does not match referenced contract.",
                            entry.id
                        ),
                        &format!("{pointer}/layer"),
                    ));
                }
                let contract_is_deprecated = matches!(
                    contract.deprecation.status,
                    jacques_types::DeprecationStatus::Deprecated
                );
                let status_matches_contract = match entry.status {
                    ComponentRegistryStatus::Planned | ComponentRegistryStatus::Active => {
                        !contract_is_deprecated
                    }
                    ComponentRegistryStatus::Deprecated | ComponentRegistryStatus::Retired => {
                        contract_is_deprecated
                    }
                };
                if !status_matches_contract {
                    diagnostics.push(diag(
                        "JACQUES-COMPONENT-REGISTRY-017",
                        format!(
                            "Registry status '{:?}' for '{}' is incompatible with referenced contract lifecycle; planned/active require active contracts and deprecated/retired require deprecated contracts.",
                            entry.status, entry.id
                        ),
                        &format!("{pointer}/status"),
                    ));
                }
            }
        }
        if !layer_allows(entry.ownership, entry.layer) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-REGISTRY-019",
                format!(
                    "Ownership '{:?}' is incompatible with layer '{:?}'.",
                    entry.ownership, entry.layer
                ),
                &format!("{pointer}/layer"),
            ));
        }
    }
}

fn identifier(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        || value.len() < 2
        || value.len() > 64
        || !value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-REGISTRY-018",
            format!("Invalid identifier '{value}'."),
            pointer,
        ));
    }
}

fn semantic_reference(value: &str) -> bool {
    value.split('.').all(|part| {
        part.len() >= 2
            && part.len() <= 64
            && part.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && part
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    })
}

fn safe_relative_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.starts_with('\\')
        && !value.contains('\\')
        && !value.contains(':')
        && !value.bytes().any(|c| c == 0 || c < 0x20)
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn layer_allows(ownership: ComponentOwnership, layer: ComponentLayer) -> bool {
    matches!(
        (ownership, layer),
        (
            ComponentOwnership::Shared,
            ComponentLayer::Foundation
                | ComponentLayer::LayoutPrimitive
                | ComponentLayer::InteractivePrimitive
                | ComponentLayer::ApplicationPattern
        ) | (
            ComponentOwnership::Application,
            ComponentLayer::ApplicationPattern | ComponentLayer::FeatureComponent
        ) | (
            ComponentOwnership::Feature,
            ComponentLayer::FeatureComponent
        )
    )
}

fn diag(code: &str, message: impl Into<String>, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "Component registries must preserve the closed component-contract semantics.",
        "Correct the referenced registry field and validate the component registry again.",
    )
}

fn invalid(
    code: &str,
    message: String,
    pointer: &str,
    source: &str,
) -> ComponentRegistryValidation {
    let mut diagnostic = diag(code, message, pointer);
    diagnostic.location = ComponentRegistryPointerIndex::build(source).location_for(pointer);
    ComponentRegistryValidation {
        registry: None,
        report: ValidationReport::new(vec![diagnostic]),
    }
}

fn attach_locations(diagnostics: &mut [Diagnostic], locations: &ComponentRegistryPointerIndex) {
    for item in diagnostics {
        if item.location.is_none() {
            if let Some(pointer) = item.pointer.as_deref() {
                item.location = locations.location_for(pointer);
            }
        }
    }
}
