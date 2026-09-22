//! Static-only Tauri shell configuration adapter.
//!
//! This crate validates declared Tauri v2 configuration from an immutable
//! workspace snapshot. It does not invoke Tauri, Cargo, a bundler, a browser,
//! native window APIs, or an operating-system capability API.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

use jacques_adapter_api::{
    AdapterCapability, AdapterDescriptor, AdapterIdentity, DescriptorDiscoveryStatus,
    PathPermissions, SurfaceFamily, WorkspacePath,
};
use jacques_core::content_digest;
use serde_json::Value;

pub const ADAPTER_ID: &str = "jacques/tauri";
pub const ADAPTER_VERSION: &str = "0.1.0";
pub const CONFIG_PATH: &str = "src-tauri/tauri.conf.json";
pub const CAPTURE_PLAN_PATH: &str = ".jacques/plans/tauri-capture-plan.json";
pub const TEST_PLAN_PATH: &str = ".jacques/plans/tauri-test-plan.json";

/// An immutable, normalized workspace input. The adapter never accesses disk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    files: BTreeMap<WorkspacePath, String>,
}

impl WorkspaceSnapshot {
    /// Creates a snapshot after rejecting unsafe and duplicate paths.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid workspace-relative path or duplicate input.
    pub fn new(files: impl IntoIterator<Item = (String, String)>) -> Result<Self, TauriError> {
        let mut normalized = BTreeMap::new();
        for (path, contents) in files {
            let path = WorkspacePath::parse(path).map_err(TauriError::from)?;
            if normalized.insert(path.clone(), contents).is_some() {
                return Err(TauriError::new(
                    "JACQUES-TAURI-001",
                    format!("Workspace snapshot contains duplicate path '{path}'."),
                ));
            }
        }
        Ok(Self { files: normalized })
    }

    #[must_use]
    pub fn get(&self, path: &str) -> Option<&str> {
        self.files
            .get(&WorkspacePath::parse(path.to_owned()).ok()?)
            .map(String::as_str)
    }
}

/// Tauri facts that can be inspected from a declared configuration only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TauriStaticInspection {
    pub config_path: WorkspacePath,
    pub product_name: String,
    pub identifier: String,
    pub frontend_dist: String,
    pub dev_url: Option<String>,
    pub window_count: usize,
}

/// A content-addressed, proposed plan artifact. It is never written or run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedArtifact {
    pub path: WorkspacePath,
    pub sha256: String,
    pub contents: String,
    pub purpose: ArtifactPurpose,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactPurpose {
    CapturePlan,
    TestPlan,
}

/// Full static Tauri planning result derived from one immutable config snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TauriAdapterPlan {
    pub inspection: TauriStaticInspection,
    pub artifacts: Vec<PlannedArtifact>,
}

/// Explicit static-only adapter error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TauriError {
    pub code: &'static str,
    pub message: String,
}

impl TauriError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<jacques_adapter_api::ProtocolError> for TauriError {
    fn from(value: jacques_adapter_api::ProtocolError) -> Self {
        Self::new("JACQUES-TAURI-001", value.to_string())
    }
}

impl fmt::Display for TauriError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for TauriError {}

/// Describes declared Tauri-shell inspection and planning, not desktop execution.
///
/// # Panics
///
/// Panics only if a hard-coded, protocol-safe path becomes invalid.
#[must_use]
pub fn descriptor() -> AdapterDescriptor {
    AdapterDescriptor {
        schema_version: "1.0".to_owned(),
        kind: "jacques-adapter-descriptor".to_owned(),
        adapter: AdapterIdentity {
            id: ADAPTER_ID.to_owned(),
            version: ADAPTER_VERSION.to_owned(),
        },
        protocol_versions: vec!["1.0.0".to_owned()],
        capabilities: vec![
            AdapterCapability::Detect,
            AdapterCapability::Inspect,
            AdapterCapability::ValidateStaticStructure,
            AdapterCapability::CapturePlan,
            AdapterCapability::TestPlan,
        ],
        surfaces: vec![SurfaceFamily::Tauri],
        required_executables: vec![],
        paths: PathPermissions {
            read: vec![WorkspacePath::parse(CONFIG_PATH).expect("constant path")],
            // Plan artifacts are in-memory only. No host has authority to
            // materialize them through this adapter yet.
            write: vec![],
        },
        discovery_status: DescriptorDiscoveryStatus::Declared,
    }
}

