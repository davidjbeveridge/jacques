//! Pure parsing and semantic validation for authored component contracts.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    AccessibilityRequirement, COMPONENT_CONTRACT_KIND, COMPONENT_CONTRACT_SCHEMA_VERSION_V1_0,
    COMPONENT_CONTRACT_SCHEMA_VERSION_V1_1, CapabilityProfile, CollapseStep, ComponentContract,
    ComponentControlRole, ComponentLayer, ComponentOwnership, ContentSemanticKind, ControlBoundary,
    DeprecationStatus, Diagnostic, FormApplicability, IconUsage, MotionPolicy, OverflowPolicy,
    PlatformBehaviorKind, PolicyApplicability, PolicyRequirement, Severity, SourceLocation,
    StressMode, ValidationReport,
};
use semver::VersionReq;
use serde_json::{Map, Value};

const COMPONENT_CONTRACT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-component-contract.schema.json");
const ROOT_ALLOWED: &[&str] = &[
    "schemaVersion",
    "kind",
    "id",
    "version",
    "semanticName",
    "ownership",
    "layer",
    "purpose",
    "applicationPolicy",
    "contentSlots",
    "behavior",
    "states",
    "events",
    "accessibility",
    "responsive",
    "platformBehavior",
    "fixtures",
    "presentationVariables",
    "implementations",
    "consumers",
    "deprecation",
];

/// Source locations for the closed v1 component-contract shape.
///
/// A key-only lookup is not sufficient here: every fixture has a `states`
/// key, so it can point a fixture-state diagnostic at a different fixture.
/// This deliberately indexes only the authored v1 fixture and top-level state
/// lists plus the closed v1.1 application-policy nesting required by semantic
/// validation; it is not a general YAML parser.
#[derive(Default)]
struct ComponentContractPointerIndex {
    locations: BTreeMap<String, SourceLocation>,
}

impl ComponentContractPointerIndex {
    #[allow(clippy::too_many_lines)]
    fn build(source: &str) -> Self {
        let mut index = Self::default();
        let mut fixture_index = None;
        let mut fixture_state_index = None;
        let mut state_index = None;
        let mut in_fixture_states = false;
        let mut in_fixtures = false;
        let mut in_states = false;
        let mut in_application_policy = false;
        let mut policy_section = None;
        let mut technical_detail_index = None;
        let mut in_technical_detail_slots = false;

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
                    fixture_index = None;
                    fixture_state_index = None;
                    state_index = None;
                    in_fixture_states = false;
                    in_fixtures = key == "fixtures";
                    in_states = key == "states";
                    in_application_policy = key == "applicationPolicy";
                    policy_section = None;
                    technical_detail_index = None;
                    in_technical_detail_slots = false;
                }
                continue;
            }

            if in_application_policy && indent == 2 {
                if let Some(key) = yaml_key(trimmed) {
                    policy_section = Some(key);
                    technical_detail_index = None;
                    in_technical_detail_slots = false;
                    index.locations.insert(
                        format!("/applicationPolicy/{}", pointer_escape(key)),
                        location,
                    );
                }
                continue;
            }

            if in_application_policy && indent == 4 {
                if let Some(section) = policy_section {
                    if let Some(key) = yaml_key(trimmed) {
                        index.locations.insert(
                            format!(
                                "/applicationPolicy/{}/{}",
                                pointer_escape(section),
                                pointer_escape(key)
                            ),
                            location,
                        );
                        in_technical_detail_slots =
                            section == "content" && key == "technicalDetailSlotIds";
                        technical_detail_index = None;
                    }
                }
                continue;
            }

            if in_application_policy
                && in_technical_detail_slots
                && indent == 6
                && trimmed.starts_with("- ")
            {
                let next = technical_detail_index.map_or(0, |value| value + 1);
                technical_detail_index = Some(next);
                index.locations.insert(
                    format!("/applicationPolicy/content/technicalDetailSlotIds/{next}"),
                    location,
                );
                continue;
            }

            if in_states && indent == 2 && trimmed.starts_with("- ") {
                let next = state_index.map_or(0, |value| value + 1);
                state_index = Some(next);
                let pointer = format!("/states/{next}");
                index.locations.insert(pointer.clone(), location.clone());
                if let Some(key) = yaml_key(&trimmed[2..]) {
                    index.locations.insert(
                        format!("{pointer}/{}", pointer_escape(key)),
                        SourceLocation::new(line_number, indent + 3),
                    );
                }
                continue;
            }

            if in_states && indent == 4 {
                if let Some(state) = state_index {
                    if let Some(key) = yaml_key(trimmed) {
                        index
                            .locations
                            .insert(format!("/states/{state}/{}", pointer_escape(key)), location);
                    }
                }
                continue;
            }

            if in_fixtures && indent == 2 && trimmed.starts_with("- ") {
                let next = fixture_index.map_or(0, |value| value + 1);
                fixture_index = Some(next);
                fixture_state_index = None;
                in_fixture_states = false;
                let pointer = format!("/fixtures/{next}");
                index.locations.insert(pointer.clone(), location.clone());
                if let Some(key) = yaml_key(&trimmed[2..]) {
                    index.locations.insert(
                        format!("{pointer}/{}", pointer_escape(key)),
                        SourceLocation::new(line_number, indent + 3),
                    );
                }
                continue;
            }

            let Some(fixture) = fixture_index else {
                continue;
            };
            let fixture_pointer = format!("/fixtures/{fixture}");
            if indent == 4 {
                if let Some(key) = yaml_key(trimmed) {
                    index.locations.insert(
                        format!("{fixture_pointer}/{}", pointer_escape(key)),
                        location,
                    );
                    in_fixture_states = key == "states";
                    fixture_state_index = None;
                }
                continue;
            }
            if in_fixture_states && indent == 6 && trimmed.starts_with("- ") {
                let next = fixture_state_index.map_or(0, |value| value + 1);
                fixture_state_index = Some(next);
                index
                    .locations
                    .insert(format!("{fixture_pointer}/states/{next}"), location);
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

/// Result of parsing and validating a component contract without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentContractValidation {
    /// Typed contract when YAML parsing and decoding succeeded.
    pub contract: Option<ComponentContract>,
    /// Deterministically ordered validation diagnostics.
    pub report: ValidationReport,
}

