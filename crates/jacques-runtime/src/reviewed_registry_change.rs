//! Launch- and command-bound reviewed persistence for one registry value.

use std::error::Error;
use std::fmt;

use jacques_core::{
    content_digest, patch_presentation_registry_value_yaml, validate_manifest_yaml,
    validate_presentation_registry_value_change_plan, validate_presentation_registry_yaml,
};
use jacques_types::{Artifact, PresentationRegistryValueChangePlan, ReviewVerdictStatus};
use serde::{Deserialize, Serialize};

use super::preview_session::PreviewSession;
use super::preview_store::PreviewStoreError;
#[cfg(unix)]
use super::secure_apply::{SecureWorkspace, Utf8TargetReplaceError};
use super::{MANIFEST_FILE_NAME, ReadOnlyWorkspace, resolve_review_evidence};

const REVIEWED_PRESENTATION_REGISTRY_CHANGE_SCHEMA_VERSION: &str =
    "jacques-reviewed-presentation-registry-change/v1";
pub const REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION: &str =
    "jacques-reviewed-presentation-registry-apply/v1";
const REVIEWED_PRESENTATION_REGISTRY_CHANGE_INPUT_MAX: usize = 16 * 1024 * 1024;

/// The two repository-relative artifacts that authorize one reviewed registry value change.
///
/// This is deliberately a separate capability from reviewed `DESIGN.md`
/// replacement. A caller may neither select the target nor supply a value at
/// apply time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewedPresentationRegistryChangeRequest {
    pub plan_file: String,
    pub review_evidence: String,
}

/// Safe metadata for one accepted reviewed registry value change.
///
/// It deliberately omits plan/evidence locations and full registry source.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedPresentationRegistryChangeSummary {
    pub schema_version: &'static str,
    pub plan_id: String,
    pub target_path: String,
    pub variable_id: String,
    pub mode: String,
    pub before_digest: String,
    pub after_digest: String,
    pub before_value: String,
    pub after_value: String,
    pub review_status: &'static str,
}

/// Exact, content-bounded confirmation for one launch-bound reviewed registry change.
///
/// A host may accept this value from a local protocol boundary, but the caller
/// cannot use it to select a different plan, target, variable, mode, or value.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewedPresentationRegistryChangeConfirmation {
    pub plan_id: String,
    pub target_path: String,
    pub variable_id: String,
    pub mode: String,
    pub before_digest: String,
    pub after_digest: String,
}

/// A sanitized reason an accepted reviewed registry capability cannot proceed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewedPresentationRegistryChangeError {
    InvalidPlan,
    ReviewEvidenceInvalid,
    ReviewNotAccepted,
    PacketMismatch,
    PlanNotReviewed,
    RevisionDrift,
    WorkspaceUnavailable,
}

/// A stable refusal from the shared preview-to-reviewed-source apply boundary.
#[derive(Debug)]
pub enum ReviewedPresentationRegistryPreviewApplyError {
    ConfirmationRefused,
    PreviewMismatch,
    Preview(PreviewStoreError),
    Change(ReviewedPresentationRegistryChangeError),
}

impl ReviewedPresentationRegistryChangeError {
    /// Returns the stable content-free refusal reason used by host surfaces.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::InvalidPlan => "invalid plan",
            Self::ReviewEvidenceInvalid => "review evidence invalid",
            Self::ReviewNotAccepted => "review not accepted",
            Self::PacketMismatch => "packet mismatch",
            Self::PlanNotReviewed => "plan-not-reviewed",
            Self::RevisionDrift => "revision drift",
            Self::WorkspaceUnavailable => "workspace unavailable",
        }
    }
}

impl fmt::Display for ReviewedPresentationRegistryChangeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.reason())
    }
}

impl Error for ReviewedPresentationRegistryChangeError {}

/// A pinned capability that can apply exactly one accepted registry value plan.
pub struct ReviewedPresentationRegistryChange {
    workspace: ReadOnlyWorkspace,
    request: ReviewedPresentationRegistryChangeRequest,
    summary: ReviewedPresentationRegistryChangeSummary,
}

impl fmt::Debug for ReviewedPresentationRegistryChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReviewedPresentationRegistryChange")
            .field("summary", &self.summary)
            .finish_non_exhaustive()
    }
}

/// The safe result categories for a reviewed registry value apply.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewedPresentationRegistryChangeApplyOutcome {
    Changed,
    Unchanged,
    ChangedUnverified,
    Refused,
}