/// Detects a declared Tauri v2 shell from its configuration alone.
///
/// # Errors
///
/// Returns the same configuration errors as [`inspect`].
pub fn detect(snapshot: &WorkspaceSnapshot) -> Result<TauriStaticInspection, TauriError> {
    inspect(snapshot)
}

/// Produces deterministic capture and test-plan artifacts from declared config only.
///
/// The returned artifacts are proposed in-memory JSON. This function does not
/// read or write files, invoke a command, start Tauri, or execute either plan.
///
/// # Errors
///
/// Returns the same configuration errors as [`inspect`].
pub fn plan(snapshot: &WorkspaceSnapshot) -> Result<TauriAdapterPlan, TauriError> {
    let source = snapshot.get(CONFIG_PATH).ok_or_else(|| {
        TauriError::new(
            "JACQUES-TAURI-002",
            format!("{CONFIG_PATH} is required for Tauri detection."),
        )
    })?;
    let inspection = inspect(snapshot)?;
    let config_sha256 = content_digest(source.as_bytes());
    let artifacts = vec![
        planned_json(
            CAPTURE_PLAN_PATH,
            capture_plan_source(&inspection, &config_sha256),
            ArtifactPurpose::CapturePlan,
        ),
        planned_json(
            TEST_PLAN_PATH,
            test_plan_source(&inspection, &config_sha256),
            ArtifactPurpose::TestPlan,
        ),
    ];
    Ok(TauriAdapterPlan {
        inspection,
        artifacts,
    })
}

/// Reads only declared Tauri v2 configuration facts.
///
/// # Errors
///
/// Returns an error for missing, malformed, incomplete, or non-v2 configuration.
///
/// # Panics
///
/// Panics only if the hard-coded, protocol-safe configuration path becomes invalid.
pub fn inspect(snapshot: &WorkspaceSnapshot) -> Result<TauriStaticInspection, TauriError> {
    let source = snapshot.get(CONFIG_PATH).ok_or_else(|| {
        TauriError::new(
            "JACQUES-TAURI-002",
            format!("{CONFIG_PATH} is required for Tauri detection."),
        )
    })?;
    let config: Value = serde_json::from_str(source).map_err(|error| {
        TauriError::new(
            "JACQUES-TAURI-003",
            format!("{CONFIG_PATH} is not valid JSON: {error}"),
        )
    })?;
    let schema = required_string(&config, "$schema")?;
    if schema != "https://schema.tauri.app/config/2" {
        return Err(TauriError::new(
            "JACQUES-TAURI-004",
            "The declared Tauri schema must be exactly https://schema.tauri.app/config/2.",
        ));
    }
    let product_name = required_string(&config, "productName")?;
    let identifier = required_string(&config, "identifier")?;
    let build = config
        .get("build")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            TauriError::new(
                "JACQUES-TAURI-005",
                "Tauri configuration requires a build object.",
            )
        })?;
    let frontend_dist_source = build
        .get("frontendDist")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            TauriError::new(
                "JACQUES-TAURI-005",
                "Tauri configuration requires build.frontendDist.",
            )
        })?
        .to_owned();
    let frontend_dist = resolve_frontend_dist(&frontend_dist_source)?;
    let dev_url = build
        .get("devUrl")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .map(|value| validate_local_dev_url(&value).map(|()| value))
        .transpose()?;
    let window_count = config
        .get("app")
        .and_then(Value::as_object)
        .and_then(|app| app.get("windows"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    if window_count == 0 {
        return Err(TauriError::new(
            "JACQUES-TAURI-005",
            "Tauri configuration requires app.windows.",
        ));
    }
    Ok(TauriStaticInspection {
        config_path: WorkspacePath::parse(CONFIG_PATH).expect("constant path"),
        product_name: product_name.to_owned(),
        identifier: identifier.to_owned(),
        frontend_dist,
        dev_url,
        window_count,
    })
}

fn resolve_frontend_dist(value: &str) -> Result<String, TauriError> {
    if value.is_empty()
        || value.starts_with(['/', '\\'])
        || value.contains('\\')
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(TauriError::new(
            "JACQUES-TAURI-006",
            "build.frontendDist must be a safe local relative string path.",
        ));
    }
    let mut resolved = vec!["src-tauri"];
    for segment in value.split('/') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(TauriError::new(
                "JACQUES-TAURI-006",
                "build.frontendDist must be a safe local relative string path.",
            ));
        }
        match segment {
            "." => {}
            ".." => {
                if resolved.pop().is_none() {
                    return Err(TauriError::new(
                        "JACQUES-TAURI-006",
                        "build.frontendDist must not escape the workspace root.",
                    ));
                }
            }
            _ => resolved.push(segment),
        }
    }
    if resolved.is_empty() {
        return Err(TauriError::new(
            "JACQUES-TAURI-006",
            "build.frontendDist must resolve to a directory below the workspace root.",
        ));
    }
    Ok(resolved.join("/"))
}

