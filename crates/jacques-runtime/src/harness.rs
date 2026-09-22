//! Bounded repository-local agent-harness inspection and one guarded Codex write route.

use std::fs;

use jacques_core::content_digest;
use serde::{Deserialize, Serialize};

use crate::{MANIFEST_FILE_NAME, Workspace, WorkspaceError, bounded_canonical_path, relative_path};

#[cfg(unix)]
use crate::secure_apply::{GeneratedTargetReplaceError, SecureWorkspace};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

/// The only harness target supported by this initial integration slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessTarget {
    /// The repository-local Codex harness convention.
    Codex,
}

/// A stable category of a discovered repository-local harness signal.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessArtifactKind {
    /// A checked-in instruction file or instruction directory.
    Instruction,
    /// A repository-local skill directory.
    Skill,
    /// A checked-in MCP configuration file.
    McpConfiguration,
    /// A checked-in hook directory.
    Hook,
    /// A checked-in command definition or manifest-declared validation command.
    RepositoryCommand,
}

/// One known, bounded path or manifest declaration found during inspection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessArtifact {
    /// Stable artifact category.
    pub kind: HarnessArtifactKind,
    /// Repository-relative path or a `jacques.yaml#...` declaration pointer.
    pub location: String,
    /// Optional safe summary; never command output or arbitrary file contents.
    pub detail: Option<String>,
}

/// Deterministic read-only harness detection result.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessDetection {
    /// The fixed local root that bounded this inspection.
    pub workspace_root: String,
    /// Known harnesses recognized from checked-in, workspace-local signals.
    pub detected_harnesses: Vec<HarnessTarget>,
    /// All observed bounded signals, sorted by type and location.
    pub artifacts: Vec<HarnessArtifact>,
    /// True when no supported harness signal was found.
    pub no_harness: bool,
    /// Explicitly unsupported discovery locations.
    pub unavailable_sources: Vec<String>,
}

/// A proposed textual edit. This is evidence for review, not an applyable write.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessPatch {
    /// The normalized repository-relative instruction path.
    pub path: String,
    /// Digest of the source file when it exists.
    pub before_digest: Option<String>,
    /// Digest of the proposed file content.
    pub after_digest: String,
    /// A deterministic unified-diff-style proposal.
    pub patch: String,
}

/// Read-only integration proposal for a supported target.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessIntegrationPlan {
    /// Requested target.
    pub target: HarnessTarget,
    /// Detection evidence used to produce this proposal.
    pub detection: HarnessDetection,
    /// Missing-pointer additions only.
    pub patches: Vec<HarnessPatch>,
    /// The Codex route supports one narrowly scoped, revision-protected write.
    pub writes_supported: bool,
    /// False because callers may opt into the supported write route explicitly.
    pub dry_run_only: bool,
    /// Digest of the exact manifest and root `AGENTS.md` state reviewed by this plan.
    pub revision: String,
}

/// Result of the only supported harness mutation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessIntegrationApplyResult {
    /// The only written or inspected repository-relative target.
    pub target_path: String,
    /// Whether missing JACQUES pointers were appended.
    pub outcome: HarnessIntegrationApplyOutcome,
    /// Digest verified after the operation.
    pub digest: String,
}

/// Stable outcome of the bounded harness mutation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessIntegrationApplyOutcome {
    /// Missing pointers were atomically appended.
    Changed,
    /// All required pointers were already present.
    Unchanged,
}

/// Stable refusal from the bounded harness mutation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessIntegrationError {
    /// Machine-stable error category.
    pub code: String,
    /// Bounded refusal reason.
    pub message: String,
}

impl HarnessIntegrationError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for HarnessIntegrationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for HarnessIntegrationError {}

