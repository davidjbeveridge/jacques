//! In-memory, revision-bound development presentation previews.
//!
//! This module owns transient preview state only. Callers provide already
//! declared workspace/worktree/session/revision identities and a parsed
//! canonical registry. A future daemon owns caller authentication, registry
//! loading, revision observation, and sharing this store with Studio and MCP.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use jacques_core::{
    PresentationConstraint, PresentationRegistry, PresentationUnit, PresentationVariable,
    PresentationVariableKind, resolve_presentation_mode,
};
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};

/// Maximum UTF-8 byte length accepted for one preview identifier.
pub const MAX_PREVIEW_IDENTIFIER_BYTES: usize = 128;
/// Maximum UTF-8 byte length accepted for one preview presentation value.
pub const MAX_PREVIEW_VALUE_BYTES: usize = 256;
/// Maximum retained undo or redo states for one preview session.
pub const MAX_PREVIEW_HISTORY: usize = 100;

/// Opaque caller scope required for every preview-store operation.
///
/// These identifiers are compared exactly; they are not paths, credentials, or
/// Git revisions resolved by this module.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewAccess {
    pub workspace_id: String,
    pub worktree_id: String,
    pub session_id: String,
    pub expected_revision: String,
}

/// Input used to create one isolated, in-memory preview session.
#[derive(Clone, Debug)]
pub struct PreviewSessionOpen {
    pub access: PreviewAccess,
    pub registry: PresentationRegistry,
    pub initial_mode: Option<String>,
    pub initial_profile: Option<String>,
}

/// One reversible preview intent.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum PreviewChange {
    SetVariable { variable_id: String, value: String },
    SetMode { mode_id: String },
    SetProfile { profile_id: Option<String> },
}

/// A preview-only variable override, ordered by mode, profile, then variable.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewOverride {
    pub mode_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    pub variable_id: String,
    pub value: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewState {
    active_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_profile: Option<String>,
    overrides: BTreeMap<(String, Option<String>, String), String>,
}

/// The before/after state produced by one accepted preview operation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewChangeSet {
    pub change: PreviewChange,
    pub before: PreviewSnapshot,
    pub after: PreviewSnapshot,
}

/// Deterministic, serializable session state for Studio, MCP, or a daemon.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSnapshot {
    pub access: PreviewAccess,
    pub active_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    pub overrides: Vec<PreviewOverride>,
    pub resolved_values: BTreeMap<String, String>,
    /// Whether the current mode, profile, or override state differs from the
    /// server-established session opening state. This is preview-only and does
    /// not imply persistence or approval.
    pub has_changes: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub diagnostics: ValidationReport,
}

#[derive(Clone, Debug)]
struct PreviewSession {
    access: PreviewAccess,
    registry: PresentationRegistry,
    initial_state: PreviewState,
    state: PreviewState,
    undo: Vec<PreviewState>,
    redo: Vec<PreviewState>,
}

/// A pure in-memory owner of isolated development preview sessions.
#[derive(Debug, Default)]
pub struct PreviewStore {
    sessions: BTreeMap<(String, String, String), PreviewSession>,
}

/// An operation refusal with deterministic diagnostics.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewStoreError {
    pub report: ValidationReport,
}

impl fmt::Display for PreviewStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = self
            .report
            .diagnostics()
            .first()
            .map_or("preview operation was refused", |diagnostic| {
                diagnostic.message.as_str()
            });
        formatter.write_str(message)
    }
}

impl Error for PreviewStoreError {}

