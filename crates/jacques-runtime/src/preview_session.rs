//! A private-access façade over one in-memory development preview.
//!
//! This type is intentionally process-local. It lets a daemon, MCP server, or
//! Studio share one preview without ever serializing the caller scope that
//! authorizes the underlying store operations.

use std::collections::BTreeMap;
use std::sync::Mutex;

use jacques_types::ValidationReport;
use serde::Serialize;

use crate::{
    PreviewAccess, PreviewChange, PreviewChangeSet, PreviewOverride, PreviewSessionOpen,
    PreviewSnapshot, PreviewStore, PreviewStoreError, ReviewedPresentationRegistryChangeSummary,
};

/// Schema version for the sanitized shared-preview state.
pub const PRESENTATION_PREVIEW_SCHEMA_VERSION: &str = "jacques-presentation-preview/v1";

/// Schema version for a sanitized shared-preview before/after change set.
pub const PRESENTATION_PREVIEW_CHANGE_SET_SCHEMA_VERSION: &str =
    "jacques-presentation-preview-change-set/v1";

/// Schema version for the content-free proof that a reviewed registry plan
/// still exactly matches the active in-memory preview.
pub const REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION: &str =
    "jacques-reviewed-presentation-registry-preview-match/v1";

/// A sanitized, session-bound answer to whether one reviewed registry plan may
/// be persisted from the current preview.
///
/// It deliberately does not disclose preview values, review-plan values, or
/// private session access scope. The answer is meaningful only for this
/// process-local [`PreviewSession`] at the instant this method returned.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedPresentationRegistryPreviewMatch {
    pub schema_version: &'static str,
    pub eligible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

/// Sanitized preview state for a process-local [`PreviewSession`].
///
/// This DTO deliberately excludes the private access scope, including its
/// workspace, worktree, session, and expected-revision identifiers.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSessionSnapshot {
    pub schema_version: &'static str,
    pub active_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    pub overrides: Vec<PreviewOverride>,
    pub resolved_values: BTreeMap<String, String>,
    pub has_changes: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub diagnostics: ValidationReport,
}

/// Sanitized before/after state from one accepted preview operation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSessionChangeSet {
    pub schema_version: &'static str,
    pub change: PreviewChange,
    pub before: PreviewSessionSnapshot,
    pub after: PreviewSessionSnapshot,
}

/// One private, mutex-protected preview-store session.
///
/// The access scope is retained only inside this process. Callers operate on
/// the already-open session and receive only sanitized DTOs.
#[derive(Debug)]
pub struct PreviewSession {
    state: Mutex<PreviewSessionState>,
    access: PreviewAccess,
}

#[derive(Debug)]
struct PreviewSessionState {
    available: bool,
    store: PreviewStore,
}

impl PreviewSession {
    /// Opens one isolated, revision-bound preview session.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::open`].
    pub fn open(input: PreviewSessionOpen) -> Result<Self, PreviewStoreError> {
        let access = input.access.clone();
        let mut store = PreviewStore::new();
        store.open(input)?;
        Ok(Self {
            state: Mutex::new(PreviewSessionState {
                available: true,
                store,
            }),
            access,
        })
    }

    /// Returns whether this session can still serve preview operations.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.state().available
    }

    /// Permanently makes this session unavailable to callers.
    ///
    /// A host should call this after its Studio listener terminates. Closing is
    /// idempotent; every later preview operation returns `JACQUES-PREVIEW-013`.
    pub fn close(&self) {
        self.state().available = false;
    }

    /// Returns the current sanitized preview state.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::inspect`].
    pub fn snapshot(&self) -> Result<PreviewSessionSnapshot, PreviewStoreError> {
        self.available_state()?
            .store
            .inspect(&self.access)
            .map(sanitize_snapshot)
    }

    /// Applies one reversible, nonpersistent preview change.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::apply`].
    pub fn apply(
        &self,
        change: PreviewChange,
    ) -> Result<PreviewSessionChangeSet, PreviewStoreError> {
        let mut state = self.available_state()?;
        let change_set = state.store.apply(&self.access, change)?;
        Ok(sanitize_change_set(change_set))
    }

    /// Restores the most recently changed preview state.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::undo`].
    pub fn undo(&self) -> Result<PreviewSessionSnapshot, PreviewStoreError> {
        let mut state = self.available_state()?;
        let snapshot = state.store.undo(&self.access)?;
        Ok(sanitize_snapshot(snapshot))
    }

    /// Reapplies the most recently undone preview state.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::redo`].
    pub fn redo(&self) -> Result<PreviewSessionSnapshot, PreviewStoreError> {
        let mut state = self.available_state()?;
        let snapshot = state.store.redo(&self.access)?;
        Ok(sanitize_snapshot(snapshot))
    }

    /// Restores the state declared when this preview session opened.
    ///
    /// # Errors
    ///
    /// Returns the same deterministic refusal diagnostics as [`PreviewStore::reset`].
    pub fn reset(&self) -> Result<PreviewSessionSnapshot, PreviewStoreError> {
        let mut state = self.available_state()?;
        let snapshot = state.store.reset(&self.access)?;
        Ok(sanitize_snapshot(snapshot))
    }

    /// Proves that an accepted reviewed registry plan exactly matches this
    /// active in-memory preview without consulting or mutating repository
    /// source.
    ///
    /// # Errors
    ///
    /// Returns `JACQUES-PREVIEW-013` if this process-local session is unavailable.
    pub fn reviewed_presentation_registry_preview_match(
        &self,
        summary: &ReviewedPresentationRegistryChangeSummary,
    ) -> Result<ReviewedPresentationRegistryPreviewMatch, PreviewStoreError> {
        let state = self.available_state()?;
        reviewed_registry_preview_match(&state.store, &self.access, summary)
    }

    /// Runs one continuation only while this preview exactly matches an
    /// accepted reviewed registry plan.
    ///
    /// The preview mutex remains held until the continuation returns, so a
    /// caller can keep the final proof indivisible from a source-write decision.
    /// If `invalidate_if` returns true, the session becomes unavailable before
    /// the mutex is released.
    /// The continuation must not call this [`PreviewSession`] again.
    ///
    /// # Errors
    ///
    /// Returns `JACQUES-PREVIEW-013` if this process-local session is unavailable.
    pub fn with_reviewed_presentation_registry_preview_match<T>(
        &self,
        summary: &ReviewedPresentationRegistryChangeSummary,
        continuation: impl FnOnce() -> T,
        invalidate_if: impl FnOnce(&T) -> bool,
    ) -> Result<Option<T>, PreviewStoreError> {
        let mut state = self.available_state()?;
        if !reviewed_registry_preview_match(&state.store, &self.access, summary)?.eligible {
            return Ok(None);
        }
        let result = continuation();
        if invalidate_if(&result) {
            state.available = false;
        }
        drop(state);
        Ok(Some(result))
    }
}

