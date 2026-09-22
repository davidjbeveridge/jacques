//! Read-only verification for one scoped adapter-conformance evidence report.
//!
//! This route verifies only an explicitly selected report and its digest-bound
//! local evidence. It does not run adapters, builds, browsers, native tools,
//! or a conformance runner, and it never promotes an authored nonconformant
//! report into a passing release result.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jacques_adapter_api::{AdapterDescriptor, SurfaceFamily, validate_descriptor};
use jacques_adapter_conformance::{
    AdapterConformanceDescriptorBinding, AdapterConformanceSummary, AdapterConformanceSurface,
    MAX_EVIDENCE_REFERENCES, MAX_FIXTURE_FILES, MAX_REPORT_BYTES,
    adapter_conformance_fixture_syntax_matches_bytes, is_adapter_conformance_report_path,
    validate_adapter_conformance_report_json,
};
use jacques_core::content_digest;
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::Serialize;

use crate::{ReadOnlyWorkspace, ReadOnlyWorkspaceRelativeFileTree};

const INSPECTION_SCHEMA_VERSION: &str = "jacques-adapter-conformance-inspection/v1";
const INSPECTION_KIND: &str = "jacques-adapter-conformance-inspection";
const MAX_EVIDENCE_BYTES: usize = 1024 * 1024;
const MAX_FIXTURE_TREE_DEPTH: usize = 8;
const MAX_FIXTURE_TREE_BYTES: usize = 4 * 1024 * 1024;

/// Deterministic status for one adapter-conformance evidence inspection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AdapterConformanceInspectionOutcome {
    /// The report and every named evidence file are structurally valid and digest-bound.
    Valid,
    /// No report digest, scope, identity, or evidence metadata is trustworthy.
    Invalid,
}

/// Fixed resource limits for this read-only evidence-inspection route.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterConformanceInspectionLimits {
    /// Maximum report bytes read through the no-follow boundary.
    pub report_bytes: usize,
    /// Maximum distinct report-bound evidence files read.
    pub evidence_files: usize,
    /// Maximum bytes read for one evidence file.
    pub evidence_bytes: usize,
    /// Maximum regular files allowed in the exact declared fixture tree.
    pub fixture_tree_files: usize,
    /// Maximum descendant-directory depth allowed in the fixture tree.
    pub fixture_tree_depth: usize,
    /// Maximum aggregate regular-file bytes allowed in the fixture tree.
    pub fixture_tree_bytes: usize,
}

impl AdapterConformanceInspectionLimits {
    const fn fixed() -> Self {
        Self {
            report_bytes: MAX_REPORT_BYTES,
            evidence_files: MAX_EVIDENCE_REFERENCES,
            evidence_bytes: MAX_EVIDENCE_BYTES,
            fixture_tree_files: MAX_FIXTURE_FILES,
            fixture_tree_depth: MAX_FIXTURE_TREE_DEPTH,
            fixture_tree_bytes: MAX_FIXTURE_TREE_BYTES,
        }
    }
}

/// Sanitized inspection result for one scoped adapter-conformance report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterConformanceInspection {
    /// Fixed result schema identity.
    pub schema_version: String,
    /// Fixed result kind.
    pub kind: String,
    /// Valid means evidence integrity, not adapter conformance.
    pub outcome: AdapterConformanceInspectionOutcome,
    /// Exact inspected report digest, returned only after successful verification.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_digest: Option<String>,
    /// Sanitized baseline verdict and counts, returned only after success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<AdapterConformanceSummary>,
    /// Fixed route bounds available for both valid and invalid outcomes.
    pub limits: AdapterConformanceInspectionLimits,
    /// Fixed diagnostics with no report source, paths, identities, or evidence values.
    pub report: ValidationReport,
}

impl AdapterConformanceInspection {
    /// Returns true only when every result field is validly bound.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.outcome == AdapterConformanceInspectionOutcome::Valid
            && self.report_digest.is_some()
            && self.summary.is_some()
            && self.report.is_valid()
    }
}

