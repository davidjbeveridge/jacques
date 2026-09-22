//! Dedicated, deliberately non-transactional v1.0-to-v1.1 pair apply protocol.

use std::path::Path;

use jacques_core::{content_digest, validate_v1_0_to_v1_1_migration_plan};

use crate::secure_apply::{MigrationRecoveryOperation, SecureWorkspace, Utf8TargetReplaceError};
use crate::{
    LOCKFILE_FILE_NAME, MANIFEST_FILE_NAME, MigrationApplyOutcome, MigrationApplyResult,
    MigrationRecoveryOutcome, ReadOnlyWorkspace, load_v1_0_to_v1_1_migration_plan,
};

/// Applies only a persisted canonical v1.0-to-v1.1 migration plan.
///
/// # Errors
///
/// Returns an error for an unsafe boundary, invalid plan, active recovery, drift, or failed write.
pub fn apply_v1_0_to_v1_1_migration(
    root: &Path,
    plan_path: &str,
) -> Result<MigrationApplyResult, String> {
    let readonly = ReadOnlyWorkspace::open(root)?;
    let (plan, _) = load_v1_0_to_v1_1_migration_plan(&readonly, plan_path)?;
    if !validate_v1_0_to_v1_1_migration_plan(&plan).is_valid() {
        return Err("migration plan is invalid".to_owned());
    }
    let secure = SecureWorkspace::open(root)?;
    if !readonly.matches_root_path(root)? {
        return Err("migration workspace changed before apply".to_owned());
    }
    let _lock = secure.acquire_apply_lock()?;
    if secure.recovery_required()? {
        return Err("generic apply recovery is active".to_owned());
    }
    if secure.migration_recovery_required()? {
        return Err("migration recovery is active".to_owned());
    }
    if plan.operations.len() != 2
        || plan.operations[0].path != LOCKFILE_FILE_NAME
        || plan.operations[1].path != MANIFEST_FILE_NAME
    {
        return Err("migration plan operations are not canonical".to_owned());
    }
    // Source registry is historical validation material and is intentionally not reopened.
    let mut targets = Vec::with_capacity(plan.operations.len());
    for op in &plan.operations {
        let mut target = secure.open_existing_utf8_target(&op.path)?;
        let current = target.read_current()?;
        if current != op.before_contents.as_bytes() || content_digest(&current) != op.before_digest
        {
            return Err("migration source or target drifted before apply".to_owned());
        }
        targets.push(target);
    }
    for binding in [plan.registry.as_ref(), plan.brand_snapshot.as_ref()]
        .into_iter()
        .flatten()
    {
        let current = secure.read_relative_utf8(&binding.path)?;
        if current != binding.contents || content_digest(current.as_bytes()) != binding.digest {
            return Err(
                "migration target-declared auxiliary input drifted before apply".to_owned(),
            );
        }
    }
    let digest = plan
        .id
        .strip_prefix("sha256:")
        .ok_or_else(|| "migration plan id is invalid".to_owned())?;
    let journal_operations = plan
        .operations
        .iter()
        .enumerate()
        .map(|(index, op)| MigrationRecoveryOperation {
            path: op.path.clone(),
            before: op.before_contents.clone(),
            before_sha256: op.before_digest.clone(),
            after: op.after_contents.clone(),
            after_sha256: op.after_digest.clone(),
            temporary_basename: format!(".jacques-migration-apply-v1-{digest}-{index}"),
        })
        .collect();
    let mut journal = secure.begin_migration_recovery(&plan.id, journal_operations)?;
    for (index, (op, target)) in plan.operations.iter().zip(&mut targets).enumerate() {
        if target.read_current()? != op.before_contents.as_bytes() {
            return Err("migration target drifted before write".to_owned());
        }
        let temp = format!(".jacques-migration-apply-v1-{digest}-{index}");
        let durability_warning = target
            .replace_utf8_named(&op.after_contents, op.before_contents.as_bytes(), &temp)
            .map_err(|error| replace_error(&error))?;
        if durability_warning.is_some() {
            target.sync_parent().map_err(|_| {
                "migration target directory durability could not be confirmed".to_owned()
            })?;
        }
        if target.read_replacement()? != op.after_contents.as_bytes() {
            return Err("migration post-write verification failed".to_owned());
        }
        journal.advance(index + 1)?;
    }
    journal.complete()?;
    Ok(MigrationApplyResult {
        changed_files: vec![LOCKFILE_FILE_NAME.to_owned(), MANIFEST_FILE_NAME.to_owned()],
        outcome: MigrationApplyOutcome::Applied,
    })
}

/// Reconciles only the separate migration journal; it never resumes an apply.
///
/// # Errors
///
/// Returns an error for an unsafe boundary or active generic recovery. Ambiguous
/// migration state returns `ConflictNoOverwrite` and preserves its journal.
pub fn recover_v1_0_to_v1_1_migration(root: &Path) -> Result<MigrationRecoveryOutcome, String> {
    let secure = SecureWorkspace::open(root)?;
    let _lock = secure.acquire_apply_lock()?;
    if secure.recovery_required()? {
        return Err("generic apply recovery is active".to_owned());
    }
    match secure.reconcile_migration_recovery() {
        Ok(outcome) => Ok(outcome),
        Err(error) if error.starts_with("conflict-no-overwrite:") => {
            Ok(MigrationRecoveryOutcome::ConflictNoOverwrite)
        }
        Err(error) => Err(error),
    }
}

fn replace_error(error: &Utf8TargetReplaceError) -> String {
    match error {
        Utf8TargetReplaceError::Drift => "migration target drifted before write".to_owned(),
        Utf8TargetReplaceError::Io(_) => "migration target replacement failed".to_owned(),
    }
}
