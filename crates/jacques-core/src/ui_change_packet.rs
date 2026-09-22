//! Pure parsing and semantic validation for authored UI change packets.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    AccessibilityRequirement, CapabilityProfile, CollapseStep, ColorStatusPolicy,
    ComponentControlRole, ComponentStateKind, ContentSemanticKind, ControlBoundary, Diagnostic,
    IconUsage, MotionPolicy, PolicyRequirement, Severity, SourceLocation, StressMode,
    UI_CHANGE_PACKET_KIND, UI_CHANGE_PACKET_SCHEMA_VERSION_V1_0,
    UI_CHANGE_PACKET_SCHEMA_VERSION_V1_1, UiChangeApprovalStatus, UiChangeControlImportance,
    UiChangeControlPlacement, UiChangeControlPurpose, UiChangeDataOwner,
    UiChangeDataRequirementKind, UiChangePacket, UiChangePacketApplicationPolicy,
    UiChangePacketFormApplicability, UiChangePolicyRegionLocation, UiChangeSurfaceImpact,
    UiChangeViewport, UiChangeWorkflowStage, ValidationReport,
};
use serde_json::{Map, Value};

const SCHEMA: &str = include_str!("../../../schemas/jacques-ui-change-packet.schema.json");

/// Exact source locations for the v1.1 application-policy subtree.
///
/// The broader v1 packet locations retain their established key lookup. The
/// policy subtree has repeated nested keys such as `id` and `placement`, so a
/// key-only lookup could point a semantic diagnostic at a different control.
#[derive(Default)]
struct UiChangePacketPointerIndex {
    locations: BTreeMap<String, SourceLocation>,
}

impl UiChangePacketPointerIndex {
    #[allow(clippy::too_many_lines)]
    fn build(source: &str) -> Self {
        let mut index = Self::default();
        let mut in_policy = false;
        let mut policy_section = None::<&str>;
        let mut region_index = None::<usize>;
        let mut control_index = None::<usize>;
        let mut capability_profile_index = None::<usize>;
        let mut technical_detail_index = None::<usize>;
        let mut in_control_icons = false;
        let mut in_region_controls = false;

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
                    in_policy = key == "applicationPolicy";
                    policy_section = None;
                    region_index = None;
                    control_index = None;
                    capability_profile_index = None;
                    technical_detail_index = None;
                    in_control_icons = false;
                    in_region_controls = false;
                }
                continue;
            }
            if !in_policy {
                continue;
            }
            if indent == 2 {
                if let Some(key) = yaml_key(trimmed) {
                    index.locations.insert(
                        format!("/applicationPolicy/{}", pointer_escape(key)),
                        location,
                    );
                    policy_section = Some(key);
                    region_index = None;
                    control_index = None;
                    capability_profile_index = None;
                    technical_detail_index = None;
                    in_control_icons = false;
                    in_region_controls = false;
                }
                continue;
            }

            match policy_section {
                Some("content") if indent == 4 => {
                    if let Some(key) = yaml_key(trimmed) {
                        index.locations.insert(
                            format!("/applicationPolicy/content/{}", pointer_escape(key)),
                            location.clone(),
                        );
                        technical_detail_index = None;
                    }
                }
                Some("content") if indent == 6 && trimmed.starts_with("- ") => {
                    let next = technical_detail_index.map_or(0, |value| value + 1);
                    technical_detail_index = Some(next);
                    index.locations.insert(
                        format!("/applicationPolicy/content/technicalDetailIds/{next}"),
                        location.clone(),
                    );
                }
                Some("copy" | "form" | "visual") if indent == 4 => {
                    if let Some(key) = yaml_key(trimmed) {
                        let section = policy_section.expect("known policy section");
                        index.locations.insert(
                            format!("/applicationPolicy/{section}/{}", pointer_escape(key)),
                            location.clone(),
                        );
                    }
                }
                Some("regions") if indent == 4 && trimmed.starts_with("- ") => {
                    let next = region_index.map_or(0, |value| value + 1);
                    region_index = Some(next);
                    control_index = None;
                    capability_profile_index = None;
                    in_control_icons = false;
                    in_region_controls = false;
                    let pointer = format!("/applicationPolicy/regions/{next}");
                    index.locations.insert(pointer.clone(), location.clone());
                    if let Some(key) = yaml_key(&trimmed[2..]) {
                        index.locations.insert(
                            format!("{pointer}/{}", pointer_escape(key)),
                            SourceLocation::new(line_number, indent + 3),
                        );
                    }
                }
                Some("regions") if indent == 6 => {
                    let Some(region) = region_index else {
                        continue;
                    };
                    if let Some(key) = yaml_key(trimmed) {
                        index.locations.insert(
                            format!(
                                "/applicationPolicy/regions/{region}/{}",
                                pointer_escape(key)
                            ),
                            location.clone(),
                        );
                        if key == "capabilityProfiles" {
                            capability_profile_index = None;
                        }
                        if key == "controls" {
                            control_index = None;
                        }
                        in_region_controls = key == "controls";
                        in_control_icons = false;
                    }
                }
                Some("regions") if indent == 8 && trimmed.starts_with("- ") => {
                    let Some(region) = region_index else {
                        continue;
                    };
                    if !in_region_controls {
                        let next = capability_profile_index.map_or(0, |value| value + 1);
                        capability_profile_index = Some(next);
                        index.locations.insert(
                            format!(
                                "/applicationPolicy/regions/{region}/capabilityProfiles/{next}"
                            ),
                            location.clone(),
                        );
                    }
                }
                _ => {}
            }

            if policy_section == Some("regions") {
                let Some(region) = region_index else {
                    continue;
                };
                if indent == 8 && trimmed.starts_with("- ") && in_region_controls {
                    let next = control_index.map_or(0, |value| value + 1);
                    control_index = Some(next);
                    in_control_icons = false;
                    let pointer = format!("/applicationPolicy/regions/{region}/controls/{next}");
                    index.locations.insert(pointer.clone(), location.clone());
                    if let Some(key) = yaml_key(&trimmed[2..]) {
                        index.locations.insert(
                            format!("{pointer}/{}", pointer_escape(key)),
                            SourceLocation::new(line_number, indent + 3),
                        );
                    }
                } else if let Some(control) = control_index {
                    let pointer = format!("/applicationPolicy/regions/{region}/controls/{control}");
                    if indent == 10 {
                        if let Some(key) = yaml_key(trimmed) {
                            index.locations.insert(
                                format!("{pointer}/{}", pointer_escape(key)),
                                location.clone(),
                            );
                            in_control_icons = key == "icons";
                        }
                    } else if in_control_icons && indent == 12 {
                        if let Some(key) = yaml_key(trimmed) {
                            index.locations.insert(
                                format!("{pointer}/icons/{}", pointer_escape(key)),
                                location.clone(),
                            );
                        }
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

/// Result of parsing and validating a UI change packet without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UiChangePacketValidation {
    /// Typed packet when YAML parsing and decoding succeeded.
    pub packet: Option<UiChangePacket>,
    /// Deterministically ordered validation diagnostics.
    pub report: ValidationReport,
}

impl UiChangePacketValidation {
    /// Returns true only when a packet decoded and no blocking diagnostic was found.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.packet.is_some() && self.report.is_valid()
    }
}

/// Failure while deriving a canonical UI change-packet JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UiChangePacketProjectionError {
    /// The authored YAML did not satisfy the existing UI change-packet contract.
    Validation(Box<UiChangePacketValidation>),
    /// The closed typed contract could not be serialized as JSON.
    Serialization(String),
}