/// Inspects one explicit report and every distinct digest-bound local evidence file.
///
/// The report path and all internally declared evidence paths are opened under
/// the same pinned no-follow workspace root. No manifest, adapter installation,
/// toolchain, network source, parent process, or ambient workspace state is read.
#[must_use]
#[allow(clippy::too_many_lines)] // The read/verify sequence stays linear for boundary auditability.
pub fn inspect_adapter_conformance(
    workspace_root: &Path,
    report_path: &str,
) -> AdapterConformanceInspection {
    if !is_adapter_conformance_report_path(report_path) {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-101",
            "Adapter conformance inspection requires a strict repository-relative JSON report path.",
        );
    }
    let Ok(root) = ReadOnlyWorkspace::open(workspace_root) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-102",
            "Adapter conformance workspace is unavailable through the no-follow read-only boundary.",
        );
    };
    let Ok(report_bytes) = root.read_relative_bytes(report_path, MAX_REPORT_BYTES) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-103",
            "Adapter conformance report is missing, unsafe, non-regular, or exceeds the fixed limit.",
        );
    };
    let Ok(report_source) = std::str::from_utf8(&report_bytes) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report must be a bounded ASCII JSON document.",
        );
    };
    let validation = validate_adapter_conformance_report_json(report_source);
    if !validation.is_valid() {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        );
    }
    let Some(references) = validation.evidence_references() else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        );
    };
    if references.len() > MAX_EVIDENCE_REFERENCES {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-105",
            "Adapter conformance report exceeds the fixed distinct-evidence bound.",
        );
    }
    let Some(descriptor_binding) = validation.descriptor_binding() else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        );
    };
    let Some(fixture_manifest_reference) = validation.fixture_manifest_reference() else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        );
    };
    let mut descriptor_bytes = None;
    let mut fixture_manifest_bytes = None;
    let mut bound_files = BTreeMap::new();
    for reference in references {
        let Ok(evidence) = root.read_relative_bytes(&reference.path, MAX_EVIDENCE_BYTES) else {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-105",
                "Declared adapter conformance evidence is missing, unsafe, non-regular, or exceeds the fixed limit.",
            );
        };
        if content_digest(&evidence) != reference.sha256 {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-106",
                "Declared adapter conformance evidence digest does not match the exact inspected bytes.",
            );
        }
        if reference.path == descriptor_binding.path {
            descriptor_bytes = Some(evidence.clone());
        }
        if reference.path == fixture_manifest_reference.path {
            fixture_manifest_bytes = Some(evidence);
        }
        bound_files.insert(reference.path, reference.sha256);
    }
    let Some(descriptor_bytes) = descriptor_bytes else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-107",
            "Bound adapter descriptor is unavailable or does not match the reported adapter scope.",
        );
    };
    let Ok(descriptor) = serde_json::from_slice::<AdapterDescriptor>(&descriptor_bytes) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-107",
            "Bound adapter descriptor is unavailable or does not match the reported adapter scope.",
        );
    };
    if !descriptor_matches_binding(&descriptor, &descriptor_binding) {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-107",
            "Bound adapter descriptor is unavailable or does not match the reported adapter scope.",
        );
    }
    let Some(fixture_manifest_bytes) = fixture_manifest_bytes else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-108",
            "Bound adapter fixture manifest is unavailable or does not match the reported scope.",
        );
    };
    let Ok(fixture_manifest_source) = std::str::from_utf8(&fixture_manifest_bytes) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-108",
            "Bound adapter fixture manifest is unavailable or does not match the reported scope.",
        );
    };
    let fixture_manifest_validation =
        validation.validate_fixture_manifest_json(report_path, fixture_manifest_source);
    let Some(fixture_manifest_binding) = fixture_manifest_validation.binding() else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-108",
            "Bound adapter fixture manifest is unavailable or does not match the reported scope.",
        );
    };
    let fixture_surface = fixture_manifest_binding.surface;
    let fixture_root = fixture_manifest_binding.fixture_root.clone();
    let declared_fixture_paths = fixture_manifest_binding
        .fixture_files
        .iter()
        .map(|fixture_file| fixture_file.path.clone())
        .collect::<BTreeSet<_>>();
    let Ok(fixture_tree) = root.snapshot_relative_regular_files(
        &fixture_root,
        MAX_FIXTURE_FILES,
        MAX_FIXTURE_TREE_DEPTH,
        MAX_FIXTURE_TREE_BYTES,
        MAX_EVIDENCE_BYTES,
    ) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-110",
            "Bound adapter fixture tree is unavailable, unsafe, or exceeds the fixed completeness limits.",
        );
    };
    if fixture_tree
        .files
        .iter()
        .map(|fixture_file| fixture_file.path.clone())
        .collect::<BTreeSet<_>>()
        != declared_fixture_paths
    {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-110",
            "Bound adapter fixture tree does not exactly match the declared fixture source set.",
        );
    }
    let fixture_root_identity = fixture_tree.root_identity;
    let fixture_snapshot_digests = fixture_tree_digests(&fixture_tree);
    let mut snapshot_files = fixture_tree
        .files
        .into_iter()
        .map(|fixture_file| (fixture_file.path, fixture_file.bytes))
        .collect::<BTreeMap<_, _>>();
    for source_fact in &fixture_manifest_binding.source_facts {
        let Some(source_bytes) = snapshot_files.get(&source_fact.path) else {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-111",
                "Bound adapter fixture syntax evidence is unavailable from the exact inspected tree.",
            );
        };
        if content_digest(source_bytes) != source_fact.sha256
            || !adapter_conformance_fixture_syntax_matches_bytes(source_fact.syntax, source_bytes)
        {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-111",
                "Bound adapter fixture syntax evidence does not match its exact inspected source bytes.",
            );
        }
    }
    if fixture_tree_has_incompatible_surface_marker(fixture_surface, &snapshot_files) {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-111",
            "Bound adapter fixture tree contains source markers incompatible with its declared surface.",
        );
    }
    for fixture_file in fixture_manifest_binding.fixture_files {
        if bound_files
            .get(&fixture_file.path)
            .is_some_and(|existing_digest| existing_digest != &fixture_file.sha256)
        {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-108",
                "Bound adapter fixture manifest is unavailable or does not match the reported scope.",
            );
        }
        if !bound_files.contains_key(&fixture_file.path)
            && bound_files.len() >= MAX_EVIDENCE_REFERENCES
        {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-105",
                "Adapter conformance report exceeds the fixed distinct-evidence bound.",
            );
        }
        let Some(fixture_bytes) = snapshot_files.remove(&fixture_file.path) else {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-109",
                "Declared adapter fixture source is missing from the exact inspected fixture tree.",
            );
        };
        if content_digest(&fixture_bytes) != fixture_file.sha256 {
            return invalid(
                "JACQUES-ADAPTER-CONFORMANCE-109",
                "Declared adapter fixture source digest does not match the exact inspected bytes.",
            );
        }
        bound_files.insert(fixture_file.path, fixture_file.sha256);
    }
    let Ok(verification_snapshot) = root.snapshot_relative_regular_files(
        &fixture_root,
        MAX_FIXTURE_FILES,
        MAX_FIXTURE_TREE_DEPTH,
        MAX_FIXTURE_TREE_BYTES,
        MAX_EVIDENCE_BYTES,
    ) else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-110",
            "Bound adapter fixture tree is unavailable, unsafe, or exceeds the fixed completeness limits.",
        );
    };
    if !fixture_tree_matches_captured_snapshot(
        fixture_root_identity,
        &fixture_snapshot_digests,
        &verification_snapshot,
    ) {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-110",
            "Bound adapter fixture tree changed while its exact source snapshot was being verified.",
        );
    }
    if root
        .relative_directory_matches_identity(&fixture_root, fixture_root_identity)
        .ok()
        != Some(true)
    {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-110",
            "Bound adapter fixture tree changed while its exact source snapshot was being verified.",
        );
    }
    let Some(summary) = validation.summary() else {
        return invalid(
            "JACQUES-ADAPTER-CONFORMANCE-104",
            "Adapter conformance report does not satisfy the closed v1 contract.",
        );
    };

    AdapterConformanceInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: AdapterConformanceInspectionOutcome::Valid,
        report_digest: Some(content_digest(&report_bytes)),
        summary: Some(summary),
        limits: AdapterConformanceInspectionLimits::fixed(),
        report: ValidationReport::new(Vec::new()),
    }
}

