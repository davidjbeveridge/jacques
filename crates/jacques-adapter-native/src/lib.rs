//! Deterministic static-only adapters for `SwiftUI` and Jetpack Compose.
//!
//! Inputs are immutable, workspace-relative snapshots. Outputs are planned text
//! artifacts; this crate does not use Xcode, Gradle, devices, simulators, or I/O.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::{self, Write};

use jacques_adapter_api::{
    AdapterCapability, AdapterDescriptor, AdapterIdentity, DescriptorDiscoveryStatus,
    PathPermissions, ResolvedPresentationInput, SurfaceFamily, WorkspacePath,
    validate_resolved_presentation_input,
};
use jacques_core::{PresentationRegistry, content_digest, resolve_presentation_mode};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};

pub const SWIFTUI_ADAPTER_ID: &str = "jacques/swiftui";
pub const COMPOSE_ADAPTER_ID: &str = "jacques/compose";
pub const ADAPTER_VERSION: &str = "0.1.0";

/// A safe, normalized in-memory workspace. It never reads a repository.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    files: BTreeMap<WorkspacePath, String>,
}

impl WorkspaceSnapshot {
    /// Rejects absolute, traversal, malformed, and duplicate paths.
    ///
    /// # Errors
    ///
    /// Returns an error for unsafe or duplicate workspace-local paths.
    pub fn new(files: impl IntoIterator<Item = (String, String)>) -> Result<Self, NativeError> {
        let mut normalized = BTreeMap::new();
        for (path, contents) in files {
            let path = WorkspacePath::parse(path).map_err(NativeError::from)?;
            if normalized.insert(path.clone(), contents).is_some() {
                return Err(NativeError::new(
                    "JACQUES-NATIVE-001",
                    format!("Duplicate path '{path}'."),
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFramework {
    SwiftUi,
    Compose,
}

impl NativeFramework {
    fn id(self) -> &'static str {
        match self {
            Self::SwiftUi => SWIFTUI_ADAPTER_ID,
            Self::Compose => COMPOSE_ADAPTER_ID,
        }
    }
    fn prefix(self) -> &'static str {
        match self {
            Self::SwiftUi => "swiftui",
            Self::Compose => "compose",
        }
    }
    fn generated_bindings_path(self) -> &'static str {
        match self {
            Self::SwiftUi => "Sources/JACQUESGeneratedPresentation.swift",
            Self::Compose => "app/src/main/java/jacques/JACQUESGeneratedPresentation.kt",
        }
    }
    fn bridge_path(self) -> &'static str {
        match self {
            Self::SwiftUi => "Sources/JACQUESDevBridge.swift",
            Self::Compose => "app/src/main/java/jacques/JACQUESDevBridge.kt",
        }
    }
    fn fixture_path(self) -> &'static str {
        match self {
            Self::SwiftUi => "Sources/JACQUESFixturePlan.swift",
            Self::Compose => "app/src/main/java/jacques/JACQUESFixturePlan.kt",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDetection {
    pub framework: NativeFramework,
    pub manifest: WorkspacePath,
    pub source_root: WorkspacePath,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeComponent {
    pub id: String,
    pub source: WorkspacePath,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactPurpose {
    PresentationBindings,
    DevBridge,
    FixturePlan,
    PreviewPlan,
    TestPlan,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedArtifact {
    pub path: WorkspacePath,
    pub sha256: String,
    pub contents: String,
    pub purpose: ArtifactPurpose,
}
/// Receipt binding generated native bindings to one semantic resolution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeResolvedPresentationReceipt {
    pub schema_version: String,
    pub surface_id: String,
    pub capability_profile_id: String,
    pub mode_id: String,
    pub sha256: String,
}
/// Deterministic `SwiftUI` or Compose bindings projected from resolved input only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeResolvedPresentationProjection {
    pub bindings: String,
    pub receipt: NativeResolvedPresentationReceipt,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeAdapterPlan {
    pub detection: NativeDetection,
    pub components: Vec<NativeComponent>,
    pub validation: ValidationReport,
    pub artifacts: Vec<PlannedArtifact>,
}

impl NativeAdapterPlan {
    #[must_use]
    pub fn is_installation_idempotent(&self, snapshot: &WorkspaceSnapshot) -> bool {
        self.artifacts.iter().all(|artifact| {
            snapshot.get(artifact.path.as_str()) == Some(artifact.contents.as_str())
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeError {
    pub code: &'static str,
    pub message: String,
}
impl NativeError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
impl From<jacques_adapter_api::ProtocolError> for NativeError {
    fn from(error: jacques_adapter_api::ProtocolError) -> Self {
        Self::new("JACQUES-NATIVE-001", error.to_string())
    }
}
impl fmt::Display for NativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for NativeError {}

/// Declares pure plan operations only; no runtime execution capability is claimed.
///
/// # Panics
///
/// Panics only if hard-coded protocol-safe paths cease to satisfy path grammar.
#[must_use]
pub fn descriptor(framework: NativeFramework) -> AdapterDescriptor {
    AdapterDescriptor {
        schema_version: "1.0".to_owned(),
        kind: "jacques-adapter-descriptor".to_owned(),
        adapter: AdapterIdentity {
            id: framework.id().to_owned(),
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
        surfaces: vec![match framework {
            NativeFramework::SwiftUi => SurfaceFamily::SwiftUi,
            NativeFramework::Compose => SurfaceFamily::Compose,
        }],
        required_executables: vec![],
        paths: PathPermissions {
            read: match framework {
                NativeFramework::SwiftUi => vec![
                    WorkspacePath::parse("Package.swift").expect("constant"),
                    WorkspacePath::parse("Sources").expect("constant"),
                ],
                NativeFramework::Compose => vec![
                    WorkspacePath::parse("app/build.gradle.kts").expect("constant"),
                    WorkspacePath::parse("app/src/main").expect("constant"),
                    WorkspacePath::parse("build.gradle.kts").expect("constant"),
                    WorkspacePath::parse("settings.gradle.kts").expect("constant"),
                ],
            },
            write: match framework {
                NativeFramework::SwiftUi => vec![
                    WorkspacePath::parse(".jacques").expect("constant"),
                    WorkspacePath::parse("Sources").expect("constant"),
                ],
                NativeFramework::Compose => vec![
                    WorkspacePath::parse(".jacques").expect("constant"),
                    WorkspacePath::parse("app/src/main").expect("constant"),
                ],
            },
        },
        discovery_status: DescriptorDiscoveryStatus::Declared,
    }
}

/// Requires both framework manifest evidence and an applicable source file.
///
/// # Errors
///
/// Returns an error for absent manifests, source roots, or framework evidence.
///
/// # Panics
///
/// Panics only if hard-coded protocol-safe paths cease to satisfy path grammar.
pub fn detect(
    snapshot: &WorkspaceSnapshot,
    framework: NativeFramework,
) -> Result<NativeDetection, NativeError> {
    let (manifest, root, extension, marker) = match framework {
        NativeFramework::SwiftUi => ("Package.swift", "Sources", ".swift", "import SwiftUI"),
        NativeFramework::Compose => (
            "build.gradle.kts",
            "app/src/main",
            ".kt",
            "androidx.compose",
        ),
    };
    let manifest_text = snapshot.get(manifest).ok_or_else(|| {
        NativeError::new(
            "JACQUES-NATIVE-002",
            format!(
                "Unsupported {} surface: {manifest} is required.",
                framework.prefix()
            ),
        )
    })?;
    let has_marker = manifest_text.contains(marker)
        || snapshot.paths().any(|path| {
            under_root(path.as_str(), root)
                && path.as_str().ends_with(extension)
                && snapshot
                    .get(path.as_str())
                    .is_some_and(|text| text.contains(marker))
        });
    if !has_marker {
        return Err(NativeError::new(
            "JACQUES-NATIVE-003",
            format!(
                "Unsupported {} surface: explicit framework evidence is required.",
                framework.prefix()
            ),
        ));
    }
    if !snapshot.paths().any(|path| {
        path.as_str().starts_with(&format!("{root}/")) && path.as_str().ends_with(extension)
    }) {
        return Err(NativeError::new(
            "JACQUES-NATIVE-004",
            format!(
                "Unsupported {} surface: no source under {root}/.",
                framework.prefix()
            ),
        ));
    }
    Ok(NativeDetection {
        framework,
        manifest: WorkspacePath::parse(manifest).expect("constant"),
        source_root: WorkspacePath::parse(root).expect("constant"),
    })
}

/// Indexes only explicit type/function declarations with native UI conformance.
#[must_use]
pub fn index_components(
    snapshot: &WorkspaceSnapshot,
    detection: &NativeDetection,
) -> Vec<NativeComponent> {
    let mut components = Vec::new();
    for path in snapshot.paths() {
        if path.as_str() == detection.framework.generated_bindings_path()
            || path.as_str() == detection.framework.bridge_path()
            || path.as_str() == detection.framework.fixture_path()
        {
            continue;
        }
        if !path
            .as_str()
            .starts_with(&format!("{}/", detection.source_root))
            || !path
                .as_str()
                .ends_with(if detection.framework == NativeFramework::SwiftUi {
                    ".swift"
                } else {
                    ".kt"
                })
        {
            continue;
        }
        let Some(source) = snapshot.get(path.as_str()) else {
            continue;
        };
        let mut compose_annotation = false;
        for line in source.lines() {
            let id = match detection.framework {
                NativeFramework::SwiftUi => swiftui_component(line),
                NativeFramework::Compose => {
                    let id = compose_component(line, compose_annotation);
                    compose_annotation = line.trim() == "@Composable";
                    id
                }
            };
            if let Some(id) = id {
                components.push(NativeComponent {
                    id: id.to_owned(),
                    source: path.clone(),
                });
            }
        }
    }
    components.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.source.cmp(&b.source)));
    components.dedup_by(|a, b| a.id == b.id && a.source == b.source);
    components
}

/// Builds registry projections and plans. It never writes them or invokes native tools.
///
/// # Errors
///
/// Returns an error for unsupported source snapshots or unresolved registries.
pub fn plan(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
    framework: NativeFramework,
) -> Result<NativeAdapterPlan, NativeError> {
    let detection = detect(snapshot, framework)?;
    let components = index_components(snapshot, &detection);
    let bindings = presentation_bindings(registry, framework)?;
    let mut diagnostics = validate_static_structure(snapshot, &detection, &components)
        .diagnostics()
        .to_vec();
    if snapshot
        .get(bindings.path.as_str())
        .is_some_and(|current| current != bindings.contents)
    {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-105",
            Severity::Error,
            "Installed bindings differ from the deterministic registry projection.",
            bindings.path.as_str(),
            1,
        ));
    }
    Ok(NativeAdapterPlan {
        detection: detection.clone(),
        components: components.clone(),
        validation: ValidationReport::new(diagnostics),
        artifacts: vec![
            bindings,
            planned(
                framework.bridge_path(),
                bridge_source(framework),
                ArtifactPurpose::DevBridge,
            ),
            planned(
                framework.fixture_path(),
                fixture_source(framework, &components),
                ArtifactPurpose::FixturePlan,
            ),
            planned(
                &format!(".jacques/plans/{}-preview-plan.json", framework.prefix()),
                json_plan(framework, "preview", &detection, &components),
                ArtifactPurpose::PreviewPlan,
            ),
            planned(
                &format!(".jacques/plans/{}-test-plan.json", framework.prefix()),
                json_plan(framework, "test", &detection, &components),
                ArtifactPurpose::TestPlan,
            ),
        ],
    })
}

#[must_use]
pub fn validate_static_structure(
    snapshot: &WorkspaceSnapshot,
    detection: &NativeDetection,
    _components: &[NativeComponent],
) -> ValidationReport {
    let mut diagnostics = Vec::new();
    for path in snapshot.paths() {
        let Some(source) = snapshot.get(path.as_str()) else {
            continue;
        };
        for (index, line) in source.lines().enumerate() {
            let forbidden = match detection.framework {
                NativeFramework::SwiftUi => line.contains("UIKit") || line.contains("AppKit"),
                NativeFramework::Compose => {
                    line.contains("android.view.") || line.contains("android.widget.")
                }
            };
            if forbidden {
                diagnostics.push(diagnostic("JACQUES-NATIVE-101", Severity::Error, "Application source imports an imperative native UI toolkit directly; use a private design-system wrapper.", path.as_str(), index + 1));
            }
        }
    }
    let bindings = detection.framework.generated_bindings_path();
    if snapshot.get(bindings).is_none() {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-104",
            Severity::Warning,
            "Presentation bindings are not installed; this plan only proposes them.",
            bindings,
            1,
        ));
    }
    if detection.framework == NativeFramework::Compose {
        compose_static_contract_diagnostics(snapshot, &mut diagnostics);
    } else {
        swiftui_static_contract_diagnostics(snapshot, &mut diagnostics);
    }
    diagnostics.sort_by(|a, b| {
        a.code
            .cmp(&b.code)
            .then_with(|| a.location.cmp(&b.location))
    });
    ValidationReport::new(diagnostics)
}

fn swiftui_static_contract_diagnostics(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let bindings = NativeFramework::SwiftUi.generated_bindings_path();
    if let Some(source) = snapshot.get(bindings) {
        for needle in [
            "struct JACQUESPresentationValues",
            "EnvironmentKey",
            "extension EnvironmentValues",
            "func jacquesPresentation",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-113",
                    Severity::Error,
                    "SwiftUI bindings must expose typed presentation values and Environment integration.",
                    bindings,
                    1,
                ));
            }
        }
    }

    let bridge = NativeFramework::SwiftUi.bridge_path();
    if let Some(source) = snapshot.get(bridge) {
        for needle in [
            "struct JACQUESInspectionMetadata",
            "enum JACQUESDevBridge",
            "protocolVersion",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-114",
                    Severity::Error,
                    "SwiftUI Studio bridge is missing a required static inspection contract.",
                    bridge,
                    1,
                ));
            }
        }
    }

    let fixture = NativeFramework::SwiftUi.fixture_path();
    if let Some(source) = snapshot.get(fixture) {
        for needle in [
            "enum JACQUESFixtureState",
            "struct JACQUESFixtureHost",
            "View",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-115",
                    Severity::Error,
                    "SwiftUI fixture projection is missing its stateful host contract.",
                    fixture,
                    1,
                ));
            }
        }
    }
}