impl ComponentContractValidation {
    /// Returns true only when a contract decoded and no blocking diagnostic was found.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.contract.is_some() && self.report.is_valid()
    }
}

/// Failure while deriving a canonical component-contract JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComponentContractProjectionError {
    /// The authored YAML did not satisfy the existing component-contract contract.
    Validation(Box<ComponentContractValidation>),
    /// The closed typed contract could not be serialized as JSON.
    Serialization(String),
}

/// Projects a valid authored component-contract YAML record to canonical JSON.
///
/// The authored YAML remains authoritative. This pure projection preserves list
/// order, uses the typed contract's deterministic extension-map order, and
/// always ends in exactly one trailing newline.
///
/// # Errors
///
/// Returns the existing component-contract validation result when the authored
/// YAML is invalid. It does not write or otherwise persist the derived JSON.
pub fn project_component_contract_yaml(
    source: &str,
) -> Result<String, ComponentContractProjectionError> {
    let validation = validate_component_contract_yaml(source);
    if !validation.is_valid() {
        return Err(ComponentContractProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(contract) = validation.contract.as_ref() else {
        return Err(ComponentContractProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_component_contract_json(contract)
        .map_err(|error| ComponentContractProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed component contract as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed contract cannot be
/// represented as JSON.
pub fn serialize_component_contract_json(
    contract: &ComponentContract,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(contract)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid component contract.
///
/// This rejects non-JSON input, invalid typed/schema/semantic contracts, and
/// JSON whose bytes differ from the canonical pretty projection. It deliberately
/// reuses the authored-contract validation path rather than creating a second
/// validation vocabulary for the derived form.
///
/// # Errors
///
/// Returns a concise parse, validation, or canonicality error.
pub fn parse_canonical_component_contract_json(source: &str) -> Result<ComponentContract, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("component contract JSON could not be parsed: {error}"))?;
    let validation = validate_component_contract_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("component contract JSON is invalid: {messages}"));
    }
    let Some(contract) = validation.contract else {
        return Err(
            "component contract JSON validation did not produce a typed contract".to_owned(),
        );
    };
    let canonical = serialize_component_contract_json(&contract)
        .map_err(|error| format!("component contract JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err(
            "component contract JSON is valid but is not the canonical projection".to_owned(),
        );
    }
    Ok(contract)
}

/// Parses and validates an authored component contract from YAML.
///
/// This deliberately validates only the standalone authored contract. Adapter implementation,
/// accessibility runtime behavior, registry linkage, generation, and promotion stay outside this
/// pure core boundary.
#[must_use]
pub fn validate_component_contract_yaml(source: &str) -> ComponentContractValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-COMPONENT-001",
                format!("Component contract YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-COMPONENT-002",
            "The component contract root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };
    let mut diagnostics = Vec::new();
    validate_root(root, &mut diagnostics);
    validate_known_nested_keys(root, &mut diagnostics);
    let schema_violations = schema_violations(&raw);
    let contract = match serde_json::from_value::<ComponentContract>(raw) {
        Ok(contract) => {
            validate_semantics(&contract, &mut diagnostics);
            Some(contract)
        }
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-002",
                format!("Component contract fields do not match the v1 contract: {error}"),
                "/",
            ));
            None
        }
    };
    // Schema validation is also the authoritative structural guard for all nested extension
    // objects. Report it even when typed decoding succeeds through flattened extensions.
    for (pointer, message) in schema_violations {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-003",
            format!("Component contract violates its v1 JSON Schema: {message}"),
            &pointer,
        ));
    }
    attach_locations(&mut diagnostics, source);
    ComponentContractValidation {
        contract,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_root(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    const REQUIRED: &[&str] = &[
        "schemaVersion",
        "kind",
        "id",
        "version",
        "semanticName",
        "ownership",
        "layer",
        "purpose",
        "contentSlots",
        "behavior",
        "states",
        "events",
        "accessibility",
        "responsive",
        "platformBehavior",
        "fixtures",
        "presentationVariables",
        "implementations",
        "consumers",
        "deprecation",
    ];
    for key in REQUIRED {
        if !root.contains_key(*key) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-004",
                format!("Component contract requires a '{key}' field."),
                &format!("/{key}"),
            ));
        }
    }
    keys(root, ROOT_ALLOWED, "/", diagnostics);
}

