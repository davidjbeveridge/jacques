//! Pure, change-aware planning for deterministic validation tiers.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, JacquesManifest, Severity, ValidationReport};
use serde::Serialize;

use super::is_normalized_relative_path;

/// Schema identity for the bounded check plan.
pub const CHECK_PLAN_SCHEMA_VERSION: &str = "jacques-check-plan/v1";

const MANIFEST_PATH: &str = "jacques.yaml";
const LOCKFILE_PATH: &str = "jacques.lock.json";

/// A requested validation tier.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckTier {
    /// Deterministic contract and local lockfile checks.
    Fast,
    /// Bounded static UI-surface checks; runtime evidence remains a separate tier input.
    Ui,
    /// Public-contract and consumer compatibility checks.
    Compatibility,
    /// All prior checks plus release-specific validation.
    Release,
}

/// A first-party fast-tier validation unit that is currently executable.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FastCheck {
    /// Parse and validate the workspace manifest.
    Manifest,
    /// Validate declared `DESIGN.md` entry points.
    Design,
    /// Validate the declared presentation registry.
    PresentationRegistry,
    /// Validate the fixed local lockfile against current canonical inputs.
    Lockfile,
}

/// A statically inspectable declared UI surface.
///
/// The contained value is a manifest surface id. It is serialized as a stable
/// check string rather than an object so existing plan consumers retain a
/// simple `id` field.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum UiCheck {
    /// Static source and generated-output ownership validation for one surface.
    StaticSurface(String),
    /// A closed, checked-in fixture runtime proof.
    RuntimeFixture(RuntimeFixture),
}

/// The only fixture runtime proofs the UI tier may request.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RuntimeFixture {
    ReactViteSsrHydration,
    VueViteSsrHydration,
    SolidViteSsrHydration,
    SvelteViteSsrHydration,
}

impl RuntimeFixture {
    /// Stable fixture identifier and runtime check suffix.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReactViteSsrHydration => "react-vite-ssr-hydration",
            Self::VueViteSsrHydration => "vue-vite-ssr-hydration",
            Self::SolidViteSsrHydration => "solid-vite-ssr-hydration",
            Self::SvelteViteSsrHydration => "svelte-vite-ssr-hydration",
        }
    }
}

/// A selected check from an implemented tier.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CheckId {
    /// A deterministic fast-tier check.
    Fast(FastCheck),
    /// A static, in-process UI-tier check.
    Ui(UiCheck),
}

impl Serialize for CheckId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str().as_str())
    }
}

impl CheckId {
    /// Returns the stable plan identifier.
    #[must_use]
    pub fn as_str(&self) -> String {
        match self {
            Self::Fast(check) => match check {
                FastCheck::Manifest => "manifest".to_owned(),
                FastCheck::Design => "design".to_owned(),
                FastCheck::PresentationRegistry => "presentation-registry".to_owned(),
                FastCheck::Lockfile => "lockfile".to_owned(),
            },
            Self::Ui(UiCheck::StaticSurface(surface_id)) => {
                format!("ui-static-surface:{surface_id}")
            }
            Self::Ui(UiCheck::RuntimeFixture(fixture)) => {
                format!("ui-runtime-fixture:{}", fixture.as_str())
            }
        }
    }
}

/// Why the planner selected one executable check.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckSelectionReason {
    /// No explicit change set was supplied, so the whole implemented fast tier runs.
    NoChangeSet,
    /// Every executable fast check depends on a changed manifest.
    ManifestChanged,
    /// A declared `DESIGN.md` entry point changed.
    DesignChanged,
    /// The declared presentation registry changed.
    PresentationRegistryChanged,
    /// The fixed workspace lockfile changed.
    LockfileChanged,
    /// An unclassified changed path requires the implemented fast tier to run.
    UnclassifiedChange,
    /// The manifest must validate before any other fast check may read its input.
    ManifestPrecondition,
    /// The presentation registry must validate before lockfile validation may run.
    RegistryPrecondition,
    /// The fixed lockfile must validate before a fixture runtime proof may run.
    LockfilePrecondition,
    /// A declared surface source path changed.
    SurfaceChanged,
    /// A generated root owned by a declared surface changed.
    GeneratedChanged,
    /// An opted-in checked-in fixture source changed.
    RuntimeFixtureChanged,
    /// A closed fixture runner or its shared keyboard assertion changed.
    RuntimeRunnerChanged,
}

