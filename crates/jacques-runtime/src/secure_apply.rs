//! Unix descriptor-relative filesystem operations for the scoped apply route.

use std::fs::{self, File, Permissions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use crate::MigrationRecoveryOutcome;
use getrandom::fill;
use jacques_types::FileState;
use rustix::fs::{
    AtFlags, Dir, FlockOperation, Mode, OFlags, flock, fsync, linkat, mkdirat, open, openat,
    renameat, unlinkat,
};
use rustix::process::geteuid;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const RUNTIME_STATE_DIRECTORY: &str = ".jacques";
const LOCK_DIRECTORY: &str = "locks";
const RECOVERY_DIRECTORY: &str = "recovery";
const MIGRATION_RECOVERY_DIRECTORY: &str = "migration-recovery";
const MIGRATION_RECOVERY_FILE_NAME: &str = "active-v1.json";
const MIGRATION_RECOVERY_TEMP_FILE_NAME: &str = "active-v1.json.tmp";
const REVIEW_PLAN_DIRECTORY: &str = "plans";
const APPLY_LOCK_FILE_NAME: &str = "apply.lock";
const APPLY_LOCK_BYTES: &[u8] = b"jacques-apply-lock-v1\n";
const RECOVERY_FILE_NAME: &str = "active-v1.json";
const RECOVERY_TEMP_FILE_NAME: &str = "active-v1.json.tmp";
const TEMPORARY_FILE_ATTEMPTS: usize = 128;

// Test-only, in-process crash seam. It is deliberately unavailable to callers,
// environment variables, and production builds.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ApplyInterruption {
    AfterJournal,
    AfterTemporary,
    FinalPreRename,
    AfterRename,
    PostVerification,
}
#[cfg(test)]
thread_local! { static APPLY_INTERRUPTION: std::cell::Cell<Option<ApplyInterruption>> = const { std::cell::Cell::new(None) }; }
#[cfg(test)]
pub(crate) fn set_apply_interruption(point: Option<ApplyInterruption>) {
    APPLY_INTERRUPTION.with(|value| value.set(point));
}
#[cfg(test)]
fn interrupt(point: ApplyInterruption) -> Result<(), String> {
    APPLY_INTERRUPTION.with(|value| {
        if value.get() == Some(point) {
            value.set(None);
            Err("synthetic bounded apply interruption".to_owned())
        } else {
            Ok(())
        }
    })
}
#[cfg(not(test))]
#[allow(clippy::unnecessary_wraps)] // Must share the test-only interruption signature.
fn interrupt_after_journal() -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
fn interrupt_after_journal() -> Result<(), String> {
    interrupt(ApplyInterruption::AfterJournal)
}
#[cfg(not(test))]
#[allow(clippy::unnecessary_wraps)] // Must share the test-only interruption signature.
fn interrupt_after_temporary() -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
fn interrupt_after_temporary() -> Result<(), String> {
    interrupt(ApplyInterruption::AfterTemporary)
}
#[cfg(not(test))]
#[allow(clippy::unnecessary_wraps)] // Must share the test-only interruption signature.
pub(crate) fn checkpoint_final_pre_rename() -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
pub(crate) fn checkpoint_final_pre_rename() -> Result<(), String> {
    interrupt(ApplyInterruption::FinalPreRename)
}
#[cfg(not(test))]
#[allow(clippy::unnecessary_wraps)] // Must share the test-only interruption signature.
fn interrupt_after_rename() -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
fn interrupt_after_rename() -> Result<(), String> {
    interrupt(ApplyInterruption::AfterRename)
}
#[cfg(not(test))]
#[allow(clippy::unnecessary_wraps)] // Must share the test-only interruption signature.
pub(crate) fn checkpoint_postverification() -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
pub(crate) fn checkpoint_postverification() -> Result<(), String> {
    interrupt(ApplyInterruption::PostVerification)
}

/// Descriptor-relative read failure categories used by bounded inspection routes.
#[derive(Debug)]
pub(crate) enum SecureReadError {
    /// A path component, target, or workspace descriptor was unsafe or unavailable.
    Unsafe,
    /// An otherwise regular file exceeded the caller's fixed read bound.
    TooLarge,
}

/// A stable, read-only descriptor for one canonical workspace root.
///
/// Unlike `SecureWorkspace`, this type deliberately does not impose mutation
/// ownership or permission requirements. It is for inspection routes that need
/// no-follow, descriptor-relative reads without granting a write capability.
#[derive(Debug)]
pub(crate) struct SecureReadWorkspace {
    root: File,
}

pub(crate) type SecureDirectoryIdentity = (u64, u64);
pub(crate) type SecureRelativeFileSnapshot = (String, Vec<u8>);
pub(crate) type SecureRelativeTreeSnapshot =
    (SecureDirectoryIdentity, Vec<SecureRelativeFileSnapshot>);

impl SecureReadWorkspace {
    /// Opens a workspace root once without following its final name and pins reads to it.
    pub(crate) fn open(root: &Path) -> Result<Self, SecureReadError> {
        let root = open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|_| SecureReadError::Unsafe)?;
        if !root
            .metadata()
            .map_err(|_| SecureReadError::Unsafe)?
            .file_type()
            .is_dir()
        {
            return Err(SecureReadError::Unsafe);
        }
        Ok(Self { root })
    }

    /// Clones this already-opened workspace descriptor without resolving its path again.
    pub(crate) fn try_clone(&self) -> Result<Self, SecureReadError> {
        self.root
            .try_clone()
            .map(|root| Self { root })
            .map_err(|_| SecureReadError::Unsafe)
    }

    /// Checks whether a pathname still refers to this opened root without following a final link.
    pub(crate) fn matches_root_path(&self, root: &Path) -> Result<bool, SecureReadError> {
        let metadata = fs::symlink_metadata(root).map_err(|_| SecureReadError::Unsafe)?;
        if !metadata.file_type().is_dir() {
            return Ok(false);
        }
        let pinned = self.root.metadata().map_err(|_| SecureReadError::Unsafe)?;
        Ok((metadata.dev(), metadata.ino()) == (pinned.dev(), pinned.ino()))
    }

    /// Reads one normalized relative regular file through no-follow descriptors.
    pub(crate) fn read_relative_bytes(
        &self,
        relative_path: &str,
        max_bytes: usize,
    ) -> Result<Vec<u8>, SecureReadError> {
        let segments =
            safe_relative_segments(relative_path).map_err(|_| SecureReadError::Unsafe)?;
        let (filename, parent_segments) = segments.split_last().ok_or(SecureReadError::Unsafe)?;
        let mut parent = self.root.try_clone().map_err(|_| SecureReadError::Unsafe)?;
        for segment in parent_segments {
            parent = open_directory_at(&parent, segment).map_err(|_| SecureReadError::Unsafe)?;
        }
        let file = openat(
            &parent,
            *filename,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|_| SecureReadError::Unsafe)?;
        let metadata = file.metadata().map_err(|_| SecureReadError::Unsafe)?;
        if !metadata.file_type().is_file() {
            return Err(SecureReadError::Unsafe);
        }
        let max_bytes_u64 = u64::try_from(max_bytes).map_err(|_| SecureReadError::TooLarge)?;
        if metadata.len() > max_bytes_u64 {
            return Err(SecureReadError::TooLarge);
        }
        let mut contents = Vec::new();
        file.take(max_bytes_u64.saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|_| SecureReadError::Unsafe)?;
        if contents.len() > max_bytes {
            return Err(SecureReadError::TooLarge);
        }
        Ok(contents)
    }

    /// Verifies that one declared workspace-relative directory can be opened
    /// through no-follow descriptors. The root path `.` uses the already
    /// pinned root descriptor directly.
    pub(crate) fn require_relative_directory(
        &self,
        relative_path: &str,
    ) -> Result<(), SecureReadError> {
        if relative_path == "." {
            return directory_identity(&self.root).map(|_| ());
        }
        let segments =
            safe_relative_segments(relative_path).map_err(|_| SecureReadError::Unsafe)?;
        let mut directory = self.root.try_clone().map_err(|_| SecureReadError::Unsafe)?;
        for segment in segments {
            directory =
                open_directory_at(&directory, segment).map_err(|_| SecureReadError::Unsafe)?;
        }
        directory_identity(&directory).map(|_| ())
    }

    /// Reads every regular file below one normalized root from the descriptor opened during the walk.
    ///
    /// The returned paths are logical repository-relative names only. Every directory entry is
    /// reopened from its already pinned parent descriptor before classification and read before
    /// that descriptor is released. Directories that do not contain a regular descendant are
    /// rejected so an empty unlisted subtree cannot be ignored. Callers must compare the complete
    /// returned set with their declared file set and verify the captured root identity before
    /// returning a result.
    pub(crate) fn snapshot_relative_regular_files(
        &self,
        relative_root: &str,
        max_files: usize,
        max_depth: usize,
        max_total_bytes: usize,
        max_file_bytes: usize,
    ) -> Result<SecureRelativeTreeSnapshot, SecureReadError> {
        let mut directory = self.root.try_clone().map_err(|_| SecureReadError::Unsafe)?;
        let logical_prefix = if relative_root == "." {
            ""
        } else {
            let segments =
                safe_relative_segments(relative_root).map_err(|_| SecureReadError::Unsafe)?;
            for segment in segments {
                directory =
                    open_directory_at(&directory, segment).map_err(|_| SecureReadError::Unsafe)?;
            }
            relative_root
        };

        let root_identity = directory_identity(&directory)?;
        let mut files = Vec::new();
        let mut total_bytes = 0_usize;
        let _ = snapshot_regular_files(
            &directory,
            logical_prefix,
            0,
            max_files,
            max_depth,
            max_total_bytes,
            max_file_bytes,
            &mut total_bytes,
            &mut files,
        )?;
        files.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        Ok((root_identity, files))
    }

    /// Reopens a declared directory name under the pinned workspace and compares its inode.
    pub(crate) fn relative_directory_matches_identity(
        &self,
        relative_root: &str,
        expected: SecureDirectoryIdentity,
    ) -> Result<bool, SecureReadError> {
        let segments =
            safe_relative_segments(relative_root).map_err(|_| SecureReadError::Unsafe)?;
        let mut directory = self.root.try_clone().map_err(|_| SecureReadError::Unsafe)?;
        for segment in segments {
            directory =
                open_directory_at(&directory, segment).map_err(|_| SecureReadError::Unsafe)?;
        }
        Ok(directory_identity(&directory)? == expected)
    }

    /// Upgrades this exact opened root descriptor into a mutation-capable descriptor.
    /// No root pathname is resolved again.
    pub(crate) fn into_secure_workspace(self) -> Result<SecureWorkspace, String> {
        ensure_owned_mutation_directory(&self.root, "workspace root")?;
        Ok(SecureWorkspace { root: self.root })
    }
}