fn validate_known_nested_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    object(
        root,
        "behavior",
        &["variants", "sizes", "polymorphism"],
        diagnostics,
    );
    if let Some(policy) = root.get("applicationPolicy").and_then(Value::as_object) {
        keys(
            policy,
            &["ruleSet", "control", "content", "form", "visual"],
            "/applicationPolicy",
            diagnostics,
        );
        object(
            policy,
            "control",
            &[
                "applicability",
                "role",
                "boundary",
                "icon",
                "visibleText",
                "accessibleName",
                "pointerTooltip",
            ],
            diagnostics,
        );
        object(
            policy,
            "content",
            &[
                "source",
                "ordinaryRawOutput",
                "essentialCssGeneratedText",
                "technicalDetailSlotIds",
            ],
            diagnostics,
        );
        object(
            policy,
            "form",
            &["applicability", "labelSlotId", "errorSlotId"],
            diagnostics,
        );
        object(policy, "visual", &["motion", "colorStatus"], diagnostics);
    }
    object(root, "accessibility", &["requirements"], diagnostics);
    object(
        root,
        "responsive",
        &["capabilityProfiles", "collapseOrder"],
        diagnostics,
    );
    object(
        root,
        "deprecation",
        &["status", "replacement", "message"],
        diagnostics,
    );
    list(
        root,
        "contentSlots",
        &[
            "id",
            "semanticKind",
            "required",
            "overflowPolicy",
            "maxLines",
        ],
        diagnostics,
    );
    list(root, "states", &["id", "kind"], diagnostics);
    list(root, "events", &["id", "intent"], diagnostics);
    list(
        root,
        "platformBehavior",
        &["platform", "behaviors"],
        diagnostics,
    );
    list(
        root,
        "fixtures",
        &["id", "stressModes", "states"],
        diagnostics,
    );
    list(
        root,
        "implementations",
        &["surfaceId", "status"],
        diagnostics,
    );
    list(
        root,
        "consumers",
        &["id", "versionRequirement"],
        diagnostics,
    );
}