impl PreviewStore {
    /// Creates a store with no sessions and no external resources.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a revision-bound session. Reusing an exact session identity is refused.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics when the session already exists or
    /// the requested mode/profile is not declared by the supplied registry.
    pub fn open(
        &mut self,
        input: PreviewSessionOpen,
    ) -> Result<PreviewSnapshot, PreviewStoreError> {
        validate_access(&input.access)?;
        validate_identifier("initial mode", input.initial_mode.as_deref())?;
        validate_identifier("initial profile", input.initial_profile.as_deref())?;
        let key = session_key(&input.access);
        if self.sessions.contains_key(&key) {
            return Err(refusal(
                "JACQUES-PREVIEW-001",
                "A preview session already exists for this workspace, worktree, and session.",
            ));
        }
        let mode = input
            .initial_mode
            .unwrap_or_else(|| input.registry.default_mode.clone());
        validate_mode(&input.registry, &mode)?;
        validate_profile(&input.registry, input.initial_profile.as_deref())?;
        let initial_state = PreviewState {
            active_mode: mode,
            active_profile: input.initial_profile,
            overrides: BTreeMap::new(),
        };
        let session = PreviewSession {
            access: input.access.clone(),
            registry: input.registry,
            initial_state: initial_state.clone(),
            state: initial_state,
            undo: Vec::new(),
            redo: Vec::new(),
        };
        let snapshot = snapshot(&session);
        self.sessions.insert(key, session);
        Ok(snapshot)
    }

    /// Returns a session snapshot only when every scope and revision field matches.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics for a missing session or revision drift.
    pub fn inspect(&self, access: &PreviewAccess) -> Result<PreviewSnapshot, PreviewStoreError> {
        Ok(snapshot(self.session(access)?))
    }

    /// Applies an immediately visible but nonpersistent reversible change.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics for scope/revision mismatch or an
    /// unavailable, unknown, locked, or constraint-violating change.
    pub fn apply(
        &mut self,
        access: &PreviewAccess,
        change: PreviewChange,
    ) -> Result<PreviewChangeSet, PreviewStoreError> {
        let session = self.session_mut(access)?;
        let before = snapshot(session);
        let candidate = mutate_candidate(session, &change)?;
        push_history(&mut session.undo, session.state.clone());
        session.state = candidate;
        session.redo.clear();
        let after = snapshot(session);
        Ok(PreviewChangeSet {
            change,
            before,
            after,
        })
    }

    /// Restores the most recent preview-only state, if one exists.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics for scope/revision mismatch or an
    /// empty undo history.
    pub fn undo(&mut self, access: &PreviewAccess) -> Result<PreviewSnapshot, PreviewStoreError> {
        let session = self.session_mut(access)?;
        let Some(previous) = session.undo.pop() else {
            return Err(refusal(
                "JACQUES-PREVIEW-010",
                "There is no preview operation to undo.",
            ));
        };
        push_history(&mut session.redo, session.state.clone());
        session.state = previous;
        Ok(snapshot(session))
    }

    /// Reapplies the most recently undone preview-only state, if one exists.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics for scope/revision mismatch or an
    /// empty redo history.
    pub fn redo(&mut self, access: &PreviewAccess) -> Result<PreviewSnapshot, PreviewStoreError> {
        let session = self.session_mut(access)?;
        let Some(next) = session.redo.pop() else {
            return Err(refusal(
                "JACQUES-PREVIEW-011",
                "There is no preview operation to redo.",
            ));
        };
        push_history(&mut session.undo, session.state.clone());
        session.state = next;
        Ok(snapshot(session))
    }

    /// Clears every override and restores the session's declared initial mode/profile.
    ///
    /// # Errors
    ///
    /// Returns deterministic diagnostics for a missing session or revision drift.
    pub fn reset(&mut self, access: &PreviewAccess) -> Result<PreviewSnapshot, PreviewStoreError> {
        let session = self.session_mut(access)?;
        let initial = session.initial_state.clone();
        if session.state != initial {
            push_history(&mut session.undo, session.state.clone());
            session.state = initial;
            session.redo.clear();
        }
        Ok(snapshot(session))
    }

    fn session(&self, access: &PreviewAccess) -> Result<&PreviewSession, PreviewStoreError> {
        validate_access(access)?;
        let key = session_key(access);
        let Some(session) = self.sessions.get(&key) else {
            return Err(refusal(
                "JACQUES-PREVIEW-002",
                "No preview session exists for this workspace, worktree, and session.",
            ));
        };
        if session.access.expected_revision != access.expected_revision {
            return Err(refusal(
                "JACQUES-PREVIEW-003",
                "Preview session revision does not match the expected revision.",
            ));
        }
        Ok(session)
    }

