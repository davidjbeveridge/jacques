//! Restricted, pure DTCG 2025.10 projection for presentation registries.
//!
//! This intentionally supports only one-mode registries with direct values. It never resolves
//! aliases or chooses among modes, because either action would silently flatten JACQUES semantics.

use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{design_contract::ExchangeClassification, registry::PresentationRegistry};

const DTCG_2025_10_SCHEMA: &str = "https://www.designtokens.org/schemas/2025.10/format.json";

/// A machine-readable reason why a projection is unavailable or lossy.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DtcgProjectionIssue {
    /// Stable issue code.
    pub code: String,
    /// Canonical JACQUES registry pointer.
    pub pointer: String,
    /// Concrete explanation of the unavailable or omitted source value.
    pub message: String,
}

/// The result of attempting the restricted DTCG 2025.10 projection.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DtcgProjection {
    /// Fidelity classification for this exchange.
    pub classification: ExchangeClassification,
    /// Deterministic pretty-printed DTCG JSON when projection is available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// All unsupported source features, sorted by pointer and code.
    pub issues: Vec<DtcgProjectionIssue>,
    /// JACQUES source semantics deliberately omitted from an otherwise available DTCG projection.
    pub losses: Vec<DtcgProjectionIssue>,
    /// Local validation diagnostics for callers that already consume JACQUES reports.
    #[serde(skip)]
    pub report: ValidationReport,
}

impl DtcgProjection {
    /// Returns true when a DTCG document was safely produced.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.classification != ExchangeClassification::Unavailable && self.source.is_some()
    }
}

