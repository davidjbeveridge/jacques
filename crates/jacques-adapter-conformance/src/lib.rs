//! Pure, closed validation for scoped adapter-conformance evidence and gaps.
//!
//! This crate validates only one authored, local report. It neither runs an
//! adapter nor starts a process, discovers a workspace, reads evidence files,
//! or turns static evidence into an adapter-conformance claim.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jacques_core::validate_asset_intake_path;
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const REPORT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-adapter-conformance-report.schema.json");
const FIXTURE_MANIFEST_SCHEMA: &str =
    include_str!("../../../schemas/jacques-adapter-conformance-fixture-manifest.schema.json");

/// The only report schema version accepted by this foundation.
pub const ADAPTER_CONFORMANCE_REPORT_SCHEMA_VERSION: &str = "jacques-adapter-conformance-report/v1";
/// The only report kind accepted by this foundation.
pub const ADAPTER_CONFORMANCE_REPORT_KIND: &str = "jacques-adapter-conformance-report";
/// The only fixture-manifest schema version accepted by this foundation.
pub const ADAPTER_CONFORMANCE_FIXTURE_MANIFEST_SCHEMA_VERSION: &str =
    "jacques-adapter-conformance-fixture-manifest/v1";
/// The only fixture-manifest kind accepted by this foundation.
pub const ADAPTER_CONFORMANCE_FIXTURE_MANIFEST_KIND: &str =
    "jacques-adapter-conformance-fixture-manifest";
/// Maximum bytes accepted for one authored report.
pub const MAX_REPORT_BYTES: usize = 256 * 1024;
/// Maximum bytes accepted for one bound fixture manifest.
pub const MAX_FIXTURE_MANIFEST_BYTES: usize = 32 * 1024;
/// Maximum source files enumerated by one bound fixture manifest.
pub const MAX_FIXTURE_FILES: usize = 32;
/// Maximum evidence references permitted per baseline requirement.
pub const MAX_EVIDENCE_PER_CHECK: usize = 8;
/// Maximum distinct evidence files exposed to the filesystem-aware boundary.
pub const MAX_EVIDENCE_REFERENCES: usize = 15 * MAX_EVIDENCE_PER_CHECK + 2;

const BASELINE_REQUIREMENTS: [AdapterBaselineRequirement; 15] = [
    AdapterBaselineRequirement::FrameworkDetection,
    AdapterBaselineRequirement::SurfaceRootDetection,
    AdapterBaselineRequirement::ComponentIndexing,
    AdapterBaselineRequirement::DesignSystemOwnershipDetection,
    AdapterBaselineRequirement::ImportBoundaryValidation,
    AdapterBaselineRequirement::PresentationBindingGeneration,
    AdapterBaselineRequirement::DevelopmentPreviewOverrideApplication,
    AdapterBaselineRequirement::ComponentInspection,
    AdapterBaselineRequirement::FixturePlanning,
    AdapterBaselineRequirement::ScreenshotPlanning,
    AdapterBaselineRequirement::StaticValidation,
    AdapterBaselineRequirement::NativeOrFrameworkBuildInvocation,
    AdapterBaselineRequirement::GeneratedFileValidation,
    AdapterBaselineRequirement::IdempotentInstallation,
    AdapterBaselineRequirement::SafeFailureWhenUnsupported,
];

/// One required section-14.3 adapter conformance baseline item.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdapterBaselineRequirement {
    /// Framework detection.
    FrameworkDetection,
    /// Surface-root detection.
    SurfaceRootDetection,
    /// Component indexing.
    ComponentIndexing,
    /// Design-system ownership detection.
    DesignSystemOwnershipDetection,
    /// Import-boundary validation.
    ImportBoundaryValidation,
    /// Presentation binding generation.
    PresentationBindingGeneration,
    /// Development preview override application.
    DevelopmentPreviewOverrideApplication,
    /// Component inspection.
    ComponentInspection,
    /// Fixture planning.
    FixturePlanning,
    /// Screenshot planning.
    ScreenshotPlanning,
    /// Static validation.
    StaticValidation,
    /// Native or framework build invocation.
    NativeOrFrameworkBuildInvocation,
    /// Generated-file validation.
    GeneratedFileValidation,
    /// Idempotent installation.
    IdempotentInstallation,
    /// Safe failure when unsupported.
    SafeFailureWhenUnsupported,
}

/// An explicit, non-promotable state for one baseline requirement.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterRequirementStatus {
    /// The authored report binds at least one local evidence file.
    Passed,
    /// The authored report records a finite failure category.
    Failed,
    /// Current implementation cannot support the requirement.
    Unsupported,
    /// The requirement has not run for this scope.
    NotRun,
}

/// Aggregate baseline verdict recorded by a scoped report.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterConformanceVerdict {
    /// All fifteen requirements passed in the report.
    Conformant,
    /// At least one requirement failed or is unsupported.
    NonConformant,
    /// No requirement failed or is unsupported, but at least one did not run.
    Incomplete,
}

impl AdapterConformanceVerdict {
    /// Returns the stable wire value used by the report and inspection result.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Conformant => "conformant",
            Self::NonConformant => "nonConformant",
            Self::Incomplete => "incomplete",
        }
    }
}