/// Inspects fixed repository-local locations only; it never searches a home
/// directory, runs a command, reads Git state, or follows an escaping symlink.
///
/// # Errors
///
/// Returns a bounded filesystem error if a present recognized path cannot be
/// safely resolved beneath the workspace root.
pub fn detect_harness(workspace: &Workspace) -> Result<HarnessDetection, WorkspaceError> {
    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let mut artifacts = Vec::new();
    for (kind, path) in fixed_harness_paths() {
        let candidate = workspace.root.join(path);
        if !candidate.exists() {
            continue;
        }
        let canonical = bounded_canonical_path(&canonical_root, &candidate)?;
        let metadata = fs::metadata(&canonical).map_err(|error| WorkspaceError::Io {
            path: canonical.clone(),
            message: error.to_string(),
        })?;
        if metadata.is_file() || metadata.is_dir() {
            artifacts.push(HarnessArtifact {
                kind,
                location: relative_path(&canonical_root, &canonical),
                detail: None,
            });
        }
    }
    if workspace.manifest_validation.is_valid() {
        if let Some(manifest) = workspace.manifest() {
            for (index, command) in manifest.validation.commands.iter().enumerate() {
                artifacts.push(HarnessArtifact {
                    kind: HarnessArtifactKind::RepositoryCommand,
                    location: format!("jacques.yaml#/validation/commands/{index}"),
                    detail: Some(command.id.clone()),
                });
            }
        }
    }
    artifacts.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.location.cmp(&right.location))
            .then_with(|| left.detail.cmp(&right.detail))
    });
    let detected_harnesses = if artifacts.iter().any(is_codex_signal) {
        vec![HarnessTarget::Codex]
    } else {
        Vec::new()
    };
    Ok(HarnessDetection {
        workspace_root: ".".to_owned(),
        no_harness: detected_harnesses.is_empty(),
        detected_harnesses,
        artifacts,
        unavailable_sources: vec![
            "user-home-harness-configuration:not-inspected".to_owned(),
            "host-process-environment:not-inspected".to_owned(),
            "git-hooks-and-git-configuration:not-inspected".to_owned(),
            "arbitrary-repository-files:not-inspected".to_owned(),
        ],
    })
}

/// Produces a Codex instruction proposal without applying it.
///
/// The proposal can only address the fixed workspace-root `AGENTS.md` file.
/// The returned revision binds the manifest and root instruction state. A
/// caller may use it with [`apply_codex_harness_integration`] and explicit
/// write authority.
///
/// # Errors
///
/// Returns a bounded filesystem error if a present `AGENTS.md` cannot be
/// safely resolved beneath the workspace root.
pub fn plan_codex_harness_integration(
    workspace: &Workspace,
) -> Result<HarnessIntegrationPlan, WorkspaceError> {
    let detection = detect_harness(workspace)?;
    let root_identity = harness_root_identity(&workspace.root)?;
    let canonical_root = fs::canonicalize(&workspace.root).map_err(|error| WorkspaceError::Io {
        path: workspace.root.clone(),
        message: error.to_string(),
    })?;
    let agents_path = workspace.root.join("AGENTS.md");
    let (existing, existing_path) = if agents_path.exists() {
        let canonical = bounded_canonical_path(&canonical_root, &agents_path)?;
        let source = fs::read_to_string(&canonical).map_err(|error| WorkspaceError::Io {
            path: canonical.clone(),
            message: error.to_string(),
        })?;
        (Some(source), Some(canonical))
    } else {
        (None, None)
    };
    let additions = missing_codex_pointers(existing.as_deref().unwrap_or_default());
    let patches = if additions.is_empty() {
        Vec::new()
    } else {
        let proposal = render_codex_additions(&additions);
        let patch = match &existing {
            Some(source) => append_patch("AGENTS.md", source, &proposal),
            None => create_patch("AGENTS.md", &proposal),
        };
        let before_digest = existing
            .as_ref()
            .map(|source| content_digest(source.as_bytes()));
        let final_content = append_codex_additions(existing.as_deref(), &proposal);
        let _ = existing_path;
        vec![HarnessPatch {
            path: "AGENTS.md".to_owned(),
            before_digest,
            after_digest: content_digest(final_content.as_bytes()),
            patch,
        }]
    };
    Ok(HarnessIntegrationPlan {
        target: HarnessTarget::Codex,
        detection,
        patches,
        writes_supported: true,
        dry_run_only: false,
        revision: harness_revision(
            &root_identity,
            &workspace.manifest_source,
            existing.as_deref(),
        ),
    })
}