    fn session_mut(
        &mut self,
        access: &PreviewAccess,
    ) -> Result<&mut PreviewSession, PreviewStoreError> {
        validate_access(access)?;
        let key = session_key(access);
        let Some(session) = self.sessions.get_mut(&key) else {
            return Err(refusal(
                "JACQUES-PREVIEW-002",
                "No preview session exists for this workspace, worktree, and session.",
            ));
        };
        if session.access.expected_revision != access.expected_revision {
            return Err(refusal(
                "JACQUES-PREVIEW-003",
                "Preview session revision does not match the expected revision.",
            ));
        }
        Ok(session)
    }
}

fn session_key(access: &PreviewAccess) -> (String, String, String) {
    (
        access.workspace_id.clone(),
        access.worktree_id.clone(),
        access.session_id.clone(),
    )
}

fn refusal(code: &str, message: &str) -> PreviewStoreError {
    PreviewStoreError {
        report: ValidationReport::new(vec![Diagnostic::new(code, Severity::Error, message, None)]),
    }
}

fn validate_access(access: &PreviewAccess) -> Result<(), PreviewStoreError> {
    for (name, value) in [
        ("workspace", access.workspace_id.as_str()),
        ("worktree", access.worktree_id.as_str()),
        ("session", access.session_id.as_str()),
        ("expected revision", access.expected_revision.as_str()),
    ] {
        validate_identifier(name, Some(value))?;
    }
    Ok(())
}

fn validate_identifier(name: &str, value: Option<&str>) -> Result<(), PreviewStoreError> {
    let Some(value) = value else {
        return Ok(());
    };
    if value.is_empty() || value.len() > MAX_PREVIEW_IDENTIFIER_BYTES {
        return Err(refusal(
            "JACQUES-PREVIEW-012",
            &format!("Preview {name} must be 1 to {MAX_PREVIEW_IDENTIFIER_BYTES} bytes."),
        ));
    }
    Ok(())
}

fn push_history(history: &mut Vec<PreviewState>, state: PreviewState) {
    if history.len() == MAX_PREVIEW_HISTORY {
        history.remove(0);
    }
    history.push(state);
}

fn validate_mode(registry: &PresentationRegistry, mode: &str) -> Result<(), PreviewStoreError> {
    let resolution = resolve_presentation_mode(registry, mode);
    if resolution.is_valid() {
        Ok(())
    } else {
        Err(PreviewStoreError {
            report: resolution.report,
        })
    }
}

fn validate_profile(
    registry: &PresentationRegistry,
    profile: Option<&str>,
) -> Result<(), PreviewStoreError> {
    let declared = registry
        .variables
        .iter()
        .flat_map(|variable| variable.constraints.iter())
        .filter_map(|constraint| match constraint {
            PresentationConstraint::Profiles { allowed } => Some(allowed),
            _ => None,
        })
        .any(|allowed| profile.is_some_and(|id| allowed.iter().any(|candidate| candidate == id)));
    match (profile, declared) {
        (None, _) | (Some(_), true) => Ok(()),
        (Some(profile), false) => Err(refusal(
            "JACQUES-PREVIEW-004",
            &format!("Profile '{profile}' is not declared by the presentation registry."),
        )),
    }
}

fn mutate_candidate(
    session: &PreviewSession,
    change: &PreviewChange,
) -> Result<PreviewState, PreviewStoreError> {
    let mut candidate = session.state.clone();
    match change {
        PreviewChange::SetMode { mode_id } => {
            validate_identifier("mode", Some(mode_id))?;
            validate_mode(&session.registry, mode_id)?;
            candidate.active_mode.clone_from(mode_id);
        }
        PreviewChange::SetProfile { profile_id } => {
            validate_identifier("profile", profile_id.as_deref())?;
            validate_profile(&session.registry, profile_id.as_deref())?;
            candidate.active_profile.clone_from(profile_id);
        }
        PreviewChange::SetVariable { variable_id, value } => {
            validate_identifier("variable", Some(variable_id))?;
            validate_value_length(value)?;
            let variable = session
                .registry
                .variables
                .iter()
                .find(|variable| variable.id == *variable_id)
                .ok_or_else(|| {
                    refusal(
                        "JACQUES-PREVIEW-005",
                        &format!(
                            "Variable '{variable_id}' is not declared by the presentation registry."
                        ),
                    )
                })?;
            validate_variable(
                variable,
                &candidate.active_mode,
                candidate.active_profile.as_deref(),
                value,
            )?;
            candidate.overrides.insert(
                (
                    candidate.active_mode.clone(),
                    candidate.active_profile.clone(),
                    variable_id.clone(),
                ),
                value.clone(),
            );
            validate_contrast_constraints(session, &candidate)?;
        }
    }
    Ok(candidate)
}