/// Projects a valid authored UI change-packet YAML record to canonical JSON.
///
/// The authored YAML remains authoritative. This pure projection preserves list
/// order, uses the typed contract's deterministic extension-map order, and
/// always ends in exactly one trailing newline.
///
/// # Errors
///
/// Returns the existing UI change-packet validation result when the authored
/// YAML is invalid. It does not write or otherwise persist the derived JSON.
pub fn project_ui_change_packet_yaml(
    source: &str,
) -> Result<String, UiChangePacketProjectionError> {
    let validation = validate_ui_change_packet_yaml(source);
    if !validation.is_valid() {
        return Err(UiChangePacketProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(packet) = validation.packet.as_ref() else {
        return Err(UiChangePacketProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_ui_change_packet_json(packet)
        .map_err(|error| UiChangePacketProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed UI change packet as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed contract cannot be
/// represented as JSON.
pub fn serialize_ui_change_packet_json(
    packet: &UiChangePacket,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(packet)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid UI change packet.
///
/// This rejects non-JSON input, invalid typed/schema/semantic contracts, and
/// JSON whose bytes differ from the canonical pretty projection. It deliberately
/// reuses the authored-contract validation path rather than creating a second
/// validation vocabulary for the derived form.
///
/// # Errors
///
/// Returns a concise parse, validation, or canonicality error.
pub fn parse_canonical_ui_change_packet_json(source: &str) -> Result<UiChangePacket, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("UI change packet JSON could not be parsed: {error}"))?;
    let validation = validate_ui_change_packet_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("UI change packet JSON is invalid: {messages}"));
    }
    let Some(packet) = validation.packet else {
        return Err("UI change packet JSON validation did not produce a typed contract".to_owned());
    };
    let canonical = serialize_ui_change_packet_json(&packet)
        .map_err(|error| format!("UI change packet JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err(
            "UI change packet JSON is valid but is not the canonical projection".to_owned(),
        );
    }
    Ok(packet)
}

/// Parses and validates an authored UI change packet from YAML.
///
/// This boundary deliberately does not claim adapter, registry, runtime, implementation, or
/// review evidence. It checks only portable authored structure and semantics.
#[must_use]
pub fn validate_ui_change_packet_yaml(source: &str) -> UiChangePacketValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-CHANGE-PACKET-001",
                format!("UI change packet YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-CHANGE-PACKET-002",
            "The UI change packet root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };
    let mut diagnostics = Vec::new();
    root_keys(root, &mut diagnostics);
    nested_keys(root, &mut diagnostics);
    let schema = schema_violations(&raw);
    let packet = match serde_json::from_value::<UiChangePacket>(raw) {
        Ok(packet) => {
            semantics(&packet, &mut diagnostics);
            Some(packet)
        }
        Err(error) => {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-002",
                format!("UI change packet fields do not match v1: {error}"),
                "/",
            ));
            None
        }
    };
    for (pointer, message) in schema {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-003",
            format!("UI change packet violates its v1 JSON Schema: {message}"),
            &pointer,
        ));
    }
    attach_locations(&mut diagnostics, source);
    UiChangePacketValidation {
        packet,
        report: ValidationReport::new(diagnostics),
    }
}

const ROOT: &[&str] = &[
    "schemaVersion",
    "kind",
    "id",
    "version",
    "title",
    "workflowStage",
    "approvalStatus",
    "desiredOutcome",
    "audience",
    "currentProblem",
    "applicationPolicy",
    "informationHierarchy",
    "contentRequirements",
    "states",
    "interactions",
    "flow",
    "responsive",
    "accessibility",
    "dataRequirements",
    "existingComponents",
    "newComponentCandidates",
    "presentationChanges",
    "affectedSurfaces",
    "risks",
    "fixtureRequirements",
    "acceptanceCriteria",
    "x-jacques",
    "x-vendor",
];
const REQUIRED: &[&str] = &[
    "schemaVersion",
    "kind",
    "id",
    "version",
    "title",
    "workflowStage",
    "approvalStatus",
    "desiredOutcome",
    "audience",
    "currentProblem",
    "informationHierarchy",
    "contentRequirements",
    "states",
    "interactions",
    "flow",
    "responsive",
    "accessibility",
    "dataRequirements",
    "existingComponents",
    "newComponentCandidates",
    "presentationChanges",
    "affectedSurfaces",
    "risks",
    "fixtureRequirements",
    "acceptanceCriteria",
];

