//! Descriptor-safe four-way drift inspection.
//!
//! This route is deliberately read-only. It consumes only the manifest-pinned
//! binding, the manifest-pinned lockfile, and bounded no-follow workspace reads.
//! It does not regenerate a lockfile, run an adapter, normalize inputs, or write
//! a receipt.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jacques_core::{
    FourWayDriftArtifact, FourWayDriftBinding, FourWayDriftDigestObservation, FourWayDriftReport,
    FourWayDriftState, FourWayDriftSubject, build_four_way_drift_report, content_digest,
    design_frontmatter_digest, parse_canonical_lockfile_json, validate_four_way_drift_binding_yaml,
    validate_manifest_yaml,
};
use jacques_types::{Diagnostic, JacquesLockfile, JacquesManifest, LOCKFILE_KIND, Severity};

use crate::{LOCKFILE_FILE_NAME, MANIFEST_FILE_NAME, ReadOnlyWorkspace};

const INPUT_MAX_BYTES: usize = 16 * 1024 * 1024;
const GENERATED_MAXIMUM_FILES: usize = 256;
const GENERATED_MAXIMUM_DEPTH: usize = 16;
const GENERATED_MAXIMUM_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const GENERATED_MAXIMUM_FILE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug)]
struct LockfileFacts {
    workspace_id: String,
    manifest_digest: String,
    registry: FourWayDriftDigestObservation,
    brand: FourWayDriftDigestObservation,
}

/// Inspects four-way drift through an already-pinned read-only workspace.
///
/// # Errors
///
/// Returns a concise refusal before producing a report when the manifest,
/// binding descriptor, or lockfile cannot establish the expectations that the
/// report would need. Once those authoritative inputs are valid, individual
/// missing, malformed, or unsafe artifacts are represented as unavailable
/// report entries instead of being treated as clean.
pub fn inspect_workspace_four_way_drift(
    workspace: &ReadOnlyWorkspace,
) -> Result<FourWayDriftReport, String> {
    let manifest_source = workspace
        .read_relative_utf8(MANIFEST_FILE_NAME, INPUT_MAX_BYTES)
        .map_err(|_| "four-way drift inspection requires a readable jacques.yaml".to_owned())?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Err("four-way drift inspection requires a valid jacques.yaml".to_owned());
    }
    let manifest = manifest_validation
        .manifest
        .ok_or("four-way drift inspection requires a valid jacques.yaml")?;
    let binding_reference = manifest.design.drift_binding.as_ref().ok_or_else(|| {
        "four-way drift inspection requires design.driftBinding in jacques.yaml".to_owned()
    })?;
    let binding_source = workspace
        .read_relative_utf8(&binding_reference.path, INPUT_MAX_BYTES)
        .map_err(|_| "the manifest-pinned four-way drift binding is unavailable".to_owned())?;
    if content_digest(binding_source.as_bytes()) != binding_reference.sha256 {
        return Err("the four-way drift binding digest does not match jacques.yaml".to_owned());
    }
    let binding_validation = validate_four_way_drift_binding_yaml(&binding_source);
    if !binding_validation.is_valid() {
        return Err("the manifest-pinned four-way drift binding is invalid".to_owned());
    }
    let binding = binding_validation
        .binding
        .ok_or("the manifest-pinned four-way drift binding is invalid")?;
    if binding.workspace_id != manifest.id {
        return Err(
            "the four-way drift binding workspaceId does not match jacques.yaml".to_owned(),
        );
    }

    let lock_source = workspace
        .read_relative_utf8(LOCKFILE_FILE_NAME, INPUT_MAX_BYTES)
        .map_err(|_| {
            "four-way drift inspection requires a readable jacques.lock.json".to_owned()
        })?;
    let lockfile = parse_canonical_lockfile_json(&lock_source).map_err(|_| {
        "four-way drift inspection requires a canonical jacques.lock.json".to_owned()
    })?;
    let facts = lockfile_facts(&lockfile)?;
    validate_authoritative_inputs(&manifest, &manifest_source, &binding, &facts)?;

    let mut entries = Vec::new();
    let mut diagnostics = Vec::new();
    inspect_design_frontmatter(
        workspace,
        &binding.design_frontmatter.path,
        &binding.design_frontmatter.sha256,
        &mut entries,
        &mut diagnostics,
    );
    inspect_lock_bound_input(
        workspace,
        FourWayDriftSubject::PresentationRegistry,
        &facts.registry,
        &mut entries,
        &mut diagnostics,
    );
    inspect_lock_bound_input(
        workspace,
        FourWayDriftSubject::BrandContract,
        &facts.brand,
        &mut entries,
        &mut diagnostics,
    );
    inspect_generated_outputs(
        workspace,
        &manifest,
        &binding,
        &mut entries,
        &mut diagnostics,
    );

    build_four_way_drift_report(
        manifest.id,
        &binding.generated_platform_outputs,
        entries,
        diagnostics,
    )
    .map_err(|_| {
        "four-way drift inspection could not retain complete, schema-conformant evidence".to_owned()
    })
}