/// A content-free response suitable for a local CLI or Studio API.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedPresentationRegistryChangeApplyResponse {
    pub schema_version: &'static str,
    pub outcome: ReviewedPresentationRegistryChangeApplyOutcome,
    pub summary: ReviewedPresentationRegistryChangeSummary,
    pub restart_required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

/// Internal apply result retaining only content-free state.
pub struct ReviewedPresentationRegistryChangeApplyResult {
    summary: ReviewedPresentationRegistryChangeSummary,
    outcome: ReviewedPresentationRegistryChangeApplyOutcome,
}

impl fmt::Debug for ReviewedPresentationRegistryChangeApplyResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReviewedPresentationRegistryChangeApplyResult")
            .field("summary", &self.summary)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl ReviewedPresentationRegistryChangeApplyResult {
    /// Returns the content-free outcome category.
    #[must_use]
    pub const fn outcome(&self) -> ReviewedPresentationRegistryChangeApplyOutcome {
        self.outcome
    }

    /// Returns whether a replacement occurred or may have occurred without verification.
    #[must_use]
    pub const fn restart_required(&self) -> bool {
        matches!(
            self.outcome,
            ReviewedPresentationRegistryChangeApplyOutcome::Changed
                | ReviewedPresentationRegistryChangeApplyOutcome::ChangedUnverified
        )
    }

    /// Returns a safe response for a local host API or CLI JSON projection.
    #[must_use]
    pub fn safe_response(&self) -> ReviewedPresentationRegistryChangeApplyResponse {
        ReviewedPresentationRegistryChangeApplyResponse {
            schema_version: REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION,
            outcome: self.outcome,
            summary: self.summary.clone(),
            restart_required: self.restart_required(),
            reason: (self.outcome == ReviewedPresentationRegistryChangeApplyOutcome::Refused)
                .then_some("apply-refused"),
        }
    }
}

impl ReviewedPresentationRegistryChange {
    /// Opens one accepted reviewed registry value capability from a pinned workspace boundary.
    ///
    /// # Errors
    ///
    /// Refuses missing, malformed, unaccepted, mismatched, or drifted review material.
    pub fn open(
        workspace: ReadOnlyWorkspace,
        request: ReviewedPresentationRegistryChangeRequest,
    ) -> Result<Self, ReviewedPresentationRegistryChangeError> {
        let (_, summary) = resolve_reviewed_presentation_registry_change(&workspace, &request)?;
        Ok(Self {
            workspace,
            request,
            summary,
        })
    }

    /// Returns the accepted plan's content-free summary.
    #[must_use]
    pub fn summary(&self) -> &ReviewedPresentationRegistryChangeSummary {
        &self.summary
    }

    /// Returns true only for the exact confirmation material shown by this capability.
    #[must_use]
    pub fn confirms(
        &self,
        plan_id: &str,
        target_path: &str,
        variable_id: &str,
        mode: &str,
        before_digest: &str,
        after_digest: &str,
    ) -> bool {
        self.summary.plan_id == plan_id
            && self.summary.target_path == target_path
            && self.summary.variable_id == variable_id
            && self.summary.mode == mode
            && self.summary.before_digest == before_digest
            && self.summary.after_digest == after_digest
    }

    /// Returns true only for the exact typed confirmation shown by this capability.
    #[must_use]
    pub fn confirms_confirmation(
        &self,
        confirmation: &ReviewedPresentationRegistryChangeConfirmation,
    ) -> bool {
        self.confirms(
            &confirmation.plan_id,
            &confirmation.target_path,
            &confirmation.variable_id,
            &confirmation.mode,
            &confirmation.before_digest,
            &confirmation.after_digest,
        )
    }

    /// Applies this exact reviewed plan only while the current preview exactly matches it.
    ///
    /// The preview mutex remains held through the locked source writer. A changed or
    /// changed-but-unverified result closes the preview session before that mutex is released.
    ///
    /// # Errors
    ///
    /// Refuses an inexact confirmation, a nonmatching or unavailable preview, or any
    /// review/source drift reported by the existing reviewed writer.
    pub fn apply_if_matching_preview(
        &self,
        preview: &PreviewSession,
        confirmation: &ReviewedPresentationRegistryChangeConfirmation,
    ) -> Result<
        ReviewedPresentationRegistryChangeApplyResponse,
        ReviewedPresentationRegistryPreviewApplyError,
    > {
        if !self.confirms_confirmation(confirmation) {
            return Err(ReviewedPresentationRegistryPreviewApplyError::ConfirmationRefused);
        }
        let result = preview
            .with_reviewed_presentation_registry_preview_match(
                self.summary(),
                || self.apply(),
                |result| {
                    result
                        .as_ref()
                        .is_ok_and(ReviewedPresentationRegistryChangeApplyResult::restart_required)
                },
            )
            .map_err(ReviewedPresentationRegistryPreviewApplyError::Preview)?
            .ok_or(ReviewedPresentationRegistryPreviewApplyError::PreviewMismatch)?
            .map_err(ReviewedPresentationRegistryPreviewApplyError::Change)?;
        Ok(result.safe_response())
    }