fn compose_static_contract_diagnostics(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    compose_gradle_contract_diagnostics(snapshot, diagnostics);
    let bindings = NativeFramework::Compose.generated_bindings_path();
    if let Some(source) = snapshot.get(bindings) {
        for (needle, message) in [
            (
                "object JACQUESPresentation",
                "Compose bindings must expose the generated semantic presentation object.",
            ),
            (
                "staticCompositionLocalOf",
                "Compose bindings must declare a CompositionLocal-backed presentation value.",
            ),
            (
                "CompositionLocalProvider",
                "Compose bindings must provide a CompositionLocal provider bridge.",
            ),
            (
                "@Composable",
                "Compose bindings must expose an idiomatic composable provider.",
            ),
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-106",
                    Severity::Error,
                    message,
                    bindings,
                    1,
                ));
            }
        }
    }
    let bridge = NativeFramework::Compose.bridge_path();
    if let Some(source) = snapshot.get(bridge) {
        for needle in [
            "object JACQUESDevBridge",
            "protocolVersion",
            "JACQUESInspectionMetadata",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-107",
                    Severity::Error,
                    "Compose Studio bridge is missing a required static inspection contract.",
                    bridge,
                    1,
                ));
            }
        }
    }
    let fixture = NativeFramework::Compose.fixture_path();
    if let Some(source) = snapshot.get(fixture) {
        for needle in [
            "enum class JACQUESFixtureState",
            "JACQUESFixtureHost",
            "@Composable",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-108",
                    Severity::Error,
                    "Compose fixture projection is missing its stateful host contract.",
                    fixture,
                    1,
                ));
            }
        }
        let required_state_contract = [
            "val inspectionState: String",
            "val testTag: String",
            "Default(\"default\", \"jacques-compose-fixture-default\")",
            "Loading(\"loading\", \"jacques-compose-fixture-loading\")",
            "Empty(\"empty\", \"jacques-compose-fixture-empty\")",
            "Error(\"error\", \"jacques-compose-fixture-error\")",
        ];
        if required_state_contract
            .iter()
            .any(|needle| !source.contains(needle))
        {
            diagnostics.push(diagnostic(
                "JACQUES-NATIVE-116",
                Severity::Error,
                "Compose fixture states must expose typed inspection values and stable state test tags.",
                fixture,
                1,
            ));
        }
    }
}