fn root_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    for key in REQUIRED {
        if !root.contains_key(*key) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-004",
                format!("UI change packet requires a '{key}' field."),
                &format!("/{key}"),
            ));
        }
    }
    keys(root, ROOT, "/", diagnostics);
}
#[allow(clippy::too_many_lines)]
fn nested_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    object(root, "flow", &["startState", "steps"], diagnostics);
    object(
        root,
        "responsive",
        &["capabilityProfiles", "collapseOrder"],
        diagnostics,
    );
    object(root, "accessibility", &["requirements"], diagnostics);
    if let Some(policy) = root.get("applicationPolicy").and_then(Value::as_object) {
        keys(
            policy,
            &["ruleSet", "content", "copy", "regions", "form", "visual"],
            "/applicationPolicy",
            diagnostics,
        );
        policy_object(
            policy,
            "content",
            &[
                "source",
                "ordinaryRawOutput",
                "essentialCssGeneratedText",
                "technicalDetailIds",
            ],
            diagnostics,
        );
        policy_object(
            policy,
            "copy",
            &[
                "userVocabulary",
                "sentenceCase",
                "actionVerbs",
                "successClaims",
                "errorGuidance",
            ],
            diagnostics,
        );
        policy_object(
            policy,
            "form",
            &[
                "applicability",
                "labelContentRequirementId",
                "errorContentRequirementId",
            ],
            diagnostics,
        );
        policy_object(
            policy,
            "visual",
            &[
                "presentation",
                "spacing",
                "typography",
                "colorMeaning",
                "motion",
                "maxEmphasisLevels",
            ],
            diagnostics,
        );
        if let Some(regions) = policy.get("regions").and_then(Value::as_array) {
            for (region_index, region) in regions.iter().enumerate() {
                let Some(region) = region.as_object() else {
                    continue;
                };
                keys(
                    region,
                    &[
                        "id",
                        "location",
                        "capabilityProfiles",
                        "controls",
                        "advancedOptions",
                        "destructiveActions",
                    ],
                    &format!("/applicationPolicy/regions/{region_index}"),
                    diagnostics,
                );
                if let Some(controls) = region.get("controls").and_then(Value::as_array) {
                    for (control_index, control) in controls.iter().enumerate() {
                        let Some(control) = control.as_object() else {
                            continue;
                        };
                        let pointer = format!(
                            "/applicationPolicy/regions/{region_index}/controls/{control_index}"
                        );
                        keys(
                            control,
                            &[
                                "id",
                                "interactionId",
                                "componentId",
                                "role",
                                "boundary",
                                "purpose",
                                "importance",
                                "placement",
                                "visibleText",
                                "accessibleName",
                                "icons",
                            ],
                            &pointer,
                            diagnostics,
                        );
                        if let Some(icons) = control.get("icons").and_then(Value::as_object) {
                            keys(
                                icons,
                                &["usage", "pointerTooltip"],
                                &format!("{pointer}/icons"),
                                diagnostics,
                            );
                        }
                    }
                }
            }
        }
    }
    list(
        root,
        "informationHierarchy",
        &["id", "label", "level", "contentRequirementIds"],
        diagnostics,
    );
    list(
        root,
        "contentRequirements",
        &["id", "semanticKind", "requirement"],
        diagnostics,
    );
    list(root, "states", &["id", "kind", "description"], diagnostics);
    list(
        root,
        "interactions",
        &["id", "intent", "fromState", "toState"],
        diagnostics,
    );
    list_object(
        root,
        "flow",
        "steps",
        &["id", "interactionId", "fromState", "toState"],
        diagnostics,
    );
    list(
        root,
        "dataRequirements",
        &["id", "kind", "owner", "requirement"],
        diagnostics,
    );
    list(
        root,
        "existingComponents",
        &["componentId", "use", "rationale"],
        diagnostics,
    );
    list(
        root,
        "newComponentCandidates",
        &["id", "semanticName", "purpose", "ownership"],
        diagnostics,
    );
    list(
        root,
        "presentationChanges",
        &["variable", "disposition", "rationale"],
        diagnostics,
    );
    list(
        root,
        "affectedSurfaces",
        &["surfaceId", "impact", "notes"],
        diagnostics,
    );
    list(
        root,
        "risks",
        &["id", "description", "severity", "mitigation"],
        diagnostics,
    );
    list(
        root,
        "fixtureRequirements",
        &["id", "surfaceId", "viewport", "stressModes", "stateIds"],
        diagnostics,
    );
    list(
        root,
        "acceptanceCriteria",
        &["id", "category", "requirement"],
        diagnostics,
    );
}
fn policy_object(
    policy: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(object) = policy.get(name).and_then(Value::as_object) {
        keys(
            object,
            allowed,
            &format!("/applicationPolicy/{name}"),
            diagnostics,
        );
    }
}
fn object(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(object) = root.get(name).and_then(Value::as_object) {
        keys(object, allowed, &format!("/{name}"), diagnostics);
    }
}
fn list(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(values) = root.get(name).and_then(Value::as_array) {
        for (i, value) in values.iter().enumerate() {
            if let Some(object) = value.as_object() {
                keys(object, allowed, &format!("/{name}/{i}"), diagnostics);
            }
        }
    }
}
fn list_object(
    root: &Map<String, Value>,
    object_name: &str,
    list_name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(values) = root
        .get(object_name)
        .and_then(Value::as_object)
        .and_then(|v| v.get(list_name))
        .and_then(Value::as_array)
    {
        for (i, value) in values.iter().enumerate() {
            if let Some(object) = value.as_object() {
                keys(
                    object,
                    allowed,
                    &format!("/{object_name}/{list_name}/{i}"),
                    diagnostics,
                );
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
        if !allowed.contains(&key.as_str()) && !extension(key) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-005",
                format!("Unknown ordinary UI change packet key '{key}'."),
                &format!("{pointer}/{key}"),
            ));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn semantics(packet: &UiChangePacket, diagnostics: &mut Vec<Diagnostic>) {
    if !matches!(
        packet.schema_version.as_str(),
        UI_CHANGE_PACKET_SCHEMA_VERSION_V1_0 | UI_CHANGE_PACKET_SCHEMA_VERSION_V1_1
    ) {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
            "schemaVersion must be either '1.0' or '1.1'.".to_owned(),
            "/schemaVersion",
        ));
    }
    match (packet.schema_version.as_str(), &packet.application_policy) {
        (UI_CHANGE_PACKET_SCHEMA_VERSION_V1_0, Some(_)) => diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
            "schemaVersion '1.0' must not declare applicationPolicy.".to_owned(),
            "/applicationPolicy",
        )),
        (UI_CHANGE_PACKET_SCHEMA_VERSION_V1_1, None) => diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
            "schemaVersion '1.1' requires applicationPolicy.".to_owned(),
            "/applicationPolicy",
        )),
        _ => {}
    }
    if packet.kind != UI_CHANGE_PACKET_KIND {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
            format!("kind must be '{UI_CHANGE_PACKET_KIND}'."),
            "/kind",
        ));
    }
    identifier(&packet.id, "packet", "/id", diagnostics);
    for (label, value, pointer) in [
        ("title", &packet.title, "/title"),
        ("desiredOutcome", &packet.desired_outcome, "/desiredOutcome"),
        ("currentProblem", &packet.current_problem, "/currentProblem"),
    ] {
        nonblank(value, label, pointer, diagnostics);
    }
    for (i, audience) in packet.audience.iter().enumerate() {
        nonblank(audience, "audience", &format!("/audience/{i}"), diagnostics);
    }
    if packet.workflow_stage == UiChangeWorkflowStage::Complete
        && packet.approval_status != UiChangeApprovalStatus::Approved
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-007",
            "workflowStage 'complete' requires approvalStatus 'approved'.".to_owned(),
            "/approvalStatus",
        ));
    }

    unique(
        packet.information_hierarchy.iter().map(|x| x.id.as_str()),
        "information hierarchy id",
        "/informationHierarchy",
        diagnostics,
    );
    if let Some((previous, current)) =
        packet
            .responsive
            .collapse_order
            .windows(2)
            .find_map(|pair| {
                (collapse_step_rank(pair[0]) > collapse_step_rank(pair[1]))
                    .then_some((pair[0], pair[1]))
            })
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-018",
            format!(
                "Responsive collapseOrder must be a strictly increasing subsequence of the canonical collapse sequence: '{}' appears before '{}'.",
                collapse_step_name(previous),
                collapse_step_name(current),
            ),
            "/responsive/collapseOrder",
        ));
    }
    if packet.responsive.capability_profiles.iter().any(|profile| {
        matches!(
            profile,
            jacques_types::CapabilityProfile::Compact | jacques_types::CapabilityProfile::Companion
        )
    }) {
        const REQUIRED: &[CollapseStep] = &[
            CollapseStep::PreservePrimaryContent,
            CollapseStep::PreserveCriticalContext,
            CollapseStep::PreservePrimaryAction,
            CollapseStep::PreserveAccessibleNames,
        ];
        let missing = REQUIRED
            .iter()
            .filter(|step| !packet.responsive.collapse_order.contains(step))
            .map(|step| collapse_step_name(*step))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-019",
                format!("Compact or companion responsive profiles require these preservation intents in collapseOrder: {}.", missing.join(", ")),
                "/responsive/collapseOrder",
            ));
        }
    }
    unique(
        packet.content_requirements.iter().map(|x| x.id.as_str()),
        "content requirement id",
        "/contentRequirements",
        diagnostics,
    );
    let content = packet
        .content_requirements
        .iter()
        .map(|x| x.id.as_str())
        .collect::<BTreeSet<_>>();
    for (i, entry) in packet.information_hierarchy.iter().enumerate() {
        identifier(
            &entry.id,
            "information hierarchy",
            &format!("/informationHierarchy/{i}/id"),
            diagnostics,
        );
        nonblank(
            &entry.label,
            "information hierarchy label",
            &format!("/informationHierarchy/{i}/label"),
            diagnostics,
        );
        for (j, id) in entry.content_requirement_ids.iter().enumerate() {
            if !content.contains(id.as_str()) {
                diagnostics.push(diag("JACQUES-CHANGE-PACKET-009", format!("Information hierarchy '{}' references undeclared content requirement '{id}'.", entry.id), &format!("/informationHierarchy/{i}/contentRequirementIds/{j}")));
            }
        }
    }
    for (i, item) in packet.content_requirements.iter().enumerate() {
        identifier(
            &item.id,
            "content requirement",
            &format!("/contentRequirements/{i}/id"),
            diagnostics,
        );
        nonblank(
            &item.requirement,
            "content requirement",
            &format!("/contentRequirements/{i}/requirement"),
            diagnostics,
        );
    }

    unique(
        packet.states.iter().map(|x| x.id.as_str()),
        "state id",
        "/states",
        diagnostics,
    );
    let states = packet
        .states
        .iter()
        .map(|x| x.id.as_str())
        .collect::<BTreeSet<_>>();
    for (i, state) in packet.states.iter().enumerate() {
        identifier(&state.id, "state", &format!("/states/{i}/id"), diagnostics);
        nonblank(
            &state.description,
            "state description",
            &format!("/states/{i}/description"),
            diagnostics,
        );
    }
    if !states.contains(packet.flow.start_state.as_str()) {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-009",
            format!(
                "flow.startState '{}' is not declared.",
                packet.flow.start_state
            ),
            "/flow/startState",
        ));
    }
    unique(
        packet.interactions.iter().map(|x| x.id.as_str()),
        "interaction id",
        "/interactions",
        diagnostics,
    );
    let interactions = packet
        .interactions
        .iter()
        .map(|x| (x.id.as_str(), (x.from_state.as_str(), x.to_state.as_str())))
        .collect::<BTreeMap<_, _>>();
    for (i, interaction) in packet.interactions.iter().enumerate() {
        identifier(
            &interaction.id,
            "interaction",
            &format!("/interactions/{i}/id"),
            diagnostics,
        );
        nonblank(
            &interaction.intent,
            "interaction intent",
            &format!("/interactions/{i}/intent"),
            diagnostics,
        );
        transition(
            &states,
            &interaction.from_state,
            &interaction.to_state,
            &format!("/interactions/{i}"),
            diagnostics,
        );
    }
    unique(
        packet.flow.steps.iter().map(|x| x.id.as_str()),
        "flow step id",
        "/flow/steps",
        diagnostics,
    );
    for (i, step) in packet.flow.steps.iter().enumerate() {
        let expected_from = if i == 0 {
            packet.flow.start_state.as_str()
        } else {
            packet.flow.steps[i - 1].to_state.as_str()
        };
        if step.from_state != expected_from {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-017",
                format!(
                    "Flow step '{}' must start from '{}', the preceding reachable state.",
                    step.id, expected_from
                ),
                &format!("/flow/steps/{i}/fromState"),
            ));
        }
        identifier(
            &step.id,
            "flow step",
            &format!("/flow/steps/{i}/id"),
            diagnostics,
        );
        transition(
            &states,
            &step.from_state,
            &step.to_state,
            &format!("/flow/steps/{i}"),
            diagnostics,
        );
        match interactions.get(step.interaction_id.as_str()) {
            Some((from, to)) if *from == step.from_state && *to == step.to_state => {}
            Some(_) => diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-010",
                format!(
                    "Flow step '{}' must exactly match interaction '{}'.",
                    step.id, step.interaction_id
                ),
                &format!("/flow/steps/{i}/interactionId"),
            )),
            None => diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-009",
                format!(
                    "Flow step '{}' references undeclared interaction '{}'.",
                    step.id, step.interaction_id
                ),
                &format!("/flow/steps/{i}/interactionId"),
            )),
        }
    }

    unique(
        packet
            .responsive
            .capability_profiles
            .iter()
            .map(|x| format!("{x:?}")),
        "capability profile",
        "/responsive/capabilityProfiles",
        diagnostics,
    );
    unique(
        packet
            .responsive
            .collapse_order
            .iter()
            .map(|x| format!("{x:?}")),
        "collapse mode",
        "/responsive/collapseOrder",
        diagnostics,
    );
    unique(
        packet
            .accessibility
            .requirements
            .iter()
            .map(|x| format!("{x:?}")),
        "accessibility requirement",
        "/accessibility/requirements",
        diagnostics,
    );
    unique(
        packet.data_requirements.iter().map(|x| x.id.as_str()),
        "data requirement id",
        "/dataRequirements",
        diagnostics,
    );
    for (i, data) in packet.data_requirements.iter().enumerate() {
        identifier(
            &data.id,
            "data requirement",
            &format!("/dataRequirements/{i}/id"),
            diagnostics,
        );
        nonblank(
            &data.requirement,
            "data requirement",
            &format!("/dataRequirements/{i}/requirement"),
            diagnostics,
        );
        if !owner_coherent(data.kind, data.owner) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-011",
                format!(
                    "Data requirement '{}' has incoherent kind and owner.",
                    data.id
                ),
                &format!("/dataRequirements/{i}/owner"),
            ));
        }
    }
    unique(
        packet
            .existing_components
            .iter()
            .map(|x| x.component_id.as_str()),
        "existing component id",
        "/existingComponents",
        diagnostics,
    );
    unique(
        packet
            .new_component_candidates
            .iter()
            .map(|x| x.id.as_str()),
        "new component candidate id",
        "/newComponentCandidates",
        diagnostics,
    );
    unique(
        packet
            .presentation_changes
            .iter()
            .map(|x| x.variable.as_str()),
        "presentation variable",
        "/presentationChanges",
        diagnostics,
    );
    for (i, item) in packet.presentation_changes.iter().enumerate() {
        if !semantic_identifier(&item.variable) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-012",
                format!(
                    "Invalid semantic presentation variable id '{}'.",
                    item.variable
                ),
                &format!("/presentationChanges/{i}/variable"),
            ));
        }
        nonblank(
            &item.rationale,
            "presentation change rationale",
            &format!("/presentationChanges/{i}/rationale"),
            diagnostics,
        );
    }
    unique(
        packet
            .affected_surfaces
            .iter()
            .map(|x| x.surface_id.as_str()),
        "affected surface id",
        "/affectedSurfaces",
        diagnostics,
    );
    if packet.affected_surfaces.is_empty() {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-013",
            "affectedSurfaces must not be empty.".to_owned(),
            "/affectedSurfaces",
        ));
    }
    let surfaces = packet
        .affected_surfaces
        .iter()
        .map(|x| x.surface_id.as_str())
        .collect::<BTreeSet<_>>();
    for (i, surface) in packet.affected_surfaces.iter().enumerate() {
        identifier(
            &surface.surface_id,
            "affected surface",
            &format!("/affectedSurfaces/{i}/surfaceId"),
            diagnostics,
        );
        if surface.impact == UiChangeSurfaceImpact::None {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-013",
                "Affected surface impact must not be 'none'.".to_owned(),
                &format!("/affectedSurfaces/{i}/impact"),
            ));
        }
    }
    unique(
        packet.fixture_requirements.iter().map(|x| x.id.as_str()),
        "fixture id",
        "/fixtureRequirements",
        diagnostics,
    );
    let mut covered_states = BTreeSet::new();
    let mut modes = BTreeSet::new();
    let mut viewports = BTreeSet::new();
    for (i, fixture) in packet.fixture_requirements.iter().enumerate() {
        identifier(
            &fixture.id,
            "fixture",
            &format!("/fixtureRequirements/{i}/id"),
            diagnostics,
        );
        if !surfaces.contains(fixture.surface_id.as_str()) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-009",
                format!(
                    "Fixture '{}' references undeclared affected surface '{}'.",
                    fixture.id, fixture.surface_id
                ),
                &format!("/fixtureRequirements/{i}/surfaceId"),
            ));
        }
        viewports.insert(fixture.viewport);
        for (j, state) in fixture.state_ids.iter().enumerate() {
            if states.contains(state.as_str()) {
                covered_states.insert(state.as_str());
            } else {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-009",
                    format!(
                        "Fixture '{}' references undeclared state '{state}'.",
                        fixture.id
                    ),
                    &format!("/fixtureRequirements/{i}/stateIds/{j}"),
                ));
            }
        }
        for mode in &fixture.stress_modes {
            modes.insert(*mode);
        }
    }
    for (i, state) in packet.states.iter().enumerate() {
        if !covered_states.contains(state.id.as_str()) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-014",
                format!("State '{}' has no fixture coverage.", state.id),
                &format!("/states/{i}/id"),
            ));
        }
    }
    for mode in REQUIRED_STRESS_MODES {
        if !modes.contains(&mode) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-015",
                format!("Required stress mode '{mode:?}' has no fixture coverage."),
                "/fixtureRequirements",
            ));
        }
    }
    for viewport in [UiChangeViewport::Narrow, UiChangeViewport::Wide] {
        if !viewports.contains(&viewport) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-016",
                format!("Fixture requirements must collectively include '{viewport:?}' coverage."),
                "/fixtureRequirements",
            ));
        }
    }
    if let Some(policy) = &packet.application_policy {
        validate_application_policy(packet, policy, diagnostics);
    }
}