fn object(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(value) = root.get(name).and_then(Value::as_object) {
        keys(value, allowed, &format!("/{name}"), diagnostics);
    }
}
fn list(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(values) = root.get(name).and_then(Value::as_array) {
        for (index, value) in values.iter().enumerate() {
            if let Some(value) = value.as_object() {
                keys(value, allowed, &format!("/{name}/{index}"), diagnostics);
            }
        }
    }
}
fn keys(
    object: &Map<String, Value>,
    allowed: &[&str],
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) && !is_extension_key(key) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-005",
                format!("Unknown ordinary component-contract key '{key}'."),
                &format!("{pointer}/{key}"),
            ));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_semantics(contract: &ComponentContract, diagnostics: &mut Vec<Diagnostic>) {
    if !matches!(
        contract.schema_version.as_str(),
        COMPONENT_CONTRACT_SCHEMA_VERSION_V1_0 | COMPONENT_CONTRACT_SCHEMA_VERSION_V1_1
    ) {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            "schemaVersion must be '1.0' or '1.1'.".to_owned(),
            "/schemaVersion",
        ));
    }
    match (
        contract.schema_version.as_str(),
        &contract.application_policy,
    ) {
        (COMPONENT_CONTRACT_SCHEMA_VERSION_V1_0, Some(_)) => diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            "schemaVersion '1.0' must not declare applicationPolicy.".to_owned(),
            "/applicationPolicy",
        )),
        (COMPONENT_CONTRACT_SCHEMA_VERSION_V1_1, None) => diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            "schemaVersion '1.1' requires applicationPolicy.".to_owned(),
            "/applicationPolicy",
        )),
        _ => {}
    }
    if contract.kind != COMPONENT_CONTRACT_KIND {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            format!("kind must be '{COMPONENT_CONTRACT_KIND}'."),
            "/kind",
        ));
    }
    identifier(&contract.id, "component", "/id", diagnostics);
    if contract.semantic_name.trim().is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            "semanticName must not be empty.".to_owned(),
            "/semanticName",
        ));
    }
    if contract.purpose.trim().is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            "purpose must not be empty.".to_owned(),
            "/purpose",
        ));
    }
    if !layer_allows(contract.ownership, contract.layer) {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-007",
            format!(
                "Ownership '{:?}' is not coherent with layer '{:?}'.",
                contract.ownership, contract.layer
            ),
            "/ownership",
        ));
    }

    unique(
        contract.content_slots.iter().map(|x| x.id.as_str()),
        "content slot",
        "/contentSlots",
        diagnostics,
    );
    for (i, slot) in contract.content_slots.iter().enumerate() {
        identifier(
            &slot.id,
            "content slot",
            &format!("/contentSlots/{i}/id"),
            diagnostics,
        );
        match (slot.overflow_policy, slot.max_lines) {
            (OverflowPolicy::TruncateLines, Some(lines)) if lines > 0 => {}
            (OverflowPolicy::TruncateLines, _) => diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-014",
                format!(
                    "Content slot '{}' uses truncate-lines and requires a positive maxLines.",
                    slot.id
                ),
                &format!("/contentSlots/{i}/maxLines"),
            )),
            (_, Some(_)) => diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-014",
                format!(
                    "Content slot '{}' may only declare maxLines with truncate-lines.",
                    slot.id
                ),
                &format!("/contentSlots/{i}/maxLines"),
            )),
            (_, None) => {}
        }
    }
    unique(
        contract.states.iter().map(|x| x.id.as_str()),
        "state",
        "/states",
        diagnostics,
    );
    for (i, state) in contract.states.iter().enumerate() {
        identifier(&state.id, "state", &format!("/states/{i}/id"), diagnostics);
    }
    unique(
        contract.events.iter().map(|x| x.id.as_str()),
        "event",
        "/events",
        diagnostics,
    );
    for (i, event) in contract.events.iter().enumerate() {
        identifier(&event.id, "event", &format!("/events/{i}/id"), diagnostics);
        if event.intent.trim().is_empty() {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-006",
                "event intent must not be empty.".to_owned(),
                &format!("/events/{i}/intent"),
            ));
        }
    }
    unique(
        contract.behavior.variants.iter().map(|x| format!("{x:?}")),
        "behavior variant",
        "/behavior/variants",
        diagnostics,
    );
    unique(
        contract.behavior.sizes.iter().map(|x| format!("{x:?}")),
        "behavior size",
        "/behavior/sizes",
        diagnostics,
    );
    unique(
        contract
            .accessibility
            .requirements
            .iter()
            .map(|x| format!("{x:?}")),
        "accessibility requirement",
        "/accessibility/requirements",
        diagnostics,
    );
    unique(
        contract
            .responsive
            .capability_profiles
            .iter()
            .map(|x| format!("{x:?}")),
        "capability profile",
        "/responsive/capabilityProfiles",
        diagnostics,
    );
    unique(
        contract
            .responsive
            .collapse_order
            .iter()
            .map(|x| format!("{x:?}")),
        "collapse step",
        "/responsive/collapseOrder",
        diagnostics,
    );
    if contract
        .responsive
        .capability_profiles
        .iter()
        .any(|profile| {
            matches!(
                profile,
                CapabilityProfile::Compact | CapabilityProfile::Companion
            )
        })
    {
        const REQUIRED_PRESERVATION_INTENTS: &[CollapseStep] = &[
            CollapseStep::PreservePrimaryContent,
            CollapseStep::PreserveCriticalContext,
            CollapseStep::PreservePrimaryAction,
            CollapseStep::PreserveAccessibleNames,
        ];
        let collapse_order = &contract.responsive.collapse_order;
        if REQUIRED_PRESERVATION_INTENTS
            .iter()
            .any(|required| !collapse_order.contains(required))
        {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-016",
                "Compact or companion responsive profiles require all four preservation intents in collapseOrder.".to_owned(),
                "/responsive/collapseOrder",
            ));
        }
    }
    let collapse_order = &contract.responsive.collapse_order;
    if let Some((previous, current)) = collapse_order.windows(2).find_map(|pair| {
        (collapse_step_rank(pair[0]) > collapse_step_rank(pair[1])).then_some((pair[0], pair[1]))
    }) {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-018",
            format!(
                "Responsive collapseOrder must be a strictly increasing subsequence of the canonical collapse sequence: '{}' appears before '{}'.",
                collapse_step_name(previous),
                collapse_step_name(current),
            ),
            "/responsive/collapseOrder",
        ));
    }
    unique(
        contract
            .platform_behavior
            .iter()
            .map(|x| format!("{:?}", x.platform)),
        "platform",
        "/platformBehavior",
        diagnostics,
    );
    for (i, platform_behavior) in contract.platform_behavior.iter().enumerate() {
        let missing = platform_behavior
            .behaviors
            .iter()
            .flat_map(|behavior| platform_behavior_prerequisites(*behavior))
            .filter(|requirement| !contract.accessibility.requirements.contains(requirement))
            .map(|requirement| accessibility_requirement_name(*requirement))
            .collect::<BTreeSet<_>>();
        if !missing.is_empty() {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-017",
                format!(
                    "Platform '{:?}' declares behavior prerequisites that are missing from accessibility.requirements: {}.",
                    platform_behavior.platform,
                    missing.into_iter().collect::<Vec<_>>().join(", ")
                ),
                &format!("/platformBehavior/{i}/behaviors"),
            ));
        }
    }
    unique(
        contract.fixtures.iter().map(|x| x.id.as_str()),
        "fixture",
        "/fixtures",
        diagnostics,
    );
    let states = contract
        .states
        .iter()
        .map(|x| x.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut covered = BTreeSet::new();
    for (i, fixture) in contract.fixtures.iter().enumerate() {
        identifier(
            &fixture.id,
            "fixture",
            &format!("/fixtures/{i}/id"),
            diagnostics,
        );
        for (j, state) in fixture.states.iter().enumerate() {
            if states.contains(state.as_str()) {
                covered.insert(state.as_str());
            } else {
                diagnostics.push(diagnostic(
                    "JACQUES-COMPONENT-009",
                    format!(
                        "Fixture '{}' references undeclared state '{state}'.",
                        fixture.id
                    ),
                    &format!("/fixtures/{i}/states/{j}"),
                ));
            }
        }
    }
    let covered_stress_modes = contract
        .fixtures
        .iter()
        .flat_map(|fixture| fixture.stress_modes.iter())
        .copied()
        .collect::<BTreeSet<_>>();
    for mode in REQUIRED_STRESS_MODES {
        if !covered_stress_modes.contains(&mode) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-015",
                format!("Required dynamic-text stress mode '{mode:?}' has no fixture coverage."),
                "/fixtures",
            ));
        }
    }
    for (i, state) in contract.states.iter().enumerate() {
        if !covered.contains(state.id.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-010",
                format!("State '{}' has no fixture coverage.", state.id),
                &format!("/states/{i}/id"),
            ));
        }
    }
    for (i, id) in contract.presentation_variables.iter().enumerate() {
        if !semantic_identifier(id) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-011",
                format!("Invalid semantic presentation variable id '{id}'."),
                &format!("/presentationVariables/{i}"),
            ));
        }
    }
    unique(
        contract.presentation_variables.iter().map(String::as_str),
        "presentation variable",
        "/presentationVariables",
        diagnostics,
    );
    unique(
        contract
            .implementations
            .iter()
            .map(|x| x.surface_id.as_str()),
        "implementation surface",
        "/implementations",
        diagnostics,
    );
    for (i, item) in contract.implementations.iter().enumerate() {
        identifier(
            &item.surface_id,
            "implementation surface",
            &format!("/implementations/{i}/surfaceId"),
            diagnostics,
        );
    }
    unique(
        contract.consumers.iter().map(|x| x.id.as_str()),
        "consumer",
        "/consumers",
        diagnostics,
    );
    for (i, consumer) in contract.consumers.iter().enumerate() {
        identifier(
            &consumer.id,
            "consumer",
            &format!("/consumers/{i}/id"),
            diagnostics,
        );
        if VersionReq::parse(&consumer.version_requirement).is_err() {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-012",
                format!(
                    "Consumer '{}' has an invalid semver requirement '{}'.",
                    consumer.id, consumer.version_requirement
                ),
                &format!("/consumers/{i}/versionRequirement"),
            ));
        }
    }
    match contract.deprecation.status {
        DeprecationStatus::Active
            if contract.deprecation.replacement.is_some()
                || contract.deprecation.message.is_some() =>
        {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-013",
                "An active component must not declare a deprecation replacement or message."
                    .to_owned(),
                "/deprecation",
            ));
        }
        DeprecationStatus::Deprecated => {
            let replacement = contract
                .deprecation
                .replacement
                .as_deref()
                .filter(|x| !x.trim().is_empty());
            let message = contract
                .deprecation
                .message
                .as_deref()
                .filter(|x| !x.trim().is_empty());
            if replacement.is_none() || message.is_none() {
                diagnostics.push(diagnostic("JACQUES-COMPONENT-013", "A deprecated component requires both a replacement and a nonempty migration message.".to_owned(), "/deprecation"));
            }
            if replacement == Some(contract.id.as_str()) {
                diagnostics.push(diagnostic(
                    "JACQUES-COMPONENT-013",
                    "A deprecated component cannot replace itself.".to_owned(),
                    "/deprecation/replacement",
                ));
            }
        }
        DeprecationStatus::Active => {}
    }

    if let Some(policy) = &contract.application_policy {
        validate_application_policy(contract, policy, diagnostics);
    }
}