fn compose_gradle_contract_diagnostics(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let root_build = "build.gradle.kts";
    if let Some(source) = snapshot.get(root_build) {
        let kotlin = gradle_plugin_version(source, "org.jetbrains.kotlin.android");
        let compose = gradle_plugin_version(source, "org.jetbrains.kotlin.plugin.compose");
        if kotlin.is_none() || compose.is_none() || kotlin != compose {
            diagnostics.push(diagnostic(
                "JACQUES-NATIVE-109",
                Severity::Error,
                "Compose root build must pin both Kotlin Android and Kotlin Compose compiler plugins to the same version.",
                root_build,
                1,
            ));
        }
    }
    let module_build = "app/build.gradle.kts";
    if let Some(source) = snapshot.get(module_build) {
        for needle in [
            "id(\"org.jetbrains.kotlin.plugin.compose\")",
            "buildFeatures",
            "compose = true",
        ] {
            if !source.contains(needle) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-109",
                    Severity::Error,
                    "Compose Android module must apply the compiler plugin and enable Compose build features.",
                    module_build,
                    1,
                ));
            }
        }
        if source.contains("id(\"com.android.application\")") {
            compose_manifest_diagnostics(snapshot, diagnostics);
            compose_activity_wiring_diagnostics(snapshot, diagnostics);
            compose_component_semantics_diagnostics(snapshot, diagnostics);
        }
    }
}