#[allow(clippy::too_many_lines)] // Maps the finite registry constraint vocabulary to preview inputs.
fn validate_variable(
    variable: &PresentationVariable,
    mode: &str,
    profile: Option<&str>,
    value: &str,
) -> Result<(), PreviewStoreError> {
    if !variable.is_editable_in_dev() {
        return Err(refusal(
            "JACQUES-PREVIEW-006",
            &format!(
                "Variable '{}' is not editable in a development preview.",
                variable.id
            ),
        ));
    }
    if !variable.allowed_modes.is_empty()
        && !variable.allowed_modes.iter().any(|allowed| allowed == mode)
    {
        return Err(refusal(
            "JACQUES-PREVIEW-007",
            &format!(
                "Variable '{}' is unavailable in mode '{mode}'.",
                variable.id
            ),
        ));
    }
    let enum_values = variable
        .constraints
        .iter()
        .find_map(|constraint| match constraint {
            PresentationConstraint::EnumValues { values } => Some(values),
            _ => None,
        });
    if let Some(values) = enum_values {
        if unsafe_value_syntax(value) {
            return Err(invalid_value(variable));
        }
        if !values.iter().any(|allowed| allowed == value) {
            return Err(refusal(
                "JACQUES-PREVIEW-009",
                &format!(
                    "Value for '{}' is not one of its declared enum values.",
                    variable.id
                ),
            ));
        }
    } else {
        validate_presentation_value(variable, value)?;
    }
    for constraint in &variable.constraints {
        match constraint {
            PresentationConstraint::Modes { allowed }
                if !allowed.iter().any(|allowed| allowed == mode) =>
            {
                return Err(refusal(
                    "JACQUES-PREVIEW-007",
                    &format!(
                        "Variable '{}' is unavailable in mode '{mode}'.",
                        variable.id
                    ),
                ));
            }
            PresentationConstraint::Profiles { allowed }
                if !profile.is_some_and(|id| allowed.iter().any(|allowed| allowed == id)) =>
            {
                return Err(refusal(
                    "JACQUES-PREVIEW-008",
                    &format!(
                        "Variable '{}' is unavailable for the active profile.",
                        variable.id
                    ),
                ));
            }
            PresentationConstraint::Minimum { value: minimum } => {
                let (numeric, _) = numeric(value).ok_or_else(|| {
                    refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' must be numeric.", variable.id),
                    )
                })?;
                if numeric < minimum.as_f64().unwrap_or(f64::NEG_INFINITY) {
                    return Err(refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' is below its minimum.", variable.id),
                    ));
                }
            }
            PresentationConstraint::Maximum { value: maximum } => {
                let (numeric, _) = numeric(value).ok_or_else(|| {
                    refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' must be numeric.", variable.id),
                    )
                })?;
                if numeric > maximum.as_f64().unwrap_or(f64::INFINITY) {
                    return Err(refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' is above its maximum.", variable.id),
                    ));
                }
            }
            PresentationConstraint::Unit { value: unit } => {
                let (_, actual) = numeric(value).ok_or_else(|| {
                    refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' must be numeric.", variable.id),
                    )
                })?;
                if actual != Some(*unit) {
                    return Err(refusal(
                        "JACQUES-PREVIEW-009",
                        &format!("Value for '{}' must use the declared unit.", variable.id),
                    ));
                }
            }
            _ => {}
        }
    }
    let step = variable
        .constraints
        .iter()
        .rev()
        .find_map(|constraint| match constraint {
            PresentationConstraint::Step { value } => value.as_f64(),
            _ => None,
        });
    if let Some(step) = step.filter(|step| *step > 0.0) {
        let (numeric, _) = numeric(value).ok_or_else(|| {
            refusal(
                "JACQUES-PREVIEW-009",
                &format!("Value for '{}' must be numeric.", variable.id),
            )
        })?;
        let minimum = variable
            .constraints
            .iter()
            .rev()
            .find_map(|constraint| match constraint {
                PresentationConstraint::Minimum { value } => value.as_f64(),
                _ => None,
            });
        let origin = minimum.unwrap_or(0.0);
        let remainder = ((numeric - origin) / step).round();
        if ((numeric - origin) / step - remainder).abs() > 1e-9 {
            return Err(refusal(
                "JACQUES-PREVIEW-009",
                &format!("Value for '{}' violates its declared step.", variable.id),
            ));
        }
    }
    Ok(())
}