/// One selected first-party check and its sorted selection reasons.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedCheck {
    /// Stable check identity.
    pub id: CheckId,
    /// Deterministically ordered reasons for the selection.
    pub reasons: Vec<CheckSelectionReason>,
}

/// Pure input to the change-aware check planner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckPlanRequest {
    /// The requested tier.
    pub tier: CheckTier,
    /// Explicit repository-relative changed paths. This planner never discovers a VCS state.
    pub changed_paths: Vec<String>,
}

/// A deterministic plan for currently executable JACQUES checks.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckPlan {
    /// Versioned plan shape.
    pub schema_version: String,
    /// Requested tier.
    pub tier: CheckTier,
    /// Normalized, sorted, deduplicated explicit changed paths.
    pub changed_paths: Vec<String>,
    /// Selected executable checks in stable execution order.
    pub checks: Vec<PlannedCheck>,
    /// Stable refusal or input diagnostics.
    pub diagnostics: Vec<Diagnostic>,
}

impl CheckPlan {
    /// Returns a report for planning failures without exposing mutable state.
    #[must_use]
    pub fn report(&self) -> ValidationReport {
        ValidationReport::new(self.diagnostics.clone())
    }

    /// Returns true only when the plan has no blocking diagnostic.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.report().is_valid()
    }
}

/// Plans the smallest safe subset of the selected implemented tier.
///
/// The planner has no filesystem, VCS, process, environment, or clock access.
/// Every changed path is caller supplied. An unknown path intentionally selects
/// every currently implemented fast check rather than omit coverage.
#[must_use]
pub fn plan_checks(manifest: Option<&JacquesManifest>, request: CheckPlanRequest) -> CheckPlan {
    let mut changed_paths = request.changed_paths;
    changed_paths.sort_unstable();
    changed_paths.dedup();

    let diagnostics = request_diagnostics(request.tier, &changed_paths);
    if !diagnostics.is_empty() {
        return CheckPlan {
            schema_version: CHECK_PLAN_SCHEMA_VERSION.to_owned(),
            tier: request.tier,
            changed_paths,
            checks: Vec::new(),
            diagnostics,
        };
    }

    let checks = match request.tier {
        CheckTier::Fast => select_fast_checks(manifest, &changed_paths),
        CheckTier::Ui => select_ui_checks(manifest, &changed_paths),
        CheckTier::Compatibility | CheckTier::Release => Vec::new(),
    };
    CheckPlan {
        schema_version: CHECK_PLAN_SCHEMA_VERSION.to_owned(),
        tier: request.tier,
        changed_paths,
        checks,
        diagnostics,
    }
}

fn request_diagnostics(tier: CheckTier, changed_paths: &[String]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (index, path) in changed_paths.iter().enumerate() {
        if !is_normalized_relative_path(path) {
            diagnostics.push(invalid_changed_path(path, index));
        }
    }
    if matches!(tier, CheckTier::Compatibility | CheckTier::Release) {
        diagnostics.push(unavailable_tier(tier));
    }
    diagnostics
}

fn invalid_changed_path(path: &str, index: usize) -> Diagnostic {
    Diagnostic::new(
        "JACQUES-CHECK-001",
        Severity::Error,
        format!("Changed path '{path}' must be a normalized repository-relative file path."),
        None,
    )
    .with_context(
        format!("/changedPaths/{index}"),
        "Change-aware selection only accepts portable repository-relative file paths.",
        "Use a nonempty slash-separated path without '.', '..', backslashes, or an absolute root.",
    )
}