/// Closed classification of a report evidence file.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum AdapterConformanceEvidenceKind {
    /// A deterministic adapter-operation receipt.
    #[serde(rename = "operationReceipt")]
    OperationReceipt,
    /// A deterministic safe-refusal receipt.
    #[serde(rename = "negativeOperationReceipt")]
    NegativeOperationReceipt,
    /// A declared generated file.
    #[serde(rename = "generatedArtifact")]
    GeneratedArtifact,
    /// A bounded filesystem snapshot or fixture manifest.
    #[serde(rename = "filesystemSnapshot")]
    FilesystemSnapshot,
    /// A build receipt captured by a future runner.
    #[serde(rename = "buildReceipt")]
    BuildReceipt,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum AdapterConformanceSanitization {
    #[serde(rename = "notRequired")]
    NotRequired,
    #[serde(rename = "sanitized")]
    Sanitized,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum AdapterConformanceSurfaceFamily {
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "native")]
    Native,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum AdapterConformanceExecutionMode {
    #[serde(rename = "static-fixture-evaluation")]
    StaticFixtureEvaluation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AdapterConformanceRunner {
    /// This foundation validates evidence integrity but does not execute adapters.
    #[serde(rename = "not-implemented")]
    NotImplemented,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum AdapterConformanceSideEffects {
    #[serde(rename = "none")]
    None,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
enum AdapterConformanceGapReason {
    #[serde(rename = "not-implemented")]
    NotImplemented,
    #[serde(rename = "requires-runtime")]
    RequiresRuntime,
    #[serde(rename = "requires-browser")]
    RequiresBrowser,
    #[serde(rename = "requires-build-toolchain")]
    RequiresBuildToolchain,
    #[serde(rename = "requires-native-toolchain")]
    RequiresNativeToolchain,
    #[serde(rename = "outside-current-scope")]
    OutsideCurrentScope,
    #[serde(rename = "not-applicable")]
    NotApplicable,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceReport {
    schema_version: String,
    kind: String,
    scope: AdapterConformanceScope,
    adapter: AdapterConformanceAdapter,
    execution: AdapterConformanceExecution,
    baseline_verdict: AdapterConformanceVerdict,
    checks: Vec<AdapterConformanceCheck>,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceScope {
    id: String,
    surface_family: AdapterConformanceSurfaceFamily,
    host_profile: String,
    fixture_manifest: AdapterConformanceFileReference,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceAdapter {
    id: String,
    version: String,
    descriptor_path: String,
    descriptor_sha256: String,
    surface: AdapterConformanceSurface,
    framework: String,
}

/// A first-party surface that a scoped conformance report can bind to a descriptor.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum AdapterConformanceSurface {
    #[serde(rename = "react")]
    React,
    #[serde(rename = "vue")]
    Vue,
    #[serde(rename = "solid")]
    Solid,
    #[serde(rename = "svelte")]
    Svelte,
    #[serde(rename = "reactNative")]
    ReactNative,
    #[serde(rename = "swiftUi")]
    SwiftUi,
    #[serde(rename = "compose")]
    Compose,
    #[serde(rename = "tauri")]
    Tauri,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceExecution {
    mode: AdapterConformanceExecutionMode,
    runner: AdapterConformanceRunner,
    side_effects: AdapterConformanceSideEffects,
    host_scan: bool,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceCheck {
    requirement: AdapterBaselineRequirement,
    status: AdapterRequirementStatus,
    evidence: Vec<AdapterConformanceEvidence>,
    gap_reason: Option<AdapterConformanceGapReason>,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceEvidence {
    kind: AdapterConformanceEvidenceKind,
    path: String,
    sha256: String,
    sanitization: AdapterConformanceSanitization,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceFileReference {
    path: String,
    sha256: String,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceFixtureManifest {
    schema_version: String,
    kind: String,
    id: String,
    surface: AdapterConformanceSurface,
    framework: String,
    host_profile: String,
    fixture_root: String,
    fixture_files: Vec<AdapterConformanceFileReference>,
    source_facts: Vec<AdapterConformanceFixtureSourceFact>,
    adapter_descriptor: String,
    report: String,
    execution: AdapterConformanceFixtureManifestExecution,
}

/// A digest-bound syntactic fact about one declared fixture file.
///
/// The pure validator cannot read source bytes. These facts are therefore only
/// accepted when they bind exactly to a declared file digest; the runtime's
/// secure walker verifies those digest bindings before it exposes a report.
#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceFixtureSourceFact {
    path: String,
    sha256: String,
    syntax: AdapterConformanceFixtureSyntax,
}

/// A closed, bounded lexical signature verified against one digest-bound source file.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum AdapterConformanceFixtureSyntax {
    VitePackage,
    HtmlModuleRoot,
    ReactDomCreateRoot,
    ReactJsxComponent,
    VueSfc,
    SolidJsxComponent,
    SvelteComponent,
    ExpoAppConfig,
    ReactNativeComponent,
    SwiftPackage,
    SwiftUiApp,
    GradleAndroidApp,
    ComposeActivity,
    TauriConfig,
    TauriReactEntry,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdapterConformanceFixtureManifestExecution {
    runner: AdapterConformanceRunner,
    side_effects: AdapterConformanceSideEffects,
    host_scan: bool,
}

/// The minimum file layout that identifies a fixture as belonging to one surface.
///
/// This is deliberately derived from the typed surface enum rather than manifest
/// strings. A report and manifest can agree with each other while still trying
/// to present a web fixture as a native one; the file profile is the independent
/// binding that prevents that relabeling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AdapterConformanceFixtureProfile {
    React,
    Vue,
    Solid,
    Svelte,
    ReactNative,
    SwiftUi,
    Compose,
    Tauri,
}

impl AdapterConformanceFixtureProfile {
    const fn for_surface(surface: AdapterConformanceSurface) -> Self {
        match surface {
            AdapterConformanceSurface::React => Self::React,
            AdapterConformanceSurface::Vue => Self::Vue,
            AdapterConformanceSurface::Solid => Self::Solid,
            AdapterConformanceSurface::Svelte => Self::Svelte,
            AdapterConformanceSurface::ReactNative => Self::ReactNative,
            AdapterConformanceSurface::SwiftUi => Self::SwiftUi,
            AdapterConformanceSurface::Compose => Self::Compose,
            AdapterConformanceSurface::Tauri => Self::Tauri,
        }
    }

    #[allow(clippy::too_many_lines)] // One closed surface/profile table is easier to audit than split rules.
    fn matches(
        self,
        fixture_root: &str,
        framework: &str,
        host_profile: &str,
        paths: &BTreeSet<&str>,
        syntax: &BTreeSet<AdapterConformanceFixtureSyntax>,
    ) -> bool {
        match self {
            Self::React => {
                fixture_root == "fixtures/react-vite-bindings"
                    && framework == "vite"
                    && host_profile == "vite"
                    && has_all_paths(paths, &["index.html", "package.json"])
                    && has_path_with_extension(paths, &[".jsx", ".tsx"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::VitePackage,
                            AdapterConformanceFixtureSyntax::HtmlModuleRoot,
                            AdapterConformanceFixtureSyntax::ReactDomCreateRoot,
                            AdapterConformanceFixtureSyntax::ReactJsxComponent,
                        ],
                    )
            }
            Self::Vue => {
                fixture_root == "fixtures/vue-css-modules"
                    && framework == "vite"
                    && host_profile == "vite"
                    && has_all_paths(paths, &["index.html", "package.json"])
                    && has_path_with_extension(paths, &[".vue"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::VitePackage,
                            AdapterConformanceFixtureSyntax::VueSfc,
                        ],
                    )
            }
            Self::Solid => {
                fixture_root == "fixtures/solid-css-modules"
                    && framework == "vite"
                    && host_profile == "vite"
                    && has_all_paths(paths, &["index.html", "package.json"])
                    && has_path_with_extension(paths, &[".tsx", ".jsx"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::VitePackage,
                            AdapterConformanceFixtureSyntax::SolidJsxComponent,
                        ],
                    )
            }
            Self::Svelte => {
                fixture_root == "fixtures/svelte-css-modules"
                    && framework == "vite"
                    && host_profile == "vite"
                    && has_all_paths(paths, &["package.json"])
                    && has_path_with_extension(paths, &[".svelte"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::VitePackage,
                            AdapterConformanceFixtureSyntax::SvelteComponent,
                        ],
                    )
            }
            Self::ReactNative => {
                fixture_root == "fixtures/react-native-expo"
                    && framework == "expo"
                    && host_profile == "expo"
                    && has_all_paths(paths, &["app.json", "package.json"])
                    && has_path_with_extension(paths, &[".tsx", ".jsx"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::ExpoAppConfig,
                            AdapterConformanceFixtureSyntax::ReactNativeComponent,
                        ],
                    )
            }
            Self::SwiftUi => {
                fixture_root == "fixtures/swiftui"
                    && framework == "swiftpm"
                    && host_profile == "swiftpm"
                    && has_all_paths(paths, &["Package.swift"])
                    && paths.iter().any(|path| {
                        path.starts_with("Sources/")
                            && std::path::Path::new(path)
                                .extension()
                                .is_some_and(|extension| extension.eq_ignore_ascii_case("swift"))
                    })
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::SwiftPackage,
                            AdapterConformanceFixtureSyntax::SwiftUiApp,
                        ],
                    )
            }
            Self::Compose => {
                fixture_root == "fixtures/compose"
                    && framework == "gradle"
                    && host_profile == "gradle"
                    && has_all_paths(
                        paths,
                        &[
                            "settings.gradle.kts",
                            "build.gradle.kts",
                            "app/build.gradle.kts",
                            "app/src/main/AndroidManifest.xml",
                        ],
                    )
                    && has_path_with_extension(paths, &[".kt"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::GradleAndroidApp,
                            AdapterConformanceFixtureSyntax::ComposeActivity,
                        ],
                    )
            }
            Self::Tauri => {
                fixture_root == "fixtures/tauri-react-static"
                    && framework == "tauri"
                    && host_profile == "tauri"
                    && has_all_paths(paths, &["package.json", "src-tauri/tauri.conf.json"])
                    && has_path_with_extension(paths, &[".jsx", ".tsx"])
                    && has_all_syntax(
                        syntax,
                        &[
                            AdapterConformanceFixtureSyntax::TauriConfig,
                            AdapterConformanceFixtureSyntax::TauriReactEntry,
                        ],
                    )
            }
        }
    }
}

/// A safe, bounded reference for a runtime to read after report validation succeeds.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AdapterConformanceEvidenceReference {
    /// Fixed classification of the evidence bytes.
    pub kind: AdapterConformanceEvidenceKind,
    /// Strict repository-relative path, withheld by the runtime inspection output.
    pub path: String,
    /// SHA-256 of exact evidence bytes.
    pub sha256: String,
}

/// Valid-only adapter descriptor facts needed by the filesystem-aware verifier.
///
/// This is not serialized into an inspection result and is unavailable for an
/// invalid report.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterConformanceDescriptorBinding {
    /// Strict repository-relative descriptor path.
    pub path: String,
    /// Adapter identity declared by the report.
    pub adapter_id: String,
    /// Adapter version declared by the report.
    pub adapter_version: String,
    /// First-party surface declared by the report.
    pub surface: AdapterConformanceSurface,
}

/// One fixture-source file whose exact bytes must be read by the runtime.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AdapterConformanceBoundFile {
    /// Strict repository-relative path below the declared fixture root.
    pub path: String,
    /// SHA-256 of exact fixture source bytes.
    pub sha256: String,
}

/// One lexical source signature whose bytes are verified by the filesystem-aware runtime.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AdapterConformanceFixtureSourceFactBinding {
    /// Strict repository-relative fixture-source path.
    pub path: String,
    /// SHA-256 of the exact source bytes.
    pub sha256: String,
    /// Closed lexical signature the exact source bytes must satisfy.
    pub syntax: AdapterConformanceFixtureSyntax,
}

/// Valid-only fixture source binding needed by the filesystem-aware verifier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterConformanceFixtureManifestBinding {
    /// First-party surface whose semantic fixture profile was validated.
    pub surface: AdapterConformanceSurface,
    /// Strict repository-relative root of the exact fixture tree.
    pub fixture_root: String,
    /// Every source file that defines the declared fixture state.
    pub fixture_files: Vec<AdapterConformanceBoundFile>,
    /// Digest-bound lexical signatures that the runtime must independently verify.
    pub source_facts: Vec<AdapterConformanceFixtureSourceFactBinding>,
}

/// Aggregate status counts exposed by the sanitized inspection result.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterConformanceCounts {
    /// Requirements marked passed.
    pub passed: usize,
    /// Requirements marked failed.
    pub failed: usize,
    /// Requirements explicitly unsupported.
    pub unsupported: usize,
    /// Requirements not run for the declared scope.
    pub not_run: usize,
}