fn validate_contrast_constraints(
    session: &PreviewSession,
    state: &PreviewState,
) -> Result<(), PreviewStoreError> {
    let values = resolved_values(&session.registry, state);
    for variable in &session.registry.variables {
        for constraint in &variable.constraints {
            let PresentationConstraint::Contrast {
                foreground,
                background,
                minimum_ratio,
            } = constraint
            else {
                continue;
            };
            let Some(foreground_value) = values.get(foreground) else {
                continue;
            };
            let Some(background_value) = values.get(background) else {
                continue;
            };
            let (Some(foreground_rgb), Some(background_rgb), Some(minimum_ratio)) = (
                opaque_rgb(foreground_value),
                opaque_rgb(background_value),
                minimum_ratio.as_f64(),
            ) else {
                return Err(refusal(
                    "JACQUES-PREVIEW-009",
                    "Contrast evaluation supports only opaque #RGB or #RRGGBB preview values.",
                ));
            };
            if contrast_ratio(foreground_rgb, background_rgb) + f64::EPSILON < minimum_ratio {
                return Err(refusal(
                    "JACQUES-PREVIEW-009",
                    &format!(
                        "Contrast ratio for '{foreground}' and '{background}' is below minimumRatio {minimum_ratio}."
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_value_length(value: &str) -> Result<(), PreviewStoreError> {
    if value.is_empty() || value.len() > MAX_PREVIEW_VALUE_BYTES {
        return Err(refusal(
            "JACQUES-PREVIEW-009",
            &format!("Preview values must be 1 to {MAX_PREVIEW_VALUE_BYTES} bytes."),
        ));
    }
    Ok(())
}

fn validate_presentation_value(
    variable: &PresentationVariable,
    value: &str,
) -> Result<(), PreviewStoreError> {
    if unsafe_value_syntax(value) {
        return Err(invalid_value(variable));
    }
    let kind = variable.kind.or_else(|| legacy_kind(&variable.value_type));
    let valid = match kind {
        Some(PresentationVariableKind::Color) => opaque_hex_color(value),
        Some(PresentationVariableKind::Length | PresentationVariableKind::FontSize) => {
            numeric(value).is_some_and(|(_, unit)| {
                matches!(unit, Some(PresentationUnit::Px | PresentationUnit::Rem))
            })
        }
        Some(
            PresentationVariableKind::Number
            | PresentationVariableKind::FontWeight
            | PresentationVariableKind::LineHeight,
        ) => numeric(value).is_some_and(|(_, unit)| unit.is_none()),
        Some(PresentationVariableKind::Duration) => numeric(value).is_some_and(|(_, unit)| {
            matches!(unit, Some(PresentationUnit::Ms | PresentationUnit::S))
        }),
        Some(PresentationVariableKind::Boolean) => matches!(value, "true" | "false"),
        Some(PresentationVariableKind::FontFamily) => font_family(value),
        Some(PresentationVariableKind::Easing) => easing(value),
        Some(PresentationVariableKind::Enum | PresentationVariableKind::IconRole) => {
            identifier_value(value)
        }
        // Shadow values are accepted only through a declared finite enum
        // vocabulary. Free-form shadows and unmapped legacy types are not safe
        // preview input.
        Some(PresentationVariableKind::Shadow) | None => false,
    };
    if valid {
        Ok(())
    } else {
        Err(invalid_value(variable))
    }
}

fn unsafe_value_syntax(value: &str) -> bool {
    value.chars().any(char::is_control)
        || value.contains([';', '{', '}'])
        || value.to_ascii_lowercase().contains("url(")
        || value.to_ascii_lowercase().contains("var(")
        || value.to_ascii_lowercase().contains("expression(")
}

fn invalid_value(variable: &PresentationVariable) -> PreviewStoreError {
    refusal(
        "JACQUES-PREVIEW-009",
        &format!(
            "Value for '{}' is not a valid presentation value.",
            variable.id
        ),
    )
}

fn legacy_kind(value_type: &str) -> Option<PresentationVariableKind> {
    match value_type {
        "color" => Some(PresentationVariableKind::Color),
        "length" | "dimension" => Some(PresentationVariableKind::Length),
        "number" => Some(PresentationVariableKind::Number),
        "font-family" | "fontFamily" => Some(PresentationVariableKind::FontFamily),
        "font-size" | "fontSize" => Some(PresentationVariableKind::FontSize),
        "font-weight" | "fontWeight" => Some(PresentationVariableKind::FontWeight),
        "line-height" | "lineHeight" => Some(PresentationVariableKind::LineHeight),
        "duration" => Some(PresentationVariableKind::Duration),
        "easing" => Some(PresentationVariableKind::Easing),
        "shadow" => Some(PresentationVariableKind::Shadow),
        "enum" => Some(PresentationVariableKind::Enum),
        "boolean" => Some(PresentationVariableKind::Boolean),
        "icon-role" | "iconRole" => Some(PresentationVariableKind::IconRole),
        _ => None,
    }
}

fn opaque_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 6 | 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn identifier_value(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn font_family(value: &str) -> bool {
    value.split(',').all(|family| {
        let family = family.trim();
        !family.is_empty()
            && family
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'-' | b'_'))
    })
}

fn easing(value: &str) -> bool {
    matches!(
        value,
        "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out"
    ) || cubic_bezier(value)
}

fn cubic_bezier(value: &str) -> bool {
    let Some(arguments) = value
        .strip_prefix("cubic-bezier(")
        .and_then(|value| value.strip_suffix(')'))
    else {
        return false;
    };
    let values = arguments.split(',').map(str::trim).collect::<Vec<_>>();
    values.len() == 4
        && values
            .into_iter()
            .all(|value| numeric(value).is_some_and(|(_, unit)| unit.is_none()))
}

fn numeric(value: &str) -> Option<(f64, Option<PresentationUnit>)> {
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
                .filter(|number| number.is_finite())
                .map(|number| (number, Some(unit)));
        }
    }
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .map(|number| (number, None))
}

fn snapshot(session: &PreviewSession) -> PreviewSnapshot {
    let values = resolved_values(&session.registry, &session.state);
    let resolution = resolve_presentation_mode(&session.registry, &session.state.active_mode);
    let overrides = session
        .state
        .overrides
        .iter()
        .map(
            |((mode_id, profile_id, variable_id), value)| PreviewOverride {
                mode_id: mode_id.clone(),
                profile_id: profile_id.clone(),
                variable_id: variable_id.clone(),
                value: value.clone(),
            },
        )
        .collect();
    PreviewSnapshot {
        access: session.access.clone(),
        active_mode: session.state.active_mode.clone(),
        active_profile: session.state.active_profile.clone(),
        overrides,
        resolved_values: values,
        has_changes: session.state != session.initial_state,
        can_undo: !session.undo.is_empty(),
        can_redo: !session.redo.is_empty(),
        diagnostics: resolution.report,
    }
}

fn resolved_values(
    registry: &PresentationRegistry,
    state: &PreviewState,
) -> BTreeMap<String, String> {
    let mut values = resolve_presentation_mode(registry, &state.active_mode)
        .values
        .into_iter()
        .map(|(id, value)| (id, value.value))
        .collect::<BTreeMap<_, _>>();
    for ((mode, profile, variable), value) in &state.overrides {
        if mode == &state.active_mode && profile == &state.active_profile {
            values.insert(variable.clone(), value.clone());
        }
    }
    values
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