#[allow(clippy::too_many_lines)]
fn validate_application_policy(
    contract: &ComponentContract,
    policy: &jacques_types::ComponentApplicationPolicy,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let control = &policy.control;
    if control.applicability == PolicyApplicability::Applicable {
        if control.accessible_name != PolicyRequirement::Required {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-021",
                "An applicable control requires an accessible name declaration.".to_owned(),
                "/applicationPolicy/control/accessibleName",
            ));
        }
        if matches!(control.icon, IconUsage::None | IconUsage::Supplemental)
            && control.visible_text != PolicyRequirement::Required
        {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-021",
                "A non-icon-only control requires visible text.".to_owned(),
                "/applicationPolicy/control/visibleText",
            ));
        }
        if let (Some(role), Some(boundary)) = (control.role, control.boundary) {
            let native_required = matches!(
                role,
                ComponentControlRole::Button
                    | ComponentControlRole::Link
                    | ComponentControlRole::TextField
                    | ComponentControlRole::TextAreaField
                    | ComponentControlRole::SelectField
                    | ComponentControlRole::Checkbox
                    | ComponentControlRole::RadioGroup
                    | ComponentControlRole::Disclosure
                    | ComponentControlRole::Status
                    | ComponentControlRole::TechnicalDetails
            );
            if native_required && boundary != ControlBoundary::NativeFirst {
                diagnostics.push(diagnostic(
                    "JACQUES-COMPONENT-020",
                    "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.".to_owned(),
                    "/applicationPolicy/control/boundary",
                ));
            }
            let private_headless_required = matches!(
                role,
                ComponentControlRole::ComboboxField
                    | ComponentControlRole::Switch
                    | ComponentControlRole::Dialog
                    | ComponentControlRole::AlertDialog
                    | ComponentControlRole::Menu
                    | ComponentControlRole::Popover
                    | ComponentControlRole::Tooltip
                    | ComponentControlRole::Tabs
                    | ComponentControlRole::Toast
            );
            if private_headless_required && boundary != ControlBoundary::PrivateHeadlessWrapper {
                diagnostics.push(diagnostic(
                    "JACQUES-COMPONENT-020",
                    "This composite control role requires the authored private-headless-wrapper boundary."
                        .to_owned(),
                    "/applicationPolicy/control/boundary",
                ));
            }
        }
    }
    if control.icon == IconUsage::IconOnly
        && !(control.visible_text == PolicyRequirement::NotApplicable
            && control.accessible_name == PolicyRequirement::Required
            && control.pointer_tooltip == PolicyRequirement::Required)
    {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-021",
            "An icon-only control requires no visible text plus required accessible name and pointer tooltip declarations.".to_owned(),
            "/applicationPolicy/control/icon",
        ));
    }
    let slots = contract
        .content_slots
        .iter()
        .map(|slot| (slot.id.as_str(), slot.semantic_kind))
        .collect::<BTreeMap<_, _>>();
    if !policy.content.technical_detail_slot_ids.is_empty()
        && control.role != Some(ComponentControlRole::TechnicalDetails)
    {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-025",
            "Technical detail slots require the explicit technical-details control role."
                .to_owned(),
            "/applicationPolicy/control/role",
        ));
    }
    for (index, id) in policy.content.technical_detail_slot_ids.iter().enumerate() {
        if !slots.contains_key(id.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-022",
                format!("technicalDetailSlotIds references undeclared content slot '{id}'."),
                &format!("/applicationPolicy/content/technicalDetailSlotIds/{index}"),
            ));
        }
    }

    if policy.form.applicability != FormApplicability::NotApplicable {
        let label = policy
            .form
            .label_slot_id
            .as_deref()
            .and_then(|id| slots.get(id))
            .is_some_and(|kind| {
                matches!(
                    kind,
                    ContentSemanticKind::Label | ContentSemanticKind::Title
                )
            });
        let error = policy
            .form
            .error_slot_id
            .as_deref()
            .and_then(|id| slots.get(id))
            .is_some_and(|kind| *kind == ContentSemanticKind::ErrorExplanation);
        let accessibility = &contract.accessibility.requirements;
        let required_accessibility = [
            AccessibilityRequirement::KeyboardNavigation,
            AccessibilityRequirement::VisibleFocus,
            AccessibilityRequirement::CorrectSemantics,
            AccessibilityRequirement::ProgrammaticLabels,
            AccessibilityRequirement::AccessibleErrors,
        ];
        let form_accessibility = required_accessibility
            .iter()
            .all(|requirement| accessibility.contains(requirement));
        let recoverable_error = contract
            .states
            .iter()
            .any(|state| state.kind == jacques_types::ComponentStateKind::RecoverableError);
        if !(label && error && form_accessibility && recoverable_error) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-023",
                "Applicable form policy requires label and error-explanation slot links, keyboard and focus obligations, semantic and programmatic labels, accessible errors, and a recoverable-error state.".to_owned(),
                "/applicationPolicy/form/applicability",
            ));
        }
    }
    let accessibility = &contract.accessibility.requirements;
    if policy.visual.motion == MotionPolicy::Meaningful
        && !accessibility.contains(&AccessibilityRequirement::ReducedMotion)
    {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-024",
            "Meaningful motion requires reduced-motion support.".to_owned(),
            "/applicationPolicy/visual/motion",
        ));
    }
    if policy.visual.color_status == jacques_types::ColorStatusPolicy::NonColorCueRequired
        && !accessibility.contains(&AccessibilityRequirement::NonColorStatusCommunication)
    {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-026",
            "Color-status cues require non-color status communication.".to_owned(),
            "/applicationPolicy/visual/colorStatus",
        ));
    }
}