/// Safe aggregate projection of one valid report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterConformanceSummary {
    /// The report's exact baseline verdict, distinct from evidence validity.
    pub baseline_verdict: AdapterConformanceVerdict,
    /// V1 always exposes that no conformance runner was executed.
    pub runner: AdapterConformanceRunner,
    /// Fixed counts over the fifteen baseline requirements.
    pub counts: AdapterConformanceCounts,
}

/// Deterministic parsing result for an authored conformance report.
#[derive(Clone, Eq, PartialEq)]
pub struct AdapterConformanceReportValidation {
    validated: Option<AdapterConformanceReport>,
    /// Fixed diagnostics that never include report content, paths, or evidence values.
    pub report: ValidationReport,
}

/// Deterministic parsing result for a fixture manifest bound to a valid report.
#[derive(Clone, Eq, PartialEq)]
pub struct AdapterConformanceFixtureManifestValidation {
    binding: Option<AdapterConformanceFixtureManifestBinding>,
    /// Fixed diagnostics that never include manifest content, paths, or values.
    pub report: ValidationReport,
}

impl AdapterConformanceFixtureManifestValidation {
    /// Returns true only after the manifest and its report binding validate.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.binding.is_some() && self.report.is_valid()
    }

    /// Returns a bounded fixture-file binding only after validation succeeds.
    #[must_use]
    pub fn binding(&self) -> Option<AdapterConformanceFixtureManifestBinding> {
        self.binding.clone().filter(|_| self.report.is_valid())
    }
}

impl fmt::Debug for AdapterConformanceFixtureManifestValidation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AdapterConformanceFixtureManifestValidation")
            .field("is_valid", &self.is_valid())
            .field("has_binding", &self.binding.is_some())
            .field("diagnostic_count", &self.report.diagnostics().len())
            .finish()
    }
}

impl AdapterConformanceReportValidation {
    /// Returns true only after schema and semantic validation succeeds.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.validated.is_some() && self.report.is_valid()
    }

    /// Returns a redacted aggregate only when the report is valid.
    #[must_use]
    pub fn summary(&self) -> Option<AdapterConformanceSummary> {
        let report = self.validated.as_ref()?;
        self.report.is_valid().then(|| report.summary())
    }

    /// Returns exact evidence references only after every report check succeeds.
    #[must_use]
    pub fn evidence_references(&self) -> Option<Vec<AdapterConformanceEvidenceReference>> {
        let report = self.validated.as_ref()?;
        self.report.is_valid().then(|| report.evidence_references())
    }

    /// Returns descriptor facts only after the report is fully valid.
    #[must_use]
    pub fn descriptor_binding(&self) -> Option<AdapterConformanceDescriptorBinding> {
        let report = self.validated.as_ref()?;
        self.report.is_valid().then(|| report.descriptor_binding())
    }

    /// Returns the digest-bound fixture manifest reference only after report validation.
    #[must_use]
    pub fn fixture_manifest_reference(&self) -> Option<AdapterConformanceBoundFile> {
        let report = self.validated.as_ref()?;
        self.report
            .is_valid()
            .then(|| report.fixture_manifest_reference())
    }

    /// Validates one exact fixture manifest against this valid report.
    #[must_use]
    pub fn validate_fixture_manifest_json(
        &self,
        selected_report_path: &str,
        source: &str,
    ) -> AdapterConformanceFixtureManifestValidation {
        let Some(report) = self.validated.as_ref() else {
            return invalid_fixture_manifest(
                "JACQUES-ADAPTER-CONFORMANCE-201",
                "Adapter conformance fixture manifest requires a valid bound report.",
            );
        };
        if !self.report.is_valid() || !is_adapter_conformance_report_path(selected_report_path) {
            return invalid_fixture_manifest(
                "JACQUES-ADAPTER-CONFORMANCE-201",
                "Adapter conformance fixture manifest requires a valid bound report.",
            );
        }
        validate_fixture_manifest(report, selected_report_path, source)
    }
}

impl fmt::Debug for AdapterConformanceReportValidation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AdapterConformanceReportValidation")
            .field("is_valid", &self.is_valid())
            .field("has_report", &self.validated.is_some())
            .field("diagnostic_count", &self.report.diagnostics().len())
            .finish()
    }
}

impl AdapterConformanceReport {
    fn summary(&self) -> AdapterConformanceSummary {
        let mut counts = AdapterConformanceCounts {
            passed: 0,
            failed: 0,
            unsupported: 0,
            not_run: 0,
        };
        for check in &self.checks {
            match check.status {
                AdapterRequirementStatus::Passed => counts.passed += 1,
                AdapterRequirementStatus::Failed => counts.failed += 1,
                AdapterRequirementStatus::Unsupported => counts.unsupported += 1,
                AdapterRequirementStatus::NotRun => counts.not_run += 1,
            }
        }
        AdapterConformanceSummary {
            baseline_verdict: self.baseline_verdict,
            runner: self.execution.runner,
            counts,
        }
    }