fn compose_manifest_diagnostics(snapshot: &WorkspaceSnapshot, diagnostics: &mut Vec<Diagnostic>) {
    match snapshot.get("app/src/main/AndroidManifest.xml") {
        None => diagnostics.push(diagnostic(
            "JACQUES-NATIVE-110",
            Severity::Error,
            "Compose Android application must declare app/src/main/AndroidManifest.xml.",
            "app/src/main/AndroidManifest.xml",
            1,
        )),
        Some(manifest) if !manifest.contains("<manifest") || !manifest.contains("</manifest>") => {
            diagnostics.push(diagnostic(
                "JACQUES-NATIVE-110",
                Severity::Error,
                "Compose Android manifest must contain a manifest root element.",
                "app/src/main/AndroidManifest.xml",
                1,
            ));
        }
        Some(manifest) => {
            let required = [
                "<activity",
                "MainActivity",
                "android:exported=\"true\"",
                "android.intent.action.MAIN",
                "android.intent.category.LAUNCHER",
            ];
            if required.iter().any(|needle| !manifest.contains(needle)) {
                diagnostics.push(diagnostic(
                    "JACQUES-NATIVE-111",
                    Severity::Error,
                    "Compose Android application must declare an exported MainActivity launcher.",
                    "app/src/main/AndroidManifest.xml",
                    1,
                ));
            }
        }
    }
}