fn platform_behavior_prerequisites(
    behavior: PlatformBehaviorKind,
) -> &'static [AccessibilityRequirement] {
    match behavior {
        PlatformBehaviorKind::NativeFocus => &[
            AccessibilityRequirement::KeyboardNavigation,
            AccessibilityRequirement::VisibleFocus,
        ],
        PlatformBehaviorKind::NativeDismissal => &[AccessibilityRequirement::EscapeAndDismissal],
        PlatformBehaviorKind::NativeTextScaling => &[AccessibilityRequirement::ZoomAndTextResizing],
        PlatformBehaviorKind::NativeAccessibility => &[
            AccessibilityRequirement::CorrectSemantics,
            AccessibilityRequirement::ProgrammaticLabels,
        ],
        PlatformBehaviorKind::NativeSizeClass => &[],
    }
}

fn accessibility_requirement_name(requirement: AccessibilityRequirement) -> &'static str {
    match requirement {
        AccessibilityRequirement::KeyboardNavigation => "keyboard-navigation",
        AccessibilityRequirement::VisibleFocus => "visible-focus",
        AccessibilityRequirement::CorrectSemantics => "correct-semantics",
        AccessibilityRequirement::ProgrammaticLabels => "programmatic-labels",
        AccessibilityRequirement::EscapeAndDismissal => "escape-and-dismissal",
        AccessibilityRequirement::ZoomAndTextResizing => "zoom-and-text-resizing",
        _ => unreachable!("only platform behavior prerequisites are named here"),
    }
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
fn unique<I, S>(values: I, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut seen = BTreeSet::new();
    for value in values {
        let value = value.as_ref();
        if !seen.insert(value.to_owned()) {
            diagnostics.push(diagnostic(
                "JACQUES-COMPONENT-008",
                format!("Duplicate {label} '{value}'."),
                pointer,
            ));
        }
    }
}
fn identifier(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_identifier(value) {
        diagnostics.push(diagnostic(
            "JACQUES-COMPONENT-006",
            format!("Invalid {label} identifier '{value}'."),
            pointer,
        ));
    }
}
fn semantic_identifier(value: &str) -> bool {
    value.split('.').all(is_identifier)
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
    value.strip_prefix("x-").is_some_and(|suffix| {
        !suffix.is_empty()
            && suffix
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_lowercase)
            && suffix
                .as_bytes()
                .iter()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    })
}