#[allow(clippy::too_many_lines)]
fn validate_application_policy(
    packet: &UiChangePacket,
    policy: &UiChangePacketApplicationPolicy,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let content = packet
        .content_requirements
        .iter()
        .map(|item| (item.id.as_str(), item.semantic_kind))
        .collect::<BTreeMap<_, _>>();
    let interactions = packet
        .interactions
        .iter()
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    let components = packet
        .existing_components
        .iter()
        .map(|item| item.component_id.as_str())
        .chain(
            packet
                .new_component_candidates
                .iter()
                .map(|item| item.id.as_str()),
        )
        .collect::<BTreeSet<_>>();
    let packet_profiles = packet
        .responsive
        .capability_profiles
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let accessibility = packet
        .accessibility
        .requirements
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();

    for (index, id) in policy.content.technical_detail_ids.iter().enumerate() {
        if !content.contains_key(id.as_str()) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-023",
                format!("technicalDetailIds references undeclared content requirement '{id}'."),
                &format!("/applicationPolicy/content/technicalDetailIds/{index}"),
            ));
        }
    }
    let mut technical_detail_ids = BTreeSet::new();
    for (index, id) in policy.content.technical_detail_ids.iter().enumerate() {
        if !technical_detail_ids.insert(id.as_str()) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-008",
                format!("Duplicate technical detail id '{id}'."),
                &format!("/applicationPolicy/content/technicalDetailIds/{index}"),
            ));
        }
    }

    if !policy.content.technical_detail_ids.is_empty()
        && !policy
            .regions
            .iter()
            .flat_map(|region| &region.controls)
            .any(|control| {
                control.role == ComponentControlRole::TechnicalDetails
                    && control.purpose == UiChangeControlPurpose::TechnicalDetails
            })
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-027",
            "technicalDetailIds require an explicitly declared technical-details control with technical-details purpose.".to_owned(),
            "/applicationPolicy/content/technicalDetailIds",
        ));
    }

    unique(
        policy.regions.iter().map(|region| region.id.as_str()),
        "application-policy region id",
        "/applicationPolicy/regions",
        diagnostics,
    );
    for (region_index, region) in policy.regions.iter().enumerate() {
        let region_pointer = format!("/applicationPolicy/regions/{region_index}");
        identifier(
            &region.id,
            "application-policy region",
            &format!("{region_pointer}/id"),
            diagnostics,
        );
        unique(
            region.controls.iter().map(|control| control.id.as_str()),
            "application-policy control id",
            &format!("{region_pointer}/controls"),
            diagnostics,
        );
        let mut region_profiles = BTreeSet::new();
        for (profile_index, profile) in region.capability_profiles.iter().enumerate() {
            if !region_profiles.insert(profile) {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-008",
                    format!("Duplicate region capability profile '{profile:?}'."),
                    &format!("{region_pointer}/capabilityProfiles/{profile_index}"),
                ));
            }
            if !packet_profiles.contains(profile) {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-021",
                    "A policy region may declare only capability profiles present in packet responsive.capabilityProfiles.".to_owned(),
                    &format!("{region_pointer}/capabilityProfiles/{profile_index}"),
                ));
            }
        }
        validate_region_density(region, &region_pointer, diagnostics);
        for (control_index, control) in region.controls.iter().enumerate() {
            let control_pointer = format!("{region_pointer}/controls/{control_index}");
            identifier(
                &control.id,
                "application-policy control",
                &format!("{control_pointer}/id"),
                diagnostics,
            );
            if !interactions.contains(control.interaction_id.as_str()) {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-020",
                    format!(
                        "Policy control '{}' references undeclared interaction '{}'.",
                        control.id, control.interaction_id
                    ),
                    &format!("{control_pointer}/interactionId"),
                ));
            }
            if !components.contains(control.component_id.as_str()) {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-020",
                    format!(
                        "Policy control '{}' references undeclared component '{}'.",
                        control.id, control.component_id
                    ),
                    &format!("{control_pointer}/componentId"),
                ));
            }
            let expected_purpose = match control.role {
                ComponentControlRole::Button => Some(UiChangeControlPurpose::Action),
                ComponentControlRole::Link => Some(UiChangeControlPurpose::Navigation),
                ComponentControlRole::TextField
                | ComponentControlRole::TextAreaField
                | ComponentControlRole::SelectField
                | ComponentControlRole::ComboboxField
                | ComponentControlRole::Checkbox
                | ComponentControlRole::RadioGroup
                | ComponentControlRole::Switch => Some(UiChangeControlPurpose::Selection),
                ComponentControlRole::Menu
                | ComponentControlRole::Tabs
                | ComponentControlRole::Disclosure => Some(UiChangeControlPurpose::Disclosure),
                ComponentControlRole::Status => Some(UiChangeControlPurpose::Status),
                ComponentControlRole::TechnicalDetails => {
                    Some(UiChangeControlPurpose::TechnicalDetails)
                }
                _ => None,
            };
            if expected_purpose.is_some_and(|purpose| control.purpose != purpose) {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-027",
                    "The control role must use its required application-policy purpose.".to_owned(),
                    &format!("{control_pointer}/purpose"),
                ));
            }
            let native_required = matches!(
                control.role,
                ComponentControlRole::Button
                    | ComponentControlRole::Link
                    | ComponentControlRole::TextField
                    | ComponentControlRole::TextAreaField
                    | ComponentControlRole::SelectField
                    | ComponentControlRole::Checkbox
                    | ComponentControlRole::RadioGroup
                    | ComponentControlRole::Disclosure
                    | ComponentControlRole::TechnicalDetails
            );
            if native_required && control.boundary != ControlBoundary::NativeFirst {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-026",
                    "This control role requires the authored native-first boundary; private headless wrappers are reserved for composite controls.".to_owned(),
                    &format!("{control_pointer}/boundary"),
                ));
            }
            let private_headless_required = matches!(
                control.role,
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
            if private_headless_required
                && control.boundary != ControlBoundary::PrivateHeadlessWrapper
            {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-026",
                    "This composite control role requires the authored private-headless-wrapper boundary."
                        .to_owned(),
                    &format!("{control_pointer}/boundary"),
                ));
            }
            if control.icons.usage == IconUsage::IconOnly
                && !(control.visible_text == PolicyRequirement::NotApplicable
                    && control.accessible_name == PolicyRequirement::Required
                    && control.icons.pointer_tooltip == PolicyRequirement::Required
                    && accessibility.contains(&AccessibilityRequirement::AccessibleIconButtonNames))
            {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-022",
                    "An icon-only consequential control requires no visible text, a required accessible name, a required pointer tooltip, and accessible-icon-button-names coverage.".to_owned(),
                    &format!("{control_pointer}/icons/usage"),
                ));
            }
            if control.icons.usage == IconUsage::Supplemental
                && control.visible_text != PolicyRequirement::Required
            {
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-022",
                    "A supplemental icon requires visible text.".to_owned(),
                    &format!("{control_pointer}/visibleText"),
                ));
            }
            if control.icons.usage != IconUsage::IconOnly
                && (control.visible_text != PolicyRequirement::Required
                    || control.accessible_name != PolicyRequirement::Required)
            {
                let pointer = if control.visible_text == PolicyRequirement::Required {
                    format!("{control_pointer}/accessibleName")
                } else {
                    format!("{control_pointer}/visibleText")
                };
                diagnostics.push(diag(
                    "JACQUES-CHANGE-PACKET-027",
                    "A non-icon-only applicable policy control requires visible text and an accessible name.".to_owned(),
                    &pointer,
                ));
            }
        }
    }

    if policy.form.applicability == UiChangePacketFormApplicability::Applicable {
        let label = policy
            .form
            .label_content_requirement_id
            .as_deref()
            .and_then(|id| content.get(id))
            .is_some_and(|kind| {
                matches!(
                    kind,
                    ContentSemanticKind::Label | ContentSemanticKind::Title
                )
            });
        let error = policy
            .form
            .error_content_requirement_id
            .as_deref()
            .and_then(|id| content.get(id))
            .is_some_and(|kind| *kind == ContentSemanticKind::ErrorExplanation);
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
        let recoverable_error = packet
            .states
            .iter()
            .any(|state| state.kind == ComponentStateKind::RecoverableError);
        if !(label && error && form_accessibility && recoverable_error) {
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-024",
                "Applicable form policy requires label and error-explanation content links, keyboard and focus obligations, semantic and programmatic labels, accessible errors, and a recoverable-error state.".to_owned(),
                "/applicationPolicy/form/applicability",
            ));
        }
    } else if policy.form.label_content_requirement_id.is_some()
        || policy.form.error_content_requirement_id.is_some()
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-027",
            "A not-applicable form policy must not declare label or error content references."
                .to_owned(),
            if policy.form.label_content_requirement_id.is_some() {
                "/applicationPolicy/form/labelContentRequirementId"
            } else {
                "/applicationPolicy/form/errorContentRequirementId"
            },
        ));
    }

    if policy.visual.motion == MotionPolicy::Meaningful
        && !accessibility.contains(&AccessibilityRequirement::ReducedMotion)
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-025",
            "Meaningful motion requires reduced-motion support.".to_owned(),
            "/applicationPolicy/visual/motion",
        ));
    }
    if policy.visual.color_meaning == ColorStatusPolicy::NonColorCueRequired
        && !accessibility.contains(&AccessibilityRequirement::NonColorStatusCommunication)
    {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-025",
            "Color status meaning requires non-color-status-communication coverage.".to_owned(),
            "/applicationPolicy/visual/colorMeaning",
        ));
    }
}

