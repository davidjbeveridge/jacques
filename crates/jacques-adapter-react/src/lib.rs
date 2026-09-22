//! Deterministic, read-model React/CSS Modules surface adapter.
//!
//! This crate intentionally accepts an in-memory workspace snapshot and returns
//! plans. It does not read a repository, execute a build, open a browser, run a
//! dev bridge, or write generated files. A future host may validate and apply
//! its artifacts through the adapter API boundary.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jacques_adapter_api::{
    AdapterCapability, AdapterDescriptor, AdapterIdentity, DescriptorDiscoveryStatus,
    PathPermissions, ResolvedPresentationInput, SurfaceFamily, WorkspacePath,
    validate_resolved_presentation_input,
};
use jacques_core::{PresentationRegistry, content_digest, resolve_presentation_mode};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde_json::Value;

pub const ADAPTER_ID: &str = "jacques/react";
pub const ADAPTER_VERSION: &str = "0.1.0";
pub const GENERATED_BINDINGS_PATH: &str = "src/jacques.presentation.generated.css";
pub const DEV_BRIDGE_PATH: &str = "src/jacques.dev-bridge.ts";
pub const FIXTURE_HOST_PATH: &str = "src/jacques.fixtures.tsx";
pub const CAPTURE_PLAN_PATH: &str = ".jacques/plans/react-capture-plan.json";
pub const TEST_PLAN_PATH: &str = ".jacques/plans/react-test-plan.json";

/// In-memory, normalized source snapshot. No disk access is performed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    files: BTreeMap<WorkspacePath, String>,
}

impl WorkspaceSnapshot {
    /// Creates a sorted snapshot and rejects unsafe repository-relative paths.
    ///
    /// # Errors
    ///
    /// Returns an error for a traversal-capable, absolute, malformed, or duplicate path.
    pub fn new(files: impl IntoIterator<Item = (String, String)>) -> Result<Self, ReactError> {
        let mut normalized = BTreeMap::new();
        for (path, contents) in files {
            let path = WorkspacePath::parse(path).map_err(ReactError::from)?;
            if normalized.insert(path.clone(), contents).is_some() {
                return Err(ReactError::new(
                    "JACQUES-REACT-001",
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

    pub fn paths(&self) -> impl Iterator<Item = &WorkspacePath> {
        self.files.keys()
    }
}

/// Detected React application facts, based only on explicit snapshot evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactDetection {
    pub package_path: WorkspacePath,
    pub surface_root: WorkspacePath,
    pub build_system: ReactBuildSystem,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReactBuildSystem {
    Vite,
    NextJs,
    Generic,
}

/// Indexed exported React component and its CSS Modules evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactComponent {
    pub id: String,
    pub source: WorkspacePath,
    pub stylesheet: Option<WorkspacePath>,
}

/// A proposed generated artifact. It is content-addressed but never written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedArtifact {
    pub path: WorkspacePath,
    pub sha256: String,
    pub contents: String,
    pub purpose: ArtifactPurpose,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactPurpose {
    PresentationBindings,
    DevBridge,
    FixtureHost,
    CapturePlan,
    TestPlan,
}

/// Full deterministic result of the supported static adapter operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactAdapterPlan {
    pub detection: ReactDetection,
    pub components: Vec<ReactComponent>,
    pub validation: ValidationReport,
    pub artifacts: Vec<PlannedArtifact>,
}

impl ReactAdapterPlan {
    #[must_use]
    pub fn is_installation_idempotent(&self, snapshot: &WorkspaceSnapshot) -> bool {
        self.artifacts.iter().all(|artifact| {
            snapshot.get(artifact.path.as_str()) == Some(artifact.contents.as_str())
        })
    }
}

/// Explicit static-only adapter error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactError {
    pub code: &'static str,
    pub message: String,
}

impl ReactError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<jacques_adapter_api::ProtocolError> for ReactError {
    fn from(value: jacques_adapter_api::ProtocolError) -> Self {
        Self::new("JACQUES-REACT-001", value.to_string())
    }
}

impl fmt::Display for ReactError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ReactError {}

/// First-party descriptor for bounded, snapshot-only React planning.
///
/// # Panics
///
/// Panics only if a hard-coded, validated adapter path stops satisfying the
/// adapter protocol's path grammar.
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
            AdapterCapability::IndexComponents,
            AdapterCapability::GeneratePresentationBindings,
            AdapterCapability::ValidateStaticStructure,
            AdapterCapability::BuildFixturePlan,
            AdapterCapability::CapturePlan,
            AdapterCapability::TestPlan,
        ],
        surfaces: vec![SurfaceFamily::React],
        required_executables: vec![],
        paths: PathPermissions {
            read: vec![
                WorkspacePath::parse("app").expect("constant path"),
                WorkspacePath::parse("package.json").expect("constant path"),
                WorkspacePath::parse("src").expect("constant path"),
                WorkspacePath::parse("vite.config.js").expect("constant path"),
                WorkspacePath::parse("vite.config.ts").expect("constant path"),
            ],
            write: vec![
                WorkspacePath::parse(".jacques").expect("constant path"),
                WorkspacePath::parse("app").expect("constant path"),
                WorkspacePath::parse("src").expect("constant path"),
            ],
        },
        discovery_status: DescriptorDiscoveryStatus::Declared,
    }
}