/// Projects a validated presentation registry into a deliberately restricted DTCG 2025.10 file.
///
/// The caller normally supplies a registry returned by
/// [`crate::validate_presentation_registry_yaml`]. This function still validates the subset it
/// relies on, so hand-constructed registries cannot cause aliases, multiple modes, unsupported
/// types, malformed values, or token-path collisions to be flattened silently.
#[must_use]
#[allow(clippy::too_many_lines)] // Every unsupported registry field is checked together before any output is emitted.
pub fn project_dtcg_2025_10(registry: &PresentationRegistry) -> DtcgProjection {
    let mut issues = Vec::new();
    let losses = registry_metadata_losses(registry);

    for key in registry.extensions.keys() {
        issue(
            &mut issues,
            "JACQUES-DTCG-008",
            format!("/{}", pointer_escape(key)),
            "The default DTCG profile does not emit JACQUES registry extensions.".to_owned(),
        );
    }

    if registry.modes.len() != 1 {
        issue(
            &mut issues,
            "JACQUES-DTCG-001",
            "/modes",
            format!(
                "DTCG 2025.10 restricted projection requires exactly one mode; registry declares {}.",
                registry.modes.len()
            ),
        );
    }

    let mode_id = registry.modes.first().map(|mode| mode.id.as_str());
    if let Some(mode) = registry.modes.first() {
        if mode.extends.is_some() {
            issue(
                &mut issues,
                "JACQUES-DTCG-002",
                "/modes/0/extends",
                "DTCG restricted projection does not flatten mode inheritance.".to_owned(),
            );
        }
        if registry.default_mode != mode.id {
            issue(
                &mut issues,
                "JACQUES-DTCG-003",
                "/defaultMode",
                "The only DTCG-exportable mode must also be the registry defaultMode.".to_owned(),
            );
        }
    }

    for (index, mode) in registry.modes.iter().enumerate() {
        for key in mode.extensions.keys() {
            issue(
                &mut issues,
                "JACQUES-DTCG-009",
                format!("/modes/{index}/{}", pointer_escape(key)),
                "The default DTCG profile does not emit JACQUES mode extensions.".to_owned(),
            );
        }
    }

    let mut root = Map::new();
    root.insert(
        "$schema".to_owned(),
        Value::String(DTCG_2025_10_SCHEMA.to_owned()),
    );
    root.insert(
        "$description".to_owned(),
        Value::String(
            "JACQUES restricted portable projection: one mode, direct color, dimension, and fontFamily values only."
                .to_owned(),
        ),
    );

    for (index, variable) in registry.variables.iter().enumerate() {
        let pointer = format!("/variables/{index}");
        if variable.domain.is_some()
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
            || variable.recipe.is_some()
        {
            issue(
                &mut issues,
                "JACQUES-DTCG-023",
                &pointer,
                "DTCG restricted projection does not emit enriched JACQUES semantic-variable metadata, constraints, or recipes."
                    .to_owned(),
            );
        }
        if variable.editable.is_some() {
            issue(
                &mut issues,
                "JACQUES-DTCG-010",
                format!("{pointer}/editable"),
                "The default DTCG profile does not emit JACQUES editable metadata.".to_owned(),
            );
        }
        if variable.projections.is_some() {
            issue(
                &mut issues,
                "JACQUES-DTCG-011",
                format!("{pointer}/projections"),
                "The default DTCG profile does not emit JACQUES adapter projections.".to_owned(),
            );
        }
        for key in variable.extensions.keys() {
            issue(
                &mut issues,
                "JACQUES-DTCG-012",
                format!("{pointer}/{}", pointer_escape(key)),
                "The default DTCG profile does not emit JACQUES variable extensions.".to_owned(),
            );
        }
        for (value_mode, raw_value) in &variable.values {
            if Some(value_mode.as_str()) != mode_id {
                issue(
                    &mut issues,
                    "JACQUES-DTCG-021",
                    format!("{pointer}/values/{}", pointer_escape(value_mode)),
                    format!(
                        "DTCG restricted projection requires values only for the sole declared mode '{}'.",
                        mode_id.unwrap_or("<none>")
                    ),
                );
            }
            if is_alias(raw_value) {
                issue(
                    &mut issues,
                    "JACQUES-DTCG-004",
                    format!("{pointer}/values/{}", pointer_escape(value_mode)),
                    "DTCG restricted projection does not flatten JACQUES variable aliases."
                        .to_owned(),
                );
            }
        }

        let Some(mode_id) = mode_id else {
            continue;
        };
        let Some(raw_value) = variable.values.get(mode_id) else {
            issue(
                &mut issues,
                "JACQUES-DTCG-005",
                format!("{pointer}/values"),
                format!(
                    "Variable '{}' has no direct value for the only declared mode '{mode_id}'.",
                    variable.id
                ),
            );
            continue;
        };
        if is_alias(raw_value) {
            continue;
        }
        let segments = match dtcg_path_segments(&variable.id) {
            Ok(segments) => segments,
            Err(message) => {
                issue(
                    &mut issues,
                    "JACQUES-DTCG-022",
                    format!("{pointer}/id"),
                    message,
                );
                continue;
            }
        };
        if variable.value_type == "fontFamily" && has_css_font_syntax(raw_value) {
            issue(
                &mut issues,
                "JACQUES-DTCG-013",
                format!("{pointer}/values/{mode_id}"),
                "Quoted or escaped CSS font-family syntax is not supported by the restricted DTCG projection."
                    .to_owned(),
            );
            continue;
        }

        let Some(value) = dtcg_value(&variable.value_type, raw_value) else {
            issue(
                &mut issues,
                "JACQUES-DTCG-006",
                format!("{pointer}/values/{mode_id}"),
                format!(
                    "Variable '{}' of type '{}' has no supported direct DTCG 2025.10 value.",
                    variable.id, variable.value_type
                ),
            );
            continue;
        };
        if let Err(message) = insert_token(&mut root, &segments, &variable.value_type, value) {
            issue(&mut issues, "JACQUES-DTCG-007", &pointer, message);
        }
    }

    if !issues.is_empty() {
        return unavailable(issues, losses);
    }

    let source = match serde_json::to_string_pretty(&Value::Object(root)) {
        Ok(source) => source,
        Err(error) => {
            issue(
                &mut issues,
                "JACQUES-DTCG-020",
                "/",
                format!("DTCG JSON serialization failed unexpectedly: {error}"),
            );
            return unavailable(issues, losses);
        }
    };

    DtcgProjection {
        classification: ExchangeClassification::Lossy,
        source: Some(source),
        issues,
        losses: losses.clone(),
        report: projection_report(&[], &losses),
    }
}