fn compose_activity_wiring_diagnostics(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let required = [
        "class MainActivity",
        "setContent",
        "ProvideJACQUESPresentation",
        "JACQUESFixtureHost",
        "AccountCard",
        "JACQUESFixtureState.Loading",
        "JACQUESFixtureState.Empty",
        "JACQUESFixtureState.Error",
    ];
    let main_activity = snapshot.paths().find(|path| {
        under_root(path.as_str(), "app/src/main")
            && std::path::Path::new(path.as_str())
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("kt"))
            && snapshot
                .get(path.as_str())
                .is_some_and(|source| source.contains("class MainActivity"))
    });
    let source_is_wired = main_activity
        .and_then(|path| snapshot.get(path.as_str()))
        .is_some_and(|source| required.iter().all(|needle| source.contains(needle)));
    if !source_is_wired {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-112",
            Severity::Error,
            "Compose fixture MainActivity must wire the presentation provider, fixture states, and AccountCard.",
            main_activity.map_or("app/src/main", WorkspacePath::as_str),
            1,
        ));
        return;
    }

    let Some((path, source)) = compose_main_activity_source(snapshot) else {
        return;
    };
    let required_state_mapping = [
        "fun JACQUESFixtureState.toAccountCardState(): AccountCardState = when (this)",
        "JACQUESFixtureState.Default -> AccountCardState.Ready",
        "JACQUESFixtureState.Loading -> AccountCardState.Loading",
        "JACQUESFixtureState.Empty -> AccountCardState.Empty",
        "JACQUESFixtureState.Error -> AccountCardState.Error",
        "val accountState = fixtureState.toAccountCardState()",
        "AccountCard(state = accountState)",
        "JACQUESDevBridge.metadata",
        "fixtureState.inspectionState",
        "fixtureState.testTag",
        "jacques-compose-inspection-output",
    ];
    if required_state_mapping
        .iter()
        .any(|needle| !source.contains(needle))
    {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-118",
            Severity::Error,
            "Compose fixture MainActivity must map all typed fixture states, expose inspection metadata, and retain stable host/output test tags.",
            path.as_str(),
            1,
        ));
    }
}

fn compose_component_semantics_diagnostics(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let component = snapshot.paths().find_map(|path| {
        (under_root(path.as_str(), "app/src/main")
            && std::path::Path::new(path.as_str())
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("kt"))
            && snapshot
                .get(path.as_str())
                .is_some_and(|source| source.contains("fun AccountCard(")))
        .then(|| (path, snapshot.get(path.as_str()).expect("source checked")))
    });
    let Some((path, source)) = component else {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-117",
            Severity::Error,
            "Compose fixture must expose an AccountCard with typed four-state and accessibility/test semantics.",
            "app/src/main",
            1,
        ));
        return;
    };
    let required_component_contract = [
        "enum class AccountCardState",
        "Loading(\"Loading account\", \"jacques-compose-account-card-loading\")",
        "Ready(\"Account\", \"jacques-compose-account-card-ready\")",
        "Empty(\"No account\", \"jacques-compose-account-card-empty\")",
        "Error(\"Account unavailable\", \"jacques-compose-account-card-error\")",
        "val presentation = LocalJACQUESPresentation.current",
        "when (state)",
        "AccountCardState.Loading ->",
        "AccountCardState.Ready ->",
        "AccountCardState.Empty ->",
        "AccountCardState.Error ->",
        ".semantics {",
        "contentDescription",
        "testTag(state.testTag)",
    ];
    if required_component_contract
        .iter()
        .any(|needle| !source.contains(needle))
    {
        diagnostics.push(diagnostic(
            "JACQUES-NATIVE-117",
            Severity::Error,
            "Compose fixture AccountCard must consume presentation values, distinguish all four states, and declare stable accessibility/test semantics.",
            path.as_str(),
            1,
        ));
    }
}

fn compose_main_activity_source(snapshot: &WorkspaceSnapshot) -> Option<(&WorkspacePath, &str)> {
    snapshot.paths().find_map(|path| {
        (under_root(path.as_str(), "app/src/main")
            && std::path::Path::new(path.as_str())
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("kt"))
            && snapshot
                .get(path.as_str())
                .is_some_and(|source| source.contains("class MainActivity")))
        .then(|| (path, snapshot.get(path.as_str()).expect("source checked")))
    })
}

fn gradle_plugin_version(source: &str, plugin_id: &str) -> Option<String> {
    let declaration = format!("id(\"{plugin_id}\")");
    source.lines().find_map(|line| {
        let remainder = line.trim().strip_prefix(&declaration)?.trim_start();
        let remainder = remainder.strip_prefix("version")?.trim_start();
        let version = remainder.strip_prefix('"')?.split_once('"')?.0;
        (!version.is_empty()).then(|| version.to_owned())
    })
}