#[allow(clippy::too_many_lines)]
fn validate_region_density(
    region: &jacques_types::UiChangePacketPolicyRegion,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let compact = region
        .capability_profiles
        .contains(&CapabilityProfile::Compact);
    let visible = |importance| {
        region
            .controls
            .iter()
            .filter(|control| {
                control.importance == importance
                    && control.placement == UiChangeControlPlacement::Visible
            })
            .count()
    };
    let any_visible = region
        .controls
        .iter()
        .any(|control| control.placement == UiChangeControlPlacement::Visible);
    let visible_controls = || {
        region
            .controls
            .iter()
            .filter(|control| control.placement == UiChangeControlPlacement::Visible)
    };
    let primary_declared = || {
        region
            .controls
            .iter()
            .filter(|control| control.importance == UiChangeControlImportance::Primary)
            .count()
    };
    let has_overflow = || {
        region
            .controls
            .iter()
            .any(|control| control.placement == UiChangeControlPlacement::Overflow)
    };
    let invalid = match region.location {
        UiChangePolicyRegionLocation::PageHeader => {
            if compact {
                visible(UiChangeControlImportance::Primary) != 1
                    || primary_declared() != 1
                    || visible_controls()
                        .any(|control| control.importance != UiChangeControlImportance::Primary)
            } else {
                visible(UiChangeControlImportance::Primary) != 1
                    || primary_declared() != 1
                    || visible(UiChangeControlImportance::Secondary) > 2
                    || visible(UiChangeControlImportance::Destructive) > 0
                    || visible(UiChangeControlImportance::Bulk) > 0
            }
        }
        UiChangePolicyRegionLocation::PanelHeader | UiChangePolicyRegionLocation::TableRow => {
            (!compact
                && region
                    .controls
                    .iter()
                    .filter(|control| control.placement == UiChangeControlPlacement::Visible)
                    .count()
                    > 1)
                || (compact && any_visible)
        }
        UiChangePolicyRegionLocation::FormFooter => {
            visible(UiChangeControlImportance::Primary) != 1
                || visible(UiChangeControlImportance::Secondary) != 1
                || visible_controls().count() != 2
                || has_overflow()
        }
        UiChangePolicyRegionLocation::EmptyState => {
            visible(UiChangeControlImportance::Primary) != 1
                || primary_declared() != 1
                || visible_controls().count() != 1
                || has_overflow()
        }
        UiChangePolicyRegionLocation::ErrorState => {
            let visible_recovery_actions = visible_controls()
                .filter(|control| {
                    control.purpose == UiChangeControlPurpose::Action
                        && control.importance == UiChangeControlImportance::Primary
                })
                .count();
            let visible_technical_details = visible_controls()
                .filter(|control| {
                    control.purpose == UiChangeControlPurpose::TechnicalDetails
                        && control.role == ComponentControlRole::TechnicalDetails
                        && control.importance == UiChangeControlImportance::Secondary
                })
                .count();
            visible_recovery_actions != 1
                || visible_technical_details > 1
                || visible_controls().count()
                    != visible_recovery_actions + visible_technical_details
                || has_overflow()
        }
        UiChangePolicyRegionLocation::Toolbar => false,
    };
    if invalid {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-021",
            "Policy controls exceed the conservative location-specific density or overflow budget."
                .to_owned(),
            &format!("{pointer}/controls"),
        ));
    }
}