/// Applies missing Codex JACQUES pointers to the repository-root `AGENTS.md` only.
///
/// `expected_revision` must be the exact `revision` emitted by a fresh plan.
/// It binds both `jacques.yaml` and the pre-write `AGENTS.md` bytes. The
/// target is opened descriptor-relatively without following links, then safely
/// appended or exclusively created; the exact final bytes are re-read and verified.
///
/// # Errors
///
/// Refuses stale revisions, unsafe targets, invalid UTF-8, concurrent target
/// changes, and hosts without the required no-follow append/create route.
#[cfg(unix)]
pub fn apply_codex_harness_integration(
    workspace: &Workspace,
    expected_revision: &str,
) -> Result<HarnessIntegrationApplyResult, HarnessIntegrationError> {
    let secure = SecureWorkspace::open(&workspace.root)
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let root_identity = secure
        .identity()
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let _lock = secure
        .acquire_apply_lock()
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let manifest = secure
        .read_relative_utf8(MANIFEST_FILE_NAME)
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let mut target = secure
        .open_harness_agents_append_target()
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let current_bytes = target
        .read_current()
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", error))?;
    let current = current_bytes
        .as_deref()
        .map(std::str::from_utf8)
        .transpose()
        .map_err(|_| {
            HarnessIntegrationError::new(
                "JACQUES-HARNESS-APPLY-003",
                "harness instruction target is not valid UTF-8",
            )
        })?;
    let actual_revision = harness_revision(&root_identity, &manifest, current);
    if actual_revision != expected_revision {
        return Err(HarnessIntegrationError::new(
            "JACQUES-HARNESS-APPLY-002",
            "harness integration revision drifted; create a fresh dry-run plan",
        ));
    }
    let additions = missing_codex_pointers(current.unwrap_or_default());
    if additions.is_empty() {
        return Ok(HarnessIntegrationApplyResult {
            target_path: "AGENTS.md".to_owned(),
            outcome: HarnessIntegrationApplyOutcome::Unchanged,
            digest: content_digest(current_bytes.as_deref().unwrap_or_default()),
        });
    }
    let proposal = render_codex_additions(&additions);
    let final_content = append_codex_additions(current, &proposal);
    let suffix = codex_additions_suffix(current, &proposal);
    target
        .append_or_create_utf8(&suffix, current_bytes.as_deref())
        .map_err(|error| match error {
            GeneratedTargetReplaceError::Drift => HarnessIntegrationError::new(
                "JACQUES-HARNESS-APPLY-002",
                "harness instruction target changed immediately before append or create",
            ),
            GeneratedTargetReplaceError::Io(message) => {
                HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-003", message)
            }
        })?;
    let verified = target
        .read_visible()
        .map_err(|error| HarnessIntegrationError::new("JACQUES-HARNESS-APPLY-004", error))?;
    let digest = content_digest(&verified);
    if verified != final_content.as_bytes() {
        return Err(HarnessIntegrationError::new(
            "JACQUES-HARNESS-APPLY-004",
            "harness instruction target changed during append or was replaced before verification",
        ));
    }
    Ok(HarnessIntegrationApplyResult {
        target_path: "AGENTS.md".to_owned(),
        outcome: HarnessIntegrationApplyOutcome::Changed,
        digest,
    })
}

/// Refuses mutation where descriptor-relative no-follow append/create is unavailable.
#[cfg(not(unix))]
pub fn apply_codex_harness_integration(
    _workspace: &Workspace,
    _expected_revision: &str,
) -> Result<HarnessIntegrationApplyResult, HarnessIntegrationError> {
    Err(HarnessIntegrationError::new(
        "JACQUES-HARNESS-APPLY-001",
        "Codex harness integration writes are currently Unix-only",
    ))
}

fn fixed_harness_paths() -> [(HarnessArtifactKind, &'static str); 14] {
    [
        (HarnessArtifactKind::Instruction, "AGENTS.md"),
        (HarnessArtifactKind::Instruction, ".codex/AGENTS.md"),
        (HarnessArtifactKind::Instruction, "CLAUDE.md"),
        (
            HarnessArtifactKind::Instruction,
            ".github/copilot-instructions.md",
        ),
        (HarnessArtifactKind::Instruction, ".cursor/rules"),
        (HarnessArtifactKind::Skill, "skills"),
        (HarnessArtifactKind::Skill, ".codex/skills"),
        (HarnessArtifactKind::McpConfiguration, ".mcp.json"),
        (HarnessArtifactKind::McpConfiguration, ".codex/mcp.json"),
        (HarnessArtifactKind::McpConfiguration, ".codex/config.toml"),
        (HarnessArtifactKind::Hook, ".codex/hooks"),
        (HarnessArtifactKind::RepositoryCommand, "package.json"),
        (HarnessArtifactKind::RepositoryCommand, "Makefile"),
        (HarnessArtifactKind::RepositoryCommand, "justfile"),
    ]
}

fn is_codex_signal(artifact: &HarnessArtifact) -> bool {
    matches!(
        artifact.location.as_str(),
        "AGENTS.md"
            | ".codex/AGENTS.md"
            | ".codex/skills"
            | ".codex/mcp.json"
            | ".codex/config.toml"
            | ".codex/hooks"
    )
}

fn missing_codex_pointers(existing: &str) -> Vec<&'static str> {
    [
        ("$jacques", "1. Use `$jacques`."),
        (
            "nearest resolved `DESIGN.md`",
            "2. Read the nearest resolved `DESIGN.md`.",
        ),
        (
            "repository jacques checks",
            "3. Run the repository jacques checks before completion.",
        ),
        (
            "presentation registry as authoritative",
            "4. Treat the presentation registry as authoritative.",
        ),
        (
            "generated presentation files",
            "5. Do not edit generated presentation files.",
        ),
        (
            "raw application values",
            "6. Do not expose raw application values to users.",
        ),
        (
            "jacques inspect --agent",
            "Run `jacques inspect --agent` for repository-specific context.",
        ),
    ]
    .into_iter()
    .filter_map(|(_marker, line)| {
        (!contains_active_instruction_line(existing, line)).then_some(line)
    })
    .collect()
}