fn swiftui_component(line: &str) -> Option<&str> {
    let line = line.trim();
    let line = line.strip_prefix("public ").unwrap_or(line);
    let rest = line.strip_prefix("struct ")?;
    let (name, rest) = rest.split_once(':')?;
    let name = name.trim();
    (has_direct_view_protocol(rest) && uppercase(name)).then_some(name)
}
fn has_direct_view_protocol(rest: &str) -> bool {
    rest.split(['{', ',']).next().is_some_and(|protocols| {
        protocols
            .split_whitespace()
            .any(|protocol| protocol == "View")
    })
}
fn compose_component(line: &str, composable_annotation: bool) -> Option<&str> {
    if !composable_annotation {
        return None;
    }
    let line = line.trim();
    let rest = line.strip_prefix("fun ")?;
    let name = rest.split('(').next()?.trim();
    (uppercase(name)).then_some(name)
}
fn uppercase(value: &str) -> bool {
    value.chars().next().is_some_and(char::is_uppercase)
}
fn under_root(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}
fn presentation_bindings(
    registry: &PresentationRegistry,
    framework: NativeFramework,
) -> Result<PlannedArtifact, NativeError> {
    let resolution = resolve_presentation_mode(registry, &registry.default_mode);
    if !resolution.report.is_valid() {
        return Err(NativeError::new(
            "JACQUES-NATIVE-005",
            "Presentation registry cannot resolve its default mode.",
        ));
    }
    let mut contents = match framework {
        NativeFramework::SwiftUi => {
            "// Generated by JACQUES. Do not edit.\npublic enum JACQUESPresentation {\n".to_owned()
        }
        NativeFramework::Compose => compose_bindings_header(),
    };
    let identifiers = native_identifiers(resolution.values.keys().map(String::as_str))?;
    let resolved_ids = resolution.values.keys().cloned().collect::<Vec<_>>();
    for (id, value) in resolution.values {
        let identifier = identifiers.get(&id).expect("all IDs were checked");
        let literal = string_literal(framework, &value.value)?;
        match framework {
            NativeFramework::SwiftUi => {
                writeln!(contents, "  public static let {identifier} = {literal}")
            }
            NativeFramework::Compose => writeln!(contents, "  const val {identifier} = {literal}"),
        }
        .expect("writing a String is infallible");
    }
    match framework {
        NativeFramework::SwiftUi => contents.push_str(&swiftui_bindings_footer(
            resolved_ids.iter().map(String::as_str),
            &identifiers,
        )),
        NativeFramework::Compose => contents.push_str(&compose_bindings_footer(
            resolved_ids.iter().map(String::as_str),
            &identifiers,
        )),
    }
    Ok(planned(
        framework.generated_bindings_path(),
        contents,
        ArtifactPurpose::PresentationBindings,
    ))
}

