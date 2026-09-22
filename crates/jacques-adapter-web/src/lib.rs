//! Pure static Vue, Solid, and Svelte adapter plans. No I/O or execution.
#![forbid(unsafe_code)]
#![allow(
    clippy::case_sensitive_file_extension_comparisons,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::semicolon_if_nothing_returned
)]
use jacques_adapter_api::{
    AdapterCapability, AdapterDescriptor, AdapterIdentity, DescriptorDiscoveryStatus,
    PathPermissions, ResolvedPresentationInput, SurfaceFamily, WorkspacePath,
    validate_resolved_presentation_input,
};
use jacques_core::{PresentationRegistry, content_digest, resolve_presentation_mode};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use semver::{Version, VersionReq};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
pub const ADAPTER_VERSION: &str = "0.1.0";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Framework {
    Vue,
    Solid,
    Svelte,
}
impl Framework {
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Vue => "jacques/vue",
            Self::Solid => "jacques/solid",
            Self::Svelte => "jacques/svelte",
        }
    }
    fn dep(self) -> &'static str {
        match self {
            Self::Vue => "vue",
            Self::Solid => "solid-js",
            Self::Svelte => "svelte",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Vue => "Vue",
            Self::Solid => "Solid",
            Self::Svelte => "Svelte",
        }
    }
    fn family(self) -> SurfaceFamily {
        match self {
            Self::Vue => SurfaceFamily::Vue,
            Self::Solid => SurfaceFamily::Solid,
            Self::Svelte => SurfaceFamily::Svelte,
        }
    }
}
const BINDINGS: &str = "src/jacques.presentation.generated.css";
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    files: BTreeMap<WorkspacePath, String>,
}
impl WorkspaceSnapshot {
    pub fn new(items: impl IntoIterator<Item = (String, String)>) -> Result<Self, WebError> {
        let mut files = BTreeMap::new();
        for (p, c) in items {
            let p = WorkspacePath::parse(p).map_err(WebError::from)?;
            if files.insert(p.clone(), c).is_some() {
                return Err(WebError::new(
                    "JACQUES-WEB-001",
                    format!("duplicate path '{p}'"),
                ));
            }
        }
        Ok(Self { files })
    }
    #[must_use]
    pub fn get(&self, p: &str) -> Option<&str> {
        self.files
            .get(&WorkspacePath::parse(p.to_owned()).ok()?)
            .map(String::as_str)
    }
    pub fn paths(&self) -> impl Iterator<Item = &WorkspacePath> {
        self.files.keys()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Detection {
    pub framework: Framework,
    pub root: WorkspacePath,
    pub vite: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    pub id: String,
    pub source: WorkspacePath,
    pub stylesheet: Option<WorkspacePath>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtifactPurpose {
    PresentationBindings,
    DevBridge,
    FixtureHost,
    CapturePlan,
    TestPlan,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedArtifact {
    pub path: WorkspacePath,
    pub sha256: String,
    pub contents: String,
    pub purpose: ArtifactPurpose,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    pub detection: Detection,
    pub components: Vec<Component>,
    pub validation: ValidationReport,
    pub artifacts: Vec<PlannedArtifact>,
}
impl Plan {
    #[must_use]
    pub fn is_installation_idempotent(&self, s: &WorkspaceSnapshot) -> bool {
        self.artifacts
            .iter()
            .all(|a| s.get(a.path.as_str()) == Some(a.contents.as_str()))
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WebError {
    pub code: &'static str,
    pub message: String,
}
impl WebError {
    fn new(c: &'static str, m: impl Into<String>) -> Self {
        Self {
            code: c,
            message: m.into(),
        }
    }
}
impl From<jacques_adapter_api::ProtocolError> for WebError {
    fn from(e: jacques_adapter_api::ProtocolError) -> Self {
        Self::new("JACQUES-WEB-001", e.to_string())
    }
}
impl fmt::Display for WebError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for WebError {}
#[must_use]
pub fn descriptor(f: Framework) -> AdapterDescriptor {
    AdapterDescriptor {
        schema_version: "1.0".into(),
        kind: "jacques-adapter-descriptor".into(),
        adapter: AdapterIdentity {
            id: f.id().into(),
            version: ADAPTER_VERSION.into(),
        },
        protocol_versions: vec!["1.0.0".into()],
        capabilities: vec![
            AdapterCapability::Detect,
            AdapterCapability::IndexComponents,
            AdapterCapability::GeneratePresentationBindings,
            AdapterCapability::ValidateStaticStructure,
            AdapterCapability::BuildFixturePlan,
            AdapterCapability::CapturePlan,
            AdapterCapability::TestPlan,
        ],
        surfaces: vec![f.family()],
        required_executables: vec![],
        paths: PathPermissions {
            // Detection reads the manifest and may read Vite configuration; indexing
            // and static validation read source files below `src`.
            read: vec![
                WorkspacePath::parse("package.json").expect("constant"),
                WorkspacePath::parse("src").expect("constant"),
                WorkspacePath::parse("vite.config.js").expect("constant"),
                WorkspacePath::parse("vite.config.ts").expect("constant"),
            ],
            write: vec![
                WorkspacePath::parse(".jacques").expect("constant"),
                WorkspacePath::parse("src").expect("constant"),
            ],
        },
        discovery_status: DescriptorDiscoveryStatus::Declared,
    }
}
pub fn detect(s: &WorkspaceSnapshot, f: Framework) -> Result<Detection, WebError> {
    let p = s
        .get("package.json")
        .ok_or_else(|| WebError::new("JACQUES-WEB-002", "package.json is required"))?;
    let p: Value = serde_json::from_str(p)
        .map_err(|e| WebError::new("JACQUES-WEB-003", format!("invalid package.json: {e}")))?;
    let d = p.get("dependencies").and_then(Value::as_object);
    let dev = p.get("devDependencies").and_then(Value::as_object);
    if !framework_dependency_is_supported(d, f) && !framework_dependency_is_supported(dev, f) {
        return Err(WebError::new(
            "JACQUES-WEB-002",
            match f {
                Framework::Vue => {
                    "unsupported surface: package.json must declare a direct Vue 3 dependency range"
                        .to_owned()
                }
                _ => format!("unsupported surface: missing '{}'", f.dep()),
            },
        ));
    }
    if !s.paths().any(|p| p.as_str().starts_with("src/")) {
        return Err(WebError::new(
            "JACQUES-WEB-004",
            "unsupported surface: no src/ root",
        ));
    }
    Ok(Detection {
        framework: f,
        root: WorkspacePath::parse("src").expect("constant"),
        vite: dep(d, "vite")
            || dep(dev, "vite")
            || s.get("vite.config.ts").is_some()
            || s.get("vite.config.js").is_some(),
    })
}
pub fn plan(
    s: &WorkspaceSnapshot,
    f: Framework,
    r: &PresentationRegistry,
) -> Result<Plan, WebError> {
    let detection = detect(s, f)?;
    let components = index_components(s, &detection);
    let bindings = bindings(f, r)?;
    let mut ds = validate_static_structure(s, &detection, &components)
        .diagnostics()
        .to_vec();
    if s.get(BINDINGS).is_some_and(|v| v != bindings.contents) {
        ds.push(diag(
            "JACQUES-WEB-105",
            Severity::Error,
            "installed bindings are stale",
            BINDINGS,
            1,
        ))
    }
    let artifacts = vec![
        bindings,
        artifact(
            "src/jacques.dev-bridge.ts",
            bridge(f),
            ArtifactPurpose::DevBridge,
        ),
        artifact(
            "src/jacques.fixtures.ts",
            fixtures(&components),
            ArtifactPurpose::FixtureHost,
        ),
        artifact(
            ".jacques/plans/web-capture-plan.json",
            json("capture", &detection, &components),
            ArtifactPurpose::CapturePlan,
        ),
        artifact(
            ".jacques/plans/web-test-plan.json",
            json("test", &detection, &components),
            ArtifactPurpose::TestPlan,
        ),
    ];
    Ok(Plan {
        detection,
        components,
        validation: ValidationReport::new(ds),
        artifacts,
    })
}

/// Plans one executable framework/Vite binding artifact supported by this adapter.
///
/// This deliberately narrow API accepts only Vue 3, Solid, or Svelte Vite
/// `src/` surfaces with exactly one framework-specific entry point. Vue and
/// Svelte use `src/main.ts` or `src/main.js`; Solid uses `src/main.tsx` or
/// `src/main.jsx`. The entry point must explicitly side-effect import
/// `./jacques.presentation.generated.css`. It performs neither I/O nor mutation;
/// the host owns the separately bounded persistence step.
///
/// # Errors
///
/// Returns an error unless the snapshot is an explicit supported framework +
/// Vite surface with one supported entry point and the required generated
/// stylesheet import, or if the registry cannot produce safe CSS bindings.
pub fn plan_vite_presentation_bindings(
    snapshot: &WorkspaceSnapshot,
    framework: Framework,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, WebError> {
    let detection = detect(snapshot, framework)?;
    if !detection.vite {
        return Err(WebError::new(
            "JACQUES-WEB-106",
            format!(
                "unsupported {} surface: Vite evidence is required",
                framework.label()
            ),
        ));
    }
    let entry_paths = match framework {
        Framework::Vue | Framework::Svelte => ["src/main.ts", "src/main.js"],
        Framework::Solid => ["src/main.tsx", "src/main.jsx"],
    };
    let entries = entry_paths
        .into_iter()
        .filter_map(|path| snapshot.get(path).map(|source| (path, source)))
        .collect::<Vec<_>>();
    let [(entry_path, entry_source)] = entries.as_slice() else {
        return Err(WebError::new(
            "JACQUES-WEB-108",
            format!(
                "unsupported {}/Vite surface: exactly one of {} or {} is required",
                framework.label(),
                entry_paths[0],
                entry_paths[1]
            ),
        ));
    };
    if !entry_source
        .lines()
        .any(is_generated_bindings_side_effect_import)
    {
        return Err(WebError::new(
            "JACQUES-WEB-109",
            format!(
                "unsupported {}/Vite surface: {entry_path} must side-effect import './jacques.presentation.generated.css'",
                framework.label(),
            ),
        ));
    }
    bindings(framework, registry)
}

/// Plans the read-only development bridge for the executable Vue/Vite, Solid/Vite, or Svelte/Vite slice.
///
/// The bridge has no transport or command channel. It installs one frozen,
/// versioned global whose only operation is `inspect`, which reads the resolved
/// CSS custom properties from the document root. The generated artifact is
/// content-addressed like every other planned artifact; this function performs
/// no I/O or mutation itself.
///
/// # Errors
///
/// Returns the Vue eligibility errors from [`plan_vite_presentation_bindings`],
/// or analogous Solid/Vite errors for its TSX/JSX entry point, unless the
/// presentation registry cannot produce the corresponding safe CSS projection.
pub fn plan_vite_dev_bridge(
    snapshot: &WorkspaceSnapshot,
    framework: Framework,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, WebError> {
    if framework == Framework::Solid {
        return plan_solid_vite_dev_bridge(snapshot, registry);
    }
    if framework == Framework::Svelte {
        return plan_svelte_vite_dev_bridge(snapshot, registry);
    }
    // Keep executable eligibility exactly aligned with the generated stylesheet:
    // a bridge without that stylesheet cannot truthfully inspect the planned
    // presentation projection.
    let _ = plan_vite_presentation_bindings(snapshot, framework, registry)?;
    let detection = detect(snapshot, framework)?;
    let components = index_components(snapshot, &detection);
    let projection = presentation_projection(registry)?;
    Ok(artifact(
        "src/jacques.dev-bridge.ts",
        vite_dev_bridge(&components, &projection),
        ArtifactPurpose::DevBridge,
    ))
}

fn plan_svelte_vite_dev_bridge(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, WebError> {
    let detection = detect(snapshot, Framework::Svelte)?;
    if !detection.vite {
        return Err(WebError::new(
            "JACQUES-WEB-106",
            "unsupported Svelte surface: Vite evidence is required",
        ));
    }
    let entries = ["src/main.ts", "src/main.js"]
        .into_iter()
        .filter_map(|path| snapshot.get(path).map(|source| (path, source)))
        .collect::<Vec<_>>();
    let [(entry_path, entry_source)] = entries.as_slice() else {
        return Err(WebError::new(
            "JACQUES-WEB-108",
            "unsupported Svelte/Vite surface: exactly one of src/main.ts or src/main.js is required",
        ));
    };
    if !entry_source
        .lines()
        .any(is_generated_bindings_side_effect_import)
    {
        return Err(WebError::new(
            "JACQUES-WEB-109",
            format!(
                "unsupported Svelte/Vite surface: {entry_path} must side-effect import './jacques.presentation.generated.css'"
            ),
        ));
    }
    let components = index_components(snapshot, &detection);
    let projection = presentation_projection(registry)?;
    Ok(artifact(
        "src/jacques.dev-bridge.ts",
        svelte_vite_dev_bridge(&components, &projection),
        ArtifactPurpose::DevBridge,
    ))
}

fn plan_solid_vite_dev_bridge(
    snapshot: &WorkspaceSnapshot,
    registry: &PresentationRegistry,
) -> Result<PlannedArtifact, WebError> {
    let detection = detect(snapshot, Framework::Solid)?;
    if !detection.vite {
        return Err(WebError::new(
            "JACQUES-WEB-106",
            "unsupported Solid surface: Vite evidence is required",
        ));
    }
    let entries = ["src/main.tsx", "src/main.jsx"]
        .into_iter()
        .filter_map(|path| snapshot.get(path).map(|source| (path, source)))
        .collect::<Vec<_>>();
    let [(entry_path, entry_source)] = entries.as_slice() else {
        return Err(WebError::new(
            "JACQUES-WEB-108",
            "unsupported Solid/Vite surface: exactly one of src/main.tsx or src/main.jsx is required",
        ));
    };
    if !entry_source
        .lines()
        .any(is_generated_bindings_side_effect_import)
    {
        return Err(WebError::new(
            "JACQUES-WEB-109",
            format!(
                "unsupported Solid/Vite surface: {entry_path} must side-effect import './jacques.presentation.generated.css'"
            ),
        ));
    }
    let components = index_components(snapshot, &detection);
    let projection = presentation_projection(registry)?;
    Ok(artifact(
        "src/jacques.dev-bridge.ts",
        solid_vite_dev_bridge(&components, &projection),
        ArtifactPurpose::DevBridge,
    ))
}
#[must_use]
pub fn index_components(s: &WorkspaceSnapshot, d: &Detection) -> Vec<Component> {
    let mut out = Vec::new();
    for p in s.paths() {
        let v = p.as_str();
        if !v.starts_with("src/") {
            continue;
        }
        let Some(src) = s.get(v) else { continue };
        let names: Vec<String> = match d.framework {
            Framework::Solid if v.ends_with(".tsx") || v.ends_with(".jsx") => src
                .lines()
                .enumerate()
                .filter_map(|(index, line)| solid_export(line, &source_after_line(src, index)))
                .map(str::to_owned)
                .collect(),
            Framework::Vue if v.ends_with(".vue") => base(v).into_iter().collect(),
            Framework::Svelte if v.ends_with(".svelte") => base(v).into_iter().collect(),
            _ => vec![],
        };
        let style = module(s, p, src);
        for id in names {
            out.push(Component {
                id,
                source: p.clone(),
                stylesheet: style.clone(),
            })
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.source.cmp(&b.source)));
    out.dedup_by(|a, b| a.id == b.id && a.source == b.source);
    out
}
#[must_use]
pub fn validate_static_structure(
    s: &WorkspaceSnapshot,
    _: &Detection,
    cs: &[Component],
) -> ValidationReport {
    let mut ds = Vec::new();
    for p in s.paths() {
        let v = p.as_str();
        if !ext(v, &["vue", "svelte", "tsx", "jsx", "ts"]) {
            continue;
        }
        let Some(src) = s.get(v) else { continue };
        let component = cs.iter().any(|c| c.source == *p);
        for (n, l) in src.lines().enumerate() {
            if l.contains("@ark-ui/") {
                ds.push(diag(
                    "JACQUES-WEB-101",
                    Severity::Error,
                    "application imports Ark UI directly; use a private wrapper",
                    v,
                    n + 1,
                ))
            }
            if component && plain_css(l) {
                ds.push(diag(
                    "JACQUES-WEB-102",
                    Severity::Error,
                    "component imports non-module CSS",
                    v,
                    n + 1,
                ))
            }
            if component && l.contains("jacques.presentation.generated.css") {
                ds.push(diag(
                    "JACQUES-WEB-103",
                    Severity::Error,
                    "generated bindings may be imported only by entry point",
                    v,
                    n + 1,
                ))
            }
        }
    }
    if s.get(BINDINGS).is_none() {
        ds.push(diag(
            "JACQUES-WEB-104",
            Severity::Warning,
            "bindings are not installed; plan contains deterministic artifact",
            BINDINGS,
            1,
        ))
    }
    ds.sort_by(|a, b| {
        a.code
            .cmp(&b.code)
            .then_with(|| a.location.cmp(&b.location))
    });
    ValidationReport::new(ds)
}
fn bindings(f: Framework, r: &PresentationRegistry) -> Result<PlannedArtifact, WebError> {
    let projection = presentation_projection(r)?;
    let mut c = format!(
        "/* Generated by JACQUES {} adapter. Do not edit. */\n:root {{\n",
        f.label()
    );
    for (name, value) in projection {
        c.push_str(&format!("  --{name}: {value};\n"))
    }
    c.push_str("}\n");
    Ok(artifact(BINDINGS, c, ArtifactPurpose::PresentationBindings))
}

/// Projects an already-resolved, lock-bound presentation input into a
/// framework-specific CSS bindings artifact. This is pure: it performs no
/// workspace I/O and does not parse a registry or select a mode.
///
/// # Errors
///
/// Returns an error when the resolved input is invalid or contains a value that
/// cannot be safely serialized as CSS.
pub fn project_resolved_presentation_bindings(
    framework: Framework,
    input: &ResolvedPresentationInput,
) -> Result<PlannedArtifact, WebError> {
    validate_resolved_presentation_input(input)?;
    let receipt = input.receipt()?;
    let mut contents = format!(
        "/* Generated by JACQUES {} adapter. Do not edit.\n * schemaVersion: {}\n * surfaceId: {}\n * capabilityProfileId: {}\n * modeId: {}\n * resolvedInputSha256: {}\n */\n:root {{\n",
        framework.label(),
        input.schema_version,
        input.surface_id,
        input.capability_profile_id,
        input.mode_id,
        receipt.sha256,
    );
    for (name, value) in resolved_input_projection(input)? {
        contents.push_str("  --");
        contents.push_str(&name);
        contents.push_str(": ");
        contents.push_str(&value);
        contents.push_str(";\n");
    }
    contents.push_str("}\n");
    Ok(artifact(
        BINDINGS,
        contents,
        ArtifactPurpose::PresentationBindings,
    ))
}

fn presentation_projection(r: &PresentationRegistry) -> Result<Vec<(String, String)>, WebError> {
    let x = resolve_presentation_mode(r, &r.default_mode);
    if !x.report.is_valid() {
        return Err(WebError::new(
            "JACQUES-WEB-005",
            "registry default mode does not resolve",
        ));
    }
    let names = css_names(x.values.keys().map(String::as_str))?;
    x.values
        .into_iter()
        .map(|(id, value)| {
            Ok((
                names.get(&id).expect("all IDs were checked").clone(),
                css_value(&value.value)?,
            ))
        })
        .collect()
}

fn resolved_input_projection(
    input: &ResolvedPresentationInput,
) -> Result<Vec<(String, String)>, WebError> {
    let names = css_names(input.values.iter().map(|value| value.variable_id.as_str()))?;
    input
        .values
        .iter()
        .map(|value| {
            Ok((
                names
                    .get(&value.variable_id)
                    .expect("all IDs were checked")
                    .clone(),
                css_value(&value.value)?,
            ))
        })
        .collect()
}

fn is_generated_bindings_side_effect_import(line: &str) -> bool {
    matches!(
        line.trim(),
        "import './jacques.presentation.generated.css';"
            | "import \"./jacques.presentation.generated.css\";"
            | "import './jacques.presentation.generated.css'"
            | "import \"./jacques.presentation.generated.css\""
    )
}
fn dep(s: Option<&serde_json::Map<String, Value>>, n: &str) -> bool {
    s.and_then(|dependencies| dependencies.get(n))
        .and_then(Value::as_str)
        .is_some_and(|requirement| !requirement.trim().is_empty())
}

fn framework_dependency_is_supported(
    dependencies: Option<&serde_json::Map<String, Value>>,
    framework: Framework,
) -> bool {
    match framework {
        Framework::Vue => dependencies
            .and_then(|dependencies| dependencies.get("vue"))
            .and_then(Value::as_str)
            .is_some_and(is_direct_vue_3_requirement),
        _ => dep(dependencies, framework.dep()),
    }
}

fn is_direct_vue_3_requirement(requirement: &str) -> bool {
    let Ok(requirement) = VersionReq::parse(requirement) else {
        return false;
    };
    if requirement
        .comparators
        .iter()
        .any(|comparator| !comparator.pre.is_empty())
    {
        return false;
    }
    let mut candidates = vec![Version::new(3, 0, 0), Version::new(3, u64::MAX, u64::MAX)];
    for comparator in &requirement.comparators {
        if comparator.major != 3 {
            continue;
        }
        let minor = comparator.minor.unwrap_or(0);
        let patch = comparator.patch.unwrap_or(0);
        candidates.push(Version::new(3, minor, patch));
        if let Some(patch) = comparator.patch {
            if let Some(next_patch) = patch.checked_add(1) {
                candidates.push(Version::new(3, minor, next_patch));
            }
        } else if let Some(next_minor) = minor.checked_add(1) {
            candidates.push(Version::new(3, next_minor, 0));
        }
    }
    candidates.sort();
    candidates.dedup();
    candidates
        .iter()
        .any(|candidate| requirement.matches(candidate))
        && !requirement.matches(&Version::new(2, u64::MAX, u64::MAX))
        && !requirement.matches(&Version::new(4, 0, 0))
}
fn artifact(p: &str, c: String, k: ArtifactPurpose) -> PlannedArtifact {
    PlannedArtifact {
        path: WorkspacePath::parse(p).expect("constant"),
        sha256: content_digest(c.as_bytes()),
        contents: c,
        purpose: k,
    }
}
fn solid_export<'a>(line: &'a str, continuation: &str) -> Option<&'a str> {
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
        let is_component_const =
            prefix == "export const " && direct_arrow_initializer(value, continuation);
        if name.chars().next().is_some_and(char::is_uppercase)
            && (is_function || is_component_const)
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
fn base(p: &str) -> Option<String> {
    let n = p.rsplit('/').next()?.split('.').next()?;
    n.chars()
        .next()
        .is_some_and(char::is_uppercase)
        .then(|| n.into())
}
fn module(s: &WorkspaceSnapshot, p: &WorkspacePath, src: &str) -> Option<WorkspacePath> {
    src.lines().find_map(|l| {
        let a = l.find("./")?;
        let b = l[a..].find(".module.css").map(|i| a + i + 11)?;
        let parent = p.as_str().rsplit_once('/').map_or("", |(x, _)| x);
        let c = format!("{parent}/{}", &l[a + 2..b]);
        s.get(&c)
            .is_some()
            .then(|| WorkspacePath::parse(c).ok())
            .flatten()
    })
}
fn plain_css(l: &str) -> bool {
    l.contains(".css")
        && !l.contains(".module.css")
        && (l.contains("import ") || l.contains("from "))
}
fn ext(p: &str, x: &[&str]) -> bool {
    p.rsplit_once('.').is_some_and(|(_, e)| x.contains(&e))
}
fn css_names<'a>(
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>, WebError> {
    let mut names = BTreeMap::new();
    let mut owners = BTreeMap::new();
    for id in ids {
        let name = format!("jacques-{}", css_identifier(id)?);
        if let Some(previous) = owners.insert(name.clone(), id) {
            return Err(WebError::new(
                "JACQUES-WEB-006",
                format!(
                    "presentation IDs '{previous}' and '{id}' normalize to CSS custom property '{name}'"
                ),
            ));
        }
        names.insert(id.to_owned(), name);
    }
    Ok(names)
}
fn css_identifier(v: &str) -> Result<String, WebError> {
    if v.is_empty() || v.chars().any(char::is_control) {
        return Err(WebError::new(
            "JACQUES-WEB-006",
            "presentation ID is empty or contains a control character",
        ));
    }
    Ok(v.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect())
}
fn css_value(value: &str) -> Result<String, WebError> {
    if value.chars().any(char::is_control) {
        return Err(WebError::new(
            "JACQUES-WEB-007",
            "presentation value contains a control character",
        ));
    }
    Ok(value
        .chars()
        .flat_map(|c| match c {
            '\\' | ';' | '{' | '}' | '/' | '*' => {
                format!("\\{:x} ", c as u32).chars().collect::<Vec<_>>()
            }
            _ => vec![c],
        })
        .collect())
}
fn diag(c: &str, s: Severity, m: &str, p: &str, l: usize) -> Diagnostic {
    Diagnostic {
        code: c.into(),
        severity: s,
        message: m.into(),
        location: Some(SourceLocation::with_path(p, l, 1)),
        pointer: None,
        explanation: None,
        remediation: None,
    }
}
fn bridge(f: Framework) -> String {
    format!(
        "// Generated JACQUES {} bridge plan; runtime transport is unimplemented.\nexport const jacquesDevBridge = {{ mode: 'static-plan-only' }} as const;\n",
        f.label()
    )
}
fn vite_dev_bridge(cs: &[Component], projection: &[(String, String)]) -> String {
    let component_ids = serde_json::to_string(
        &cs.iter()
            .map(|component| component.id.as_str())
            .collect::<BTreeSet<_>>(),
    )
    .expect("strings always serialize");
    let property_names =
        serde_json::to_string(&projection.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .expect("strings always serialize");
    let mut source = r"// Generated by JACQUES Vue adapter. Do not edit.
// Development-only read model: no transport, storage, or mutation commands.
export const JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION = 'jacques-vue-dev-bridge/v1' as const;

const adapter = Object.freeze({ id: 'jacques/vue', version: '0.1.0' } as const);
const componentIds = Object.freeze(__COMPONENT_IDS__) as readonly string[];
const presentationProperties = Object.freeze(__PRESENTATION_PROPERTIES__) as readonly string[];
const surfaceFamily = 'vue' as const;
const surfaceHost = 'vite' as const;
const surfaceRoot = 'src' as const;

export type JacquesVueDevSnapshot = Readonly<{
  schemaVersion: typeof JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  surface: Readonly<{ id: string; family: typeof surfaceFamily; host: typeof surfaceHost; root: typeof surfaceRoot }>;
  componentIds: readonly string[];
  presentation: Readonly<Record<string, string>>;
}>;

export type JacquesVueDevBridge = Readonly<{
  schemaVersion: typeof JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  inspect: () => JacquesVueDevSnapshot;
}>;

declare global {
  interface Window {
    __JACQUES_VUE_DEV_BRIDGE__?: JacquesVueDevBridge;
  }
}

function inspect(surfaceId: string): JacquesVueDevSnapshot {
  const computed = window.getComputedStyle(document.documentElement);
  const presentation: Record<string, string> = Object.create(null) as Record<string, string>;
  for (const property of presentationProperties) {
    const cssProperty = `--${property}`;
    presentation[cssProperty] = computed.getPropertyValue(cssProperty).trim();
  }
  return Object.freeze({
    schemaVersion: JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot }),
    componentIds,
    presentation: Object.freeze(presentation),
  });
}

function isKnownBridge(value: unknown): value is JacquesVueDevBridge {
  if (typeof value !== 'object' || value === null || !Object.isFrozen(value)) {
    return false;
  }
  const candidate = value as JacquesVueDevBridge;
  return candidate.schemaVersion === JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION
    && candidate.adapter.id === adapter.id
    && candidate.adapter.version === adapter.version
    && typeof candidate.inspect === 'function';
}

export function installJacquesVueDevBridge(surfaceId: string): JacquesVueDevBridge {
  const normalizedSurfaceId = surfaceId.trim();
  if (normalizedSurfaceId.length === 0) {
    throw new Error('JACQUES Vue dev bridge requires a non-empty surface ID.');
  }
  const existing: unknown = window.__JACQUES_VUE_DEV_BRIDGE__;
  if (existing !== undefined) {
    if (!isKnownBridge(existing)) {
      throw new Error('JACQUES Vue dev bridge global is already occupied.');
    }
    return existing;
  }
  const bridge: JacquesVueDevBridge = Object.freeze({
    schemaVersion: JACQUES_VUE_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    inspect: () => inspect(normalizedSurfaceId),
  });
  Object.defineProperty(window, '__JACQUES_VUE_DEV_BRIDGE__', {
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
        ("__PRESENTATION_PROPERTIES__", property_names),
    ] {
        source = source.replace(placeholder, &value);
    }
    source
}
fn solid_vite_dev_bridge(cs: &[Component], projection: &[(String, String)]) -> String {
    let component_ids = serde_json::to_string(
        &cs.iter()
            .map(|component| component.id.as_str())
            .collect::<BTreeSet<_>>(),
    )
    .expect("strings always serialize");
    let property_names =
        serde_json::to_string(&projection.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .expect("strings always serialize");
    let mut source = r"// Generated by JACQUES Solid adapter. Do not edit.
// Development-only read model: no transport, storage, or mutation commands.
export const JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION = 'jacques-solid-dev-bridge/v1' as const;

const adapter = Object.freeze({ id: 'jacques/solid', version: '0.1.0' } as const);
const componentIds = Object.freeze(__COMPONENT_IDS__) as readonly string[];
const presentationProperties = Object.freeze(__PRESENTATION_PROPERTIES__) as readonly string[];
const surfaceFamily = 'solid' as const;
const surfaceHost = 'vite' as const;
const surfaceRoot = 'src' as const;

export type JacquesSolidDevSnapshot = Readonly<{
  schemaVersion: typeof JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  surface: Readonly<{ id: string; family: typeof surfaceFamily; host: typeof surfaceHost; root: typeof surfaceRoot }>;
  componentIds: readonly string[];
  presentation: Readonly<Record<string, string>>;
}>;

export type JacquesSolidDevBridge = Readonly<{
  schemaVersion: typeof JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION;
  adapter: typeof adapter;
  inspect: () => JacquesSolidDevSnapshot;
}>;

declare global {
  interface Window {
    __JACQUES_SOLID_DEV_BRIDGE__?: JacquesSolidDevBridge;
  }
}

function inspect(surfaceId: string): JacquesSolidDevSnapshot {
  const computed = window.getComputedStyle(document.documentElement);
  const presentation: Record<string, string> = Object.create(null) as Record<string, string>;
  for (const property of presentationProperties) {
    const cssProperty = `--${property}`;
    presentation[cssProperty] = computed.getPropertyValue(cssProperty).trim();
  }
  return Object.freeze({
    schemaVersion: JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot }),
    componentIds,
    presentation: Object.freeze(presentation),
  });
}

function isKnownBridge(value: unknown): value is JacquesSolidDevBridge {
  if (typeof value !== 'object' || value === null || !Object.isFrozen(value)) {
    return false;
  }
  const candidate = value as JacquesSolidDevBridge;
  return candidate.schemaVersion === JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION
    && candidate.adapter.id === adapter.id
    && candidate.adapter.version === adapter.version
    && typeof candidate.inspect === 'function';
}

export function installJacquesSolidDevBridge(surfaceId: string): JacquesSolidDevBridge {
  const normalizedSurfaceId = surfaceId.trim();
  if (normalizedSurfaceId.length === 0) {
    throw new Error('JACQUES Solid dev bridge requires a non-empty surface ID.');
  }
  const existing: unknown = window.__JACQUES_SOLID_DEV_BRIDGE__;
  if (existing !== undefined) {
    if (!isKnownBridge(existing)) {
      throw new Error('JACQUES Solid dev bridge global is already occupied.');
    }
    return existing;
  }
  const bridge: JacquesSolidDevBridge = Object.freeze({
    schemaVersion: JACQUES_SOLID_DEV_BRIDGE_SCHEMA_VERSION,
    adapter,
    inspect: () => inspect(normalizedSurfaceId),
  });
  Object.defineProperty(window, '__JACQUES_SOLID_DEV_BRIDGE__', {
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
        ("__PRESENTATION_PROPERTIES__", property_names),
    ] {
        source = source.replace(placeholder, &value);
    }
    source
}
fn svelte_vite_dev_bridge(cs: &[Component], projection: &[(String, String)]) -> String {
    solid_vite_dev_bridge(cs, projection)
        .replace("Solid", "Svelte")
        .replace("SOLID", "SVELTE")
        .replace("solid", "svelte")
}
fn fixtures(cs: &[Component]) -> String {
    let ids = serde_json::to_string(&cs.iter().map(|c| &c.id).collect::<Vec<_>>())
        .expect("strings always serialize");
    format!(
        "// Generated fixture plan; consumer rendering is unimplemented.\nexport const jacquesFixtureComponents = {ids} as const;\n",
    )
}
fn json(k: &str, d: &Detection, cs: &[Component]) -> String {
    let value = serde_json::json!({
        "kind": format!("jacques-{}-{k}-plan", d.framework.label().to_ascii_lowercase()),
        "surfaceRoot": d.root.as_str(),
        "targets": cs.iter().map(|c| &c.id).collect::<Vec<_>>(),
        "execution": "not-implemented",
    });
    format!(
        "{}\n",
        serde_json::to_string_pretty(&value).expect("plan values serialize")
    )
}