/// Detects a React DOM surface from an explicit package manifest and source tree.
///
/// # Errors
///
/// Returns an error when package metadata is malformed or the snapshot has no
/// supported React dependency and source root evidence.
///
/// # Panics
///
/// Panics only if hard-coded, validated source-root constants violate the
/// adapter protocol's path grammar.
pub fn detect(snapshot: &WorkspaceSnapshot) -> Result<ReactDetection, ReactError> {
    let package = snapshot.get("package.json").ok_or_else(|| {
        ReactError::new(
            "JACQUES-REACT-002",
            "Unsupported surface: package.json is required for React detection.",
        )
    })?;
    let package: Value = serde_json::from_str(package).map_err(|error| {
        ReactError::new(
            "JACQUES-REACT-003",
            format!("package.json is not valid JSON: {error}"),
        )
    })?;
    let dependencies = package.get("dependencies").and_then(Value::as_object);
    let dev_dependencies = package.get("devDependencies").and_then(Value::as_object);
    if !has_dependency(dependencies, "react") && !has_dependency(dev_dependencies, "react") {
        return Err(ReactError::new(
            "JACQUES-REACT-002",
            "Unsupported surface: package.json does not declare the 'react' dependency.",
        ));
    }
    let surface_root = if snapshot
        .paths()
        .any(|path| path.as_str().starts_with("src/"))
    {
        WorkspacePath::parse("src").expect("constant path")
    } else if snapshot
        .paths()
        .any(|path| path.as_str().starts_with("app/"))
    {
        WorkspacePath::parse("app").expect("constant path")
    } else {
        return Err(ReactError::new(
            "JACQUES-REACT-004",
            "Unsupported React surface: no 'src/' or 'app/' source root is present.",
        ));
    };
    let build_system =
        if has_dependency(dependencies, "next") || has_dependency(dev_dependencies, "next") {
            ReactBuildSystem::NextJs
        } else if has_dependency(dependencies, "vite")
            || has_dependency(dev_dependencies, "vite")
            || snapshot.get("vite.config.ts").is_some()
            || snapshot.get("vite.config.js").is_some()
        {
            ReactBuildSystem::Vite
        } else {
            ReactBuildSystem::Generic
        };
    Ok(ReactDetection {
        package_path: WorkspacePath::parse("package.json").expect("constant path"),
        surface_root,
        build_system,
    })
}