    fn evidence_references(&self) -> Vec<AdapterConformanceEvidenceReference> {
        let mut references = BTreeMap::new();
        insert_reference(
            &mut references,
            AdapterConformanceEvidenceKind::FilesystemSnapshot,
            &self.scope.fixture_manifest.path,
            &self.scope.fixture_manifest.sha256,
        );
        insert_reference(
            &mut references,
            AdapterConformanceEvidenceKind::FilesystemSnapshot,
            &self.adapter.descriptor_path,
            &self.adapter.descriptor_sha256,
        );
        for check in &self.checks {
            for evidence in &check.evidence {
                insert_reference(
                    &mut references,
                    evidence.kind,
                    &evidence.path,
                    &evidence.sha256,
                );
            }
        }
        references.into_values().collect()
    }

    fn descriptor_binding(&self) -> AdapterConformanceDescriptorBinding {
        AdapterConformanceDescriptorBinding {
            path: self.adapter.descriptor_path.clone(),
            adapter_id: self.adapter.id.clone(),
            adapter_version: self.adapter.version.clone(),
            surface: self.adapter.surface,
        }
    }

    fn fixture_manifest_reference(&self) -> AdapterConformanceBoundFile {
        AdapterConformanceBoundFile {
            path: self.scope.fixture_manifest.path.clone(),
            sha256: self.scope.fixture_manifest.sha256.clone(),
        }
    }

    fn fixture_manifest_binding(
        manifest: &AdapterConformanceFixtureManifest,
    ) -> AdapterConformanceFixtureManifestBinding {
        AdapterConformanceFixtureManifestBinding {
            surface: manifest.surface,
            fixture_root: manifest.fixture_root.clone(),
            fixture_files: manifest
                .fixture_files
                .iter()
                .map(|file| AdapterConformanceBoundFile {
                    path: file.path.clone(),
                    sha256: file.sha256.clone(),
                })
                .collect(),
            source_facts: manifest
                .source_facts
                .iter()
                .map(|fact| AdapterConformanceFixtureSourceFactBinding {
                    path: fact.path.clone(),
                    sha256: fact.sha256.clone(),
                    syntax: fact.syntax,
                })
                .collect(),
        }
    }
}

fn insert_reference(
    references: &mut BTreeMap<String, AdapterConformanceEvidenceReference>,
    kind: AdapterConformanceEvidenceKind,
    path: &str,
    sha256: &str,
) {
    references
        .entry(path.to_owned())
        .or_insert_with(|| AdapterConformanceEvidenceReference {
            kind,
            path: path.to_owned(),
            sha256: sha256.to_owned(),
        });
}

/// Validates a closed, bounded adapter-conformance report without filesystem access.
#[must_use]
pub fn validate_adapter_conformance_report_json(
    source: &str,
) -> AdapterConformanceReportValidation {
    if source.is_empty() || source.len() > MAX_REPORT_BYTES || !source.is_ascii() {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-001",
            "Adapter conformance report must be a bounded ASCII JSON document.",
        );
    }
    if serde_json::from_str::<DuplicateFreeJson>(source).is_err() {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-001",
            "Adapter conformance report must be duplicate-free JSON.",
        );
    }
    let Ok(raw) = serde_json::from_str::<Value>(source) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-001",
            "Adapter conformance report must be duplicate-free JSON.",
        );
    };
    if !raw.is_object() {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-002",
            "Adapter conformance report root must be an object.",
        );
    }

    let mut diagnostics = Vec::new();
    if !schema_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-003",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        ));
    }
    let report = if let Ok(report) = serde_json::from_value::<AdapterConformanceReport>(raw) {
        Some(report)
    } else {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-003",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        ));
        None
    };
    if let Some(report) = &report {
        validate_semantics(report, &mut diagnostics);
    }

    let validation_report = ValidationReport::new(diagnostics);
    AdapterConformanceReportValidation {
        validated: validation_report.is_valid().then_some(report).flatten(),
        report: validation_report,
    }
}

/// Returns whether a caller-supplied report path is a strict JSON repository path.
#[must_use]
pub fn is_adapter_conformance_report_path(value: &str) -> bool {
    validate_asset_intake_path(value) && has_json_extension(value)
}

fn schema_valid(candidate: &Value) -> bool {
    let schema = serde_json::from_str::<Value>(REPORT_SCHEMA)
        .expect("checked-in adapter conformance schema must be JSON");
    jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in adapter conformance schema must compile")
        .is_valid(candidate)
}

fn fixture_manifest_schema_valid(candidate: &Value) -> bool {
    let schema = serde_json::from_str::<Value>(FIXTURE_MANIFEST_SCHEMA)
        .expect("checked-in adapter conformance fixture manifest schema must be JSON");
    jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in adapter conformance fixture manifest schema must compile")
        .is_valid(candidate)
}

fn validate_fixture_manifest(
    report: &AdapterConformanceReport,
    selected_report_path: &str,
    source: &str,
) -> AdapterConformanceFixtureManifestValidation {
    if source.is_empty() || source.len() > MAX_FIXTURE_MANIFEST_BYTES || !source.is_ascii() {
        return invalid_fixture_manifest(
            "JACQUES-ADAPTER-CONFORMANCE-201",
            "Adapter conformance fixture manifest must be a bounded ASCII JSON document.",
        );
    }
    if serde_json::from_str::<DuplicateFreeJson>(source).is_err() {
        return invalid_fixture_manifest(
            "JACQUES-ADAPTER-CONFORMANCE-201",
            "Adapter conformance fixture manifest must be duplicate-free JSON.",
        );
    }
    let Ok(raw) = serde_json::from_str::<Value>(source) else {
        return invalid_fixture_manifest(
            "JACQUES-ADAPTER-CONFORMANCE-201",
            "Adapter conformance fixture manifest must be duplicate-free JSON.",
        );
    };
    if !raw.is_object() {
        return invalid_fixture_manifest(
            "JACQUES-ADAPTER-CONFORMANCE-202",
            "Adapter conformance fixture manifest root must be an object.",
        );
    }

    let mut diagnostics = Vec::new();
    if !fixture_manifest_schema_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-203",
            "Adapter conformance fixture manifest does not satisfy the closed v1 contract.",
        ));
    }
    let manifest =
        if let Ok(manifest) = serde_json::from_value::<AdapterConformanceFixtureManifest>(raw) {
            Some(manifest)
        } else {
            diagnostics.push(diagnostic(
                "JACQUES-ADAPTER-CONFORMANCE-203",
                "Adapter conformance fixture manifest does not satisfy the closed v1 contract.",
            ));
            None
        };
    if let Some(manifest) = &manifest {
        validate_fixture_manifest_semantics(
            report,
            selected_report_path,
            manifest,
            &mut diagnostics,
        );
    }

    let validation_report = ValidationReport::new(diagnostics);
    AdapterConformanceFixtureManifestValidation {
        binding: validation_report
            .is_valid()
            .then(|| {
                manifest
                    .as_ref()
                    .map(AdapterConformanceReport::fixture_manifest_binding)
            })
            .flatten(),
        report: validation_report,
    }
}