    /// Applies this exact reviewed plan for an MCP confirmation that deliberately omits paths.
    ///
    /// The target path is taken only from the launch-bound capability, then delegated to the
    /// shared preview-to-source apply boundary. This keeps the MCP request unable to select a
    /// file while preserving the same exact confirmation and atomic preview gate as Studio.
    ///
    /// # Errors
    ///
    /// Refuses an inexact confirmation, a nonmatching or unavailable preview, or any
    /// review/source drift reported by the existing reviewed writer.
    pub fn apply_if_matching_mcp_preview(
        &self,
        preview: &PreviewSession,
        plan_id: &str,
        variable_id: &str,
        mode: &str,
        before_digest: &str,
        after_digest: &str,
    ) -> Result<
        ReviewedPresentationRegistryChangeApplyResponse,
        ReviewedPresentationRegistryPreviewApplyError,
    > {
        self.apply_if_matching_preview(
            preview,
            &ReviewedPresentationRegistryChangeConfirmation {
                plan_id: plan_id.to_owned(),
                target_path: self.summary.target_path.clone(),
                variable_id: variable_id.to_owned(),
                mode: mode.to_owned(),
                before_digest: before_digest.to_owned(),
                after_digest: after_digest.to_owned(),
            },
        )
    }

    /// Reloads and applies the exact launch-bound reviewed registry value plan.
    ///
    /// # Errors
    ///
    /// Refuses when authorization inputs or repository preconditions drifted before the locked
    /// writer starts.
    pub fn apply(
        &self,
    ) -> Result<
        ReviewedPresentationRegistryChangeApplyResult,
        ReviewedPresentationRegistryChangeError,
    > {
        #[cfg(unix)]
        {
            let verification_workspace = self
                .workspace
                .try_clone()
                .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?;
            let secure_workspace = self
                .workspace
                .try_clone()
                .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?
                .into_secure_workspace()
                .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?;
            let _lock = secure_workspace
                .acquire_apply_lock()
                .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?;
            let (plan, summary) = resolve_reviewed_presentation_registry_change(
                &verification_workspace,
                &self.request,
            )?;
            if summary != self.summary {
                return Err(ReviewedPresentationRegistryChangeError::PlanNotReviewed);
            }
            let outcome = apply_locked_registry_value_change(&secure_workspace, &plan)?;
            Ok(ReviewedPresentationRegistryChangeApplyResult { summary, outcome })
        }
        #[cfg(not(unix))]
        {
            Err(ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)
        }
    }
}