fn reviewed_registry_preview_match(
    store: &PreviewStore,
    access: &PreviewAccess,
    summary: &ReviewedPresentationRegistryChangeSummary,
) -> Result<ReviewedPresentationRegistryPreviewMatch, PreviewStoreError> {
    if summary.review_status != "accepted" {
        return Ok(reviewed_registry_preview_mismatch("review-not-accepted"));
    }

    let snapshot = store.inspect(access)?;
    if snapshot.active_mode != summary.mode {
        return Ok(reviewed_registry_preview_mismatch("preview-mode-mismatch"));
    }
    if snapshot.active_profile.is_some() {
        return Ok(reviewed_registry_preview_mismatch("preview-profile-active"));
    }
    let [override_entry] = snapshot.overrides.as_slice() else {
        return Ok(reviewed_registry_preview_mismatch(
            "preview-override-count-mismatch",
        ));
    };
    if override_entry.profile_id.is_some()
        || override_entry.mode_id != summary.mode
        || override_entry.variable_id != summary.variable_id
        || override_entry.value != summary.after_value
    {
        return Ok(reviewed_registry_preview_mismatch(
            "preview-override-mismatch",
        ));
    }
    if snapshot.resolved_values.get(&summary.variable_id) != Some(&summary.after_value) {
        return Ok(reviewed_registry_preview_mismatch(
            "preview-resolution-mismatch",
        ));
    }
    Ok(ReviewedPresentationRegistryPreviewMatch {
        schema_version: REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION,
        eligible: true,
        reason: None,
    })
}

impl PreviewSession {
    fn state(&self) -> std::sync::MutexGuard<'_, PreviewSessionState> {
        // A panic while a preview operation holds the lock must not make a
        // later request report a fabricated authorization or validation error.
        // Recovering the state preserves PreviewStore's deterministic semantics.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn available_state(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, PreviewSessionState>, PreviewStoreError> {
        let state = self.state();
        if !state.available {
            return Err(PreviewStoreError {
                report: ValidationReport::new(vec![jacques_types::Diagnostic::new(
                    "JACQUES-PREVIEW-013",
                    jacques_types::Severity::Error,
                    "Preview session is no longer available.",
                    None,
                )]),
            });
        }
        Ok(state)
    }
}

fn reviewed_registry_preview_mismatch(
    reason: &'static str,
) -> ReviewedPresentationRegistryPreviewMatch {
    ReviewedPresentationRegistryPreviewMatch {
        schema_version: REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION,
        eligible: false,
        reason: Some(reason),
    }
}

fn sanitize_change_set(change_set: PreviewChangeSet) -> PreviewSessionChangeSet {
    PreviewSessionChangeSet {
        schema_version: PRESENTATION_PREVIEW_CHANGE_SET_SCHEMA_VERSION,
        change: change_set.change,
        before: sanitize_snapshot(change_set.before),
        after: sanitize_snapshot(change_set.after),
    }
}

fn sanitize_snapshot(snapshot: PreviewSnapshot) -> PreviewSessionSnapshot {
    PreviewSessionSnapshot {
        schema_version: PRESENTATION_PREVIEW_SCHEMA_VERSION,
        active_mode: snapshot.active_mode,
        active_profile: snapshot.active_profile,
        overrides: snapshot.overrides,
        resolved_values: snapshot.resolved_values,
        has_changes: snapshot.has_changes,
        can_undo: snapshot.can_undo,
        can_redo: snapshot.can_redo,
        diagnostics: snapshot.diagnostics,
    }
}