fn validate_fixture_manifest_semantics(
    report: &AdapterConformanceReport,
    selected_report_path: &str,
    manifest: &AdapterConformanceFixtureManifest,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if manifest.schema_version != ADAPTER_CONFORMANCE_FIXTURE_MANIFEST_SCHEMA_VERSION
        || manifest.kind != ADAPTER_CONFORMANCE_FIXTURE_MANIFEST_KIND
        || !is_identifier(&manifest.id)
        || !is_identifier(&manifest.framework)
        || !is_identifier(&manifest.host_profile)
        || !validate_asset_intake_path(&manifest.fixture_root)
        || !is_adapter_conformance_report_path(&manifest.report)
        || !is_adapter_conformance_report_path(selected_report_path)
        || !validate_asset_intake_path(&manifest.adapter_descriptor)
        || !has_json_extension(&manifest.adapter_descriptor)
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-204",
            "Adapter conformance fixture manifest contains invalid fixed metadata or references.",
        ));
    }
    if manifest.id != report.scope.id
        || manifest.surface != report.adapter.surface
        || manifest.framework != report.adapter.framework
        || manifest.host_profile != report.scope.host_profile
        || manifest.adapter_descriptor != report.adapter.descriptor_path
        || manifest.report != selected_report_path
        || manifest.execution.runner != AdapterConformanceRunner::NotImplemented
        || manifest.execution.side_effects != AdapterConformanceSideEffects::None
        || manifest.execution.host_scan
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-205",
            "Adapter conformance fixture manifest does not match its bound report scope.",
        ));
    }
    if manifest.fixture_files.len() > MAX_FIXTURE_FILES {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-206",
            "Adapter conformance fixture manifest exceeds the fixed fixture-file bound.",
        ));
    }

    let fixture_prefix = format!("{}/", manifest.fixture_root);
    let mut paths = BTreeSet::new();
    let mut previous_path: Option<&str> = None;
    for file in &manifest.fixture_files {
        if !is_safe_reference(&file.path, &file.sha256)
            || !file.path.starts_with(&fixture_prefix)
            || !paths.insert(file.path.as_str())
            || previous_path.is_some_and(|previous| previous >= file.path.as_str())
        {
            diagnostics.push(diagnostic(
                "JACQUES-ADAPTER-CONFORMANCE-207",
                "Adapter conformance fixture manifest contains an unsafe, duplicate, unordered, or out-of-root fixture file.",
            ));
        }
        previous_path = Some(&file.path);
    }

    let fixture_paths = manifest
        .fixture_files
        .iter()
        .filter_map(|file| file.path.strip_prefix(&fixture_prefix))
        .collect();
    let fixture_digests = manifest
        .fixture_files
        .iter()
        .map(|file| (file.path.as_str(), file.sha256.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut syntax = BTreeSet::new();
    let mut source_facts = BTreeSet::new();
    let mut previous_fact: Option<(&str, AdapterConformanceFixtureSyntax)> = None;
    for fact in &manifest.source_facts {
        if !is_safe_reference(&fact.path, &fact.sha256)
            || fixture_digests.get(fact.path.as_str()) != Some(&fact.sha256.as_str())
            || !source_facts.insert((fact.path.as_str(), fact.syntax))
            || previous_fact.is_some_and(|previous| previous >= (fact.path.as_str(), fact.syntax))
        {
            diagnostics.push(diagnostic(
                "JACQUES-ADAPTER-CONFORMANCE-209",
                "Adapter conformance fixture manifest contains an invalid or unbound source syntax fact.",
            ));
        }
        syntax.insert(fact.syntax);
        previous_fact = Some((fact.path.as_str(), fact.syntax));
    }
    let profile = AdapterConformanceFixtureProfile::for_surface(manifest.surface);
    if !profile.matches(
        &manifest.fixture_root,
        &manifest.framework,
        &manifest.host_profile,
        &fixture_paths,
        &syntax,
    ) {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-208",
            "Adapter conformance fixture manifest does not match the declared surface fixture profile.",
        ));
    }
}

fn has_all_paths(paths: &BTreeSet<&str>, required: &[&str]) -> bool {
    required.iter().all(|path| paths.contains(path))
}

fn has_path_with_extension(paths: &BTreeSet<&str>, extensions: &[&str]) -> bool {
    paths
        .iter()
        .any(|path| extensions.iter().any(|extension| path.ends_with(extension)))
}

fn has_all_syntax(
    syntax: &BTreeSet<AdapterConformanceFixtureSyntax>,
    required: &[AdapterConformanceFixtureSyntax],
) -> bool {
    required.iter().all(|signature| syntax.contains(signature))
}

/// Verifies one closed lexical source signature against the exact bounded bytes named by a fact.
///
/// This is a deterministic content classification, not a build, parser, or conformance result.
/// It exists so an authored fixture manifest cannot assert a foreign surface merely by inventing
/// a filename and a digest-bound syntax label.
#[must_use]
pub fn adapter_conformance_fixture_syntax_matches_bytes(
    syntax: AdapterConformanceFixtureSyntax,
    bytes: &[u8],
) -> bool {
    let Ok(source) = std::str::from_utf8(bytes) else {
        return false;
    };
    match syntax {
        AdapterConformanceFixtureSyntax::VitePackage => {
            package_has_script_and_dependency(bytes, "vite", "vite")
        }
        AdapterConformanceFixtureSyntax::HtmlModuleRoot => {
            source.contains("<div id=\"root\"")
                && source.contains("<script type=\"module\"")
                && source.contains("src=\"/src/")
        }
        AdapterConformanceFixtureSyntax::ReactDomCreateRoot => {
            source.contains("react-dom/client") && source.contains("createRoot(")
        }
        AdapterConformanceFixtureSyntax::ReactJsxComponent => {
            contains_any(source, &["from 'react'", "from \"react\""])
                && source.contains("export ")
                && source.contains('<')
        }
        AdapterConformanceFixtureSyntax::VueSfc => {
            source.contains("<template")
                && (source.contains("<script setup") || source.contains("export default"))
        }
        AdapterConformanceFixtureSyntax::SolidJsxComponent => {
            source.contains("solid-js")
                && (source.contains("render(") || source.contains("createSignal("))
        }
        AdapterConformanceFixtureSyntax::SvelteComponent => {
            source.contains("<script")
                && (source.contains("$:")
                    || source.contains("export let")
                    || source.contains("<svelte:")
                    // Svelte 5 runes replace the legacy reactive and prop forms.
                    || source.contains("$state(")
                    || source.contains("$props(" )
                    || source.contains("$props<"))
        }
        AdapterConformanceFixtureSyntax::ExpoAppConfig => json_has_object_key(bytes, "expo"),
        AdapterConformanceFixtureSyntax::ReactNativeComponent => {
            contains_any(source, &["from 'react-native'", "from \"react-native\""])
                && (source.contains("<View") || source.contains("StyleSheet"))
        }
        AdapterConformanceFixtureSyntax::SwiftPackage => {
            source.contains("// swift-tools-version:")
                && source.contains("Package(")
                && source.contains(".library(")
        }
        AdapterConformanceFixtureSyntax::SwiftUiApp => {
            source.contains("import SwiftUI")
                && (source.contains(": View") || source.contains("@main"))
        }
        AdapterConformanceFixtureSyntax::GradleAndroidApp => {
            source.contains("com.android.application")
                && source.contains("android {")
                && source.contains("kotlin")
        }
        AdapterConformanceFixtureSyntax::ComposeActivity => {
            source.contains("androidx.compose")
                && (source.contains("setContent") || source.contains("@Composable"))
        }
        AdapterConformanceFixtureSyntax::TauriConfig => {
            let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
                return false;
            };
            value.get("productName").and_then(Value::as_str).is_some() && value.get("app").is_some()
        }
        AdapterConformanceFixtureSyntax::TauriReactEntry => {
            source.contains("@tauri-apps/") && source.contains("from ")
        }
    }
}

fn package_has_script_and_dependency(bytes: &[u8], script_marker: &str, dependency: &str) -> bool {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    let script_matches = value
        .get("scripts")
        .and_then(Value::as_object)
        .and_then(|scripts| scripts.get("build"))
        .and_then(Value::as_str)
        .is_some_and(|script| script.split_whitespace().any(|word| word == script_marker));
    let has_dependency = ["dependencies", "devDependencies"]
        .into_iter()
        .filter_map(|field| value.get(field))
        .filter_map(Value::as_object)
        .any(|dependencies| dependencies.contains_key(dependency));
    script_matches && has_dependency
}

fn json_has_object_key(bytes: &[u8], key: &str) -> bool {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|value| value.get(key).cloned())
        .is_some_and(|value| value.is_object())
}

fn contains_any(source: &str, markers: &[&str]) -> bool {
    markers.iter().any(|marker| source.contains(marker))
}