fn contains_active_instruction_line(existing: &str, expected: &str) -> bool {
    let mut fence = None;
    let mut comment = false;
    for line in existing.lines() {
        let trimmed = line.trim_start();
        if comment {
            if trimmed.contains("-->") {
                comment = false;
            }
            continue;
        }
        if let Some(opener) = trimmed.find("<!--") {
            if !trimmed[opener + "<!--".len()..].contains("-->") {
                comment = true;
            }
            continue;
        }
        if let Some((marker, length)) = fence {
            if is_fence_closer(trimmed, marker, length) {
                fence = None;
            }
            continue;
        }
        if let Some(marker) = code_fence_marker(trimmed) {
            fence = Some(marker);
            continue;
        }
        if line.starts_with('\t') || line.starts_with("    ") {
            continue;
        }
        if normalized_instruction_line(line) == normalized_instruction_line(expected) {
            return true;
        }
    }
    false
}

fn code_fence_marker(line: &str) -> Option<(char, usize)> {
    ['`', '~'].into_iter().find_map(|marker| {
        let length = line
            .chars()
            .take_while(|character| *character == marker)
            .count();
        (length >= 3).then_some((marker, length))
    })
}

fn is_fence_closer(line: &str, marker: char, minimum_length: usize) -> bool {
    let length = line
        .chars()
        .take_while(|character| *character == marker)
        .count();
    length >= minimum_length && line.chars().skip(length).all(char::is_whitespace)
}

fn normalized_instruction_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn render_codex_additions(additions: &[&str]) -> String {
    let mut lines = vec!["## JACQUES interface work", ""];
    let mut numbered = Vec::new();
    let mut trailing = Vec::new();
    for addition in additions {
        if addition.starts_with(char::is_numeric) {
            numbered.push(*addition);
        } else {
            trailing.push(*addition);
        }
    }
    if !numbered.is_empty() {
        lines.push("For frontend, native UI, design-system, or UX work:");
        lines.push("");
        lines.extend(numbered);
    }
    if !trailing.is_empty() {
        lines.push("");
        lines.extend(trailing);
    }
    format!("{}\n", lines.join("\n"))
}

fn append_codex_additions(existing: Option<&str>, proposal: &str) -> String {
    match existing {
        None => proposal.to_owned(),
        Some(source) if source.ends_with('\n') => format!("{source}\n{proposal}"),
        Some(source) => format!("{source}\n\n{proposal}"),
    }
}

fn codex_additions_suffix(existing: Option<&str>, proposal: &str) -> String {
    match existing {
        None => proposal.to_owned(),
        Some(source) if source.ends_with('\n') => format!("\n{proposal}"),
        Some(_) => format!("\n\n{proposal}"),
    }
}

fn harness_revision(root_identity: &(u64, u64), manifest: &str, agents: Option<&str>) -> String {
    let identity = serde_json::to_vec(&(
        root_identity,
        content_digest(manifest.as_bytes()),
        agents.map(|source| content_digest(source.as_bytes())),
    ))
    .expect("harness revision identity serializes");
    content_digest(&identity)
}

#[cfg(unix)]
fn harness_root_identity(root: &std::path::Path) -> Result<(u64, u64), WorkspaceError> {
    let metadata = fs::symlink_metadata(root).map_err(|error| WorkspaceError::Io {
        path: root.to_path_buf(),
        message: error.to_string(),
    })?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
        return Err(WorkspaceError::Io {
            path: root.to_path_buf(),
            message: "workspace root must be a non-symbolic-link directory for harness mutation"
                .to_owned(),
        });
    }
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn harness_root_identity(root: &std::path::Path) -> Result<(u64, u64), WorkspaceError> {
    let _ = root;
    Ok((0, 0))
}

fn create_patch(path: &str, proposal: &str) -> String {
    let lines = proposal
        .lines()
        .map(|line| format!("+{line}"))
        .collect::<Vec<_>>();
    format!(
        "--- /dev/null\n+++ {path}\n@@ -0,0 +1,{} @@\n{}\n",
        lines.len(),
        lines.join("\n")
    )
}

fn append_patch(path: &str, existing: &str, proposal: &str) -> String {
    let start = existing.lines().count() + 1;
    let lines = proposal
        .lines()
        .map(|line| format!("+{line}"))
        .collect::<Vec<_>>();
    format!(
        "--- {path}\n+++ {path}\n@@ -{start},0 +{start},{} @@\n{}\n",
        lines.len(),
        lines.join("\n")
    )
}