const REQUIRED_STRESS_MODES: [StressMode; 12] = [
    StressMode::Empty,
    StressMode::Normal,
    StressMode::Long,
    StressMode::UnbrokenLong,
    StressMode::Missing,
    StressMode::LargePositive,
    StressMode::LargeNegative,
    StressMode::Zero,
    StressMode::LongDecimal,
    StressMode::PseudoLocalized,
    StressMode::UnusualPunctuation,
    StressMode::LongWord,
];

fn schema_violations(raw: &Value) -> Vec<(String, String)> {
    let schema: Value = serde_json::from_str(COMPONENT_CONTRACT_SCHEMA)
        .expect("checked-in component schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in component schema must compile");
    let mut values = validator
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
    values.sort_unstable();
    values
}
fn invalid(
    code: &str,
    message: String,
    pointer: &str,
    source: &str,
) -> ComponentContractValidation {
    let mut item = diagnostic(code, message, pointer);
    let locations = ComponentContractPointerIndex::build(source);
    item.location = location_for(source, pointer, &locations);
    ComponentContractValidation {
        contract: None,
        report: ValidationReport::new(vec![item]),
    }
}
fn diagnostic(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "Component contracts must express closed, portable user-facing semantics.",
        "Correct the value at this JSON pointer and validate the component contract again.",
    )
}