fn unavailable_tier(tier: CheckTier) -> Diagnostic {
    Diagnostic::new(
        "JACQUES-CHECK-002",
        Severity::Error,
        format!(
            "The '{}' check tier is not implemented; only the bounded fast and static UI tiers are executable.",
            tier_name(tier)
        ),
        None,
    )
    .with_context(
        "/tier",
        "JACQUES must not silently substitute a lower tier for compatibility or release coverage.",
        "Request '--tier fast' or '--tier ui' until the selected tier has an implemented executable contract.",
    )
}

fn select_fast_checks(
    manifest: Option<&JacquesManifest>,
    changed_paths: &[String],
) -> Vec<PlannedCheck> {
    let Some(manifest) = manifest else {
        return vec![PlannedCheck {
            id: CheckId::Fast(FastCheck::Manifest),
            reasons: vec![CheckSelectionReason::ManifestPrecondition],
        }];
    };

    let mut selected = BTreeMap::<FastCheck, BTreeSet<CheckSelectionReason>>::new();
    if changed_paths.is_empty() {
        select_all(&mut selected, CheckSelectionReason::NoChangeSet);
    } else {
        for path in changed_paths {
            select_for_changed_path(&mut selected, manifest, path);
        }
    }
    add_fast_check_preconditions(&mut selected);
    selected
        .into_iter()
        .map(|(id, reasons)| PlannedCheck {
            id: CheckId::Fast(id),
            reasons: reasons.into_iter().collect(),
        })
        .collect()
}

fn select_ui_checks(
    manifest: Option<&JacquesManifest>,
    changed_paths: &[String],
) -> Vec<PlannedCheck> {
    let Some(manifest) = manifest else {
        return vec![PlannedCheck {
            id: CheckId::Fast(FastCheck::Manifest),
            reasons: vec![CheckSelectionReason::ManifestPrecondition],
        }];
    };
    let mut selected = BTreeMap::<CheckId, BTreeSet<CheckSelectionReason>>::new();
    if changed_paths.is_empty() {
        select_all_ui(&mut selected, manifest, CheckSelectionReason::NoChangeSet);
    } else {
        for path in changed_paths {
            select_ui_for_changed_path(&mut selected, manifest, path);
        }
    }
    add_ui_check_preconditions(&mut selected);
    selected
        .into_iter()
        .map(|(id, reasons)| PlannedCheck {
            id,
            reasons: reasons.into_iter().collect(),
        })
        .collect()
}

fn select_ui_for_changed_path(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
    path: &str,
) {
    if path == MANIFEST_PATH {
        select_all_ui(selected, manifest, CheckSelectionReason::ManifestChanged);
        select_all_runtime_fixtures(selected, manifest, CheckSelectionReason::ManifestChanged);
    } else if manifest
        .design
        .entry_points
        .iter()
        .any(|entry| entry == path)
    {
        select(
            selected,
            CheckId::Fast(FastCheck::Design),
            CheckSelectionReason::DesignChanged,
        );
        select_all_ui_surfaces(selected, manifest, CheckSelectionReason::DesignChanged);
        select_all_runtime_fixtures(selected, manifest, CheckSelectionReason::DesignChanged);
    } else if manifest.design.registry.as_deref() == Some(path) {
        select(
            selected,
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckSelectionReason::PresentationRegistryChanged,
        );
        select_all_ui_surfaces(
            selected,
            manifest,
            CheckSelectionReason::PresentationRegistryChanged,
        );
        select_all_runtime_fixtures(
            selected,
            manifest,
            CheckSelectionReason::PresentationRegistryChanged,
        );
    } else if let Some(generated) = manifest
        .generated
        .iter()
        .find(|generated| path_is_within(path, &generated.path))
    {
        select_surface(
            selected,
            &generated.owner,
            CheckSelectionReason::GeneratedChanged,
        );
    } else if let Some(surface) = manifest
        .surfaces
        .iter()
        .find(|surface| path_is_within(path, &surface.path))
    {
        select_surface(selected, &surface.id, CheckSelectionReason::SurfaceChanged);
        if let Some(fixture) = runtime_fixture_for_surface(surface) {
            select(
                selected,
                CheckId::Ui(UiCheck::RuntimeFixture(fixture)),
                CheckSelectionReason::RuntimeFixtureChanged,
            );
        }
    } else if runtime_runner_path(path) {
        select_all_runtime_fixtures(
            selected,
            manifest,
            CheckSelectionReason::RuntimeRunnerChanged,
        );
        select_invalid_runtime_fixture_surfaces(selected, manifest);
    } else {
        select_all_ui(selected, manifest, CheckSelectionReason::UnclassifiedChange);
        select_all_runtime_fixtures(selected, manifest, CheckSelectionReason::UnclassifiedChange);
    }
}

