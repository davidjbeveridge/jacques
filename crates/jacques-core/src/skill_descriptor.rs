//! Pure parsing and validation for optional JACQUES skill descriptors.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const SKILL_DESCRIPTOR_SCHEMA: &str =
    include_str!("../../../schemas/jacques-skill-descriptor.schema.json");

/// An optional machine-readable declaration paired with a `SKILL.md` file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDescriptor {
    /// Descriptor compatibility version.
    pub schema_version: u32,
    /// Stable skill identity.
    pub skill: String,
    /// Capabilities provided by this skill.
    #[serde(default)]
    pub provides: Vec<String>,
    /// Named input artifacts accepted by this skill.
    #[serde(default)]
    pub accepts: Vec<String>,
    /// Named output artifacts produced by this skill.
    #[serde(default)]
    pub produces: Vec<String>,
    /// Declarative ordering requirements.
    #[serde(default)]
    pub ordering: BTreeMap<String, String>,
    /// Whether the skill can persist repository changes.
    #[serde(default)]
    pub mutates_repository: bool,
    /// Hosts on which this descriptor is applicable.
    #[serde(default)]
    pub supported_hosts: Vec<String>,
    /// Optional named fallback skill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// Preserved namespaced extension data.
    #[serde(flatten)]
    pub extensions: BTreeMap<String, Value>,
}

/// Deterministic descriptor validation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillDescriptorValidation {
    /// Typed descriptor when parsing and decoding succeeded.
    pub descriptor: Option<SkillDescriptor>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

/// Failure while deriving a canonical skill-descriptor JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SkillDescriptorProjectionError {
    /// The authored YAML did not satisfy the existing descriptor contract.
    Validation(Box<SkillDescriptorValidation>),
    /// The closed typed descriptor could not be serialized as JSON.
    Serialization(String),
}

impl SkillDescriptorValidation {
    /// Returns true only for a typed descriptor without blocking diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.descriptor.is_some() && self.report.is_valid()
    }
}

/// Projects valid authored skill-descriptor YAML to canonical JSON.
///
/// The descriptor YAML remains metadata authority and this pure function does
/// not read, validate, execute, or resolve the paired `SKILL.md`. Optional
/// fields omitted by YAML normalize to their typed defaults; authored
/// formatting and key order are not preserved. Lists retain authored order,
/// while extension maps are serialized deterministically.
///
/// # Errors
///
/// Returns the existing descriptor validation result for invalid YAML or a
/// serialization error for an unrepresentable typed descriptor.
pub fn project_skill_descriptor_yaml(
    source: &str,
) -> Result<String, SkillDescriptorProjectionError> {
    let validation = validate_skill_descriptor_yaml(source);
    if !validation.is_valid() {
        return Err(SkillDescriptorProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(descriptor) = validation.descriptor.as_ref() else {
        return Err(SkillDescriptorProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_skill_descriptor_json(descriptor)
        .map_err(|error| SkillDescriptorProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed skill descriptor as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the descriptor cannot be represented as
/// JSON.
pub fn serialize_skill_descriptor_json(
    descriptor: &SkillDescriptor,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(descriptor)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid skill descriptor.
///
/// The existing typed, schema, and semantic validation path is reused. JSON
/// must also match the exact pretty-printed projection byte-for-byte.
///
/// # Errors
///
/// Returns a parse, validation, or canonicality error.
pub fn parse_canonical_skill_descriptor_json(source: &str) -> Result<SkillDescriptor, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("skill descriptor JSON could not be parsed: {error}"))?;
    let validation = validate_skill_descriptor_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("skill descriptor JSON is invalid: {messages}"));
    }
    let Some(descriptor) = validation.descriptor else {
        return Err(
            "skill descriptor JSON validation did not produce a typed descriptor".to_owned(),
        );
    };
    let canonical = serialize_skill_descriptor_json(&descriptor)
        .map_err(|error| format!("skill descriptor JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err(
            "skill descriptor JSON is valid but is not the canonical projection".to_owned(),
        );
    }
    Ok(descriptor)
}

/// Parses and validates a skill descriptor without filesystem access.
///
/// # Panics
///
/// Panics only if the checked-in descriptor JSON Schema is malformed. That is a
/// build-time repository invariant covered by the schema tests.
#[must_use]
pub fn validate_skill_descriptor_yaml(source: &str) -> SkillDescriptorValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(
                "JACQUES-SKILL-001",
                format!("Skill descriptor YAML could not be parsed: {error}"),
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-SKILL-002",
            "The skill descriptor root must be a mapping.".to_owned(),
        );
    };
    let mut diagnostics = validate_keys(root);
    let schema = serde_json::from_str::<Value>(SKILL_DESCRIPTOR_SCHEMA)
        .expect("checked-in skill descriptor schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in skill descriptor schema must compile");
    if !validator.is_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-004",
            "Skill descriptor does not satisfy the v1 structural contract.".to_owned(),
        ));
    }
    let descriptor = match serde_json::from_value::<SkillDescriptor>(raw) {
        Ok(descriptor) => Some(descriptor),
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-004",
                format!("Skill descriptor fields do not match the v1 contract: {error}"),
            ));
            None
        }
    };
    if let Some(descriptor) = &descriptor {
        validate_semantics(descriptor, &mut diagnostics);
    }
    SkillDescriptorValidation {
        descriptor,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_keys(root: &serde_json::Map<String, Value>) -> Vec<Diagnostic> {
    const ALLOWED: &[&str] = &[
        "schemaVersion",
        "skill",
        "provides",
        "accepts",
        "produces",
        "ordering",
        "mutatesRepository",
        "supportedHosts",
        "fallback",
    ];
    root.keys()
        .filter(|key| !ALLOWED.contains(&key.as_str()) && !is_extension_key(key))
        .map(|key| {
            diagnostic(
                "JACQUES-SKILL-003",
                format!("Unknown ordinary key '{key}'."),
            )
        })
        .collect()
}

fn validate_semantics(descriptor: &SkillDescriptor, diagnostics: &mut Vec<Diagnostic>) {
    if descriptor.schema_version != 1 {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-005",
            "schemaVersion must be 1.".to_owned(),
        ));
    }
    if !is_identifier(&descriptor.skill) {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-006",
            format!("Invalid skill name '{}'.", descriptor.skill),
        ));
    }
    validate_unique_identifiers(&descriptor.provides, "capability", true, diagnostics);
    validate_unique_identifiers(&descriptor.accepts, "accepted artifact", false, diagnostics);
    validate_unique_identifiers(
        &descriptor.produces,
        "produced artifact",
        false,
        diagnostics,
    );
    validate_unique_identifiers(&descriptor.supported_hosts, "host", false, diagnostics);
    if descriptor
        .fallback
        .as_ref()
        .is_some_and(|value| !is_identifier(value))
    {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-006",
            "fallback must be a valid skill name.".to_owned(),
        ));
    }
    if descriptor.fallback.as_ref() == Some(&descriptor.skill) {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-007",
            "fallback must not name the skill itself.".to_owned(),
        ));
    }
}

fn validate_unique_identifiers(
    values: &[String],
    label: &str,
    capability: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut unique = BTreeSet::new();
    for value in values {
        let valid = if capability {
            is_capability(value)
        } else {
            is_identifier(value)
        };
        if !valid || !unique.insert(value) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-006",
                format!("Invalid or duplicate {label} '{value}'."),
            ));
        }
    }
}

fn invalid(code: &str, message: String) -> SkillDescriptorValidation {
    SkillDescriptorValidation {
        descriptor: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn diagnostic(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}

fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_capability(value: &str) -> bool {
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
