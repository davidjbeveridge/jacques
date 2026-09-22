//! Deterministic, static-only React Native and Expo adapter.
//!
//! This crate reads only an in-memory snapshot and produces plans. It never
//! accesses disk, starts Metro/Expo, writes files, or runs a device.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use jacques_adapter_api::{
    AdapterCapability, AdapterDescriptor, AdapterIdentity, DescriptorDiscoveryStatus,
    PathPermissions, ResolvedPresentationInput, SurfaceFamily, WorkspacePath,
    validate_resolved_presentation_input,
};
use jacques_core::{PresentationRegistry, content_digest, resolve_presentation_mode};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde_json::Value;

pub const ADAPTER_ID: &str = "jacques/react-native";
pub const ADAPTER_VERSION: &str = "0.1.0";
pub const GENERATED_BINDINGS_PATH: &str = "src/jacques.native.presentation.generated.ts";
/// The conventional `src/` application entry used by the bundled Expo fixture.
pub const GENERATED_BINDINGS_ENTRY_PATH: &str = "src/App.tsx";
pub const PREVIEW_PATH: &str = "src/jacques.native.preview.generated.tsx";
pub const DEV_BRIDGE_PATH: &str = "src/jacques.native.dev-bridge.generated.ts";
pub const FIXTURE_PATH: &str = "src/jacques.native.fixtures.generated.ts";
pub const TEST_PLAN_PATH: &str = ".jacques/plans/react-native-test-plan.json";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    files: BTreeMap<WorkspacePath, String>,
}
impl WorkspaceSnapshot {
    /// Creates a sorted snapshot after validating every workspace-relative path.
    ///
    /// # Errors
    ///
    /// Returns an error for unsafe or duplicate paths.
    pub fn new(
        files: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, ReactNativeError> {
        let mut map = BTreeMap::new();
        for (name, content) in files {
            let path = WorkspacePath::parse(name).map_err(ReactNativeError::from)?;
            if map.insert(path.clone(), content).is_some() {
                return Err(ReactNativeError::new(
                    "JACQUES-RN-001",
                    format!("Duplicate workspace path '{path}'."),
                ));
            }
        }
        Ok(Self { files: map })
    }
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.files
            .get(&WorkspacePath::parse(name.to_owned()).ok()?)
            .map(String::as_str)
    }
    pub fn paths(&self) -> impl Iterator<Item = &WorkspacePath> {
        self.files.keys()
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeRuntime {
    ReactNative,
    Expo,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeDetection {
    pub package_path: WorkspacePath,
    pub surface_root: WorkspacePath,
    pub runtime: NativeRuntime,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeComponent {
    pub id: String,
    pub source: WorkspacePath,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactPurpose {
    PresentationBindings,
    Preview,
    DevBridge,
    Fixture,
    TestPlan,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedArtifact {
    pub path: WorkspacePath,
    pub sha256: String,
    pub contents: String,
    pub purpose: ArtifactPurpose,
}
/// Receipt binding generated React Native bindings to one semantic resolution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeResolvedPresentationReceipt {
    pub schema_version: String,
    pub surface_id: String,
    pub capability_profile_id: String,
    pub mode_id: String,
    pub sha256: String,
}
/// Deterministic React Native bindings projected from resolved input only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeResolvedPresentationProjection {
    pub bindings: String,
    pub receipt: ReactNativeResolvedPresentationReceipt,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeAdapterPlan {
    pub detection: ReactNativeDetection,
    pub components: Vec<ReactNativeComponent>,
    pub validation: ValidationReport,
    pub artifacts: Vec<PlannedArtifact>,
}
impl ReactNativeAdapterPlan {
    #[must_use]
    pub fn is_installation_idempotent(&self, snapshot: &WorkspaceSnapshot) -> bool {
        self.artifacts
            .iter()
            .all(|item| snapshot.get(item.path.as_str()) == Some(item.contents.as_str()))
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactNativeError {
    pub code: &'static str,
    pub message: String,
}
impl ReactNativeError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
impl From<jacques_adapter_api::ProtocolError> for ReactNativeError {
    fn from(error: jacques_adapter_api::ProtocolError) -> Self {
        Self::new("JACQUES-RN-001", error.to_string())
    }
}
impl fmt::Display for ReactNativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for ReactNativeError {}

#[must_use]
pub fn descriptor() -> AdapterDescriptor {
    AdapterDescriptor {
        schema_version: "1.0".into(),
        kind: "jacques-adapter-descriptor".into(),
        adapter: AdapterIdentity {
            id: ADAPTER_ID.into(),
            version: ADAPTER_VERSION.into(),
        },
        protocol_versions: vec!["1.0.0".into()],
        capabilities: vec![
            AdapterCapability::Detect,
            AdapterCapability::IndexComponents,
            AdapterCapability::GeneratePresentationBindings,
            AdapterCapability::ValidateStaticStructure,
            AdapterCapability::BuildFixturePlan,
            AdapterCapability::TestPlan,
        ],
        surfaces: vec![SurfaceFamily::ReactNative],
        required_executables: vec![],
        paths: PathPermissions {
            read: vec![path("app"), path("package.json"), path("src")],
            write: vec![path(".jacques"), path("app"), path("src")],
        },
        discovery_status: DescriptorDiscoveryStatus::Declared,
    }
}

/// Detects only explicit React Native or Expo manifest and source-root evidence.
///
/// # Errors
///
/// Returns an error when the manifest is absent, malformed, or unsupported.
pub fn detect(snapshot: &WorkspaceSnapshot) -> Result<ReactNativeDetection, ReactNativeError> {
    let source = snapshot.get("package.json").ok_or_else(|| {
        ReactNativeError::new(
            "JACQUES-RN-002",
            "Unsupported surface: package.json is required.",
        )
    })?;
    let manifest: Value = serde_json::from_str(source).map_err(|e| {
        ReactNativeError::new(
            "JACQUES-RN-003",
            format!("package.json is not valid JSON: {e}"),
        )
    })?;
    let deps = manifest.get("dependencies").and_then(Value::as_object);
    let dev = manifest.get("devDependencies").and_then(Value::as_object);
    let expo = dependency(deps, "expo") || dependency(dev, "expo");
    let rn = dependency(deps, "react-native") || dependency(dev, "react-native");
    if !expo && !rn {
        return Err(ReactNativeError::new(
            "JACQUES-RN-002",
            "Unsupported surface: package.json must explicitly declare 'react-native' or 'expo'.",
        ));
    }
    let root = ["src", "app"]
        .into_iter()
        .find(|root| {
            snapshot
                .paths()
                .any(|entry| entry.as_str().starts_with(&format!("{root}/")))
        })
        .map(path)
        .ok_or_else(|| {
            ReactNativeError::new(
                "JACQUES-RN-004",
                "Unsupported native surface: no 'src/' or 'app/' source root is present.",
            )
        })?;
    Ok(ReactNativeDetection {
        package_path: path("package.json"),
        surface_root: root,
        runtime: if expo {
            NativeRuntime::Expo
        } else {
            NativeRuntime::ReactNative
        },
    })
}
/// Plans supported static adapter artifacts from immutable inputs.
///
/// # Errors
///
/// Returns an error for unsupported surfaces or unresolved default registry modes.
pub fn plan(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<ReactNativeAdapterPlan, ReactNativeError> {
    let detection = detect(snapshot)?;
    let components = index_components(snapshot, &detection.surface_root);
    let bindings = bindings(&detection.surface_root, registry)?;
    let fixture = fixture_contract(&detection.surface_root, &components);
    let mut diagnostics = validate_static_structure(snapshot, &detection, &components)
        .diagnostics()
        .to_vec();
    if snapshot
        .get(bindings.path.as_str())
        .is_some_and(|actual| actual != bindings.contents)
    {
        diagnostics.push(diag("JACQUES-RN-105", Severity::Error, "Installed native presentation bindings differ from the deterministic registry projection.", bindings.path.as_str(), 1));
    }
    if snapshot
        .get(fixture.path.as_str())
        .is_some_and(|actual| actual != fixture.contents)
    {
        diagnostics.push(diag(
            "JACQUES-RN-106",
            Severity::Error,
            "Installed native fixture contract differs from the deterministic component projection.",
            fixture.path.as_str(),
            1,
        ));
    }
    let artifacts = vec![
        bindings,
        artifact(
            &generated_path(&detection.surface_root, PREVIEW_PATH),
            format!(
                "// Generated static preview contract; rendering is intentionally unimplemented.\nexport const jacquesNativePreviewTargets = {} as const;\n",
                ids(&components)
            ),
            ArtifactPurpose::Preview,
        ),
        artifact(
            &generated_path(&detection.surface_root, DEV_BRIDGE_PATH),
            "// Generated development-bridge plan; device and Metro transport are intentionally unimplemented.\nexport const jacquesNativeDevBridge = { version: '0.1.0', mode: 'static-plan-only' } as const;\n".into(),
            ArtifactPurpose::DevBridge,
        ),
        fixture,
        artifact(
            TEST_PLAN_PATH,
            test_plan(&detection, &components),
            ArtifactPurpose::TestPlan,
        ),
    ];
    Ok(ReactNativeAdapterPlan {
        detection,
        components,
        validation: ValidationReport::new(diagnostics),
        artifacts,
    })
}
#[must_use]
pub fn index_components(
    snapshot: &WorkspaceSnapshot,
    root: &WorkspacePath,
) -> Vec<ReactNativeComponent> {
    let prefix = format!("{root}/");
    let mut result = vec![];
    for file in snapshot
        .paths()
        .filter(|file| file.as_str().starts_with(&prefix) && has_extension(file.as_str(), "tsx"))
    {
        if let Some(source) = snapshot.get(file.as_str()) {
            for (index, line) in source.lines().enumerate() {
                if let Some(id) = export_name(line, &source_after_line(source, index)) {
                    result.push(ReactNativeComponent {
                        id: id.into(),
                        source: file.clone(),
                    });
                }
            }
        }
    }
    result.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.source.cmp(&b.source)));
    result.dedup_by(|a, b| a.id == b.id && a.source == b.source);
    result
}
#[must_use]
pub fn validate_static_structure(
    snapshot: &WorkspaceSnapshot,
    detection: &ReactNativeDetection,
    _components: &[ReactNativeComponent],
) -> ValidationReport {
    let mut diagnostics = vec![];
    let entry_path = format!("{}/App.tsx", detection.surface_root);
    let bindings_path = generated_path(&detection.surface_root, GENERATED_BINDINGS_PATH);
    let fixture_path = generated_path(&detection.surface_root, FIXTURE_PATH);
    for file in snapshot
        .paths()
        .filter(|file| has_extension(file.as_str(), "tsx") || has_extension(file.as_str(), "ts"))
    {
        let Some(source) = snapshot.get(file.as_str()) else {
            continue;
        };
        for (index, line) in source.lines().enumerate() {
            if line.contains("@ark-ui/") {
                diagnostics.push(diag("JACQUES-RN-101", Severity::Error, "Application source imports Ark UI directly; use a private native design-system wrapper.", file.as_str(), index + 1));
            }
            if line.contains("jacques.native.presentation.generated") && file.as_str() != entry_path
            {
                diagnostics.push(diag("JACQUES-RN-102", Severity::Error, "Generated native presentation bindings may be imported only by the detected native App.tsx entry; components and other source files must not import them.", file.as_str(), index + 1));
            }
            if line.contains("jacques.native.fixtures.generated") && file.as_str() != entry_path {
                diagnostics.push(diag("JACQUES-RN-103", Severity::Error, "Generated native fixture contracts may be imported only by the detected native App.tsx entry; components and other source files must not import them.", file.as_str(), index + 1));
            }
        }
    }
    if snapshot.get(&bindings_path).is_none() {
        diagnostics.push(diag("JACQUES-RN-104", Severity::Warning, "Native presentation bindings are not installed; the plan contains the deterministic generated artifact.", &bindings_path, 1));
    }
    if snapshot.get(&fixture_path).is_none() {
        diagnostics.push(diag("JACQUES-RN-107", Severity::Warning, "Native fixture contract is not installed; the plan contains the deterministic generated artifact.", &fixture_path, 1));
    }
    diagnostics.sort_by(|a, b| {
        a.code
            .cmp(&b.code)
            .then_with(|| a.location.cmp(&b.location))
    });
    ValidationReport::new(diagnostics)
}
fn bindings(
    root: &WorkspacePath,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactNativeError> {
    let resolution = resolve_presentation_mode(registry, &registry.default_mode);
    if !resolution.report.is_valid() {
        return Err(ReactNativeError::new(
            "JACQUES-RN-005",
            "Presentation registry cannot resolve its declared default mode.",
        ));
    }
    let mut tokens = BTreeMap::new();
    for (id, value) in resolution.values {
        validate_generated_string(&id)?;
        validate_generated_string(&value.value)?;
        tokens.insert(id, value.value);
    }
    let tokens = serde_json::to_string_pretty(&tokens).expect("serializable tokens");
    Ok(artifact(
        &generated_path(root, GENERATED_BINDINGS_PATH),
        format!(
            "// Generated by JACQUES React Native adapter. Do not edit.\nexport const jacquesNativeTokens = {tokens} as const;\n"
        ),
        ArtifactPurpose::PresentationBindings,
    ))
}

/// Projects validated lock-bound semantic values into React Native bindings.
///
/// This function never reads a workspace or resolves a registry. The legacy
/// registry-based [`plan`] API remains unchanged.
///
/// # Errors
///
/// Returns an error when the input is invalid or values cannot be represented
/// in generated TypeScript.
pub fn project_resolved_presentation(
    input: &ResolvedPresentationInput,
) -> Result<ReactNativeResolvedPresentationProjection, ReactNativeError> {
    validate_resolved_presentation_input(input).map_err(ReactNativeError::from)?;
    let mut tokens = BTreeMap::new();
    for value in &input.values {
        validate_generated_string(&value.variable_id)?;
        validate_generated_string(&value.value)?;
        tokens.insert(&value.variable_id, &value.value);
    }
    let tokens = serde_json::to_string_pretty(&tokens).map_err(|_| {
        ReactNativeError::new(
            "JACQUES-RN-006",
            "Resolved presentation values could not be serialized.",
        )
    })?;
    let receipt = input.receipt().map_err(ReactNativeError::from)?;
    Ok(ReactNativeResolvedPresentationProjection {
        bindings: format!(
            "// Generated by JACQUES React Native adapter. Do not edit.\nexport const jacquesNativeTokens = {tokens} as const;\n"
        ),
        receipt: ReactNativeResolvedPresentationReceipt {
            schema_version: "jacques-react-native-presentation-projection/v1".to_owned(),
            surface_id: input.surface_id.clone(),
            capability_profile_id: input.capability_profile_id.clone(),
            mode_id: input.mode_id.clone(),
            sha256: receipt.sha256,
        },
    })
}
fn fixture_contract(root: &WorkspacePath, components: &[ReactNativeComponent]) -> PlannedArtifact {
    artifact(
        &generated_path(root, FIXTURE_PATH),
        format!(
            concat!(
                "// Generated by JACQUES React Native adapter. Do not edit.\n",
                "export const jacquesNativeFixtureStates = ['default', 'loading', 'empty', 'error'] as const;\n",
                "export type JACQUESNativeFixtureState = (typeof jacquesNativeFixtureStates)[number];\n\n",
                "export const jacquesNativeFixtureComponentIds = {} as const;\n",
                "export type JACQUESNativeFixtureComponentId = (typeof jacquesNativeFixtureComponentIds)[number];\n\n",
                "export type JACQUESNativeFixtureInspection = Readonly<{{\n",
                "  componentId: JACQUESNativeFixtureComponentId;\n",
                "  state: JACQUESNativeFixtureState;\n",
                "  presentationIds: readonly string[];\n",
                "}}>;\n\n",
                "export function jacquesNativeFixtureInspection(\n",
                "  componentId: JACQUESNativeFixtureComponentId,\n",
                "  state: JACQUESNativeFixtureState,\n",
                "  presentationIds: readonly string[],\n",
                "): JACQUESNativeFixtureInspection {{\n",
                "  return {{ componentId, state, presentationIds: [...presentationIds] }};\n",
                "}}\n",
            ),
            ids(components)
        ),
        ArtifactPurpose::Fixture,
    )
}
fn artifact(name: &str, contents: String, purpose: ArtifactPurpose) -> PlannedArtifact {
    PlannedArtifact {
        path: path(name),
        sha256: content_digest(contents.as_bytes()),
        contents,
        purpose,
    }
}
fn path(name: &str) -> WorkspacePath {
    WorkspacePath::parse(name).expect("constant adapter path")
}
fn dependency(section: Option<&serde_json::Map<String, Value>>, name: &str) -> bool {
    section.is_some_and(|items| items.contains_key(name))
}
fn has_extension(file: &str, extension: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|actual| actual.eq_ignore_ascii_case(extension))
}
fn export_name<'a>(line: &'a str, continuation: &str) -> Option<&'a str> {
    for prefix in [
        "export function ",
        "export const ",
        "export default function ",
    ] {
        let Some(rest) = line.trim_start().strip_prefix(prefix) else {
            continue;
        };
        let name = rest
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()?;
        let is_function = prefix.contains("function");
        let is_arrow_component =
            prefix == "export const " && direct_arrow_initializer(rest, continuation);
        if name.chars().next().is_some_and(char::is_uppercase)
            && (is_function || is_arrow_component)
        {
            return Some(name);
        }
    }
    None
}
fn source_after_line(source: &str, line_index: usize) -> String {
    source
        .lines()
        .skip(line_index + 1)
        .collect::<Vec<_>>()
        .join("\n")
}
fn direct_arrow_initializer(value: &str, continuation: &str) -> bool {
    let Some((_, initializer)) = value.split_once('=') else {
        return false;
    };
    let declaration = format!("{initializer}\n{continuation}");
    let initializer = declaration.trim_start();
    if let Some(rest) = initializer.strip_prefix('(') {
        let mut depth = 1usize;
        for (index, character) in rest.char_indices() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return rest[index + 1..].trim_start().starts_with("=>");
                    }
                }
                _ => {}
            }
        }
        false
    } else {
        let name_end = initializer
            .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .unwrap_or(initializer.len());
        name_end > 0 && initializer[name_end..].trim_start().starts_with("=>")
    }
}
fn diag(code: &str, severity: Severity, message: &str, file: &str, line: usize) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        severity,
        message: message.into(),
        location: Some(SourceLocation::with_path(file, line, 1)),
        pointer: None,
        explanation: None,
        remediation: None,
    }
}
fn ids(components: &[ReactNativeComponent]) -> String {
    serde_json::to_string(&components.iter().map(|item| &item.id).collect::<Vec<_>>())
        .expect("serializable component identifiers")
}
fn test_plan(detection: &ReactNativeDetection, components: &[ReactNativeComponent]) -> String {
    let runtime = match detection.runtime {
        NativeRuntime::Expo => "expo",
        NativeRuntime::ReactNative => "react-native",
    };
    serde_json::to_string_pretty(&serde_json::json!({
        "kind": "jacques-react-native-test-plan", "runtime": runtime,
        "surfaceRoot": detection.surface_root.as_str(),
        "components": components.iter().map(|component| &component.id).collect::<Vec<_>>(),
        "execution": "plan-only"
    }))
    .expect("serializable plan")
        + "\n"
}

fn generated_path(root: &WorkspacePath, default_path: &str) -> String {
    default_path.replacen("src/", &format!("{root}/"), 1)
}

fn validate_generated_string(value: &str) -> Result<(), ReactNativeError> {
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(ReactNativeError::new(
            "JACQUES-RN-007",
            "Generated token strings must be non-empty and control-character-free.",
        ));
    }
    Ok(())
}