/// Projects validated lock-bound semantic values into `SwiftUI` or Compose bindings.
///
/// This function never reads a workspace or resolves a registry. The legacy
/// registry-based [`plan`] API remains unchanged.
///
/// # Errors
///
/// Returns an error when the input is invalid or cannot be safely represented
/// by the selected native platform.
pub fn project_resolved_presentation(
    input: &ResolvedPresentationInput,
    framework: NativeFramework,
) -> Result<NativeResolvedPresentationProjection, NativeError> {
    validate_resolved_presentation_input(input).map_err(NativeError::from)?;
    let identifiers =
        native_identifiers(input.values.iter().map(|value| value.variable_id.as_str()))?;
    let mut bindings = match framework {
        NativeFramework::SwiftUi => {
            "// Generated by JACQUES. Do not edit.\npublic enum JACQUESPresentation {\n".to_owned()
        }
        NativeFramework::Compose => compose_bindings_header(),
    };
    for value in &input.values {
        let identifier = identifiers.get(&value.variable_id).ok_or_else(|| {
            NativeError::new(
                "JACQUES-NATIVE-006",
                "Resolved presentation value has no safe native identifier.",
            )
        })?;
        let literal = string_literal(framework, &value.value)?;
        match framework {
            NativeFramework::SwiftUi => {
                writeln!(bindings, "  public static let {identifier} = {literal}")
            }
            NativeFramework::Compose => writeln!(bindings, "  const val {identifier} = {literal}"),
        }
        .map_err(|_| {
            NativeError::new(
                "JACQUES-NATIVE-007",
                "Resolved presentation bindings could not be generated.",
            )
        })?;
    }
    let ids = input.values.iter().map(|value| value.variable_id.as_str());
    match framework {
        NativeFramework::SwiftUi => bindings.push_str(&swiftui_bindings_footer(ids, &identifiers)),
        NativeFramework::Compose => bindings.push_str(&compose_bindings_footer(ids, &identifiers)),
    }
    let receipt = input.receipt().map_err(NativeError::from)?;
    Ok(NativeResolvedPresentationProjection {
        bindings,
        receipt: NativeResolvedPresentationReceipt {
            schema_version: "jacques-native-presentation-projection/v1".to_owned(),
            surface_id: input.surface_id.clone(),
            capability_profile_id: input.capability_profile_id.clone(),
            mode_id: input.mode_id.clone(),
            sha256: receipt.sha256,
        },
    })
}
fn planned(path: &str, contents: String, purpose: ArtifactPurpose) -> PlannedArtifact {
    PlannedArtifact {
        path: WorkspacePath::parse(path).expect("constant"),
        sha256: content_digest(contents.as_bytes()),
        contents,
        purpose,
    }
}
fn native_identifiers<'a>(
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>, NativeError> {
    let mut identifiers = BTreeMap::new();
    let mut owners = BTreeMap::new();
    for id in ids {
        if id.is_empty() || id.chars().any(char::is_control) {
            return Err(NativeError::new(
                "JACQUES-NATIVE-006",
                "Presentation ID is empty or contains a control character.",
            ));
        }
        let identifier = format!(
            "JACQUES_{}",
            id.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() {
                        c.to_ascii_uppercase()
                    } else {
                        '_'
                    }
                })
                .collect::<String>()
        );
        if let Some(previous) = owners.insert(identifier.clone(), id) {
            return Err(NativeError::new(
                "JACQUES-NATIVE-006",
                format!(
                    "Presentation IDs '{previous}' and '{id}' normalize to native identifier '{identifier}'."
                ),
            ));
        }
        identifiers.insert(id.to_owned(), identifier);
    }
    Ok(identifiers)
}
fn string_literal(framework: NativeFramework, value: &str) -> Result<String, NativeError> {
    if value.chars().any(char::is_control) {
        return Err(NativeError::new(
            "JACQUES-NATIVE-007",
            "Presentation value contains a control character.",
        ));
    }
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    let escaped = match framework {
        NativeFramework::SwiftUi => escaped,
        NativeFramework::Compose => escaped.replace('$', "\\$"),
    };
    Ok(format!("\"{escaped}\""))
}
fn bridge_source(framework: NativeFramework) -> String {
    if framework == NativeFramework::Compose {
        return "// Generated JACQUES Compose Studio bridge contract. Do not edit.\npackage jacques\n\nimport androidx.compose.runtime.Immutable\n\n@Immutable\ndata class JACQUESInspectionMetadata(\n    val componentId: String,\n    val state: String,\n    val presentationIds: List<String>,\n)\n\nobject JACQUESDevBridge {\n    const val protocolVersion: String = \"jacques-compose-bridge/v1\"\n\n    fun metadata(componentId: String, state: String, presentationIds: List<String>): JACQUESInspectionMetadata =\n        JACQUESInspectionMetadata(componentId, state, presentationIds)\n}\n".to_owned();
    }
    "// Generated JACQUES SwiftUI Studio bridge contract. Do not edit.\nimport Foundation\n\npublic struct JACQUESInspectionMetadata: Equatable {\n    public let componentId: String\n    public let state: String\n    public let presentationIds: [String]\n\n    public init(componentId: String, state: String, presentationIds: [String]) {\n        self.componentId = componentId\n        self.state = state\n        self.presentationIds = presentationIds\n    }\n}\n\npublic enum JACQUESDevBridge {\n    public static let protocolVersion = \"jacques-swiftui-bridge/v1\"\n\n    public static func metadata(\n        componentId: String,\n        state: String,\n        presentationIds: [String]\n    ) -> JACQUESInspectionMetadata {\n        JACQUESInspectionMetadata(\n            componentId: componentId,\n            state: state,\n            presentationIds: presentationIds\n        )\n    }\n}\n"
        .to_owned()
}
fn fixture_source(framework: NativeFramework, components: &[NativeComponent]) -> String {
    let component_ids =
        serde_json::to_string(&components.iter().map(|c| &c.id).collect::<Vec<_>>())
            .expect("strings always serialize");
    if framework == NativeFramework::Compose {
        return format!(
            "// Generated JACQUES Compose fixture host. Do not edit.\npackage jacques\n\nimport androidx.compose.runtime.Composable\n\nenum class JACQUESFixtureState(\n    val inspectionState: String,\n    val testTag: String,\n) {{\n    Default(\"default\", \"jacques-compose-fixture-default\"),\n    Loading(\"loading\", \"jacques-compose-fixture-loading\"),\n    Empty(\"empty\", \"jacques-compose-fixture-empty\"),\n    Error(\"error\", \"jacques-compose-fixture-error\"),\n}}\n\n@Composable\nfun JACQUESFixtureHost(\n    state: JACQUESFixtureState = JACQUESFixtureState.Default,\n    content: @Composable (JACQUESFixtureState) -> Unit,\n) {{\n    content(state)\n}}\n\n// Indexed component IDs (JSON): {component_ids}\n",
        );
    }
    format!(
        "// Generated JACQUES SwiftUI fixture host. Do not edit.\nimport SwiftUI\n\npublic enum JACQUESFixtureState: String, CaseIterable {{\n    case defaultState\n    case loading\n    case empty\n    case error\n}}\n\npublic struct JACQUESFixtureHost<Content: View>: View {{\n    public let state: JACQUESFixtureState\n    private let content: (JACQUESFixtureState) -> Content\n\n    public init(\n        state: JACQUESFixtureState = .defaultState,\n        @ViewBuilder content: @escaping (JACQUESFixtureState) -> Content\n    ) {{\n        self.state = state\n        self.content = content\n    }}\n\n    public var body: some View {{\n        content(state)\n    }}\n}}\n\n// Indexed component IDs (JSON): {component_ids}\n"
    )
}