/// Opens a workspace through the no-follow boundary and inspects four-way drift.
///
/// # Errors
///
/// Returns the same authority or safe-workspace refusal as
/// [`inspect_workspace_four_way_drift`].
pub fn inspect_workspace_four_way_drift_at_path(root: &Path) -> Result<FourWayDriftReport, String> {
    let workspace = ReadOnlyWorkspace::open(root)?;
    inspect_workspace_four_way_drift(&workspace)
}

fn lockfile_facts(lockfile: &JacquesLockfile) -> Result<LockfileFacts, String> {
    let (kind, workspace, registry, brand) = match lockfile {
        JacquesLockfile::V1_0(lockfile) => (
            lockfile.kind.as_str(),
            &lockfile.workspace,
            lockfile.presentation_registry.as_ref(),
            lockfile.brand_snapshot.as_ref(),
        ),
        JacquesLockfile::V1_1(lockfile) => (
            lockfile.kind.as_str(),
            &lockfile.workspace,
            lockfile.presentation_registry.as_ref(),
            lockfile.brand_snapshot.as_ref(),
        ),
    };
    if kind != LOCKFILE_KIND {
        return Err("four-way drift inspection requires a JACQUES lockfile kind".to_owned());
    }
    let registry = registry.ok_or_else(|| {
        "four-way drift inspection requires a lockfile presentationRegistry binding".to_owned()
    })?;
    let brand = brand.ok_or_else(|| {
        "four-way drift inspection requires a lockfile brandSnapshot binding".to_owned()
    })?;
    let registry_digest = lockfile_digest(&registry.digest).ok_or_else(|| {
        "four-way drift inspection requires a valid lockfile presentationRegistry digest".to_owned()
    })?;
    let brand_digest = lockfile_digest(&brand.hash).ok_or_else(|| {
        "four-way drift inspection requires a valid lockfile brandSnapshot hash".to_owned()
    })?;
    Ok(LockfileFacts {
        workspace_id: workspace.id.clone(),
        manifest_digest: workspace.manifest_digest.clone(),
        registry: FourWayDriftDigestObservation {
            path: registry.path.clone(),
            sha256: registry_digest,
        },
        brand: FourWayDriftDigestObservation {
            path: brand.path.clone(),
            sha256: brand_digest,
        },
    })
}

fn validate_authoritative_inputs(
    manifest: &JacquesManifest,
    manifest_source: &str,
    binding: &FourWayDriftBinding,
    facts: &LockfileFacts,
) -> Result<(), String> {
    if manifest.schema_version != "1.1"
        || facts.workspace_id != manifest.id
        || facts.manifest_digest != strip_digest_prefix(&content_digest(manifest_source.as_bytes()))
    {
        return Err("jacques.lock.json does not bind the current jacques.yaml".to_owned());
    }
    if manifest.design.registry.as_deref() != Some(facts.registry.path.as_str())
        || manifest.design.brand_snapshot.as_deref() != Some(facts.brand.path.as_str())
    {
        return Err(
            "jacques.lock.json does not bind the manifest-declared registry and brand paths"
                .to_owned(),
        );
    }
    if !manifest
        .design
        .entry_points
        .iter()
        .any(|path| path == &binding.design_frontmatter.path)
    {
        return Err(
            "the four-way drift binding DESIGN path is not a manifest entry point".to_owned(),
        );
    }
    if manifest.generated.is_empty() {
        return Err(
            "four-way drift inspection requires at least one manifest-generated root".to_owned(),
        );
    }

    let mut covered_roots = BTreeSet::new();
    for output in &binding.generated_platform_outputs {
        let surface = manifest
            .surfaces
            .iter()
            .find(|surface| surface.id == output.surface_id)
            .ok_or_else(|| {
                "the four-way drift binding names an undeclared generated-output surface".to_owned()
            })?;
        if surface.adapter.id != output.adapter_id
            || surface.adapter.version != output.adapter_version
        {
            return Err(
                "the four-way drift binding adapter does not match its manifest surface".to_owned(),
            );
        }
        let root = manifest
            .generated
            .iter()
            .find(|root| {
                root.owner == output.surface_id && strict_descendant(&output.path, &root.path)
            })
            .ok_or_else(|| {
                "the four-way drift binding output is outside its manifest-generated root"
                    .to_owned()
            })?;
        covered_roots.insert(root.path.as_str());
    }
    if covered_roots.len() != manifest.generated.len()
        || manifest
            .generated
            .iter()
            .any(|root| !covered_roots.contains(root.path.as_str()))
    {
        return Err(
            "the four-way drift binding must cover every manifest-generated root".to_owned(),
        );
    }
    Ok(())
}