fn dtcg_path_segments(variable_id: &str) -> Result<Vec<&str>, String> {
    let segments = variable_id.split('.').collect::<Vec<_>>();
    if segments.iter().all(|segment| is_dtcg_path_segment(segment)) {
        return Ok(segments);
    }
    Err(format!(
        "Variable id '{variable_id}' cannot be converted to a safe DTCG token path; every dot-separated segment must start with a lowercase ASCII letter and contain only lowercase ASCII letters, digits, or hyphens."
    ))
}

fn is_dtcg_path_segment(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn unavailable(
    mut issues: Vec<DtcgProjectionIssue>,
    mut losses: Vec<DtcgProjectionIssue>,
) -> DtcgProjection {
    issues.sort_by(|left, right| {
        (&left.pointer, &left.code, &left.message).cmp(&(
            &right.pointer,
            &right.code,
            &right.message,
        ))
    });
    losses.sort_by(|left, right| {
        (&left.pointer, &left.code, &left.message).cmp(&(
            &right.pointer,
            &right.code,
            &right.message,
        ))
    });
    let report = projection_report(&issues, &losses);
    DtcgProjection {
        classification: ExchangeClassification::Unavailable,
        source: None,
        issues,
        losses: losses.clone(),
        report,
    }
}

fn projection_report(
    issues: &[DtcgProjectionIssue],
    losses: &[DtcgProjectionIssue],
) -> ValidationReport {
    let errors = issues.iter().map(|item| {
        Diagnostic::new(&item.code, Severity::Error, &item.message, None).with_context(
            &item.pointer,
            "This registry feature cannot be represented by the restricted portable DTCG projection.",
            "Use a one-mode registry with direct supported values, or use the JACQUES extended exchange profile.",
        )
    });
    let warnings = losses.iter().map(|item| {
        Diagnostic::new(&item.code, Severity::Warning, &item.message, None).with_context(
            &item.pointer,
            "This JACQUES registry semantic has no representation in the restricted portable DTCG projection.",
            "Use the JACQUES extended exchange profile when this metadata must be retained.",
        )
    });
    ValidationReport::new(errors.chain(warnings).collect())
}

fn registry_metadata_losses(registry: &PresentationRegistry) -> Vec<DtcgProjectionIssue> {
    [
        (
            "JACQUES-DTCG-014",
            "/schemaVersion",
            "DTCG does not retain the JACQUES presentation-registry schemaVersion.",
        ),
        (
            "JACQUES-DTCG-015",
            "/kind",
            "DTCG does not retain the JACQUES presentation-registry kind.",
        ),
        (
            "JACQUES-DTCG-016",
            "/id",
            "DTCG does not retain the JACQUES presentation-registry id.",
        ),
        (
            "JACQUES-DTCG-017",
            "/version",
            "DTCG does not retain the JACQUES presentation-registry version.",
        ),
        (
            "JACQUES-DTCG-018",
            "/defaultMode",
            "DTCG does not retain the JACQUES presentation-registry defaultMode.",
        ),
    ]
    .into_iter()
    .map(|(code, pointer, message)| DtcgProjectionIssue {
        code: code.to_owned(),
        pointer: pointer.to_owned(),
        message: message.to_owned(),
    })
    .chain(registry.modes.first().map(|mode| DtcgProjectionIssue {
        code: "JACQUES-DTCG-019".to_owned(),
        pointer: "/modes/0/id".to_owned(),
        message: format!(
            "DTCG does not retain the JACQUES presentation mode id '{}'.",
            mode.id
        ),
    }))
    .collect()
}

fn pointer_escape(value: &str) -> String {
    value.replace('~', "~0").replace('/', "~1")
}

fn issue(
    issues: &mut Vec<DtcgProjectionIssue>,
    code: &str,
    pointer: impl Into<String>,
    message: String,
) {
    issues.push(DtcgProjectionIssue {
        code: code.to_owned(),
        pointer: pointer.into(),
        message,
    });
}

fn is_alias(value: &str) -> bool {
    value
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .is_some()
}

fn dtcg_value(value_type: &str, raw: &str) -> Option<Value> {
    match value_type {
        "color" => srgb_color(raw),
        "dimension" => dimension(raw),
        "fontFamily" => font_families(raw),
        _ => None,
    }
}

fn srgb_color(value: &str) -> Option<Value> {
    let hex = value.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let component = |offset| u8::from_str_radix(&hex[offset..offset + 2], 16).ok();
    let red = component(0)?;
    let green = component(2)?;
    let blue = component(4)?;
    let alpha = if hex.len() == 8 {
        Some(component(6)?)
    } else {
        None
    };
    let mut output = Map::from_iter([
        ("colorSpace".to_owned(), Value::String("srgb".to_owned())),
        (
            "components".to_owned(),
            Value::Array(vec![number(red)?, number(green)?, number(blue)?]),
        ),
        (
            "hex".to_owned(),
            Value::String(format!("#{red:02x}{green:02x}{blue:02x}")),
        ),
    ]);
    if let Some(alpha) = alpha {
        output.insert("alpha".to_owned(), number(alpha)?);
    }
    Some(Value::Object(output))
}

fn number(value: u8) -> Option<Value> {
    serde_json::Number::from_f64(f64::from(value) / 255.0).map(Value::Number)
}

fn dimension(value: &str) -> Option<Value> {
    let (number_text, unit) = value
        .strip_suffix("rem")
        .map(|number| (number, "rem"))
        .or_else(|| value.strip_suffix("px").map(|number| (number, "px")))?;
    if number_text.is_empty() || number_text.chars().any(char::is_whitespace) {
        return None;
    }
    let number = number_text
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())?;
    Some(Value::Object(Map::from_iter([
        (
            "value".to_owned(),
            Value::Number(serde_json::Number::from_f64(number)?),
        ),
        ("unit".to_owned(), Value::String(unit.to_owned())),
    ])))
}