fn transition(
    states: &BTreeSet<&str>,
    from: &str,
    to: &str,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !states.contains(from) {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-009",
            format!("Transition references undeclared fromState '{from}'."),
            &format!("{pointer}/fromState"),
        ));
    }
    if !states.contains(to) {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-009",
            format!("Transition references undeclared toState '{to}'."),
            &format!("{pointer}/toState"),
        ));
    }
    if from == to {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-010",
            "A transition must not target its own source state.".to_owned(),
            &format!("{pointer}/toState"),
        ));
    }
}
fn owner_coherent(kind: UiChangeDataRequirementKind, owner: UiChangeDataOwner) -> bool {
    matches!(
        (kind, owner),
        (
            UiChangeDataRequirementKind::DomainData,
            UiChangeDataOwner::ServerDomain
        ) | (
            UiChangeDataRequirementKind::ServerCache,
            UiChangeDataOwner::ExistingQueryLayer
        ) | (
            UiChangeDataRequirementKind::RouteState,
            UiChangeDataOwner::Router
        ) | (
            UiChangeDataRequirementKind::FormDraft,
            UiChangeDataOwner::FormController
        ) | (
            UiChangeDataRequirementKind::WorkflowState,
            UiChangeDataOwner::ReducerOrStateMachine
        ) | (
            UiChangeDataRequirementKind::UiState,
            UiChangeDataOwner::LocalComponent
        ) | (
            UiChangeDataRequirementKind::UserPreference,
            UiChangeDataOwner::ApprovedPreferenceStore
        ) | (
            UiChangeDataRequirementKind::Presentation,
            UiChangeDataOwner::PresentationRegistry
                | UiChangeDataOwner::DevelopmentOverrideStore
                | UiChangeDataOwner::PresentationStudio
                | UiChangeDataOwner::BuildOutput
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
            diagnostics.push(diag(
                "JACQUES-CHANGE-PACKET-008",
                format!("Duplicate {label} '{value}'."),
                pointer,
            ));
        }
    }
}
fn nonblank(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.trim().is_empty() {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
            format!("{label} must not be blank."),
            pointer,
        ));
    }
}
fn identifier(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_identifier(value) {
        diagnostics.push(diag(
            "JACQUES-CHANGE-PACKET-006",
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
fn extension(key: &str) -> bool {
    key.strip_prefix("x-").is_some_and(|suffix| {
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
    let schema: Value =
        serde_json::from_str(SCHEMA).expect("checked-in UI change packet schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in UI change packet schema must compile");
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
fn invalid(code: &str, message: String, pointer: &str, source: &str) -> UiChangePacketValidation {
    let mut item = diag(code, message, pointer);
    let locations = UiChangePacketPointerIndex::build(source);
    item.location = location_for(source, pointer, &locations);
    UiChangePacketValidation {
        packet: None,
        report: ValidationReport::new(vec![item]),
    }
}
fn diag(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "UI change packets must express closed, portable user-facing change semantics.",
        "Correct the value at this JSON pointer and validate the UI change packet again.",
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
    let locations = UiChangePacketPointerIndex::build(source);
    for item in diagnostics {
        if let Some(pointer) = item.pointer.as_deref() {
            item.location = location_for(source, pointer, &locations);
        }
    }
}
fn location_for(
    source: &str,
    pointer: &str,
    locations: &UiChangePacketPointerIndex,
) -> Option<SourceLocation> {
    if pointer == "/applicationPolicy" || pointer.starts_with("/applicationPolicy/") {
        return locations.location_for(pointer);
    }
    let key = pointer
        .rsplit('/')
        .find(|segment| !segment.is_empty() && segment.parse::<usize>().is_err())
        .unwrap_or_default()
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
        (trimmed.starts_with(&format!("{key}:")) || trimmed.starts_with(&format!("{key}: ")))
            .then(|| SourceLocation::new(index + 1, line.len() - line.trim_start().len() + 1))
    })
}