fn validate_local_dev_url(value: &str) -> Result<(), TauriError> {
    if value.chars().any(char::is_whitespace) || value.contains(['?', '#', '@']) {
        return Err(invalid_dev_url());
    }
    let authority_and_path = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .ok_or_else(invalid_dev_url)?;
    let (authority, path) = authority_and_path
        .split_once('/')
        .map_or((authority_and_path, ""), |(authority, suffix)| {
            (authority, suffix)
        });
    let (host, port) = if let Some(rest) = authority.strip_prefix("[::1]:") {
        ("[::1]", rest)
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        (host, port)
    } else {
        return Err(invalid_dev_url());
    };
    if !matches!(host, "localhost" | "127.0.0.1" | "[::1]")
        || port.parse::<u16>().ok().is_none_or(|port| port == 0)
        || (!path.is_empty()
            && (!path.split('/').all(|segment| {
                !segment.is_empty()
                    && !matches!(segment, "." | "..")
                    && segment.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~')
                    })
            })))
    {
        return Err(invalid_dev_url());
    }
    Ok(())
}

fn invalid_dev_url() -> TauriError {
    TauriError::new(
        "JACQUES-TAURI-007",
        "build.devUrl must be a local http(s) URL with localhost, 127.0.0.1, or [::1], a nonzero port, and an optional unencoded safe absolute path.",
    )
}

/// Validates the supported declared Tauri v2 shell shape without executing it.
///
/// # Errors
///
/// Returns the same configuration errors as [`inspect`].
pub fn validate_static_structure(snapshot: &WorkspaceSnapshot) -> Result<(), TauriError> {
    inspect(snapshot).map(|_| ())
}

fn planned_json(path: &str, contents: String, purpose: ArtifactPurpose) -> PlannedArtifact {
    PlannedArtifact {
        path: WorkspacePath::parse(path).expect("constant path"),
        sha256: content_digest(contents.as_bytes()),
        contents,
        purpose,
    }
}

fn capture_plan_source(inspection: &TauriStaticInspection, config_sha256: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "kind": "jacques-tauri-capture-plan",
        "configPath": inspection.config_path.as_str(),
        "configSha256": config_sha256,
        "productName": inspection.product_name,
        "identifier": inspection.identifier,
        "frontendDist": inspection.frontend_dist,
        "devUrl": inspection.dev_url,
        "windowCount": inspection.window_count,
        "execution": "plan-only"
    }))
    .expect("serializable plan")
        + "\n"
}

fn test_plan_source(inspection: &TauriStaticInspection, config_sha256: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "kind": "jacques-tauri-test-plan",
        "configPath": inspection.config_path.as_str(),
        "configSha256": config_sha256,
        "identifier": inspection.identifier,
        "frontendDist": inspection.frontend_dist,
        "devUrl": inspection.dev_url,
        "windowCount": inspection.window_count,
        "buildInvocation": "plan-only"
    }))
    .expect("serializable plan")
        + "\n"
}

fn required_string<'a>(config: &'a Value, field: &str) -> Result<&'a str, TauriError> {
    config
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            TauriError::new(
                "JACQUES-TAURI-005",
                format!("Tauri configuration requires a non-empty {field}."),
            )
        })
}