fn inspect_design_frontmatter(
    workspace: &ReadOnlyWorkspace,
    path: &str,
    expected_sha256: &str,
    entries: &mut Vec<FourWayDriftArtifact>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let expected = observation(path, expected_sha256);
    let Ok(source) = workspace.read_relative_utf8(path, INPUT_MAX_BYTES) else {
        unavailable(
            entries,
            diagnostics,
            FourWayDriftSubject::DesignFrontmatter,
            None,
            None,
            None,
            Some(expected),
            "Declared DESIGN.md input is missing, unsafe, non-regular, or unreadable.",
            "JACQUES-DRIFT-101",
        );
        return;
    };
    let observed_sha256 = match design_frontmatter_digest(&source) {
        Ok(Some(digest)) => digest,
        Ok(None) => {
            unavailable(
                entries,
                diagnostics,
                FourWayDriftSubject::DesignFrontmatter,
                None,
                None,
                None,
                Some(expected),
                "Declared DESIGN.md has no leading YAML frontmatter.",
                "JACQUES-DRIFT-101",
            );
            return;
        }
        Err(_) => {
            unavailable(
                entries,
                diagnostics,
                FourWayDriftSubject::DesignFrontmatter,
                None,
                None,
                None,
                Some(expected),
                "Declared DESIGN.md frontmatter is malformed or unsupported.",
                "JACQUES-DRIFT-101",
            );
            return;
        }
    };
    observe(
        entries,
        diagnostics,
        FourWayDriftSubject::DesignFrontmatter,
        None,
        None,
        None,
        expected,
        observation(path, &observed_sha256),
        "JACQUES-DRIFT-102",
    );
}

fn inspect_lock_bound_input(
    workspace: &ReadOnlyWorkspace,
    subject: FourWayDriftSubject,
    expected: &FourWayDriftDigestObservation,
    entries: &mut Vec<FourWayDriftArtifact>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Ok(bytes) = workspace.read_relative_bytes(&expected.path, INPUT_MAX_BYTES) else {
        unavailable(
            entries,
            diagnostics,
            subject,
            None,
            None,
            None,
            Some(expected.clone()),
            "Lockfile-bound input is missing, unsafe, non-regular, or unreadable.",
            match subject {
                FourWayDriftSubject::PresentationRegistry => "JACQUES-DRIFT-103",
                FourWayDriftSubject::BrandContract => "JACQUES-DRIFT-104",
                _ => unreachable!("only registry and brand use this helper"),
            },
        );
        return;
    };
    observe(
        entries,
        diagnostics,
        subject,
        None,
        None,
        None,
        expected.clone(),
        observation(&expected.path, &content_digest(&bytes)),
        match subject {
            FourWayDriftSubject::PresentationRegistry => "JACQUES-DRIFT-105",
            FourWayDriftSubject::BrandContract => "JACQUES-DRIFT-106",
            _ => unreachable!("only registry and brand use this helper"),
        },
    );
}