fn font_families(value: &str) -> Option<Value> {
    let values = value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| Value::String(item.to_owned()))
        .collect::<Vec<_>>();
    (!values.is_empty() && values.len() == value.split(',').count()).then_some(Value::Array(values))
}

fn has_css_font_syntax(value: &str) -> bool {
    value
        .chars()
        .any(|character| matches!(character, '\'' | '"' | '\\'))
}

fn insert_token(
    root: &mut Map<String, Value>,
    segments: &[&str],
    value_type: &str,
    value: Value,
) -> Result<(), String> {
    let (segment, remainder) = segments
        .split_first()
        .ok_or_else(|| "A variable id cannot be empty in a DTCG token path.".to_owned())?;
    if remainder.is_empty() {
        if root.contains_key(*segment) {
            return Err(format!(
                "DTCG token path '{}' collides with an existing token or group.",
                segments.join(".")
            ));
        }
        root.insert(
            (*segment).to_owned(),
            Value::Object(Map::from_iter([
                ("$type".to_owned(), Value::String(value_type.to_owned())),
                ("$value".to_owned(), value),
            ])),
        );
        return Ok(());
    }

    let entry = root
        .entry((*segment).to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(group) = entry.as_object_mut() else {
        return Err(format!(
            "DTCG token path '{}' collides with an existing token.",
            segments.join(".")
        ));
    };
    if group.contains_key("$value") || group.contains_key("$type") {
        return Err(format!(
            "DTCG token path '{}' extends an existing token.",
            segments.join(".")
        ));
    }
    insert_token(group, remainder, value_type, value)
}