/// A stable directory descriptor for one workspace root.
#[derive(Debug)]
pub(crate) struct SecureWorkspace {
    root: File,
}

impl SecureWorkspace {
    /// Opens the supplied workspace directory once, without following a final symlink.
    pub(crate) fn open(root: &Path) -> Result<Self, String> {
        let root = open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|error| error.to_string())?;
        ensure_owned_mutation_directory(&root, "workspace root")?;
        Ok(Self { root })
    }

    /// Returns the device/inode identity of the pinned workspace descriptor.
    pub(crate) fn identity(&self) -> Result<(u64, u64), String> {
        let metadata = self.root.metadata().map_err(|error| error.to_string())?;
        Ok((metadata.dev(), metadata.ino()))
    }

    /// Acquires the worktree-local lock beneath the opened workspace descriptor.
    pub(crate) fn acquire_apply_lock(&self) -> Result<ApplyLock, String> {
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let locks = open_or_create_private_directory(&state, LOCK_DIRECTORY)?;
        let file = match openat(
            &locks,
            APPLY_LOCK_FILE_NAME,
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        ) {
            Ok(file) => {
                let mut file = File::from(file);
                file.write_all(APPLY_LOCK_BYTES)
                    .and_then(|()| file.sync_all())
                    .map_err(|e| e.to_string())?;
                fsync(&locks).map_err(|e| e.to_string())?;
                file
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => openat(
                &locks,
                APPLY_LOCK_FILE_NAME,
                OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .map(File::from)
            .map_err(|e| e.to_string())?,
            Err(error) => return Err(error.to_string()),
        };
        let metadata = file.metadata().map_err(|e| e.to_string())?;
        if !metadata.file_type().is_file()
            || metadata.uid() != geteuid().as_raw()
            || metadata.mode() & 0o777 != 0o600
            || metadata.len() != APPLY_LOCK_BYTES.len() as u64
        {
            return Err("apply lock is not the required private regular marker file".to_owned());
        }
        let mut observed = Vec::new();
        let mut inspection = file.try_clone().map_err(|e| e.to_string())?;
        inspection
            .seek(SeekFrom::Start(0))
            .map_err(|e| e.to_string())?;
        inspection
            .read_to_end(&mut observed)
            .map_err(|e| e.to_string())?;
        if observed != APPLY_LOCK_BYTES {
            return Err(
                "apply lock has unknown or legacy contents; preserve it and resolve manually"
                    .to_owned(),
            );
        }
        flock(&file, FlockOperation::NonBlockingLockExclusive).map_err(|e| e.to_string())?;
        Ok(ApplyLock { locks, _file: file })
    }

    pub(crate) fn recovery_required(&self) -> Result<bool, String> {
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, RECOVERY_DIRECTORY)?;
        if read_regular_bytes_at_optional(&recovery, RECOVERY_TEMP_FILE_NAME)
            .map_err(|_| "conflict-no-overwrite: recovery temporary journal is unsafe".to_owned())?
            .is_some()
        {
            return Err(
                "conflict-no-overwrite: orphan recovery temporary journal is present".to_owned(),
            );
        }
        Ok(
            read_regular_bytes_at_optional(&recovery, RECOVERY_FILE_NAME)
                .map_err(|_| "recovery journal is unsafe".to_owned())?
                .is_some(),
        )
    }

    pub(crate) fn migration_recovery_required(&self) -> Result<bool, String> {
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, MIGRATION_RECOVERY_DIRECTORY)?;
        match read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_TEMP_FILE_NAME) {
            Ok(Some(_)) => {
                return Err("migration recovery temporary journal is active or orphaned".to_owned());
            }
            Ok(None) => {}
            Err(_) => return Err("migration recovery temporary journal is unsafe".to_owned()),
        }
        Ok(read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_FILE_NAME)?.is_some())
    }

    pub(crate) fn begin_migration_recovery(
        &self,
        plan_id: &str,
        operations: Vec<MigrationRecoveryOperation>,
    ) -> Result<MigrationRecoveryJournal, String> {
        if operations.len() != 2
            || operations[0].path != "jacques.lock.json"
            || operations[1].path != "jacques.yaml"
            || !is_digest(plan_id)
        {
            return Err("migration recovery journal fields are invalid".to_owned());
        }
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, MIGRATION_RECOVERY_DIRECTORY)?;
        if read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_FILE_NAME)?.is_some()
            || read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_TEMP_FILE_NAME)?
                .is_some()
        {
            return Err("migration recovery required before another migration apply".to_owned());
        }
        let record = MigrationRecoveryRecord {
            schema_version: "jacques-migration-apply-recovery/v1".to_owned(),
            plan_id: plan_id.to_owned(),
            operations,
            progress: 0,
        };
        write_migration_record(&recovery, &record)?;
        Ok(MigrationRecoveryJournal { recovery, record })
    }

    #[allow(clippy::too_many_lines)] // The complete fixed two-file recovery state machine is audited as one boundary.
    pub(crate) fn reconcile_migration_recovery(&self) -> Result<MigrationRecoveryOutcome, String> {
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, MIGRATION_RECOVERY_DIRECTORY)?;
        if read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_TEMP_FILE_NAME)
            .map_err(|_| "conflict-no-overwrite: migration temporary journal is unsafe".to_owned())?
            .is_some()
        {
            return Err(
                "conflict-no-overwrite: orphan migration temporary journal is present".to_owned(),
            );
        }
        let Some(bytes) =
            read_regular_bytes_at_optional(&recovery, MIGRATION_RECOVERY_FILE_NAME)
                .map_err(|_| "conflict-no-overwrite: migration journal is unsafe".to_owned())?
        else {
            return Ok(MigrationRecoveryOutcome::NoActiveRecovery);
        };
        let record: MigrationRecoveryRecord = serde_json::from_slice(&bytes)
            .map_err(|_| "conflict-no-overwrite: migration journal is malformed".to_owned())?;
        if !record.valid() || migration_record_bytes(&record)? != bytes {
            return Err(
                "conflict-no-overwrite: migration journal is noncanonical or unsafe".to_owned(),
            );
        }
        let mut current = Vec::new();
        for op in &record.operations {
            if self.migration_temporary_exists(&op.path, &op.temporary_basename)? {
                return Err("conflict-no-overwrite: migration temporary file is present".to_owned());
            }
            let mut target = self
                .open_existing_utf8_target(&op.path)
                .map_err(|_| "conflict-no-overwrite: migration target is unsafe".to_owned())?;
            let value = target
                .read_current()
                .map_err(|_| "conflict-no-overwrite: migration target is unsafe".to_owned())?;
            if value != op.before.as_bytes() && value != op.after.as_bytes() {
                return Err("conflict-no-overwrite: migration target drifted".to_owned());
            }
            current.push(value);
        }
        let before = current
            .iter()
            .zip(&record.operations)
            .all(|(v, o)| v == o.before.as_bytes());
        let after = current
            .iter()
            .zip(&record.operations)
            .all(|(v, o)| v == o.after.as_bytes());
        let outcome = if before && record.progress == 0 {
            for op in &record.operations {
                self.open_existing_utf8_target(&op.path)
                    .map_err(|_| "conflict-no-overwrite: migration target is unsafe".to_owned())?
                    .sync_parent()
                    .map_err(|_| {
                        "conflict-no-overwrite: migration target durability is unavailable"
                            .to_owned()
                    })?;
            }
            MigrationRecoveryOutcome::CleanedUntouched
        } else if current[0] == record.operations[0].after.as_bytes()
            && current[1] == record.operations[1].before.as_bytes()
            && record.progress <= 1
        {
            let lockfile = self
                .open_existing_utf8_target(&record.operations[0].path)
                .map_err(|_| "conflict-no-overwrite: migration lockfile is unsafe".to_owned())?;
            let durability_warning = lockfile
                .replace_utf8_named(
                    record.operations[0].before.as_str(),
                    record.operations[0].after.as_bytes(),
                    &record.operations[0].temporary_basename,
                )
                .map_err(|_| "conflict-no-overwrite: migration rollback refused".to_owned())?;
            if durability_warning.is_some() {
                lockfile.sync_parent().map_err(|_| {
                    "conflict-no-overwrite: migration rollback durability is unavailable".to_owned()
                })?;
            }
            if lockfile.read_replacement().map_err(|_| {
                "conflict-no-overwrite: migration rollback verification failed".to_owned()
            })? != record.operations[0].before.as_bytes()
            {
                return Err(
                    "conflict-no-overwrite: migration rollback verification failed".to_owned(),
                );
            }
            MigrationRecoveryOutcome::RolledBackLockfile
        } else if after && record.progress >= 1 {
            for op in &record.operations {
                self.open_existing_utf8_target(&op.path)
                    .map_err(|_| "conflict-no-overwrite: migration target is unsafe".to_owned())?
                    .sync_parent()
                    .map_err(|_| {
                        "conflict-no-overwrite: migration target durability is unavailable"
                            .to_owned()
                    })?;
            }
            MigrationRecoveryOutcome::ReconciledCommitted
        } else {
            return Err("conflict-no-overwrite: migration paired state is ambiguous".to_owned());
        };
        unlinkat(&recovery, MIGRATION_RECOVERY_FILE_NAME, AtFlags::empty())
            .map_err(|e| e.to_string())?;
        fsync(&recovery).map_err(|e| e.to_string())?;
        Ok(outcome)
    }

    fn migration_temporary_exists(
        &self,
        relative_path: &str,
        temporary: &str,
    ) -> Result<bool, String> {
        let segments = safe_relative_segments(relative_path)?;
        let (_, parents) = segments
            .split_last()
            .ok_or_else(|| "unsafe migration target path".to_owned())?;
        let mut parent = self.root.try_clone().map_err(|e| e.to_string())?;
        for segment in parents {
            parent = open_directory_at(&parent, segment)?;
            ensure_owned_mutation_directory(&parent, "migration target parent")?;
        }
        Ok(read_owned_regular_bytes_at_optional(&parent, temporary)?.is_some())
    }

    pub(crate) fn begin_recovery(
        &self,
        operation: &str,
        plan_id: &str,
        target_path: &str,
        before: FileState,
        after_sha256: &str,
    ) -> Result<RecoveryJournal, String> {
        if !matches!(
            operation,
            "design-replace" | "generated-presentation-bindings"
        ) || !is_digest(after_sha256)
            || safe_relative_segments(target_path).is_err()
        {
            return Err("recovery journal fields are invalid".to_owned());
        }
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, RECOVERY_DIRECTORY)?;
        if read_regular_bytes_at_optional(&recovery, RECOVERY_FILE_NAME)
            .map_err(|_| "recovery journal is unsafe".to_owned())?
            .is_some()
        {
            return Err("recovery required before another apply".to_owned());
        }
        let temporary_basename = deterministic_temporary_basename(plan_id)
            .ok_or_else(|| "recovery journal plan id is invalid".to_owned())?;
        let journal = RecoveryRecord {
            schema_version: "jacques-apply-recovery/v1".to_owned(),
            operation: operation.to_owned(),
            plan_id: plan_id.to_owned(),
            target_path: target_path.to_owned(),
            temporary_basename,
            before,
            after_sha256: after_sha256.to_owned(),
        };
        let mut bytes = serde_json::to_string_pretty(&journal)
            .map_err(|_| "recovery journal could not serialize".to_owned())?
            .into_bytes();
        bytes.push(b'\n');
        let temp = openat(
            &recovery,
            RECOVERY_TEMP_FILE_NAME,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|e| e.to_string())?;
        write_temporary(temp, &bytes, &Permissions::from_mode(0o600))?;
        renameat(
            &recovery,
            RECOVERY_TEMP_FILE_NAME,
            &recovery,
            RECOVERY_FILE_NAME,
        )
        .map_err(|e| e.to_string())?;
        fsync(&recovery).map_err(|e| e.to_string())?;
        interrupt_after_journal()?;
        Ok(RecoveryJournal {
            recovery,
            temporary_basename: journal.temporary_basename,
        })
    }

    pub(crate) fn reconcile_recovery(&self) -> Result<RecoveryOutcome, String> {
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let recovery = open_or_create_private_directory(&state, RECOVERY_DIRECTORY)?;
        if read_regular_bytes_at_optional(&recovery, RECOVERY_TEMP_FILE_NAME)
            .map_err(|_| "conflict-no-overwrite: recovery temporary journal is unsafe".to_owned())?
            .is_some()
        {
            return Err(
                "conflict-no-overwrite: orphan recovery temporary journal is present".to_owned(),
            );
        }
        let Some(bytes) = read_regular_bytes_at_optional(&recovery, RECOVERY_FILE_NAME)
            .map_err(|_| "conflict-no-overwrite: recovery journal is unsafe".to_owned())?
        else {
            return Ok(RecoveryOutcome::NoActiveRecovery);
        };
        let record: RecoveryRecord = serde_json::from_slice(&bytes)
            .map_err(|_| "conflict-no-overwrite: recovery journal is malformed".to_owned())?;
        let mut canonical = serde_json::to_string_pretty(&record)
            .map_err(|_| "conflict-no-overwrite: recovery journal is malformed".to_owned())?
            .into_bytes();
        canonical.push(b'\n');
        if canonical != bytes || !record.valid() {
            return Err(
                "conflict-no-overwrite: recovery journal is noncanonical or unsafe".to_owned(),
            );
        }
        let segments = safe_relative_segments(&record.target_path)
            .map_err(|_| "conflict-no-overwrite: unsafe target path".to_owned())?;
        let (name, parents) = segments
            .split_last()
            .ok_or_else(|| "conflict-no-overwrite: unsafe target path".to_owned())?;
        let mut parent = self.root.try_clone().map_err(|e| e.to_string())?;
        for segment in parents {
            parent = open_directory_at(&parent, segment)
                .map_err(|_| "conflict-no-overwrite: unsafe target parent".to_owned())?;
            ensure_owned_mutation_directory(&parent, "recovery target parent")
                .map_err(|_| "conflict-no-overwrite: unsafe target parent".to_owned())?;
        }
        ensure_owned_mutation_directory(&parent, "recovery target parent")
            .map_err(|_| "conflict-no-overwrite: unsafe target parent".to_owned())?;
        let target = read_owned_regular_bytes_at_optional(&parent, name)
            .map_err(|_| "conflict-no-overwrite: unsafe target".to_owned())?;
        let temporary = read_owned_regular_bytes_at_optional(&parent, &record.temporary_basename)
            .map_err(|_| "conflict-no-overwrite: unsafe temporary".to_owned())?;
        let before = file_state_matches(&record.before, target.as_deref());
        let after = target
            .as_deref()
            .is_some_and(|v| digest(v) == record.after_sha256);
        let temp_after = temporary
            .as_deref()
            .is_some_and(|v| digest(v) == record.after_sha256);
        let outcome = if before && temporary.is_none() {
            RecoveryOutcome::NotAppliedClean
        } else if before && temp_after {
            unlinkat(&parent, &record.temporary_basename, AtFlags::empty())
                .map_err(|e| e.to_string())?;
            fsync(&parent).map_err(|e| e.to_string())?;
            RecoveryOutcome::NotAppliedCleaned
        } else if after && temporary.is_none() {
            fsync(&parent).map_err(|e| e.to_string())?;
            let verified = read_owned_regular_bytes_at_optional(&parent, name).map_err(|_| {
                "conflict-no-overwrite: target changed during reconciliation".to_owned()
            })?;
            if verified
                .as_deref()
                .is_none_or(|value| digest(value) != record.after_sha256)
            {
                return Err(
                    "conflict-no-overwrite: target changed during reconciliation".to_owned(),
                );
            }
            RecoveryOutcome::AppliedReconciled
        } else if after && temp_after {
            return Err(
                "conflict-no-overwrite: target and temporary both contain committed bytes"
                    .to_owned(),
            );
        } else {
            return Err(
                "conflict-no-overwrite: target and recovery state are ambiguous".to_owned(),
            );
        };
        unlinkat(&recovery, RECOVERY_FILE_NAME, AtFlags::empty()).map_err(|e| e.to_string())?;
        fsync(&recovery).map_err(|e| e.to_string())?;
        Ok(outcome)
    }

    /// Persists one content-bearing reviewed plan in the runtime-owned private
    /// state directory. The caller never controls its path: it is derived only
    /// from the already validated plan id. Existing plans are accepted only
    /// when their exact bytes match, making retries idempotent and tampering
    /// fail closed.
    pub(crate) fn persist_review_plan(
        &self,
        plan_id: &str,
        contents: &[u8],
    ) -> Result<String, String> {
        let digest = plan_id
            .strip_prefix("sha256:")
            .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| "reviewed plan id is not a SHA-256 digest".to_owned())?;
        let state = open_or_create_private_directory(&self.root, RUNTIME_STATE_DIRECTORY)?;
        let plans = open_or_create_private_directory(&state, REVIEW_PLAN_DIRECTORY)?;
        let filename = format!("{digest}.json");

        match read_regular_bytes_at_optional(&plans, &filename) {
            Ok(Some(existing)) if existing == contents => {
                return Ok(format!(
                    "{RUNTIME_STATE_DIRECTORY}/{REVIEW_PLAN_DIRECTORY}/{filename}"
                ));
            }
            Ok(Some(_)) => {
                return Err("existing reviewed plan bytes do not match its id".to_owned());
            }
            Ok(None) => {}
            Err(_) => return Err("reviewed plan artifact is unavailable or unsafe".to_owned()),
        }

        let plan = openat(
            &plans,
            &filename,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|error| error.to_string())?;
        if let Err(error) = write_temporary(plan, contents, &Permissions::from_mode(0o600)) {
            let _ = unlinkat(&plans, &filename, AtFlags::empty());
            return Err(error);
        }
        let verified = read_regular_bytes_at(&plans, &filename)
            .map_err(|_| "reviewed plan artifact could not be verified".to_owned())?;
        if verified != contents {
            return Err("reviewed plan artifact verification failed".to_owned());
        }
        fsync(&plans).map_err(|error| error.to_string())?;
        Ok(format!(
            "{RUNTIME_STATE_DIRECTORY}/{REVIEW_PLAN_DIRECTORY}/{filename}"
        ))
    }

    /// Reads the fixed manifest filename from this stable workspace descriptor.
    pub(crate) fn read_manifest_source(&self, manifest_file_name: &str) -> Result<String, String> {
        read_regular_utf8_at(&self.root, manifest_file_name)
    }

    /// Reads an existing regular UTF-8 file through non-symbolic-link components.
    pub(crate) fn read_relative_utf8(&self, relative_path: &str) -> Result<String, String> {
        self.read_relative_utf8_optional(relative_path)?
            .ok_or_else(|| "declared file does not exist".to_owned())
    }

    /// Reads a regular UTF-8 file through non-symbolic-link components, or `None` when absent.
    pub(crate) fn read_relative_utf8_optional(
        &self,
        relative_path: &str,
    ) -> Result<Option<String>, String> {
        let segments = safe_relative_segments(relative_path)?;
        let (filename, parent_segments) = segments
            .split_last()
            .ok_or_else(|| "relative path is empty".to_owned())?;
        let mut parent = self.root.try_clone().map_err(|error| error.to_string())?;
        for segment in parent_segments {
            parent = match openat(
                &parent,
                *segment,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                Mode::empty(),
            ) {
                Ok(directory) => File::from(directory),
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.to_string()),
            };
        }
        read_regular_utf8_at_optional(&parent, filename)
    }

    /// Opens one existing declared generated root without following any path component.
    pub(crate) fn open_generated_target(
        &self,
        generated_root: &str,
        filename: &str,
    ) -> Result<SecureGeneratedTarget, String> {
        if !matches!(
            filename,
            "jacques.presentation.generated.css" | "jacques.dev-bridge.ts"
        ) {
            return Err("generated artifact target filename is not fixed".to_owned());
        }
        let segments = safe_relative_segments(generated_root)?;
        let mut parent = self.root.try_clone().map_err(|error| error.to_string())?;
        for segment in segments {
            parent = open_directory_at(&parent, segment)?;
            ensure_owned_mutation_directory(&parent, "declared generated root")?;
        }
        let existing = match openat(
            &parent,
            filename,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        ) {
            Ok(file) => {
                let file = File::from(file);
                let metadata = file.metadata().map_err(|error| error.to_string())?;
                if !metadata.file_type().is_file() {
                    return Err("generated presentation target is not a regular file".to_owned());
                }
                ensure_owned_mutation_file(&metadata)?;
                Some((file, metadata.permissions()))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        Ok(SecureGeneratedTarget {
            parent,
            filename: filename.to_owned(),
            existing,
        })
    }

    /// Opens root `AGENTS.md` for non-destructive append or exclusive create.
    pub(crate) fn open_harness_agents_append_target(
        &self,
    ) -> Result<SecureHarnessAgentsTarget, String> {
        const AGENTS_FILE: &str = "AGENTS.md";
        let existing = match openat(
            &self.root,
            AGENTS_FILE,
            OFlags::RDWR | OFlags::APPEND | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        ) {
            Ok(file) => {
                let file = File::from(file);
                let metadata = file.metadata().map_err(|error| error.to_string())?;
                if !metadata.file_type().is_file() {
                    return Err("harness instruction target is not a regular file".to_owned());
                }
                ensure_owned_mutation_file(&metadata)?;
                Some((file, (metadata.dev(), metadata.ino())))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        Ok(SecureHarnessAgentsTarget {
            parent: self.root.try_clone().map_err(|error| error.to_string())?,
            existing,
        })
    }

    /// Opens an existing declared UTF-8 document through every parent directory descriptor.
    pub(crate) fn open_existing_utf8_target(
        &self,
        relative_path: &str,
    ) -> Result<SecureUtf8Target, String> {
        let segments = safe_relative_segments(relative_path)?;
        let (filename, parent_segments) = segments
            .split_last()
            .ok_or_else(|| "declared UTF-8 target path is empty".to_owned())?;
        let mut parent = self.root.try_clone().map_err(|error| error.to_string())?;
        for segment in parent_segments {
            parent = open_directory_at(&parent, segment)?;
            ensure_owned_mutation_directory(&parent, "declared target parent")?;
        }

        let file = openat(
            &parent,
            *filename,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|error| error.to_string())?;
        let metadata = file.metadata().map_err(|error| error.to_string())?;
        if !metadata.file_type().is_file() {
            return Err("declared UTF-8 target is not a regular file".to_owned());
        }
        ensure_owned_mutation_file(&metadata)?;
        let original_identity = (metadata.dev(), metadata.ino());

        Ok(SecureUtf8Target {
            parent,
            filename: (*filename).to_owned(),
            original: file,
            original_permissions: metadata.permissions(),
            original_identity,
        })
    }
}

/// A lock that removes only its own descriptor-relative entry on release.
#[derive(Debug)]
pub(crate) struct ApplyLock {
    locks: File,
    _file: File,
}

impl Drop for ApplyLock {
    fn drop(&mut self) {
        let _ = unlinkat(&self.locks, APPLY_LOCK_FILE_NAME, AtFlags::empty());
        let _ = fsync(&self.locks);
    }
}

#[derive(Debug)]
pub(crate) struct RecoveryJournal {
    recovery: File,
    temporary_basename: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MigrationRecoveryOperation {
    pub path: String,
    pub before: String,
    pub before_sha256: String,
    pub after: String,
    pub after_sha256: String,
    pub temporary_basename: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MigrationRecoveryRecord {
    schema_version: String,
    plan_id: String,
    operations: Vec<MigrationRecoveryOperation>,
    progress: usize,
}
impl MigrationRecoveryRecord {
    fn valid(&self) -> bool {
        self.schema_version == "jacques-migration-apply-recovery/v1"
            && is_digest(&self.plan_id)
            && self.operations.len() == 2
            && self.operations[0].path == "jacques.lock.json"
            && self.operations[1].path == "jacques.yaml"
            && self.progress <= 2
            && self.operations.iter().enumerate().all(|(index, op)| {
                is_digest(&op.before_sha256)
                    && is_digest(&op.after_sha256)
                    && digest(op.before.as_bytes()) == op.before_sha256
                    && digest(op.after.as_bytes()) == op.after_sha256
                    && op.temporary_basename
                        == format!(".jacques-migration-apply-v1-{}-{index}", &self.plan_id[7..])
            })
    }
}
fn migration_record_bytes(record: &MigrationRecoveryRecord) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_string_pretty(record)
        .map_err(|_| "migration journal could not serialize".to_owned())?
        .into_bytes();
    bytes.push(b'\n');
    Ok(bytes)
}
fn write_migration_record(recovery: &File, record: &MigrationRecoveryRecord) -> Result<(), String> {
    let bytes = migration_record_bytes(record)?;
    let temp = openat(
        recovery,
        MIGRATION_RECOVERY_TEMP_FILE_NAME,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::RUSR | Mode::WUSR,
    )
    .map(File::from)
    .map_err(|e| e.to_string())?;
    write_temporary(temp, &bytes, &Permissions::from_mode(0o600))?;
    renameat(
        recovery,
        MIGRATION_RECOVERY_TEMP_FILE_NAME,
        recovery,
        MIGRATION_RECOVERY_FILE_NAME,
    )
    .map_err(|e| e.to_string())?;
    fsync(recovery).map_err(|e| e.to_string())
}
pub(crate) struct MigrationRecoveryJournal {
    recovery: File,
    record: MigrationRecoveryRecord,
}
impl MigrationRecoveryJournal {
    pub(crate) fn advance(&mut self, progress: usize) -> Result<(), String> {
        if progress > 2 {
            return Err("migration progress is invalid".to_owned());
        }
        self.record.progress = progress;
        write_migration_record(&self.recovery, &self.record)
    }
    pub(crate) fn complete(self) -> Result<(), String> {
        unlinkat(
            &self.recovery,
            MIGRATION_RECOVERY_FILE_NAME,
            AtFlags::empty(),
        )
        .map_err(|e| e.to_string())?;
        fsync(&self.recovery).map_err(|e| e.to_string())
    }
}
impl RecoveryJournal {
    pub(crate) fn temporary_basename(&self) -> &str {
        &self.temporary_basename
    }
    pub(crate) fn complete(self) -> Result<(), String> {
        unlinkat(&self.recovery, RECOVERY_FILE_NAME, AtFlags::empty())
            .map_err(|e| e.to_string())?;
        fsync(&self.recovery).map_err(|e| e.to_string())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryOutcome {
    NoActiveRecovery,
    NotAppliedClean,
    NotAppliedCleaned,
    AppliedReconciled,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryRecord {
    schema_version: String,
    operation: String,
    plan_id: String,
    target_path: String,
    temporary_basename: String,
    before: FileState,
    after_sha256: String,
}
impl RecoveryRecord {
    fn valid(&self) -> bool {
        let target_is_allowed = (self.operation == "design-replace"
            && self.target_path == "DESIGN.md")
            || (self.operation == "generated-presentation-bindings"
                && self
                    .target_path
                    .ends_with("/jacques.presentation.generated.css")
                && self.target_path != "jacques.presentation.generated.css"
                && safe_relative_segments(&self.target_path).is_ok());
        self.schema_version == "jacques-apply-recovery/v1"
            && target_is_allowed
            && deterministic_temporary_basename(&self.plan_id).as_deref()
                == Some(&self.temporary_basename)
            && is_digest(&self.after_sha256)
            && match &self.before {
                FileState::Absent => true,
                FileState::Digest { sha256 } => is_digest(sha256),
            }
    }
}
fn deterministic_temporary_basename(plan_id: &str) -> Option<String> {
    let digest = plan_id.strip_prefix("sha256:")?;
    (digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!(".jacques-apply-v1-{digest}"))
}
fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
fn is_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn file_state_matches(state: &FileState, bytes: Option<&[u8]>) -> bool {
    match state {
        FileState::Absent => bytes.is_none(),
        FileState::Digest { sha256 } => bytes.is_some_and(|v| digest(v) == *sha256),
    }
}

/// A regular target file and its stable parent directory descriptor.
#[derive(Debug)]
pub(crate) struct SecureUtf8Target {
    parent: File,
    filename: String,
    original: File,
    original_permissions: Permissions,
    original_identity: (u64, u64),
}

/// A generated target that may be absent, with a stable generated-root descriptor.
#[derive(Debug)]
pub(crate) struct SecureGeneratedTarget {
    parent: File,
    filename: String,
    existing: Option<(File, Permissions)>,
}

/// Root instruction target that can only append to an existing file or create it exclusively.
#[derive(Debug)]
pub(crate) struct SecureHarnessAgentsTarget {
    parent: File,
    existing: Option<(File, (u64, u64))>,
}

impl SecureHarnessAgentsTarget {
    /// Reads the exact bytes from the opened existing file, if any.
    pub(crate) fn read_current(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some((file, _)) = &mut self.existing else {
            return Ok(None);
        };
        file.seek(SeekFrom::Start(0))
            .map_err(|error| error.to_string())?;
        let mut contents = Vec::new();
        file.read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(Some(contents))
    }

    /// Appends to the opened file, or creates `AGENTS.md` exactly once when absent.
    ///
    /// This never replaces an existing name. Concurrent writers may append too,
    /// but their content is retained; a concurrent create makes this operation
    /// refuse rather than overwrite the new file.
    pub(crate) fn append_or_create_utf8(
        &mut self,
        contents: &str,
        expected: Option<&[u8]>,
    ) -> Result<(), GeneratedTargetReplaceError> {
        if self.existing.is_some() {
            self.recheck_visible_matches(expected)?;
            let Some((file, _)) = self.existing.as_mut() else {
                return Err(GeneratedTargetReplaceError::Drift);
            };
            file.write_all(contents.as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
            return Ok(());
        }
        let temporary_name = random_temporary_name().map_err(GeneratedTargetReplaceError::Io)?;
        let file = openat(
            &self.parent,
            &temporary_name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
        if let Err(error) =
            write_temporary(file, contents.as_bytes(), &Permissions::from_mode(0o600))
        {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(GeneratedTargetReplaceError::Io(error));
        }
        if let Err(error) = linkat(
            &self.parent,
            &temporary_name,
            &self.parent,
            "AGENTS.md",
            AtFlags::empty(),
        ) {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(if error.kind() == ErrorKind::AlreadyExists {
                GeneratedTargetReplaceError::Drift
            } else {
                GeneratedTargetReplaceError::Io(error.to_string())
            });
        }
        unlinkat(&self.parent, &temporary_name, AtFlags::empty())
            .map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
        fsync(&self.parent).map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
        Ok(())
    }

    /// Reopens the visible name without following a symlink after mutation.
    pub(crate) fn read_visible(&self) -> Result<Vec<u8>, String> {
        read_regular_bytes_at(&self.parent, "AGENTS.md")
    }

    fn recheck_visible_matches(
        &self,
        expected: Option<&[u8]>,
    ) -> Result<(), GeneratedTargetReplaceError> {
        let Some((_, identity)) = &self.existing else {
            return Err(GeneratedTargetReplaceError::Drift);
        };
        let file = openat(
            &self.parent,
            "AGENTS.md",
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                GeneratedTargetReplaceError::Drift
            } else {
                GeneratedTargetReplaceError::Io(error.to_string())
            }
        })?;
        let metadata = file
            .metadata()
            .map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
        if !metadata.file_type().is_file() || (metadata.dev(), metadata.ino()) != *identity {
            return Err(GeneratedTargetReplaceError::Drift);
        }
        let mut bytes = Vec::new();
        let mut file = file;
        file.read_to_end(&mut bytes)
            .map_err(|error| GeneratedTargetReplaceError::Io(error.to_string()))?;
        if Some(bytes.as_slice()) != expected {
            return Err(GeneratedTargetReplaceError::Drift);
        }
        Ok(())
    }
}

impl SecureGeneratedTarget {
    pub(crate) fn replace_utf8_with_recovery(
        &self,
        contents: &str,
        expected: Option<&[u8]>,
        journal: &RecoveryJournal,
    ) -> Result<Option<String>, GeneratedTargetReplaceError> {
        let permissions = self
            .existing
            .as_ref()
            .map(|(_, permissions)| permissions.clone());
        let temporary_name = journal.temporary_basename();
        let temporary = openat(
            &self.parent,
            temporary_name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|e| GeneratedTargetReplaceError::Io(e.to_string()))?;
        if let Err(error) = write_temporary(
            temporary,
            contents.as_bytes(),
            permissions
                .as_ref()
                .unwrap_or(&Permissions::from_mode(0o600)),
        ) {
            return Err(GeneratedTargetReplaceError::Io(error));
        }
        interrupt_after_temporary().map_err(GeneratedTargetReplaceError::Io)?;
        if let Err(error) = self.read_current_name().and_then(|current| {
            if current.as_deref() == expected {
                Ok(())
            } else {
                Err("target drift".to_owned())
            }
        }) {
            return Err(if error == "target drift" {
                GeneratedTargetReplaceError::Drift
            } else {
                GeneratedTargetReplaceError::Io(error)
            });
        }
        checkpoint_final_pre_rename().map_err(GeneratedTargetReplaceError::Io)?;
        renameat(&self.parent, temporary_name, &self.parent, &self.filename)
            .map_err(|e| GeneratedTargetReplaceError::Io(e.to_string()))?;
        interrupt_after_rename().map_err(GeneratedTargetReplaceError::Io)?;
        Ok(fsync(&self.parent).err().map(|e| e.to_string()))
    }
    /// Reads an existing regular target, or returns `None` when it is absent.
    pub(crate) fn read_current(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some((file, _)) = &mut self.existing else {
            return Ok(None);
        };
        file.seek(SeekFrom::Start(0))
            .map_err(|error| error.to_string())?;
        let mut contents = Vec::new();
        file.read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(Some(contents))
    }

    /// Atomically replaces this direct child after a final name-based precondition check.
    ///
    /// This narrows the interval between checking the target and `renameat`; POSIX
    /// does not offer a portable content-conditional replacement primitive.
    pub(crate) fn replace_utf8_if_unchanged(
        &self,
        contents: &str,
        expected: Option<&[u8]>,
    ) -> Result<Option<String>, GeneratedTargetReplaceError> {
        let permissions = self
            .existing
            .as_ref()
            .map(|(_, permissions)| permissions.clone());
        let temporary_name = self
            .reserve_and_write_temporary(contents.as_bytes(), permissions.as_ref())
            .map_err(GeneratedTargetReplaceError::Io)?;
        let current = match self.read_current_name() {
            Ok(current) => current,
            Err(error) => {
                let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
                return Err(GeneratedTargetReplaceError::Io(error));
            }
        };
        if current.as_deref() != expected {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(GeneratedTargetReplaceError::Drift);
        }
        if let Err(error) = renameat(&self.parent, &temporary_name, &self.parent, &self.filename) {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(GeneratedTargetReplaceError::Io(error.to_string()));
        }
        Ok(fsync(&self.parent).err().map(|error| error.to_string()))
    }

    /// Reopens the post-rename direct child without following symbolic links.
    pub(crate) fn read_replacement(&self) -> Result<Vec<u8>, String> {
        read_regular_bytes_at(&self.parent, &self.filename)
    }

    fn read_current_name(&self) -> Result<Option<Vec<u8>>, String> {
        read_regular_bytes_at_optional(&self.parent, &self.filename)
    }

    fn reserve_and_write_temporary(
        &self,
        contents: &[u8],
        existing_permissions: Option<&Permissions>,
    ) -> Result<String, String> {
        for _ in 0..TEMPORARY_FILE_ATTEMPTS {
            let temporary_name = random_temporary_name()?;
            let temporary = match openat(
                &self.parent,
                &temporary_name,
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                Mode::RUSR | Mode::WUSR,
            ) {
                Ok(file) => File::from(file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.to_string()),
            };
            let permissions = existing_permissions
                .cloned()
                .unwrap_or_else(|| Permissions::from_mode(0o600));
            if let Err(error) = write_temporary(temporary, contents, &permissions) {
                let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
                return Err(error);
            }
            return Ok(temporary_name);
        }
        Err("could not reserve a random same-directory temporary file".to_owned())
    }
}

/// The distinguishable failure states of a final generated-target replacement.
#[derive(Debug)]
pub(crate) enum GeneratedTargetReplaceError {
    /// The direct-child name changed after the initial plan precondition check.
    Drift,
    /// The scoped filesystem operation could not be completed safely.
    Io(String),
}

/// The distinguishable failure states of a final reviewed UTF-8 replacement.
#[derive(Debug)]
pub(crate) enum Utf8TargetReplaceError {
    /// The target's visible name or bytes changed after the precondition check.
    Drift,
    /// The scoped filesystem operation could not be completed safely.
    Io(String),
}

impl SecureUtf8Target {
    /// Retries the target-parent durability barrier after a visible replacement.
    ///
    /// A caller MUST retain its recovery journal if this fails.
    pub(crate) fn sync_parent(&self) -> Result<(), String> {
        fsync(&self.parent).map_err(|error| error.to_string())
    }

    pub(crate) fn replace_utf8_named(
        &self,
        contents: &str,
        expected: &[u8],
        temporary_name: &str,
    ) -> Result<Option<String>, Utf8TargetReplaceError> {
        if !temporary_name.starts_with(".jacques-migration-apply-v1-") {
            return Err(Utf8TargetReplaceError::Io(
                "migration temporary name is invalid".to_owned(),
            ));
        }
        let temporary = openat(
            &self.parent,
            temporary_name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|e| Utf8TargetReplaceError::Io(e.to_string()))?;
        if let Err(error) =
            write_temporary(temporary, contents.as_bytes(), &self.original_permissions)
        {
            return Err(Utf8TargetReplaceError::Io(error));
        }
        if let Err(error) = self.recheck_visible_matches(expected) {
            let _ = unlinkat(&self.parent, temporary_name, AtFlags::empty());
            return Err(error);
        }
        renameat(&self.parent, temporary_name, &self.parent, &self.filename)
            .map_err(|e| Utf8TargetReplaceError::Io(e.to_string()))?;
        Ok(fsync(&self.parent).err().map(|e| e.to_string()))
    }
    pub(crate) fn replace_utf8_with_recovery(
        &self,
        contents: &str,
        expected: &[u8],
        journal: &RecoveryJournal,
    ) -> Result<Option<String>, Utf8TargetReplaceError> {
        let temporary_name = journal.temporary_basename();
        let temporary = openat(
            &self.parent,
            temporary_name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        )
        .map(File::from)
        .map_err(|e| Utf8TargetReplaceError::Io(e.to_string()))?;
        if let Err(error) =
            write_temporary(temporary, contents.as_bytes(), &self.original_permissions)
        {
            return Err(Utf8TargetReplaceError::Io(error));
        }
        interrupt_after_temporary().map_err(Utf8TargetReplaceError::Io)?;
        self.recheck_visible_matches(expected)?;
        checkpoint_final_pre_rename().map_err(Utf8TargetReplaceError::Io)?;
        renameat(&self.parent, temporary_name, &self.parent, &self.filename)
            .map_err(|e| Utf8TargetReplaceError::Io(e.to_string()))?;
        interrupt_after_rename().map_err(Utf8TargetReplaceError::Io)?;
        Ok(fsync(&self.parent).err().map(|e| e.to_string()))
    }
    /// Reads the exact precondition bytes from the already-open regular file.
    pub(crate) fn read_current(&mut self) -> Result<Vec<u8>, String> {
        self.original
            .seek(SeekFrom::Start(0))
            .map_err(|error| error.to_string())?;
        let mut contents = Vec::new();
        self.original
            .read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(contents)
    }

    /// Replaces the target through a random same-directory temporary file.
    ///
    /// The visible direct child is reopened without following symbolic links and
    /// compared with the exact bytes and identity observed at the precondition
    /// check immediately before `renameat`. POSIX does not provide a portable
    /// content-conditional rename, so this deliberately narrows the final race
    /// window and refuses detectable concurrent replacement.
    ///
    /// A successful return means `renameat` completed. A directory-sync problem
    /// is returned as a warning because the new name is already visible.
    pub(crate) fn replace_utf8_if_unchanged(
        &self,
        contents: &str,
        expected: &[u8],
    ) -> Result<Option<String>, Utf8TargetReplaceError> {
        let temporary_name = self
            .reserve_and_write_temporary(contents.as_bytes())
            .map_err(Utf8TargetReplaceError::Io)?;
        if let Err(error) = self.recheck_visible_matches(expected) {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(error);
        }
        if let Err(error) = renameat(&self.parent, &temporary_name, &self.parent, &self.filename) {
            let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
            return Err(Utf8TargetReplaceError::Io(error.to_string()));
        }
        Ok(fsync(&self.parent).err().map(|error| error.to_string()))
    }

    /// Reopens the post-rename name without following a symlink for verification.
    pub(crate) fn read_replacement(&self) -> Result<Vec<u8>, String> {
        read_regular_bytes_at(&self.parent, &self.filename)
    }

    fn reserve_and_write_temporary(&self, contents: &[u8]) -> Result<String, String> {
        for _ in 0..TEMPORARY_FILE_ATTEMPTS {
            let temporary_name = random_temporary_name()?;
            let temporary = match openat(
                &self.parent,
                &temporary_name,
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                Mode::RUSR | Mode::WUSR,
            ) {
                Ok(file) => File::from(file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.to_string()),
            };
            if let Err(error) = write_temporary(temporary, contents, &self.original_permissions) {
                let _ = unlinkat(&self.parent, &temporary_name, AtFlags::empty());
                return Err(error);
            }
            return Ok(temporary_name);
        }
        Err("could not reserve a random same-directory temporary file".to_owned())
    }

    fn recheck_visible_matches(&self, expected: &[u8]) -> Result<(), Utf8TargetReplaceError> {
        let file = openat(
            &self.parent,
            &self.filename,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                Utf8TargetReplaceError::Drift
            } else {
                Utf8TargetReplaceError::Io(error.to_string())
            }
        })?;
        let metadata = file
            .metadata()
            .map_err(|error| Utf8TargetReplaceError::Io(error.to_string()))?;
        if !metadata.file_type().is_file()
            || (metadata.dev(), metadata.ino()) != self.original_identity
        {
            return Err(Utf8TargetReplaceError::Drift);
        }
        ensure_owned_mutation_file(&metadata).map_err(Utf8TargetReplaceError::Io)?;
        let mut file = file;
        let mut current = Vec::new();
        file.read_to_end(&mut current)
            .map_err(|error| Utf8TargetReplaceError::Io(error.to_string()))?;
        if current != expected {
            return Err(Utf8TargetReplaceError::Drift);
        }
        Ok(())
    }
}

fn open_or_create_directory(parent: &File, name: &str) -> Result<File, String> {
    match open_directory_at(parent, name) {
        Ok(directory) => Ok(directory),
        Err(error) => {
            let create_error = mkdirat(parent, name, Mode::RWXU).err();
            match create_error {
                None => open_directory_at(parent, name),
                Some(create_error) if create_error.kind() == ErrorKind::AlreadyExists => {
                    open_directory_at(parent, name)
                }
                Some(create_error) => Err(format!(
                    "could not open existing directory '{name}' ({error}) or create it ({create_error})"
                )),
            }
        }
    }
}

fn open_or_create_private_directory(parent: &File, name: &str) -> Result<File, String> {
    let directory = open_or_create_directory(parent, name)?;
    ensure_owned_mutation_directory(&directory, name)?;
    let mode = directory
        .metadata()
        .map_err(|error| error.to_string())?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        return Err(format!(
            "runtime state directory '{name}' must not grant group or other access"
        ));
    }
    Ok(directory)
}

fn ensure_owned_mutation_directory(directory: &File, description: &str) -> Result<(), String> {
    let metadata = directory.metadata().map_err(|error| error.to_string())?;
    let mode = metadata.permissions().mode();
    if metadata.uid() != geteuid().as_raw() || mode & 0o022 != 0 {
        return Err(format!(
            "{description} must be owned by the effective user and not writable by group or other users"
        ));
    }
    Ok(())
}

fn ensure_owned_mutation_file(metadata: &fs::Metadata) -> Result<(), String> {
    let mode = metadata.permissions().mode();
    if metadata.uid() != geteuid().as_raw() || mode & 0o022 != 0 {
        return Err(
            "declared design target must be owned by the effective user and not writable by group or other users"
                .to_owned(),
        );
    }
    Ok(())
}

fn open_directory_at(parent: &File, name: &str) -> Result<File, String> {
    openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| error.to_string())
}

fn directory_identity(directory: &File) -> Result<SecureDirectoryIdentity, SecureReadError> {
    let metadata = directory.metadata().map_err(|_| SecureReadError::Unsafe)?;
    if !metadata.file_type().is_dir() {
        return Err(SecureReadError::Unsafe);
    }
    Ok((metadata.dev(), metadata.ino()))
}

/// Snapshots one already-open directory and returns whether it contains a regular descendant.
///
/// The `prefix` is only a logical key for the caller's exact-set comparison; all filesystem
/// operations and file reads use descriptors opened from `directory`.
#[allow(clippy::too_many_arguments)] // Keeping all fixed caller bounds explicit makes this boundary auditable.
fn snapshot_regular_files(
    directory: &File,
    prefix: &str,
    depth: usize,
    max_files: usize,
    max_depth: usize,
    max_total_bytes: usize,
    max_file_bytes: usize,
    total_bytes: &mut usize,
    files: &mut Vec<SecureRelativeFileSnapshot>,
) -> Result<bool, SecureReadError> {
    let entries = Dir::read_from(directory).map_err(|_| SecureReadError::Unsafe)?;
    let mut contains_regular_descendant = false;
    for entry in entries {
        let entry = entry.map_err(|_| SecureReadError::Unsafe)?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|_| SecureReadError::Unsafe)?;
        if name == "." || name == ".." {
            continue;
        }
        if safe_relative_segments(name).is_err() {
            return Err(SecureReadError::Unsafe);
        }
        let child = openat(
            directory,
            name,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|_| SecureReadError::Unsafe)?;
        let metadata = child.metadata().map_err(|_| SecureReadError::Unsafe)?;
        let logical_path = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        if metadata.file_type().is_file() {
            if files.len() >= max_files {
                return Err(SecureReadError::TooLarge);
            }
            let remaining_bytes = max_total_bytes
                .checked_sub(*total_bytes)
                .ok_or(SecureReadError::TooLarge)?;
            let maximum_read_bytes = remaining_bytes.min(max_file_bytes);
            let maximum_read_bytes_u64 =
                u64::try_from(maximum_read_bytes).map_err(|_| SecureReadError::TooLarge)?;
            if metadata.len() > maximum_read_bytes_u64 {
                return Err(SecureReadError::TooLarge);
            }
            let mut contents = Vec::new();
            child
                .take(maximum_read_bytes_u64.saturating_add(1))
                .read_to_end(&mut contents)
                .map_err(|_| SecureReadError::Unsafe)?;
            if contents.len() > maximum_read_bytes {
                return Err(SecureReadError::TooLarge);
            }
            *total_bytes = total_bytes
                .checked_add(contents.len())
                .filter(|total| *total <= max_total_bytes)
                .ok_or(SecureReadError::TooLarge)?;
            files.push((logical_path, contents));
            contains_regular_descendant = true;
        } else if metadata.file_type().is_dir() {
            if depth >= max_depth {
                return Err(SecureReadError::TooLarge);
            }
            if !snapshot_regular_files(
                &child,
                &logical_path,
                depth.saturating_add(1),
                max_files,
                max_depth,
                max_total_bytes,
                max_file_bytes,
                total_bytes,
                files,
            )? {
                return Err(SecureReadError::Unsafe);
            }
            contains_regular_descendant = true;
        } else {
            return Err(SecureReadError::Unsafe);
        }
    }
    Ok(contains_regular_descendant)
}

fn read_regular_utf8_at(parent: &File, name: &str) -> Result<String, String> {
    String::from_utf8(read_regular_bytes_at(parent, name)?)
        .map_err(|error| format!("file is not valid UTF-8: {error}"))
}

fn read_regular_utf8_at_optional(parent: &File, name: &str) -> Result<Option<String>, String> {
    read_regular_bytes_at_optional(parent, name)?
        .map(|contents| {
            String::from_utf8(contents).map_err(|error| format!("file is not valid UTF-8: {error}"))
        })
        .transpose()
}

fn read_regular_bytes_at(parent: &File, name: &str) -> Result<Vec<u8>, String> {
    read_regular_bytes_at_optional(parent, name)?
        .ok_or_else(|| "declared target does not exist".to_owned())
}

fn read_regular_bytes_at_optional(parent: &File, name: &str) -> Result<Option<Vec<u8>>, String> {
    let file = openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map(File::from);
    let mut file = match file {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file() {
        return Err("declared target is not a regular file".to_owned());
    }
    let mut contents = Vec::new();
    file.read_to_end(&mut contents)
        .map_err(|error| error.to_string())?;
    Ok(Some(contents))
}

fn read_owned_regular_bytes_at_optional(
    parent: &File,
    name: &str,
) -> Result<Option<Vec<u8>>, String> {
    let file = openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map(File::from);
    let mut file = match file {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file() {
        return Err("recovery file is not regular".to_owned());
    }
    ensure_owned_mutation_file(&metadata)?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents)
        .map_err(|error| error.to_string())?;
    Ok(Some(contents))
}

fn safe_relative_segments(relative_path: &str) -> Result<Vec<&str>, String> {
    if relative_path.is_empty()
        || relative_path.starts_with('/')
        || relative_path.starts_with('\\')
        || relative_path.contains('\\')
    {
        return Err("declared design target path is not a normalized relative path".to_owned());
    }
    let segments = relative_path.split('/').collect::<Vec<_>>();
    if segments
        .iter()
        .any(|segment| segment.is_empty() || *segment == "." || *segment == "..")
    {
        return Err("declared design target path contains an unsafe component".to_owned());
    }
    Ok(segments)
}

fn write_temporary(
    mut temporary: File,
    contents: &[u8],
    original_permissions: &Permissions,
) -> Result<(), String> {
    temporary
        .write_all(contents)
        .and_then(|()| temporary.set_permissions(original_permissions.clone()))
        .and_then(|()| temporary.sync_all())
        .map_err(|error| error.to_string())
}

fn random_temporary_name() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    fill(&mut bytes).map_err(|error| error.to_string())?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(encoded, "{byte:02x}").expect("writing hexadecimal bytes to String cannot fail");
    }
    Ok(format!(".jacques-{encoded}.tmp"))
}

#[cfg(test)]
mod tests {
    use jacques_types::FileState;
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{
        GeneratedTargetReplaceError, RecoveryOutcome, SecureReadWorkspace, SecureWorkspace,
        Utf8TargetReplaceError, digest,
    };

    static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    const GENERATED_TARGET_FILE: &str = "jacques.presentation.generated.css";

    #[test]
    fn optional_input_missing_parent_is_absent_but_symlink_parent_refuses() {
        let root = temporary_directory("optional-parent");
        fs::create_dir_all(&root).expect("root");
        let secure = SecureWorkspace::open(&root).expect("workspace");
        assert_eq!(
            secure
                .read_relative_utf8_optional("src/app/layout.tsx")
                .expect("absent parent"),
            None
        );
        fs::create_dir_all(root.join("outside")).expect("outside");
        symlink(root.join("outside"), root.join("src")).expect("linked parent");
        assert!(
            secure
                .read_relative_utf8_optional("src/app/layout.tsx")
                .is_err()
        );
        fs::remove_file(root.join("src")).expect("remove link");
        fs::create_dir_all(root.join("src/app")).expect("parents");
        fs::write(root.join("src/app/layout.tsx"), "present").expect("file");
        assert_eq!(
            secure
                .read_relative_utf8_optional("src/app/layout.tsx")
                .expect("read"),
            Some("present".to_owned())
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn recovery_matrix_reopens_each_bounded_target_without_overwrite() {
        for (label, operation, target) in [
            ("design", "design-replace", "DESIGN.md"),
            (
                "generated",
                "generated-presentation-bindings",
                "src/jacques.presentation.generated.css",
            ),
        ] {
            for state in ["clean", "temp", "applied", "ambiguous"] {
                let root = temporary_directory(&format!("recovery-{label}-{state}"));
                fs::create_dir_all(root.join("src")).expect("parent should create");
                let path = root.join(target);
                fs::write(&path, "before\n").expect("before should write");
                let before = FileState::Digest {
                    sha256: digest(b"before\n"),
                };
                let after = digest(b"after\n");
                let plan = format!("sha256:{}", "a".repeat(64));
                let workspace = SecureWorkspace::open(&root).expect("workspace should open");
                let journal = workspace
                    .begin_recovery(operation, &plan, target, before, &after)
                    .expect("journal should persist");
                let temp = path
                    .parent()
                    .expect("parent")
                    .join(journal.temporary_basename());
                drop(journal);
                if matches!(state, "temp" | "ambiguous") {
                    fs::write(&temp, "after\n").expect("temp should write");
                }
                if matches!(state, "applied" | "ambiguous") {
                    fs::write(&path, "after\n").expect("target should write");
                }
                drop(workspace);
                let reopened = SecureWorkspace::open(&root).expect("fresh workspace should open");
                let result = reopened.reconcile_recovery();
                match state {
                    "clean" => assert_eq!(
                        result.expect("clean recovery"),
                        RecoveryOutcome::NotAppliedClean
                    ),
                    "temp" => {
                        assert_eq!(
                            result.expect("temp recovery"),
                            RecoveryOutcome::NotAppliedCleaned
                        );
                        assert!(!temp.exists());
                    }
                    "applied" => assert_eq!(
                        result.expect("applied recovery"),
                        RecoveryOutcome::AppliedReconciled
                    ),
                    "ambiguous" => {
                        assert!(
                            result
                                .expect_err("ambiguous must refuse")
                                .starts_with("conflict-no-overwrite:")
                        );
                        assert!(temp.exists());
                        assert_eq!(
                            fs::read_to_string(&path).expect("target survives"),
                            "after\n"
                        );
                    }
                    _ => unreachable!(),
                }
                fs::remove_dir_all(root).expect("root should remove");
            }
        }
    }

    #[test]
    fn recovery_refuses_malformed_and_noncanonical_journals_without_removal() {
        for contents in [b"not json\n".as_slice(), b"\n{}\n".as_slice()] {
            let root = temporary_directory("recovery-malformed");
            fs::create_dir_all(&root).expect("root should create");
            fs::write(root.join("DESIGN.md"), "before\n").expect("target should write");
            let workspace = SecureWorkspace::open(&root).expect("workspace should open");
            let journal = workspace
                .begin_recovery(
                    "design-replace",
                    &format!("sha256:{}", "b".repeat(64)),
                    "DESIGN.md",
                    FileState::Digest {
                        sha256: digest(b"before\n"),
                    },
                    &digest(b"after\n"),
                )
                .expect("journal should persist");
            drop(journal);
            drop(workspace);
            fs::write(root.join(".jacques/recovery/active-v1.json"), contents)
                .expect("journal should tamper");
            let reopened = SecureWorkspace::open(&root).expect("fresh workspace should open");
            assert!(
                reopened
                    .reconcile_recovery()
                    .expect_err("invalid journal must refuse")
                    .starts_with("conflict-no-overwrite:")
            );
            assert!(root.join(".jacques/recovery/active-v1.json").exists());
            fs::remove_dir_all(root).expect("root should remove");
        }
    }

    #[test]
    fn recovery_refuses_unsafe_temporary_without_unlinking_it_or_its_journal() {
        let root = temporary_directory("recovery-unsafe-temp");
        fs::create_dir_all(&root).expect("root should create");
        fs::write(root.join("DESIGN.md"), "before\n").expect("target should write");
        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let journal = workspace
            .begin_recovery(
                "design-replace",
                &format!("sha256:{}", "c".repeat(64)),
                "DESIGN.md",
                FileState::Digest {
                    sha256: digest(b"before\n"),
                },
                &digest(b"after\n"),
            )
            .expect("journal should persist");
        let temp = root.join(journal.temporary_basename());
        drop(journal);
        drop(workspace);
        fs::write(&temp, "after\n").expect("temp should write");
        fs::set_permissions(&temp, Permissions::from_mode(0o666))
            .expect("temp should become unsafe");
        let reopened = SecureWorkspace::open(&root).expect("fresh workspace should open");
        assert!(
            reopened
                .reconcile_recovery()
                .expect_err("unsafe temp must refuse")
                .starts_with("conflict-no-overwrite:")
        );
        assert!(temp.exists());
        assert!(root.join(".jacques/recovery/active-v1.json").exists());
        fs::remove_dir_all(root).expect("root should remove");
    }

    #[test]
    fn harness_append_refuses_visible_drift_without_overwriting_it() {
        let root = temporary_directory("harness-append-drift");
        fs::create_dir_all(&root).expect("workspace root should create");
        let target_path = root.join("AGENTS.md");
        fs::write(&target_path, "before\n").expect("target should write");
        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let mut target = workspace
            .open_harness_agents_append_target()
            .expect("target should open");
        let before = target.read_current().expect("target should read");
        fs::write(&target_path, "external drift\n").expect("target should drift");

        assert!(matches!(
            target.append_or_create_utf8("JACQUES block\n", before.as_deref()),
            Err(GeneratedTargetReplaceError::Drift)
        ));
        assert_eq!(
            fs::read_to_string(&target_path).expect("drifted target should remain"),
            "external drift\n"
        );
        fs::remove_dir_all(&root).expect("temporary directory should remove");
    }

    #[test]
    fn harness_create_refuses_a_concurrent_creator_without_overwriting_it() {
        let root = temporary_directory("harness-create-drift");
        fs::create_dir_all(&root).expect("workspace root should create");
        let target_path = root.join("AGENTS.md");
        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let mut target = workspace
            .open_harness_agents_append_target()
            .expect("target should open");
        assert!(target.read_current().expect("target should read").is_none());
        fs::write(&target_path, "external creator\n").expect("target should create");

        assert!(matches!(
            target.append_or_create_utf8("JACQUES block\n", None),
            Err(GeneratedTargetReplaceError::Drift)
        ));
        assert_eq!(
            fs::read_to_string(&target_path).expect("created target should remain"),
            "external creator\n"
        );
        fs::remove_dir_all(&root).expect("temporary directory should remove");
    }

    #[test]
    fn final_name_check_refuses_a_target_replaced_after_initial_read() {
        let root = temporary_directory("generated-target-drift");
        let generated_root = root.join("app/src/jacques");
        fs::create_dir_all(&generated_root).expect("generated root should create");
        let target_path = generated_root.join(GENERATED_TARGET_FILE);
        fs::write(&target_path, "before\n").expect("target should write");

        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let mut target = workspace
            .open_generated_target("app/src/jacques", GENERATED_TARGET_FILE)
            .expect("target should open");
        let before = target.read_current().expect("target should read");
        fs::write(&target_path, "external drift\n").expect("target should drift");

        assert!(matches!(
            target.replace_utf8_if_unchanged("generated\n", before.as_deref()),
            Err(GeneratedTargetReplaceError::Drift)
        ));
        assert_eq!(
            fs::read_to_string(&target_path).expect("drifted target should remain"),
            "external drift\n"
        );
        fs::remove_dir_all(&root).expect("temporary directory should remove");
    }

    #[test]
    fn final_name_check_refuses_a_reviewed_utf8_target_replaced_after_initial_read() {
        let root = temporary_directory("reviewed-utf8-target-drift");
        fs::create_dir_all(&root).expect("workspace root should create");
        let target_path = root.join("DESIGN.md");
        let replacement_path = root.join("external-replacement.md");
        fs::write(&target_path, "before\n").expect("target should write");

        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let mut target = workspace
            .open_existing_utf8_target("DESIGN.md")
            .expect("target should open");
        let before = target.read_current().expect("target should read");
        fs::write(&replacement_path, "external replacement\n").expect("replacement should write");
        fs::rename(&replacement_path, &target_path).expect("target should replace");

        assert!(matches!(
            target.replace_utf8_if_unchanged("reviewed\n", &before),
            Err(Utf8TargetReplaceError::Drift)
        ));
        assert_eq!(
            fs::read_to_string(&target_path).expect("replaced target should remain"),
            "external replacement\n"
        );
        fs::remove_dir_all(&root).expect("temporary directory should remove");
    }

    #[test]
    fn reviewed_utf8_replacement_rechecks_target_ownership_before_commit() {
        let root = temporary_directory("reviewed-utf8-target-permission-drift");
        fs::create_dir_all(&root).expect("workspace root should create");
        let target_path = root.join("DESIGN.md");
        fs::write(&target_path, "before\n").expect("target should write");

        let workspace = SecureWorkspace::open(&root).expect("workspace should open");
        let mut target = workspace
            .open_existing_utf8_target("DESIGN.md")
            .expect("target should open");
        let before = target.read_current().expect("target should read");
        fs::set_permissions(&target_path, Permissions::from_mode(0o666))
            .expect("target permissions should drift");

        assert!(matches!(
            target.replace_utf8_if_unchanged("reviewed\n", &before),
            Err(Utf8TargetReplaceError::Io(_))
        ));
        assert_eq!(
            fs::read_to_string(&target_path).expect("permission-drifted target should remain"),
            "before\n"
        );
        fs::remove_dir_all(&root).expect("temporary directory should remove");
    }

    #[test]
    fn descriptor_relative_read_stays_in_the_opened_workspace_after_name_replacement() {
        let root = temporary_directory("stable-reader-root");
        let moved = temporary_directory("stable-reader-moved");
        let outside = temporary_directory("stable-reader-outside");
        fs::create_dir_all(&root).expect("workspace root should create");
        fs::create_dir_all(&outside).expect("outside root should create");
        fs::write(root.join("inside.txt"), "inside\n").expect("inside file should write");
        fs::write(outside.join("inside.txt"), "outside\n").expect("outside file should write");

        let reader = SecureReadWorkspace::open(&root).expect("reader should open workspace");
        fs::rename(&root, &moved).expect("workspace root should move");
        symlink(&outside, &root).expect("workspace name should become an outside symlink");

        assert_eq!(
            reader
                .read_relative_bytes("inside.txt", 1024)
                .expect("descriptor read should remain within original root"),
            b"inside\n"
        );

        fs::remove_file(&root).expect("replacement symlink should remove");
        fs::remove_dir_all(&moved).expect("moved root should remove");
        fs::remove_dir_all(&outside).expect("outside root should remove");
    }

    #[test]
    fn upgraded_reader_persists_only_in_the_original_root_after_name_replacement() {
        let root = temporary_directory("stable-writer-root");
        let moved = temporary_directory("stable-writer-moved");
        let outside = temporary_directory("stable-writer-outside");
        fs::create_dir_all(&root).expect("workspace root should create");
        fs::create_dir_all(&outside).expect("outside root should create");
        let reader = SecureReadWorkspace::open(&root).expect("reader should open workspace");
        fs::rename(&root, &moved).expect("workspace root should move");
        symlink(&outside, &root).expect("workspace name should become an outside symlink");

        reader
            .into_secure_workspace()
            .expect("opened descriptor should upgrade")
            .persist_review_plan(&format!("sha256:{}", "a".repeat(64)), b"plan")
            .expect("plan should persist through original descriptor");

        assert!(moved.join(".jacques/plans").exists());
        assert!(!outside.join(".jacques").exists());
        fs::remove_file(&root).expect("replacement symlink should remove");
        fs::remove_dir_all(&moved).expect("moved root should remove");
        fs::remove_dir_all(&outside).expect("outside root should remove");
    }

    #[test]
    fn fixture_tree_snapshot_refuses_a_root_replaced_after_capture() {
        let root = temporary_directory("fixture-tree-rename-race");
        let fixture_root = root.join("fixtures/captured");
        fs::create_dir_all(&fixture_root).expect("fixture root should create");
        fs::write(fixture_root.join("declared.txt"), "captured\n")
            .expect("fixture source should write");
        let reader = SecureReadWorkspace::open(&root).expect("reader should open workspace");
        let (identity, files) = reader
            .snapshot_relative_regular_files("fixtures/captured", 4, 4, 1024, 1024)
            .expect("fixture tree should snapshot");
        assert_eq!(
            files,
            vec![(
                "fixtures/captured/declared.txt".to_owned(),
                b"captured\n".to_vec()
            )]
        );

        fs::rename(&fixture_root, root.join("fixtures/captured-before-replace"))
            .expect("captured root should move");
        fs::create_dir_all(&fixture_root).expect("replacement fixture root should create");
        fs::write(fixture_root.join("declared.txt"), "captured\n")
            .expect("replacement declared source should write");
        fs::write(fixture_root.join("undeclared.txt"), "new source\n")
            .expect("replacement undeclared source should write");

        assert!(
            !reader
                .relative_directory_matches_identity("fixtures/captured", identity)
                .expect("replacement root identity should inspect")
        );
        fs::remove_dir_all(root).expect("temporary directory should remove");
    }

    #[test]
    fn root_tree_snapshot_uses_the_pinned_root_and_keeps_paths_relative() {
        let root = temporary_directory("root-tree-snapshot");
        fs::create_dir_all(root.join("src")).expect("source directory should create");
        fs::write(root.join("src/App.tsx"), "export const App = () => null;\n")
            .expect("source should write");
        let expected = fs::metadata(&root).expect("root metadata should read");
        let reader = SecureReadWorkspace::open(&root).expect("reader should open workspace");

        let (identity, files) = reader
            .snapshot_relative_regular_files(".", 4, 4, 1024, 1024)
            .expect("root snapshot should succeed");
        assert_eq!(identity, (expected.dev(), expected.ino()));
        assert_eq!(
            files,
            vec![(
                "src/App.tsx".to_owned(),
                b"export const App = () => null;\n".to_vec()
            )]
        );
        assert!(
            reader
                .snapshot_relative_regular_files("../outside", 4, 4, 1024, 1024)
                .is_err()
        );

        let outside = temporary_directory("root-tree-snapshot-outside");
        fs::create_dir_all(&outside).expect("outside directory should create");
        symlink(&outside, root.join("linked")).expect("symlink should create");
        assert!(
            reader
                .snapshot_relative_regular_files(".", 4, 4, 1024, 1024)
                .is_err()
        );
        fs::remove_dir_all(root).expect("temporary directory should remove");
        fs::remove_dir_all(outside).expect("outside directory should remove");
    }

    #[test]
    fn read_workspace_refuses_root_direct_and_intermediate_symbolic_links() {
        let root = temporary_directory("read-no-follow");
        let outside = temporary_directory("read-no-follow-outside");
        let root_link = temporary_directory("read-no-follow-root-link");
        fs::create_dir_all(&root).expect("workspace root should create");
        fs::create_dir_all(&outside).expect("outside root should create");
        fs::write(root.join("regular.txt"), "inside\n").expect("regular file should write");
        fs::write(outside.join("outside.txt"), "outside\n").expect("outside file should write");
        fs::create_dir_all(outside.join("nested")).expect("outside nested directory should create");
        fs::write(outside.join("nested/file.txt"), "outside nested\n")
            .expect("outside nested file should write");
        symlink(outside.join("outside.txt"), root.join("direct.txt"))
            .expect("direct symbolic link should create");
        symlink(outside.join("nested"), root.join("linked"))
            .expect("intermediate symbolic link should create");
        symlink(&root, &root_link).expect("root symbolic link should create");

        let reader = SecureReadWorkspace::open(&root).expect("real root should open");
        assert!(reader.read_relative_bytes("direct.txt", 1024).is_err());
        assert!(reader.read_relative_bytes("linked/file.txt", 1024).is_err());
        assert!(SecureReadWorkspace::open(&root_link).is_err());

        fs::remove_file(&root_link).expect("root symbolic link should remove");
        fs::remove_dir_all(&root).expect("workspace root should remove");
        fs::remove_dir_all(&outside).expect("outside root should remove");
    }

    fn temporary_directory(label: &str) -> PathBuf {
        let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "jacques-runtime-secure-apply-{label}-{}-{sequence}",
            std::process::id()
        ))
    }
}