fn fixture_tree_digests(tree: &ReadOnlyWorkspaceRelativeFileTree) -> BTreeMap<String, String> {
    tree.files
        .iter()
        .map(|fixture_file| {
            (
                fixture_file.path.clone(),
                content_digest(&fixture_file.bytes),
            )
        })
        .collect()
}

fn fixture_tree_matches_captured_snapshot(
    expected_root_identity: (u64, u64),
    expected_digests: &BTreeMap<String, String>,
    actual: &ReadOnlyWorkspaceRelativeFileTree,
) -> bool {
    actual.root_identity == expected_root_identity
        && fixture_tree_digests(actual) == *expected_digests
}

fn descriptor_matches_binding(
    descriptor: &AdapterDescriptor,
    binding: &AdapterConformanceDescriptorBinding,
) -> bool {
    validate_descriptor(descriptor).is_ok()
        && descriptor.adapter.id == binding.adapter_id
        && descriptor.adapter.version == binding.adapter_version
        && descriptor
            .surfaces
            .contains(&descriptor_surface(binding.surface))
}

fn fixture_tree_has_incompatible_surface_marker(
    surface: AdapterConformanceSurface,
    files: &BTreeMap<String, Vec<u8>>,
) -> bool {
    files.iter().any(|(path, bytes)| {
        let source = std::str::from_utf8(bytes).unwrap_or_default();
        match surface {
            AdapterConformanceSurface::React | AdapterConformanceSurface::Tauri => {
                has_extension(path, &["swift", "kt"])
                    || source.contains("react-native")
                    || source.contains("androidx.compose")
                    || source.contains("import SwiftUI")
            }
            AdapterConformanceSurface::Vue
            | AdapterConformanceSurface::Solid
            | AdapterConformanceSurface::Svelte => {
                source.contains("react-dom/client")
                    || source.contains("react-native")
                    || source.contains("androidx.compose")
                    || source.contains("import SwiftUI")
            }
            AdapterConformanceSurface::ReactNative => {
                has_extension(path, &["swift", "kt", "html"])
                    || source.contains("react-dom/client")
                    || source.contains("\"vite\"")
                    || source.contains("'vite'")
                    || source.contains("androidx.compose")
                    || source.contains("import SwiftUI")
            }
            AdapterConformanceSurface::SwiftUi => {
                has_extension(path, &["jsx", "tsx", "html"])
                    || source.contains("react-dom")
                    || source.contains("react-native")
                    || source.contains("androidx.compose")
                    || source.contains("\"vite\"")
                    || source.contains("'vite'")
            }
            AdapterConformanceSurface::Compose => {
                has_extension(path, &["jsx", "tsx", "html"])
                    || source.contains("react-dom")
                    || source.contains("react-native")
                    || source.contains("import SwiftUI")
                    || source.contains("\"vite\"")
                    || source.contains("'vite'")
            }
        }
    })
}