#[allow(clippy::too_many_lines)] // The closed fifteen-item status semantics are easiest to audit in one place.
fn validate_semantics(report: &AdapterConformanceReport, diagnostics: &mut Vec<Diagnostic>) {
    if report.schema_version != ADAPTER_CONFORMANCE_REPORT_SCHEMA_VERSION
        || report.kind != ADAPTER_CONFORMANCE_REPORT_KIND
        || !is_identifier(&report.scope.id)
        || !is_identifier(&report.scope.host_profile)
        || !is_identifier(&report.adapter.framework)
        || !is_adapter_id(&report.adapter.id)
        || !is_semver(&report.adapter.version)
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-004",
            "Adapter conformance report contains invalid fixed scope or adapter metadata.",
        ));
    }

    if !is_safe_reference(
        &report.scope.fixture_manifest.path,
        &report.scope.fixture_manifest.sha256,
    ) || !is_safe_reference(
        &report.adapter.descriptor_path,
        &report.adapter.descriptor_sha256,
    ) || !has_json_extension(&report.adapter.descriptor_path)
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-005",
            "Adapter conformance report contains an unsafe or invalid bound reference.",
        ));
    }

    if !adapter_matches_scope(report.adapter.surface, report.scope.surface_family)
        || !adapter_id_matches_surface(&report.adapter.id, report.adapter.surface)
        || report.execution.mode != AdapterConformanceExecutionMode::StaticFixtureEvaluation
        || report.execution.runner != AdapterConformanceRunner::NotImplemented
        || report.execution.side_effects != AdapterConformanceSideEffects::None
        || report.execution.host_scan
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-006",
            "Adapter conformance report declares an unsupported v1 execution scope.",
        ));
    }

    if report.baseline_verdict == AdapterConformanceVerdict::Conformant {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-014",
            "A static v1 evidence report cannot declare an adapter conformant without an execution runner.",
        ));
    }

    if report.checks.len() != BASELINE_REQUIREMENTS.len()
        || report
            .checks
            .iter()
            .map(|check| check.requirement)
            .ne(BASELINE_REQUIREMENTS)
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-007",
            "Adapter conformance report must contain the canonical fifteen baseline requirements.",
        ));
    }

    let mut references = BTreeMap::<String, String>::new();
    validate_reference_conflict(
        &mut references,
        &report.scope.fixture_manifest.path,
        &report.scope.fixture_manifest.sha256,
        diagnostics,
    );
    validate_reference_conflict(
        &mut references,
        &report.adapter.descriptor_path,
        &report.adapter.descriptor_sha256,
        diagnostics,
    );

    let mut counts = AdapterConformanceCounts {
        passed: 0,
        failed: 0,
        unsupported: 0,
        not_run: 0,
    };
    for check in &report.checks {
        if check.evidence.len() > MAX_EVIDENCE_PER_CHECK {
            diagnostics.push(diagnostic(
                "JACQUES-ADAPTER-CONFORMANCE-008",
                "Adapter conformance report exceeds the fixed evidence bound for a requirement.",
            ));
        }
        match check.status {
            AdapterRequirementStatus::Passed => {
                counts.passed += 1;
                if check.evidence.is_empty() || check.gap_reason.is_some() {
                    diagnostics.push(diagnostic(
                        "JACQUES-ADAPTER-CONFORMANCE-009",
                        "Passed adapter conformance requirements require evidence and no gap reason.",
                    ));
                }
            }
            AdapterRequirementStatus::Failed => {
                counts.failed += 1;
                if !check.evidence.is_empty() || check.gap_reason.is_none() {
                    diagnostics.push(diagnostic(
                        "JACQUES-ADAPTER-CONFORMANCE-009",
                        "Non-passed adapter conformance requirements require a finite gap reason only.",
                    ));
                }
            }
            AdapterRequirementStatus::Unsupported => {
                counts.unsupported += 1;
                if !check.evidence.is_empty() || check.gap_reason.is_none() {
                    diagnostics.push(diagnostic(
                        "JACQUES-ADAPTER-CONFORMANCE-009",
                        "Non-passed adapter conformance requirements require a finite gap reason only.",
                    ));
                }
            }
            AdapterRequirementStatus::NotRun => {
                counts.not_run += 1;
                if !check.evidence.is_empty() || check.gap_reason.is_none() {
                    diagnostics.push(diagnostic(
                        "JACQUES-ADAPTER-CONFORMANCE-009",
                        "Non-passed adapter conformance requirements require a finite gap reason only.",
                    ));
                }
            }
        }
        for evidence in &check.evidence {
            if !is_safe_reference(&evidence.path, &evidence.sha256) {
                diagnostics.push(diagnostic(
                    "JACQUES-ADAPTER-CONFORMANCE-010",
                    "Adapter conformance report contains an unsafe or invalid evidence reference.",
                ));
            }
            if evidence.kind != AdapterConformanceEvidenceKind::FilesystemSnapshot
                || evidence.sanitization != AdapterConformanceSanitization::NotRequired
            {
                diagnostics.push(diagnostic(
                    "JACQUES-ADAPTER-CONFORMANCE-015",
                    "Static v1 evidence permits only unsanitized local filesystem snapshots.",
                ));
            }
            validate_reference_conflict(
                &mut references,
                &evidence.path,
                &evidence.sha256,
                diagnostics,
            );
        }
    }
    if references.len() > MAX_EVIDENCE_REFERENCES {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-011",
            "Adapter conformance report exceeds the fixed distinct-evidence bound.",
        ));
    }

    let expected_verdict = if counts.failed > 0 || counts.unsupported > 0 {
        AdapterConformanceVerdict::NonConformant
    } else if counts.not_run > 0 {
        AdapterConformanceVerdict::Incomplete
    } else {
        AdapterConformanceVerdict::Conformant
    };
    if report.baseline_verdict != expected_verdict {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-012",
            "Adapter conformance baseline verdict does not match its requirement states.",
        ));
    }
}

fn validate_reference_conflict(
    references: &mut BTreeMap<String, String>,
    path: &str,
    sha256: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(existing) = references.insert(path.to_owned(), sha256.to_owned())
        && existing != sha256
    {
        diagnostics.push(diagnostic(
            "JACQUES-ADAPTER-CONFORMANCE-013",
            "Adapter conformance report binds one evidence path to conflicting digests.",
        ));
    }
}

fn is_safe_reference(path: &str, sha256: &str) -> bool {
    validate_asset_intake_path(path) && is_sha256_digest(sha256)
}

fn has_json_extension(value: &str) -> bool {
    value
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension == "json")
}

fn adapter_matches_scope(
    surface: AdapterConformanceSurface,
    family: AdapterConformanceSurfaceFamily,
) -> bool {
    matches!(
        (surface, family),
        (
            AdapterConformanceSurface::React
                | AdapterConformanceSurface::Vue
                | AdapterConformanceSurface::Solid
                | AdapterConformanceSurface::Svelte,
            AdapterConformanceSurfaceFamily::Web
        ) | (
            AdapterConformanceSurface::Tauri,
            AdapterConformanceSurfaceFamily::Desktop
        ) | (
            AdapterConformanceSurface::ReactNative
                | AdapterConformanceSurface::SwiftUi
                | AdapterConformanceSurface::Compose,
            AdapterConformanceSurfaceFamily::Native
        )
    )
}