/// Plans all supported React adapter operations from immutable inputs.
///
/// # Errors
///
/// Returns an error for an unsupported React snapshot or an unresolved
/// presentation registry default mode.
pub fn plan(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<ReactAdapterPlan, ReactError> {
    let detection = detect(snapshot)?;
    let components = index_components(snapshot, &detection.surface_root);
    let bindings = presentation_bindings(&detection.surface_root, registry)?;
    let dev_bridge = dev_bridge_artifact(&detection, &components, registry)?;
    let mut diagnostics = validate_static_structure(snapshot, &detection, &components)
        .diagnostics()
        .to_vec();
    match snapshot.get(bindings.path.as_str()) {
        Some(contents) if contents != bindings.contents => diagnostics.push(diagnostic(
            "JACQUES-REACT-105",
            Severity::Error,
            "Installed presentation bindings differ from the deterministic registry projection.",
            bindings.path.as_str(),
            1,
        )),
        _ => {}
    }
    let validation = ValidationReport::new(diagnostics);
    let artifacts = vec![
        bindings,
        dev_bridge,
        planned_text(
            &generated_path(&detection.surface_root, FIXTURE_HOST_PATH),
            fixture_host_source(&components),
            ArtifactPurpose::FixtureHost,
        ),
        planned_text(
            CAPTURE_PLAN_PATH,
            capture_plan_source(&detection, &components),
            ArtifactPurpose::CapturePlan,
        ),
        planned_text(
            TEST_PLAN_PATH,
            test_plan_source(&detection, &components),
            ArtifactPurpose::TestPlan,
        ),
    ];
    Ok(ReactAdapterPlan {
        detection,
        components,
        validation,
        artifacts,
    })
}

/// Plans the one executable React binding artifact supported by this adapter.
///
/// This deliberately narrower API is only for a React DOM application with a
/// Vite entry point at `src/main.tsx` or `src/main.jsx`. The entry point must
/// explicitly side-effect import `./jacques.presentation.generated.css`; no
/// framework inference, source rewriting, process execution, or filesystem
/// mutation occurs here.
///
/// # Errors
///
/// Returns an error unless the snapshot is an explicit React + Vite `src/`
/// surface with the required entry-point import, or if the registry cannot
/// produce safe CSS bindings.
pub fn plan_vite_presentation_bindings(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactError> {
    let detection = detect(snapshot)?;
    validate_vite_binding_surface(snapshot, &detection)?;
    presentation_bindings(&detection.surface_root, registry)
}

/// Plans the bounded React/Next.js presentation stylesheet binding.
///
/// # Errors
///
/// Refuses non-Next surfaces, unsupported or ambiguous root layouts, missing
/// stylesheet imports, and registries that cannot produce safe CSS.
pub fn plan_next_presentation_bindings(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactError> {
    let detection = detect(snapshot)?;
    validate_next_binding_surface(snapshot, &detection)?;
    let root = WorkspacePath::parse("app").map_err(ReactError::from)?;
    presentation_bindings(&root, registry)
}

/// Plans the read-only React/Vite development bridge source.
///
/// The source is not installed or executed by this pure adapter. A consumer
/// must explicitly import it, call its installer with its manifest surface ID,
/// and prove the running application separately.
///
/// # Errors
///
/// Returns an error unless the snapshot is an explicit React + Vite `src/`
/// surface with the generated presentation-binding entry import, or if the
/// registry cannot produce safe presentation-property identifiers.
pub fn plan_vite_dev_bridge(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactError> {
    let detection = detect(snapshot)?;
    validate_vite_binding_surface(snapshot, &detection)?;
    let components = index_components(snapshot, &detection.surface_root);
    dev_bridge_artifact(&detection, &components, registry)
}

fn validate_vite_binding_surface(
    snapshot: &WorkspaceSnapshot,
    detection: &ReactDetection,
) -> Result<(), ReactError> {
    match detection.build_system {
        ReactBuildSystem::Vite => {}
        ReactBuildSystem::NextJs => {
            return Err(ReactError::new(
                "JACQUES-REACT-106",
                "Unsupported binding surface: Next.js is not supported by the React/Vite binding planner.",
            ));
        }
        ReactBuildSystem::Generic => {
            return Err(ReactError::new(
                "JACQUES-REACT-107",
                "Unsupported binding surface: an explicit Vite React surface is required.",
            ));
        }
    }
    if detection.surface_root.as_str() != "src" {
        return Err(ReactError::new(
            "JACQUES-REACT-108",
            "Unsupported binding surface: React/Vite bindings require the 'src/' source root.",
        ));
    }
    if !has_vite_entry_bindings_import(snapshot) {
        return Err(ReactError::new(
            "JACQUES-REACT-109",
            "React/Vite entry point must explicitly import './jacques.presentation.generated.css'.",
        ));
    }
    Ok(())
}

fn validate_next_binding_surface(
    snapshot: &WorkspaceSnapshot,
    detection: &ReactDetection,
) -> Result<(), ReactError> {
    if detection.build_system != ReactBuildSystem::NextJs {
        return Err(ReactError::new(
            "JACQUES-REACT-110",
            "Unsupported binding surface: an explicit Next.js React surface is required.",
        ));
    }
    if snapshot
        .paths()
        .any(|path| path.as_str().starts_with("src/app/"))
    {
        return Err(ReactError::new(
            "JACQUES-REACT-111",
            "Unsupported Next.js layout location: src/app is not supported by this binding planner.",
        ));
    }
    if ["app/layout.js", "app/layout.ts"]
        .iter()
        .any(|path| snapshot.get(path).is_some())
    {
        return Err(ReactError::new(
            "JACQUES-REACT-112",
            "Unsupported Next.js layout extension: use exactly one app/layout.tsx or app/layout.jsx.",
        ));
    }
    let layouts = ["app/layout.tsx", "app/layout.jsx"]
        .into_iter()
        .filter(|path| snapshot.get(path).is_some())
        .collect::<Vec<_>>();
    if layouts.len() != 1 {
        return Err(ReactError::new(
            "JACQUES-REACT-112",
            "Next.js binding surface requires exactly one app/layout.tsx or app/layout.jsx.",
        ));
    }
    if !snapshot
        .get(layouts[0])
        .is_some_and(|source| source.lines().any(is_generated_bindings_import))
    {
        return Err(ReactError::new(
            "JACQUES-REACT-113",
            "Next.js root layout must explicitly import './jacques.presentation.generated.css'.",
        ));
    }
    Ok(())
}

/// Conservative component index: only explicit uppercase exported declarations
/// in .jsx/.tsx sources are indexed. It intentionally does not infer runtime types.
#[must_use]
pub fn index_components(snapshot: &WorkspaceSnapshot, root: &WorkspacePath) -> Vec<ReactComponent> {
    let mut components = Vec::new();
    for path in snapshot.paths() {
        let value = path.as_str();
        if !value.starts_with(&format!("{root}/"))
            || !has_supported_extension(value, &["tsx", "jsx"])
        {
            continue;
        }
        let Some(source) = snapshot.get(value) else {
            continue;
        };
        let stylesheet = module_stylesheet(snapshot, path, source);
        for (index, line) in source.lines().enumerate() {
            let Some(name) = exported_component_name(line, &source_after_line(source, index))
            else {
                continue;
            };
            components.push(ReactComponent {
                id: name.to_owned(),
                source: path.clone(),
                stylesheet: stylesheet.clone(),
            });
        }
    }
    components.sort_by(|left, right| {
        left.id
            .cmp(&right.id)
            .then_with(|| left.source.cmp(&right.source))
    });
    components.dedup_by(|left, right| left.id == right.id && left.source == right.source);
    components
}

/// Checks only evidence that can be proven without executing source code.
#[must_use]
pub fn validate_static_structure(
    snapshot: &WorkspaceSnapshot,
    detection: &ReactDetection,
    components: &[ReactComponent],
) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let root_prefix = format!("{}/", detection.surface_root);
    for path in snapshot.paths() {
        let path_string = path.as_str();
        if !path_string.starts_with(&root_prefix)
            || !has_supported_extension(path_string, &["tsx", "jsx", "ts"])
        {
            continue;
        }
        let Some(source) = snapshot.get(path_string) else {
            continue;
        };
        let is_component = components.iter().any(|component| component.source == *path);
        let is_entry_point = matches!(
            path_string,
            "src/main.tsx"
                | "src/main.jsx"
                | "src/index.tsx"
                | "src/index.jsx"
                | "app/layout.tsx"
                | "app/layout.jsx"
        );
        for (line_number, line) in source.lines().enumerate() {
            if line.contains("@ark-ui/") {
                diagnostics.push(diagnostic("JACQUES-REACT-101", Severity::Error,
                    "Application source imports Ark UI directly; use a private design-system wrapper.", path_string, line_number + 1));
            }
            if is_component && !is_entry_point && imports_plain_css(line) {
                diagnostics.push(diagnostic("JACQUES-REACT-102", Severity::Error,
                    "Component source imports a non-module CSS file; React component styles must use CSS Modules.", path_string, line_number + 1));
            }
            if is_component
                && !is_entry_point
                && line.contains("jacques.presentation.generated.css")
            {
                diagnostics.push(diagnostic("JACQUES-REACT-103", Severity::Error,
                    "Generated presentation bindings may be imported by the application entry point, not an individual component.", path_string, line_number + 1));
            }
        }
    }
    if snapshot.get(GENERATED_BINDINGS_PATH).is_none() {
        diagnostics.push(diagnostic("JACQUES-REACT-104", Severity::Warning,
            "Presentation bindings are not installed; the plan contains the deterministic generated artifact.", GENERATED_BINDINGS_PATH, 1));
    }
    diagnostics.sort_by(|left, right| {
        left.code
            .cmp(&right.code)
            .then_with(|| left.location.cmp(&right.location))
    });
    ValidationReport::new(diagnostics)
}

fn presentation_bindings(
    root: &WorkspacePath,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactError> {
    let properties = resolved_presentation_properties(registry)?;
    let mut contents =
        String::from("/* Generated by JACQUES React adapter. Do not edit. */\n:root {\n");
    for (identifier, serialized_value) in properties {
        contents.push_str("  --jacques-");
        contents.push_str(&identifier);
        contents.push_str(": ");
        contents.push_str(&serialized_value);
        contents.push_str(";\n");
    }
    contents.push_str("}\n");
    let artifact = planned_text(
        &generated_path(root, GENERATED_BINDINGS_PATH),
        contents,
        ArtifactPurpose::PresentationBindings,
    );
    Ok(artifact)
}

/// Projects an already-resolved, lock-bound presentation input into the React
/// CSS bindings artifact. This is pure: it performs no workspace I/O and does
/// not parse a registry or select a mode.
///
/// # Errors
///
/// Returns an error when the resolved input is invalid or contains a value that
/// cannot be safely serialized as CSS.
pub fn project_resolved_presentation_bindings(
    input: &ResolvedPresentationInput,
) -> Result<PlannedArtifact, ReactError> {
    validate_resolved_presentation_input(input)?;
    let receipt = input.receipt()?;
    let mut contents = format!(
        "/* Generated by JACQUES React adapter. Do not edit.\n * schemaVersion: {}\n * surfaceId: {}\n * capabilityProfileId: {}\n * modeId: {}\n * resolvedInputSha256: {}\n */\n:root {{\n",
        input.schema_version,
        input.surface_id,
        input.capability_profile_id,
        input.mode_id,
        receipt.sha256,
    );
    for (identifier, value) in resolved_input_properties(input)? {
        contents.push_str("  --jacques-");
        contents.push_str(&identifier);
        contents.push_str(": ");
        contents.push_str(&value);
        contents.push_str(";\n");
    }
    contents.push_str("}\n");
    Ok(planned_text(
        GENERATED_BINDINGS_PATH,
        contents,
        ArtifactPurpose::PresentationBindings,
    ))
}

fn resolved_presentation_properties(
    registry: &PresentationRegistry,
) -> Result<BTreeMap<String, String>, ReactError> {
    let resolution = resolve_presentation_mode(registry, &registry.default_mode);
    if !resolution.report.is_valid() {
        return Err(ReactError::new(
            "JACQUES-REACT-005",
            "Presentation registry cannot resolve its declared default mode.",
        ));
    }
    presentation_properties(
        resolution
            .values
            .into_iter()
            .map(|(id, value)| (id, value.value)),
    )
}

fn resolved_input_properties(
    input: &ResolvedPresentationInput,
) -> Result<BTreeMap<String, String>, ReactError> {
    presentation_properties(
        input
            .values
            .iter()
            .map(|value| (value.variable_id.clone(), value.value.clone())),
    )
}

fn presentation_properties(
    values: impl IntoIterator<Item = (String, String)>,
) -> Result<BTreeMap<String, String>, ReactError> {
    let mut emitted = BTreeMap::new();
    for (id, value) in values {
        let identifier = css_identifier(&id);
        let serialized_value = css_value(&value)?;
        if let Some((previous, _)) = emitted.get(&identifier) {
            return Err(ReactError::new(
                "JACQUES-REACT-006",
                format!(
                    "Presentation identifiers '{previous}' and '{id}' normalize to the same CSS custom property."
                ),
            ));
        }
        emitted.insert(identifier, (id, serialized_value));
    }
    Ok(emitted
        .into_iter()
        .map(|(identifier, (_, serialized_value))| (identifier, serialized_value))
        .collect())
}

fn has_vite_entry_bindings_import(snapshot: &WorkspaceSnapshot) -> bool {
    ["src/main.tsx", "src/main.jsx"]
        .into_iter()
        .filter_map(|path| snapshot.get(path))
        .any(|source| source.lines().any(is_generated_bindings_import))
}

fn is_generated_bindings_import(line: &str) -> bool {
    let statement = line.trim().trim_end_matches(';').trim();
    matches!(
        statement,
        "import './jacques.presentation.generated.css'"
            | "import \"./jacques.presentation.generated.css\""
    )
}

fn planned_text(path: &str, contents: String, purpose: ArtifactPurpose) -> PlannedArtifact {
    PlannedArtifact {
        path: WorkspacePath::parse(path).expect("adapter constant path"),
        sha256: content_digest(contents.as_bytes()),
        contents,
        purpose,
    }
}

fn has_dependency(section: Option<&serde_json::Map<String, Value>>, name: &str) -> bool {
    section.is_some_and(|dependencies| dependencies.contains_key(name))
}

fn exported_component_name<'a>(line: &'a str, continuation: &str) -> Option<&'a str> {
    for prefix in [
        "export function ",
        "export const ",
        "export default function ",
    ] {
        let Some(value) = line.trim_start().strip_prefix(prefix) else {
            continue;
        };
        let name = value
            .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .next()?;
        let is_function = prefix.contains("function");
        let is_arrow_component =
            prefix == "export const " && direct_arrow_initializer(value, continuation);
        if name.chars().next().is_some_and(char::is_uppercase)
            && (is_function || is_arrow_component)
        {
            return Some(name);
        }
    }
    None
}

fn module_stylesheet(
    snapshot: &WorkspaceSnapshot,
    source_path: &WorkspacePath,
    source: &str,
) -> Option<WorkspacePath> {
    for line in source.lines() {
        let marker = ".module.css";
        let Some(start) = line.find("./") else {
            continue;
        };
        let Some(end) = line[start..]
            .find(marker)
            .map(|index| start + index + marker.len())
        else {
            continue;
        };
        let candidate = sibling_path(source_path.as_str(), &line[start..end]);
        if snapshot.get(&candidate).is_some() {
            return WorkspacePath::parse(candidate).ok();
        }
    }
    None
}

fn sibling_path(source: &str, relative: &str) -> String {
    let parent = source.rsplit_once('/').map_or("", |(parent, _)| parent);
    format!("{parent}/{}", relative.trim_start_matches("./"))
}

fn imports_plain_css(line: &str) -> bool {
    line.contains(".css")
        && !line.contains(".module.css")
        && (line.contains("import ") || line.contains("from "))
}

fn has_supported_extension(path: &str, supported: &[&str]) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| supported.contains(&extension))
}