fn swiftui_bindings_footer<'a>(
    ids: impl IntoIterator<Item = &'a str>,
    identifiers: &BTreeMap<String, String>,
) -> String {
    let ids = ids.into_iter().collect::<Vec<_>>();
    let mut contents =
        "}\n\nimport SwiftUI\n\npublic struct JACQUESPresentationValues: Equatable, Sendable {\n"
            .to_owned();
    for id in &ids {
        let identifier = identifiers.get(*id).expect("all IDs were checked");
        let property = identifier
            .strip_prefix("JACQUES_")
            .unwrap_or(identifier)
            .to_ascii_lowercase();
        writeln!(contents, "    public var {property}: String").expect("String");
    }
    contents.push_str("\n    public init(\n");
    for id in &ids {
        let identifier = identifiers.get(*id).expect("all IDs were checked");
        let property = identifier
            .strip_prefix("JACQUES_")
            .unwrap_or(identifier)
            .to_ascii_lowercase();
        writeln!(
            contents,
            "        {property}: String = JACQUESPresentation.{identifier},"
        )
        .expect("String");
    }
    contents.push_str("    ) {\n");
    for id in &ids {
        let identifier = identifiers.get(*id).expect("all IDs were checked");
        let property = identifier
            .strip_prefix("JACQUES_")
            .unwrap_or(identifier)
            .to_ascii_lowercase();
        writeln!(contents, "        self.{property} = {property}").expect("String");
    }
    contents.push_str("    }\n}\n\nprivate struct JACQUESPresentationValuesKey: EnvironmentKey {\n    static let defaultValue = JACQUESPresentationValues()\n}\n\npublic extension EnvironmentValues {\n    var jacquesPresentationValues: JACQUESPresentationValues {\n        get { self[JACQUESPresentationValuesKey.self] }\n        set { self[JACQUESPresentationValuesKey.self] = newValue }\n    }\n}\n\npublic extension View {\n    func jacquesPresentation(_ values: JACQUESPresentationValues = JACQUESPresentationValues()) -> some View {\n        environment(\\.jacquesPresentationValues, values)\n    }\n}\n");
    contents
}

fn compose_bindings_header() -> String {
    "// Generated by JACQUES. Do not edit.\npackage jacques\n\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.CompositionLocalProvider\nimport androidx.compose.runtime.Immutable\nimport androidx.compose.runtime.staticCompositionLocalOf\n\nobject JACQUESPresentation {\n".to_owned()
}

fn compose_bindings_footer<'a>(
    ids: impl IntoIterator<Item = &'a str>,
    identifiers: &BTreeMap<String, String>,
) -> String {
    let mut contents = "}\n\n@Immutable\ndata class JACQUESPresentationValues(\n".to_owned();
    for id in ids {
        let identifier = identifiers.get(id).expect("all IDs were checked");
        let property = identifier
            .strip_prefix("JACQUES_")
            .unwrap_or(identifier)
            .to_ascii_lowercase();
        writeln!(
            contents,
            "    val {property}: String = JACQUESPresentation.{identifier},"
        )
        .expect("String");
    }
    contents.push_str(
        ")\n\nval LocalJACQUESPresentation = staticCompositionLocalOf { JACQUESPresentationValues() }\n\n@Composable\nfun ProvideJACQUESPresentation(\n    values: JACQUESPresentationValues = JACQUESPresentationValues(),\n    content: @Composable () -> Unit,\n) {\n    CompositionLocalProvider(LocalJACQUESPresentation provides values, content = content)\n}\n",
    );
    contents
}
fn json_plan(
    framework: NativeFramework,
    kind: &str,
    detection: &NativeDetection,
    components: &[NativeComponent],
) -> String {
    let value = serde_json::json!({
        "kind": format!("jacques-{}-{kind}-plan", framework.prefix()),
        "surfaceRoot": detection.source_root.as_str(),
        "components": components.iter().map(|c| &c.id).collect::<Vec<_>>(),
        "execution": "not-implemented",
    });
    format!(
        "{}\n",
        serde_json::to_string_pretty(&value).expect("plan values serialize")
    )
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