#[allow(clippy::too_many_lines)] // The complete expected-vs-observed generated-root comparison is intentionally linear for auditability.
fn inspect_generated_outputs(
    workspace: &ReadOnlyWorkspace,
    manifest: &JacquesManifest,
    binding: &FourWayDriftBinding,
    entries: &mut Vec<FourWayDriftArtifact>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let expected_paths = binding
        .generated_platform_outputs
        .iter()
        .map(|output| output.path.as_str())
        .collect::<BTreeSet<_>>();

    for root in &manifest.generated {
        let declared = binding
            .generated_platform_outputs
            .iter()
            .filter(|output| strict_descendant(&output.path, &root.path))
            .collect::<Vec<_>>();
        let Some(surface) = manifest
            .surfaces
            .iter()
            .find(|surface| surface.id == root.owner)
        else {
            for output in declared {
                unavailable(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    Some(observation(&output.path, &output.sha256)),
                    "Manifest-generated root has no declared owner surface.",
                    "JACQUES-DRIFT-107",
                );
            }
            continue;
        };
        let snapshot = workspace.snapshot_relative_regular_files(
            &root.path,
            GENERATED_MAXIMUM_FILES,
            GENERATED_MAXIMUM_DEPTH,
            GENERATED_MAXIMUM_TOTAL_BYTES,
            GENERATED_MAXIMUM_FILE_BYTES,
        );
        let Ok(tree) = snapshot else {
            for output in declared {
                unavailable(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    Some(observation(&output.path, &output.sha256)),
                    "Manifest-generated root is missing, unsafe, contains an unsupported entry, or exceeds fixed inspection limits.",
                    "JACQUES-DRIFT-107",
                );
            }
            continue;
        };
        let verification_snapshot = workspace.snapshot_relative_regular_files(
            &root.path,
            GENERATED_MAXIMUM_FILES,
            GENERATED_MAXIMUM_DEPTH,
            GENERATED_MAXIMUM_TOTAL_BYTES,
            GENERATED_MAXIMUM_FILE_BYTES,
        );
        let Ok(verification_tree) = verification_snapshot else {
            for output in declared {
                unavailable(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    Some(observation(&output.path, &output.sha256)),
                    "Manifest-generated root changed while its exact source snapshot was being inspected.",
                    "JACQUES-DRIFT-107",
                );
            }
            continue;
        };
        if !generated_root_has_stable_snapshots(&tree, &verification_tree)
            || !generated_root_matches_captured_identity(workspace, &root.path, tree.root_identity)
        {
            for output in declared {
                unavailable(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    Some(observation(&output.path, &output.sha256)),
                    "Manifest-generated root changed while its exact source snapshot was being inspected.",
                    "JACQUES-DRIFT-107",
                );
            }
            continue;
        }
        let actual = tree
            .files
            .into_iter()
            .map(|file| (file.path, content_digest(&file.bytes)))
            .collect::<BTreeMap<_, _>>();
        for output in declared {
            let expected = observation(&output.path, &output.sha256);
            match actual.get(&output.path) {
                Some(digest) => observe(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    expected,
                    observation(&output.path, digest),
                    "JACQUES-DRIFT-108",
                ),
                None => unavailable(
                    entries,
                    diagnostics,
                    FourWayDriftSubject::GeneratedPlatformOutput,
                    Some(output.surface_id.clone()),
                    Some(output.adapter_id.clone()),
                    Some(output.adapter_version.clone()),
                    Some(expected),
                    "Expected generated output is missing from its manifest-generated root.",
                    "JACQUES-DRIFT-107",
                ),
            }
        }
        for (path, digest) in actual {
            if expected_paths.contains(path.as_str()) {
                continue;
            }
            entries.push(FourWayDriftArtifact {
                subject: FourWayDriftSubject::GeneratedPlatformOutput,
                surface_id: Some(surface.id.clone()),
                adapter_id: Some(surface.adapter.id.clone()),
                adapter_version: Some(surface.adapter.version.clone()),
                state: FourWayDriftState::Drifted,
                expected: None,
                observed: Some(observation(&path, &digest)),
                reason: Some(
                    "Manifest-generated root contains an unbound regular file.".to_owned(),
                ),
            });
            diagnostics.push(diagnostic(
                "JACQUES-DRIFT-109",
                "Manifest-generated root contains an unbound regular file.",
            ));
        }
    }
}

fn generated_root_has_stable_snapshots(
    captured: &crate::ReadOnlyWorkspaceRelativeFileTree,
    verification: &crate::ReadOnlyWorkspaceRelativeFileTree,
) -> bool {
    captured == verification
}

fn generated_root_matches_captured_identity(
    workspace: &ReadOnlyWorkspace,
    root_path: &str,
    captured_identity: (u64, u64),
) -> bool {
    workspace
        .relative_directory_matches_identity(root_path, captured_identity)
        .ok()
        == Some(true)
}