fn select_invalid_runtime_fixture_surfaces(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
) {
    for surface in &manifest.surfaces {
        if surface
            .extensions
            .get("x-jacques")
            .is_some_and(|extension| extension.get("runtimeFixture").is_some())
            && runtime_fixture_for_surface(surface).is_none()
        {
            select_surface(
                selected,
                &surface.id,
                CheckSelectionReason::RuntimeRunnerChanged,
            );
        }
    }
}

fn path_is_within(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn select_all_ui(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
    reason: CheckSelectionReason,
) {
    for check in [
        FastCheck::Manifest,
        FastCheck::Design,
        FastCheck::PresentationRegistry,
    ] {
        select(selected, CheckId::Fast(check), reason);
    }
    select_all_ui_surfaces(selected, manifest, reason);
    select_all_runtime_fixtures(selected, manifest, reason);
}

fn select_all_runtime_fixtures(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
    reason: CheckSelectionReason,
) {
    for surface in &manifest.surfaces {
        if let Some(fixture) = runtime_fixture_for_surface(surface) {
            select(
                selected,
                CheckId::Ui(UiCheck::RuntimeFixture(fixture)),
                reason,
            );
        }
    }
}

fn runtime_runner_path(path: &str) -> bool {
    matches!(
        path,
        "scripts/validate-react-vite-ssr-fixture.mjs"
            | "scripts/validate-vue-vite-ssr-fixture.mjs"
            | "scripts/validate-solid-vite-ssr-fixture.mjs"
            | "scripts/validate-svelte-vite-ssr-fixture.mjs"
            | "scripts/validate-vite-keyboard-accessibility.mjs"
    )
}

fn runtime_fixture_for_surface(
    surface: &jacques_types::SurfaceDeclaration,
) -> Option<RuntimeFixture> {
    let requested = surface
        .extensions
        .get("x-jacques")?
        .get("runtimeFixture")?
        .as_str()?;
    let fixture = match requested {
        "react-vite-ssr-hydration" => RuntimeFixture::ReactViteSsrHydration,
        "vue-vite-ssr-hydration" => RuntimeFixture::VueViteSsrHydration,
        "solid-vite-ssr-hydration" => RuntimeFixture::SolidViteSsrHydration,
        "svelte-vite-ssr-hydration" => RuntimeFixture::SvelteViteSsrHydration,
        _ => return None,
    };
    let valid = match fixture {
        RuntimeFixture::ReactViteSsrHydration => {
            surface.adapter.id == "jacques/react-css-modules"
                && surface.path == "fixtures/react-vite-bindings"
        }
        RuntimeFixture::VueViteSsrHydration => {
            surface.adapter.id == "jacques/vue" && surface.path == "fixtures/vue-css-modules"
        }
        RuntimeFixture::SolidViteSsrHydration => {
            surface.adapter.id == "jacques/solid" && surface.path == "fixtures/solid-css-modules"
        }
        RuntimeFixture::SvelteViteSsrHydration => {
            surface.adapter.id == "jacques/svelte" && surface.path == "fixtures/svelte-css-modules"
        }
    };
    valid.then_some(fixture)
}

fn select_all_ui_surfaces(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
    reason: CheckSelectionReason,
) {
    for surface in &manifest.surfaces {
        select_surface(selected, &surface.id, reason);
    }
}

fn select_surface(
    selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>,
    surface_id: &str,
    reason: CheckSelectionReason,
) {
    select(
        selected,
        CheckId::Ui(UiCheck::StaticSurface(surface_id.to_owned())),
        reason,
    );
}

fn add_ui_check_preconditions(selected: &mut BTreeMap<CheckId, BTreeSet<CheckSelectionReason>>) {
    if !selected.is_empty() {
        select(
            selected,
            CheckId::Fast(FastCheck::Manifest),
            CheckSelectionReason::ManifestPrecondition,
        );
    }
    if selected.keys().any(|check| matches!(check, CheckId::Ui(_))) {
        select(
            selected,
            CheckId::Fast(FastCheck::PresentationRegistry),
            CheckSelectionReason::RegistryPrecondition,
        );
    }
    if selected
        .keys()
        .any(|check| matches!(check, CheckId::Ui(UiCheck::RuntimeFixture(_))))
    {
        select(
            selected,
            CheckId::Fast(FastCheck::Lockfile),
            CheckSelectionReason::LockfilePrecondition,
        );
    }
}

fn select_for_changed_path(
    selected: &mut BTreeMap<FastCheck, BTreeSet<CheckSelectionReason>>,
    manifest: &JacquesManifest,
    path: &str,
) {
    if path == MANIFEST_PATH {
        select_all(selected, CheckSelectionReason::ManifestChanged);
    } else if manifest
        .design
        .entry_points
        .iter()
        .any(|entry| entry == path)
    {
        select(
            selected,
            FastCheck::Design,
            CheckSelectionReason::DesignChanged,
        );
    } else if manifest.design.registry.as_deref() == Some(path) {
        select(
            selected,
            FastCheck::PresentationRegistry,
            CheckSelectionReason::PresentationRegistryChanged,
        );
        select(
            selected,
            FastCheck::Lockfile,
            CheckSelectionReason::PresentationRegistryChanged,
        );
    } else if path == LOCKFILE_PATH {
        select(
            selected,
            FastCheck::Lockfile,
            CheckSelectionReason::LockfileChanged,
        );
    } else {
        select_all(selected, CheckSelectionReason::UnclassifiedChange);
    }
}

fn add_fast_check_preconditions(
    selected: &mut BTreeMap<FastCheck, BTreeSet<CheckSelectionReason>>,
) {
    if !selected.is_empty() {
        select(
            selected,
            FastCheck::Manifest,
            CheckSelectionReason::ManifestPrecondition,
        );
    }
    if selected.contains_key(&FastCheck::Lockfile) {
        select(
            selected,
            FastCheck::PresentationRegistry,
            CheckSelectionReason::RegistryPrecondition,
        );
    }
}

fn select<K>(
    selected: &mut BTreeMap<K, BTreeSet<CheckSelectionReason>>,
    check: K,
    reason: CheckSelectionReason,
) where
    K: Ord,
{
    selected.entry(check).or_default().insert(reason);
}

fn select_all(
    selected: &mut BTreeMap<FastCheck, BTreeSet<CheckSelectionReason>>,
    reason: CheckSelectionReason,
) {
    for check in [
        FastCheck::Manifest,
        FastCheck::Design,
        FastCheck::PresentationRegistry,
        FastCheck::Lockfile,
    ] {
        select(selected, check, reason);
    }
}

fn tier_name(tier: CheckTier) -> &'static str {
    match tier {
        CheckTier::Fast => "fast",
        CheckTier::Ui => "ui",
        CheckTier::Compatibility => "compatibility",
        CheckTier::Release => "release",
    }
}