fn css_identifier(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

fn generated_path(root: &WorkspacePath, default_path: &str) -> String {
    default_path.replacen("src/", &format!("{root}/"), 1)
}

fn source_after_line(source: &str, line_index: usize) -> String {
    source
        .lines()
        .skip(line_index + 1)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Detects only an immediately-initialized arrow function. This deliberately
/// refuses factory calls and wrapper callbacks rather than pretending to parse TypeScript.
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

fn css_value(value: &str) -> Result<String, ReactError> {
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(ReactError::new(
            "JACQUES-REACT-007",
            "Presentation value is unsafe for CSS generation.",
        ));
    }
    Ok(value
        .chars()
        .flat_map(|character| match character {
            '\\' | ';' | '{' | '}' | '/' | '*' => format!("\\{:x} ", character as u32)
                .chars()
                .collect::<Vec<_>>(),
            _ => vec![character],
        })
        .collect())
}

fn diagnostic(
    code: &str,
    severity: Severity,
    message: &str,
    path: &str,
    line: usize,
) -> Diagnostic {
    Diagnostic {
        code: code.to_owned(),
        severity,
        message: message.to_owned(),
        location: Some(SourceLocation::with_path(path, line, 1)),
        pointer: None,
        explanation: None,
        remediation: None,
    }
}

fn dev_bridge_artifact(
    detection: &ReactDetection,
    components: &[ReactComponent],
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, ReactError> {
    let properties = resolved_presentation_properties(registry)?;
    Ok(planned_text(
        &generated_path(&detection.surface_root, DEV_BRIDGE_PATH),
        dev_bridge_source(detection, components, &properties),
        ArtifactPurpose::DevBridge,
    ))
}

// Kept as one source template so the checked-in fixture can verify the exact
// generated artifact byte-for-byte.
#[allow(clippy::too_many_lines)]
fn dev_bridge_source(
    detection: &ReactDetection,
    components: &[ReactComponent],
    properties: &BTreeMap<String, String>,
) -> String {
    let component_ids = serde_json::to_string(
        &components
            .iter()
            .map(|component| component.id.as_str())
            .collect::<BTreeSet<_>>(),
    )
    .expect("component identifiers serialize");
    let presentation_properties =
        serde_json::to_string(&properties.keys().map(String::as_str).collect::<Vec<_>>())
            .expect("presentation identifiers serialize");
    let host = serde_json::to_string(match detection.build_system {
        ReactBuildSystem::Vite => "vite",
        ReactBuildSystem::NextJs => "nextjs",
        ReactBuildSystem::Generic => "generic",
    })
    .expect("host identifier serializes");
    let root =
        serde_json::to_string(detection.surface_root.as_str()).expect("surface root serializes");

    let mut source = r"// Generated by JACQUES React adapter. Do not edit.
// Development-only read model: no transport, storage, or mutation commands.
export const JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION = 'jacques-react-dev-bridge/v1' as const;

const adapter = Object.freeze({ id: 'jacques/react', version: '0.1.0' } as const);
const componentIds = Object.freeze(__COMPONENT_IDS__) as readonly string[];
const presentationProperties = Object.freeze(__PRESENTATION_PROPERTIES__) as readonly string[];
const surfaceFamily = 'react' as const;
const surfaceHost = __SURFACE_HOST__ as const;
const surfaceRoot = __SURFACE_ROOT__ as const;

export type JacquesReactDevSnapshot = Readonly<{
  schemaVersion: typeof JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  surface: Readonly<{ id: string; family: typeof surfaceFamily; host: typeof surfaceHost; root: typeof surfaceRoot }>;
  componentIds: readonly string[];
  presentation: Readonly<Record<string, string>>;
}>;

export type JacquesReactDevBridge = Readonly<{
  schemaVersion: typeof JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  inspect: () => JacquesReactDevSnapshot;
}>;

declare global {
  interface Window {
    __JACQUES_REACT_DEV_BRIDGE__?: JacquesReactDevBridge;
  }
}

function inspect(surfaceId: string): JacquesReactDevSnapshot {
  const computed = window.getComputedStyle(document.documentElement);
  const presentation: Record<string, string> = Object.create(null) as Record<string, string>;
  for (const property of presentationProperties) {
    const cssProperty = `--jacques-${property}`;
    presentation[cssProperty] = computed.getPropertyValue(cssProperty).trim();
  }
  return Object.freeze({
    schemaVersion: JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot }),
    componentIds,
    presentation: Object.freeze(presentation),
  });
}

function isKnownBridge(value: unknown): value is JacquesReactDevBridge {
  if (typeof value !== 'object' || value === null || !Object.isFrozen(value)) {
    return false;
  }
  const candidate = value as JacquesReactDevBridge;
  return candidate.schemaVersion === JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION
    && candidate.adapter.id === adapter.id
    && candidate.adapter.version === adapter.version
    && typeof candidate.inspect === 'function';
}

export function installJacquesReactDevBridge(surfaceId: string): JacquesReactDevBridge {
  const normalizedSurfaceId = surfaceId.trim();
  if (normalizedSurfaceId.length === 0) {
    throw new Error('JACQUES React dev bridge requires a non-empty surface ID.');
  }
  const existing: unknown = window.__JACQUES_REACT_DEV_BRIDGE__;
  if (existing !== undefined) {
    if (!isKnownBridge(existing)) {
      throw new Error('JACQUES React dev bridge global is already occupied.');
    }
    return existing;
  }
  const bridge: JacquesReactDevBridge = Object.freeze({
    schemaVersion: JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    inspect: () => inspect(normalizedSurfaceId),
  });
  Object.defineProperty(window, '__JACQUES_REACT_DEV_BRIDGE__', {
    value: bridge,
    configurable: false,
    enumerable: false,
    writable: false,
  });
  return bridge;
}
"
    .to_owned();
    for (placeholder, value) in [
        ("__COMPONENT_IDS__", component_ids),
        ("__PRESENTATION_PROPERTIES__", presentation_properties),
        ("__SURFACE_HOST__", host),
        ("__SURFACE_ROOT__", root),
    ] {
        source = source.replace(placeholder, &value);
    }
    source
}

fn fixture_host_source(components: &[ReactComponent]) -> String {
    let ids = components
        .iter()
        .map(|component| serde_json::to_string(&component.id).expect("string serialization"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "// Generated JACQUES fixture-host declaration; consumers supply rendering.\nexport const jacquesFixtureComponents = [{ids}] as const;\n"
    )
}

fn capture_plan_source(detection: &ReactDetection, components: &[ReactComponent]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "kind": "jacques-react-capture-plan", "surfaceRoot": detection.surface_root.as_str(),
        "targets": components.iter().map(|component| &component.id).collect::<Vec<_>>(),
        "execution": "plan-only"
    }))
    .expect("serializable plan")
        + "\n"
}

fn test_plan_source(detection: &ReactDetection, components: &[ReactComponent]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "kind": "jacques-react-test-plan", "surfaceRoot": detection.surface_root.as_str(),
        "components": components.iter().map(|component| &component.id).collect::<Vec<_>>(),
        "buildInvocation": "plan-only"
    }))
    .expect("serializable plan")
        + "\n"
}