fn collapse_step_rank(step: CollapseStep) -> usize {
    match step {
        CollapseStep::RemoveDecoration => 0,
        CollapseStep::ReduceNonessentialMetadata => 1,
        CollapseStep::UseApprovedShortLabels => 2,
        CollapseStep::MoveInfrequentActionsToOverflow => 3,
        CollapseStep::RecomposeMultiColumnLayouts => 4,
        CollapseStep::ReduceDensityWithinApprovedLimits => 5,
        CollapseStep::PreservePrimaryContent => 6,
        CollapseStep::PreserveCriticalContext => 7,
        CollapseStep::PreservePrimaryAction => 8,
        CollapseStep::PreserveAccessibleNames => 9,
    }
}

fn collapse_step_name(step: CollapseStep) -> &'static str {
    match step {
        CollapseStep::RemoveDecoration => "remove-decoration",
        CollapseStep::ReduceNonessentialMetadata => "reduce-nonessential-metadata",
        CollapseStep::UseApprovedShortLabels => "use-approved-short-labels",
        CollapseStep::MoveInfrequentActionsToOverflow => "move-infrequent-actions-to-overflow",
        CollapseStep::RecomposeMultiColumnLayouts => "recompose-multi-column-layouts",
        CollapseStep::ReduceDensityWithinApprovedLimits => "reduce-density-within-approved-limits",
        CollapseStep::PreservePrimaryContent => "preserve-primary-content",
        CollapseStep::PreserveCriticalContext => "preserve-critical-context",
        CollapseStep::PreservePrimaryAction => "preserve-primary-action",
        CollapseStep::PreserveAccessibleNames => "preserve-accessible-names",
    }
}

fn attach_locations(diagnostics: &mut [Diagnostic], source: &str) {
    let locations = ComponentContractPointerIndex::build(source);
    for item in diagnostics {
        if let Some(pointer) = item.pointer.as_deref() {
            item.location = location_for(source, pointer, &locations);
        }
    }
}

/// Locates only the fixture-list and top-level state-list paths that require a
/// pointer index, retaining the established key lookup for every other closed
/// v1 contract path.
fn location_for(
    source: &str,
    pointer: &str,
    locations: &ComponentContractPointerIndex,
) -> Option<SourceLocation> {
    if pointer == "/applicationPolicy"
        || pointer.starts_with("/applicationPolicy/")
        || pointer == "/fixtures"
        || pointer.starts_with("/fixtures/")
        || pointer == "/states"
        || pointer.starts_with("/states/")
    {
        return locations.location_for(pointer);
    }

    let key = pointer
        .rsplit('/')
        .next()?
        .replace("~1", "/")
        .replace("~0", "~");
    if key.is_empty() {
        return source
            .lines()
            .position(|line| !line.trim().is_empty())
            .map(|line| SourceLocation::new(line + 1, 1));
    }
    source.lines().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim_start().trim_start_matches("- ");
        let matches =
            trimmed.starts_with(&format!("{key}:")) || trimmed.starts_with(&format!("{key}: "));
        matches.then(|| SourceLocation::new(index + 1, line.len() - line.trim_start().len() + 1))
    })
}