fn adapter_id_matches_surface(id: &str, surface: AdapterConformanceSurface) -> bool {
    let expected = match surface {
        AdapterConformanceSurface::React => "jacques/react",
        AdapterConformanceSurface::Vue => "jacques/vue",
        AdapterConformanceSurface::Solid => "jacques/solid",
        AdapterConformanceSurface::Svelte => "jacques/svelte",
        AdapterConformanceSurface::ReactNative => "jacques/react-native",
        AdapterConformanceSurface::SwiftUi => "jacques/swiftui",
        AdapterConformanceSurface::Compose => "jacques/compose",
        AdapterConformanceSurface::Tauri => "jacques/tauri",
    };
    id == expected
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

fn is_adapter_id(value: &str) -> bool {
    let Some((namespace, name)) = value.split_once('/') else {
        return false;
    };
    !name.contains('/') && is_identifier(namespace) && is_identifier(name)
}

fn is_semver(value: &str) -> bool {
    let (core, _) = value.split_once(['-', '+']).unwrap_or((value, ""));
    let mut parts = core.split('.');
    parts.clone().count() == 3
        && parts.all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}

fn invalid(code: &str, message: &str) -> AdapterConformanceReportValidation {
    AdapterConformanceReportValidation {
        validated: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn invalid_fixture_manifest(
    code: &str,
    message: &str,
) -> AdapterConformanceFixtureManifestValidation {
    AdapterConformanceFixtureManifestValidation {
        binding: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

struct DuplicateFreeJson;

impl<'de> Deserialize<'de> for DuplicateFreeJson {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(DuplicateFreeJsonVisitor)
    }
}

struct DuplicateFreeJsonVisitor;

impl<'de> Visitor<'de> for DuplicateFreeJsonVisitor {
    type Value = DuplicateFreeJson;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON without duplicate object keys")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_i64<E>(self, _value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_u64<E>(self, _value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_f64<E>(self, _value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_string<E>(self, _value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while sequence.next_element::<DuplicateFreeJson>()?.is_some() {}
        Ok(DuplicateFreeJson)
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate JSON object key"));
            }
            map.next_value::<DuplicateFreeJson>()?;
        }
        Ok(DuplicateFreeJson)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str =
        include_str!("../../../fixtures/adapter-conformance/v1/react-vite-report.json");
    const FIXTURE_MANIFEST: &str =
        include_str!("../../../fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json");

    fn report_value() -> Value {
        serde_json::from_str(REPORT).expect("checked-in conformance report JSON")
    }

    fn serialized(value: &Value) -> String {
        serde_json::to_string(value).expect("test report serializes")
    }

    fn fixture_manifest_value() -> Value {
        serde_json::from_str(FIXTURE_MANIFEST).expect("checked-in fixture manifest JSON")
    }

    fn make_all_pass() -> Value {
        let mut value = report_value();
        let evidence = value["checks"][0]["evidence"][0].clone();
        let checks = value["checks"].as_array_mut().expect("checks array");
        for check in checks {
            check["status"] = Value::String("passed".to_owned());
            check["evidence"] = Value::Array(vec![evidence.clone()]);
            check
                .as_object_mut()
                .expect("check object")
                .remove("gapReason");
        }
        value["baselineVerdict"] = Value::String("conformant".to_owned());
        value
    }

    #[test]
    fn schema_is_meta_valid_and_checked_in_static_report_is_valid_but_nonconformant() {
        let schema: Value = serde_json::from_str(REPORT_SCHEMA).expect("report schema JSON");
        jsonschema::draft202012::meta::validate(&schema).expect("report schema meta-valid");
        let validator = jsonschema::draft202012::options()
            .build(&schema)
            .expect("report schema compiles");
        assert!(validator.is_valid(&report_value()));

        let validation = validate_adapter_conformance_report_json(REPORT);
        assert!(
            validation.is_valid(),
            "{:?}",
            validation.report.diagnostics()
        );
        let summary = validation.summary().expect("redacted summary");
        assert_eq!(
            summary.baseline_verdict,
            AdapterConformanceVerdict::NonConformant
        );
        assert_eq!(summary.runner, AdapterConformanceRunner::NotImplemented);
        assert_eq!(
            summary.counts,
            AdapterConformanceCounts {
                passed: 10,
                failed: 0,
                unsupported: 5,
                not_run: 0,
            }
        );
        let references = validation.evidence_references().expect("references");
        assert_eq!(references.len(), 2);
        assert!(references.iter().any(|reference| {
            reference.path == "fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json"
        }));
        assert!(references.iter().any(|reference| {
            reference.path == "fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json"
        }));
        let encoded = serde_json::to_string(&summary).expect("summary serializes");
        assert!(!encoded.contains("fixtures/"));
        assert!(!encoded.contains("jacques/react"));
    }

    #[test]
    fn fixture_manifest_is_schema_valid_and_transitively_binds_the_report_scope() {
        let schema: Value =
            serde_json::from_str(FIXTURE_MANIFEST_SCHEMA).expect("fixture manifest schema JSON");
        jsonschema::draft202012::meta::validate(&schema).expect("fixture manifest meta-valid");
        let validator = jsonschema::draft202012::options()
            .build(&schema)
            .expect("fixture manifest schema compiles");
        assert!(validator.is_valid(&fixture_manifest_value()));

        let report_validation = validate_adapter_conformance_report_json(REPORT);
        assert!(report_validation.is_valid());
        let manifest_validation = report_validation.validate_fixture_manifest_json(
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            FIXTURE_MANIFEST,
        );
        assert!(
            manifest_validation.is_valid(),
            "{:?}",
            manifest_validation.report.diagnostics()
        );
        let binding = manifest_validation.binding().expect("fixture binding");
        assert_eq!(binding.fixture_root, "fixtures/react-vite-bindings");
        assert_eq!(binding.fixture_files.len(), 15);
        assert_eq!(
            binding.fixture_files[0].path,
            "fixtures/react-vite-bindings/index.html"
        );
    }

    #[test]
    fn rejects_fixture_manifest_scope_or_tree_escapes_without_reflection() {
        let report_validation = validate_adapter_conformance_report_json(REPORT);
        assert!(report_validation.is_valid());
        let mut hostile = fixture_manifest_value();
        hostile["id"] = Value::String("secret-fixture".to_owned());
        hostile["fixtureFiles"][0]["path"] = Value::String("outside/private.txt".to_owned());
        let hostile_source = serialized(&hostile);
        let validation = report_validation.validate_fixture_manifest_json(
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            &hostile_source,
        );
        assert!(!validation.is_valid());
        assert!(validation.binding().is_none());
        let debug = format!("{validation:?}");
        assert!(!debug.contains("secret-fixture"));
        assert!(!debug.contains("private.txt"));
    }

    #[test]
    fn requires_digest_bound_surface_syntax_facts_and_matching_host_profile() {
        let report_validation = validate_adapter_conformance_report_json(REPORT);
        assert!(report_validation.is_valid());

        let mut missing_react_semantics = fixture_manifest_value();
        missing_react_semantics["sourceFacts"] = Value::Array(vec![
            missing_react_semantics["sourceFacts"][0].clone(),
            missing_react_semantics["sourceFacts"][1].clone(),
            missing_react_semantics["sourceFacts"][2].clone(),
        ]);
        let validation = report_validation.validate_fixture_manifest_json(
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            &serialized(&missing_react_semantics),
        );
        assert!(!validation.is_valid());
        assert!(
            validation
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-208")
        );

        let mut unbound_fact = fixture_manifest_value();
        unbound_fact["sourceFacts"][0]["sha256"] =
            Value::String(format!("sha256:{}", "0".repeat(64)));
        let validation = report_validation.validate_fixture_manifest_json(
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            &serialized(&unbound_fact),
        );
        assert!(!validation.is_valid());
        assert!(
            validation
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-209")
        );

        let mut host_mismatch = report_value();
        host_mismatch["scope"]["hostProfile"] = Value::String("other-host".to_owned());
        let host_validation = validate_adapter_conformance_report_json(&serialized(&host_mismatch));
        assert!(host_validation.is_valid());
        let validation = host_validation.validate_fixture_manifest_json(
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            FIXTURE_MANIFEST,
        );
        assert!(!validation.is_valid());
        assert!(
            validation
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-205")
        );
    }

    #[test]
    fn rejects_conformant_static_evidence_and_preserves_incomplete_work() {
        let all_pass = make_all_pass();
        assert!(!schema_valid(&all_pass));
        let all_pass_validation = validate_adapter_conformance_report_json(&serialized(&all_pass));
        assert!(!all_pass_validation.is_valid());
        assert!(all_pass_validation.summary().is_none());
        assert!(
            all_pass_validation
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-014")
        );

        let mut incomplete = all_pass;
        incomplete["baselineVerdict"] = Value::String("incomplete".to_owned());
        let first = incomplete["checks"][0]
            .as_object_mut()
            .expect("first check object");
        first.insert("status".to_owned(), Value::String("notRun".to_owned()));
        first.insert("evidence".to_owned(), Value::Array(Vec::new()));
        first.insert(
            "gapReason".to_owned(),
            Value::String("requires-browser".to_owned()),
        );
        assert!(
            schema_valid(&incomplete),
            "{:?}",
            schema_errors(&incomplete)
        );
        let incomplete_validation =
            validate_adapter_conformance_report_json(&serialized(&incomplete));
        assert!(
            incomplete_validation.is_valid(),
            "{:?}",
            incomplete_validation.report.diagnostics()
        );
        let summary = incomplete_validation.summary().expect("summary");
        assert_eq!(
            summary.baseline_verdict,
            AdapterConformanceVerdict::Incomplete
        );
        assert_eq!(summary.counts.not_run, 1);
        assert_eq!(summary.counts.passed, 14);
    }

    #[test]
    fn represents_native_adapter_envelopes_but_refuses_the_react_fixture_binding() {
        for (id, surface, framework) in [
            ("jacques/react-native", "reactNative", "expo"),
            ("jacques/swiftui", "swiftUi", "swiftpm"),
            ("jacques/compose", "compose", "gradle"),
        ] {
            let mut native = report_value();
            native["scope"]["id"] = Value::String("native-static".to_owned());
            native["scope"]["surfaceFamily"] = Value::String("native".to_owned());
            native["scope"]["hostProfile"] = Value::String(framework.to_owned());
            native["adapter"]["id"] = Value::String(id.to_owned());
            native["adapter"]["surface"] = Value::String(surface.to_owned());
            native["adapter"]["framework"] = Value::String(framework.to_owned());

            assert!(schema_valid(&native), "{:?}", schema_errors(&native));
            let validation = validate_adapter_conformance_report_json(&serialized(&native));
            assert!(
                validation.is_valid(),
                "{surface}: {:?}",
                validation.report.diagnostics()
            );
            assert_eq!(
                validation
                    .summary()
                    .expect("native envelope summary")
                    .baseline_verdict,
                AdapterConformanceVerdict::NonConformant
            );
            let fixture_binding = validation.validate_fixture_manifest_json(
                "fixtures/adapter-conformance/v1/react-vite-report.json",
                FIXTURE_MANIFEST,
            );
            assert!(
                !fixture_binding.is_valid(),
                "a React fixture must not authenticate {surface}"
            );
            assert!(fixture_binding.binding().is_none());
        }
    }

    #[test]
    fn rejects_relabelled_react_fixture_profiles_for_native_reports_and_manifests() {
        for (id, surface, framework) in [
            ("jacques/react-native", "reactNative", "expo"),
            ("jacques/swiftui", "swiftUi", "swiftpm"),
            ("jacques/compose", "compose", "gradle"),
        ] {
            let mut native_report = report_value();
            native_report["scope"]["id"] = Value::String("native-static".to_owned());
            native_report["scope"]["surfaceFamily"] = Value::String("native".to_owned());
            native_report["scope"]["hostProfile"] = Value::String(framework.to_owned());
            native_report["adapter"]["id"] = Value::String(id.to_owned());
            native_report["adapter"]["surface"] = Value::String(surface.to_owned());
            native_report["adapter"]["framework"] = Value::String(framework.to_owned());
            let report_validation =
                validate_adapter_conformance_report_json(&serialized(&native_report));
            assert!(
                report_validation.is_valid(),
                "{surface}: {:?}",
                report_validation.report.diagnostics()
            );

            let mut relabelled_manifest = fixture_manifest_value();
            relabelled_manifest["id"] = Value::String("native-static".to_owned());
            relabelled_manifest["surface"] = Value::String(surface.to_owned());
            relabelled_manifest["framework"] = Value::String(framework.to_owned());
            assert!(
                fixture_manifest_schema_valid(&relabelled_manifest),
                "{surface}: {:?}",
                schema_errors(&relabelled_manifest)
            );

            let fixture_binding = report_validation.validate_fixture_manifest_json(
                "fixtures/adapter-conformance/v1/react-vite-report.json",
                &serialized(&relabelled_manifest),
            );
            assert!(
                !fixture_binding.is_valid(),
                "a relabelled React fixture must not authenticate {surface}"
            );
            assert!(fixture_binding.binding().is_none());
            assert!(
                fixture_binding
                    .report
                    .diagnostics()
                    .iter()
                    .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-208")
            );
        }
    }

    #[test]
    fn rejects_wrong_verdict_paths_conflicting_evidence_and_duplicate_json_without_reflection() {
        let mut wrong_verdict = report_value();
        wrong_verdict["baselineVerdict"] = Value::String("conformant".to_owned());
        let validation = validate_adapter_conformance_report_json(&serialized(&wrong_verdict));
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());

        let mut unsafe_path = report_value();
        unsafe_path["checks"][0]["evidence"][0]["path"] =
            Value::String("../private.txt".to_owned());
        let validation = validate_adapter_conformance_report_json(&serialized(&unsafe_path));
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());

        let mut fabricated_sanitization = report_value();
        fabricated_sanitization["checks"][0]["evidence"][0]["sanitization"] =
            Value::String("sanitized".to_owned());
        let validation =
            validate_adapter_conformance_report_json(&serialized(&fabricated_sanitization));
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());

        let mut conflict = report_value();
        conflict["checks"][1]["evidence"][0]["sha256"] =
            Value::String(format!("sha256:{}", "b".repeat(64)));
        let validation = validate_adapter_conformance_report_json(&serialized(&conflict));
        assert!(!validation.is_valid());
        assert!(
            validation
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == "JACQUES-ADAPTER-CONFORMANCE-013")
        );

        let duplicate = REPORT.replacen(
            "\"kind\": \"jacques-adapter-conformance-report\",",
            "\"kind\": \"jacques-adapter-conformance-report\",\"kind\":\"private-capture\",",
            1,
        );
        let validation = validate_adapter_conformance_report_json(&duplicate);
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());
        let debug = format!("{validation:?}");
        assert!(!debug.contains("private-capture"));
        assert!(!debug.contains("react-vite"));
    }

    #[test]
    fn rejects_noncanonical_requirement_order_and_oversized_evidence() {
        let mut wrong_order = report_value();
        let checks = wrong_order["checks"].as_array_mut().expect("checks array");
        checks.swap(0, 1);
        let validation = validate_adapter_conformance_report_json(&serialized(&wrong_order));
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());

        let mut oversized = report_value();
        let evidence = oversized["checks"][0]["evidence"][0].clone();
        oversized["checks"][0]["evidence"] = Value::Array(vec![evidence; 9]);
        let validation = validate_adapter_conformance_report_json(&serialized(&oversized));
        assert!(!validation.is_valid());
        assert!(validation.summary().is_none());
    }

    fn schema_errors(value: &Value) -> Vec<String> {
        let schema: Value = serde_json::from_str(REPORT_SCHEMA).expect("report schema JSON");
        jsonschema::draft202012::options()
            .build(&schema)
            .expect("report schema compiles")
            .iter_errors(value)
            .map(|error| error.to_string())
            .collect()
    }
}