fn has_extension(path: &str, extensions: &[&str]) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

const fn descriptor_surface(surface: AdapterConformanceSurface) -> SurfaceFamily {
    match surface {
        AdapterConformanceSurface::React => SurfaceFamily::React,
        AdapterConformanceSurface::Vue => SurfaceFamily::Vue,
        AdapterConformanceSurface::Solid => SurfaceFamily::Solid,
        AdapterConformanceSurface::Svelte => SurfaceFamily::Svelte,
        AdapterConformanceSurface::ReactNative => SurfaceFamily::ReactNative,
        AdapterConformanceSurface::SwiftUi => SurfaceFamily::SwiftUi,
        AdapterConformanceSurface::Compose => SurfaceFamily::Compose,
        AdapterConformanceSurface::Tauri => SurfaceFamily::Tauri,
    }
}

fn invalid(code: &str, message: &str) -> AdapterConformanceInspection {
    AdapterConformanceInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: AdapterConformanceInspectionOutcome::Invalid,
        report_digest: None,
        summary: None,
        limits: AdapterConformanceInspectionLimits::fixed(),
        report: ValidationReport::new(vec![Diagnostic::new(code, Severity::Error, message, None)]),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[cfg(unix)]
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        AdapterConformanceSurface, fixture_tree_digests,
        fixture_tree_has_incompatible_surface_marker, fixture_tree_matches_captured_snapshot,
    };
    #[cfg(unix)]
    use crate::ReadOnlyWorkspace;

    const INDEX: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/index.html");
    const PACKAGE: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/package.json");
    const APP: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/src/App.jsx");
    const MAIN: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/src/main.jsx");
    #[cfg(unix)]
    static TEMPORARY_DIRECTORY_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn rejects_a_react_tree_padded_with_native_markers_for_every_native_surface() {
        let react_tree = BTreeMap::from([
            (
                "fixtures/react-vite-bindings/index.html".to_owned(),
                INDEX.to_vec(),
            ),
            (
                "fixtures/react-vite-bindings/package.json".to_owned(),
                PACKAGE.to_vec(),
            ),
            (
                "fixtures/react-vite-bindings/src/App.jsx".to_owned(),
                APP.to_vec(),
            ),
            (
                "fixtures/react-vite-bindings/src/main.jsx".to_owned(),
                MAIN.to_vec(),
            ),
        ]);
        assert!(!fixture_tree_has_incompatible_surface_marker(
            AdapterConformanceSurface::React,
            &react_tree,
        ));
        for surface in [
            AdapterConformanceSurface::ReactNative,
            AdapterConformanceSurface::SwiftUi,
            AdapterConformanceSurface::Compose,
        ] {
            assert!(
                fixture_tree_has_incompatible_surface_marker(surface, &react_tree),
                "a padded React tree must not authenticate {surface:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_same_root_fixture_mutation_between_descriptor_captures() {
        let root = temporary_directory("adapter-conformance-same-root-mutation");
        let fixture_root = root.join("fixtures/captured");
        fs::create_dir_all(&fixture_root).expect("fixture root should create");
        fs::write(fixture_root.join("declared.txt"), "before\n")
            .expect("fixture source should write");
        let reader = ReadOnlyWorkspace::open(&root).expect("reader should open workspace");
        let captured = reader
            .snapshot_relative_regular_files("fixtures/captured", 4, 4, 1024, 1024)
            .expect("first capture should succeed");
        let expected_digests = fixture_tree_digests(&captured);

        fs::write(fixture_root.join("undeclared.txt"), "after\n")
            .expect("same-root mutation should write");
        let verification = reader
            .snapshot_relative_regular_files("fixtures/captured", 4, 4, 1024, 1024)
            .expect("second capture should succeed");

        assert_eq!(captured.root_identity, verification.root_identity);
        assert!(!fixture_tree_matches_captured_snapshot(
            captured.root_identity,
            &expected_digests,
            &verification,
        ));
        fs::remove_dir_all(root).expect("temporary workspace should remove");
    }

    #[cfg(unix)]
    fn temporary_directory(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("jacques-{label}-{nonce}-{sequence}"))
    }
}