/// Persists a canonical private registry value plan in the runtime-owned plan store.
///
/// # Errors
///
/// Returns a sanitized failure when the workspace cannot provide its descriptor-relative store.
pub fn persist_review_bound_presentation_registry_value_change_plan(
    workspace: ReadOnlyWorkspace,
    plan: &PresentationRegistryValueChangePlan,
) -> Result<Artifact, String> {
    let bytes = serde_json::to_vec(plan)
        .map_err(|_| "reviewed presentation registry plan could not serialize".to_owned())?;
    #[cfg(unix)]
    {
        let secure_workspace = workspace
            .into_secure_workspace()
            .map_err(|_| "private reviewed plan store is unavailable".to_owned())?;
        let path = secure_workspace
            .persist_review_plan(&plan.id, &bytes)
            .map_err(|_| "private reviewed plan store is unavailable".to_owned())?;
        Ok(Artifact {
            id: plan.id.clone(),
            kind: "jacques-presentation-registry-value-change-plan".to_owned(),
            path: Some(path),
            digest: Some(content_digest(&bytes)),
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (workspace, bytes);
        Err("private reviewed plan storage is unsupported on this host".to_owned())
    }
}

/// Loads only a canonical runtime-owned reviewed registry value plan.
///
/// # Errors
///
/// Returns a sanitized error when the private path, bytes, plan shape, or canonical serialization
/// are not exact.
pub fn load_review_bound_presentation_registry_value_change_plan(
    workspace: &ReadOnlyWorkspace,
    plan_path: &str,
) -> Result<(PresentationRegistryValueChangePlan, Vec<u8>), String> {
    let file_digest = private_plan_digest(plan_path)?;
    let bytes = workspace
        .read_relative_bytes(plan_path, REVIEWED_PRESENTATION_REGISTRY_CHANGE_INPUT_MAX)?;
    let plan: PresentationRegistryValueChangePlan =
        serde_json::from_slice(&bytes).map_err(|_| "reviewed plan is invalid".to_owned())?;
    if !validate_presentation_registry_value_change_plan(&plan).is_valid()
        || plan.id.strip_prefix("sha256:") != Some(file_digest)
        || serde_json::to_vec(&plan).map_err(|_| "reviewed plan is invalid".to_owned())? != bytes
    {
        return Err("reviewed plan is invalid".to_owned());
    }
    Ok((plan, bytes))
}

fn resolve_reviewed_presentation_registry_change(
    workspace: &ReadOnlyWorkspace,
    request: &ReviewedPresentationRegistryChangeRequest,
) -> Result<
    (
        PresentationRegistryValueChangePlan,
        ReviewedPresentationRegistryChangeSummary,
    ),
    ReviewedPresentationRegistryChangeError,
> {
    let (plan, plan_bytes) =
        load_review_bound_presentation_registry_value_change_plan(workspace, &request.plan_file)
            .map_err(|_| ReviewedPresentationRegistryChangeError::InvalidPlan)?;
    let resolution = resolve_review_evidence(workspace, &request.review_evidence);
    if resolution.outcome != "valid" {
        return Err(ReviewedPresentationRegistryChangeError::ReviewEvidenceInvalid);
    }
    if resolution.final_verdict != Some(ReviewVerdictStatus::Accepted) {
        return Err(ReviewedPresentationRegistryChangeError::ReviewNotAccepted);
    }
    let packet_matches = resolution.change_packet.as_ref().is_some_and(|material| {
        material.path == plan.change_packet.path
            && material.sha256 == plan.change_packet.sha256.trim_start_matches("sha256:")
    });
    if !packet_matches {
        return Err(ReviewedPresentationRegistryChangeError::PacketMismatch);
    }
    let plan_matches = resolution
        .implementation_plan
        .as_ref()
        .is_some_and(|material| {
            material.path == request.plan_file
                && material.sha256 == content_digest(&plan_bytes).trim_start_matches("sha256:")
        });
    if !plan_matches {
        return Err(ReviewedPresentationRegistryChangeError::PlanNotReviewed);
    }
    let manifest_source = workspace
        .read_relative_utf8(
            MANIFEST_FILE_NAME,
            REVIEWED_PRESENTATION_REGISTRY_CHANGE_INPUT_MAX,
        )
        .map_err(|_| ReviewedPresentationRegistryChangeError::RevisionDrift)?;
    if content_digest(manifest_source.as_bytes()) != plan.manifest.sha256 {
        return Err(ReviewedPresentationRegistryChangeError::RevisionDrift);
    }
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    let manifest = manifest_validation
        .is_valid()
        .then_some(manifest_validation.manifest)
        .flatten()
        .ok_or(ReviewedPresentationRegistryChangeError::RevisionDrift)?;
    if manifest.design.registry.as_deref() != Some(plan.registry.path.as_str()) {
        return Err(ReviewedPresentationRegistryChangeError::RevisionDrift);
    }
    let registry_source = workspace
        .read_relative_utf8(
            &plan.registry.path,
            REVIEWED_PRESENTATION_REGISTRY_CHANGE_INPUT_MAX,
        )
        .map_err(|_| ReviewedPresentationRegistryChangeError::RevisionDrift)?;
    let registry_digest = content_digest(registry_source.as_bytes());
    if registry_digest != plan.registry.sha256 && registry_digest != plan.operation.after_digest {
        return Err(ReviewedPresentationRegistryChangeError::RevisionDrift);
    }
    if registry_digest == plan.operation.after_digest && registry_source != plan.operation.contents
    {
        return Err(ReviewedPresentationRegistryChangeError::RevisionDrift);
    }
    if registry_digest == plan.registry.sha256 {
        let expected = patch_presentation_registry_value_yaml(
            &registry_source,
            &plan.operation.variable_id,
            &plan.operation.mode,
            &plan.operation.after_value,
        )
        .map_err(|_| ReviewedPresentationRegistryChangeError::InvalidPlan)?;
        if expected != plan.operation.contents
            || direct_registry_value(
                &registry_source,
                &plan.operation.variable_id,
                &plan.operation.mode,
            )
            .as_deref()
                != Some(plan.operation.before_value.as_str())
        {
            return Err(ReviewedPresentationRegistryChangeError::InvalidPlan);
        }
    }
    let summary = ReviewedPresentationRegistryChangeSummary {
        schema_version: REVIEWED_PRESENTATION_REGISTRY_CHANGE_SCHEMA_VERSION,
        plan_id: plan.id.clone(),
        target_path: plan.registry.path.clone(),
        variable_id: plan.operation.variable_id.clone(),
        mode: plan.operation.mode.clone(),
        before_digest: plan.operation.before_digest.clone(),
        after_digest: plan.operation.after_digest.clone(),
        before_value: plan.operation.before_value.clone(),
        after_value: plan.operation.after_value.clone(),
        review_status: "accepted",
    };
    Ok((plan, summary))
}

#[cfg(unix)]
fn apply_locked_registry_value_change(
    secure_workspace: &SecureWorkspace,
    plan: &PresentationRegistryValueChangePlan,
) -> Result<ReviewedPresentationRegistryChangeApplyOutcome, ReviewedPresentationRegistryChangeError>
{
    let mut target = secure_workspace
        .open_existing_utf8_target(&plan.operation.path)
        .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?;
    let current = target
        .read_current()
        .map_err(|_| ReviewedPresentationRegistryChangeError::WorkspaceUnavailable)?;
    let current = String::from_utf8(current)
        .map_err(|_| ReviewedPresentationRegistryChangeError::RevisionDrift)?;
    let current_digest = content_digest(current.as_bytes());
    if current_digest == plan.operation.after_digest {
        return Ok(ReviewedPresentationRegistryChangeApplyOutcome::Unchanged);
    }
    if current_digest != plan.operation.before_digest
        || direct_registry_value(&current, &plan.operation.variable_id, &plan.operation.mode)
            .as_deref()
            != Some(plan.operation.before_value.as_str())
    {
        return Err(ReviewedPresentationRegistryChangeError::RevisionDrift);
    }
    let expected = patch_presentation_registry_value_yaml(
        &current,
        &plan.operation.variable_id,
        &plan.operation.mode,
        &plan.operation.after_value,
    )
    .map_err(|_| ReviewedPresentationRegistryChangeError::InvalidPlan)?;
    if expected != plan.operation.contents {
        return Err(ReviewedPresentationRegistryChangeError::InvalidPlan);
    }
    target
        .replace_utf8_if_unchanged(&plan.operation.contents, current.as_bytes())
        .map_err(|error| match error {
            Utf8TargetReplaceError::Drift => ReviewedPresentationRegistryChangeError::RevisionDrift,
            Utf8TargetReplaceError::Io(_) => {
                ReviewedPresentationRegistryChangeError::WorkspaceUnavailable
            }
        })?;
    let Ok(verified) = target.read_replacement() else {
        return Ok(ReviewedPresentationRegistryChangeApplyOutcome::ChangedUnverified);
    };
    if content_digest(&verified) != plan.operation.after_digest {
        return Ok(ReviewedPresentationRegistryChangeApplyOutcome::ChangedUnverified);
    }
    Ok(ReviewedPresentationRegistryChangeApplyOutcome::Changed)
}

fn direct_registry_value(source: &str, variable_id: &str, mode: &str) -> Option<String> {
    validate_presentation_registry_yaml(source)
        .registry
        .as_ref()
        .and_then(|registry| {
            registry
                .variables
                .iter()
                .find(|item| item.id == variable_id)
        })
        .and_then(|variable| variable.values.get(mode))
        .cloned()
}

fn private_plan_digest(plan_path: &str) -> Result<&str, String> {
    let expected_prefix = ".jacques/plans/";
    let expected_suffix = ".json";
    let Some(file_digest) = plan_path
        .strip_prefix(expected_prefix)
        .and_then(|value| value.strip_suffix(expected_suffix))
    else {
        return Err("reviewed plan path is invalid".to_owned());
    };
    if file_digest.len() != 64 || !file_digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("reviewed plan path is invalid".to_owned());
    }
    Ok(file_digest)
}