#[allow(clippy::too_many_arguments)]
fn observe(
    entries: &mut Vec<FourWayDriftArtifact>,
    diagnostics: &mut Vec<Diagnostic>,
    subject: FourWayDriftSubject,
    surface_id: Option<String>,
    adapter_id: Option<String>,
    adapter_version: Option<String>,
    expected: FourWayDriftDigestObservation,
    observed: FourWayDriftDigestObservation,
    code: &'static str,
) {
    let state = if expected.sha256 == observed.sha256 {
        FourWayDriftState::Clean
    } else {
        FourWayDriftState::Drifted
    };
    if state == FourWayDriftState::Drifted {
        diagnostics.push(diagnostic(
            code,
            "Declared artifact digest does not match its expected binding.",
        ));
    }
    entries.push(FourWayDriftArtifact {
        subject,
        surface_id,
        adapter_id,
        adapter_version,
        state,
        expected: Some(expected),
        observed: Some(observed),
        reason: None,
    });
}

#[allow(clippy::too_many_arguments)]
fn unavailable(
    entries: &mut Vec<FourWayDriftArtifact>,
    diagnostics: &mut Vec<Diagnostic>,
    subject: FourWayDriftSubject,
    surface_id: Option<String>,
    adapter_id: Option<String>,
    adapter_version: Option<String>,
    expected: Option<FourWayDriftDigestObservation>,
    reason: &str,
    code: &'static str,
) {
    entries.push(FourWayDriftArtifact {
        subject,
        surface_id,
        adapter_id,
        adapter_version,
        state: FourWayDriftState::Unavailable,
        expected,
        observed: None,
        reason: Some(reason.to_owned()),
    });
    diagnostics.push(diagnostic(code, reason));
}

fn observation(path: &str, sha256: &str) -> FourWayDriftDigestObservation {
    FourWayDriftDigestObservation {
        path: path.to_owned(),
        sha256: sha256.to_owned(),
    }
}

fn lockfile_digest(value: &str) -> Option<String> {
    (value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then(|| format!("sha256:{value}"))
}

fn strip_digest_prefix(value: &str) -> &str {
    value
        .strip_prefix("sha256:")
        .expect("content_digest always prefixes SHA-256 digests")
}

fn strict_descendant(path: &str, root: &str) -> bool {
    root == "."
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn diagnostic(code: &'static str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{generated_root_has_stable_snapshots, generated_root_matches_captured_identity};
    use crate::ReadOnlyWorkspace;

    static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn replaced_generated_root_does_not_match_its_captured_snapshot_identity() {
        let root = temporary_directory("four-way-drift-root-identity");
        let generated = root.join("app/src/jacques");
        fs::create_dir_all(&generated).expect("generated root");
        fs::write(generated.join("receipt.css"), "captured\n").expect("generated output");
        let workspace = ReadOnlyWorkspace::open(&root).expect("read-only workspace");
        let captured = workspace
            .snapshot_relative_regular_files("app/src/jacques", 4, 4, 1024, 1024)
            .expect("generated root snapshot");

        fs::rename(&generated, root.join("app/src/jacques-before-replace"))
            .expect("move captured generated root");
        fs::create_dir_all(&generated).expect("replacement generated root");
        fs::write(generated.join("receipt.css"), "captured\n")
            .expect("replacement generated output");

        assert!(!generated_root_matches_captured_identity(
            &workspace,
            "app/src/jacques",
            captured.root_identity,
        ));
        fs::remove_dir_all(root).expect("temporary workspace cleanup");
    }

    #[test]
    fn in_place_child_mutation_does_not_match_the_captured_snapshot() {
        let root = temporary_directory("four-way-drift-child-mutation");
        let generated = root.join("app/src/jacques");
        fs::create_dir_all(&generated).expect("generated root");
        let output = generated.join("receipt.css");
        fs::write(&output, "captured\n").expect("generated output");
        let workspace = ReadOnlyWorkspace::open(&root).expect("read-only workspace");
        let captured = workspace
            .snapshot_relative_regular_files("app/src/jacques", 4, 4, 1024, 1024)
            .expect("captured generated-root snapshot");

        fs::write(&output, "mutated\n").expect("mutated generated output");
        let verification = workspace
            .snapshot_relative_regular_files("app/src/jacques", 4, 4, 1024, 1024)
            .expect("verification generated-root snapshot");

        assert!(!generated_root_has_stable_snapshots(
            &captured,
            &verification,
        ));
        assert!(generated_root_matches_captured_identity(
            &workspace,
            "app/src/jacques",
            captured.root_identity,
        ));
        fs::remove_dir_all(root).expect("temporary workspace cleanup");
    }

    fn temporary_directory(label: &str) -> PathBuf {
        let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("jacques-{label}-{}-{sequence}", std::process::id()))
    }
}
