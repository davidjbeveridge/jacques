#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jacques_runtime::plan_stitch_import;

const STRICT: &str =
    include_str!("../../../fixtures/design-contract/strict-stitch/expected-DESIGN.md");
const EXTENDED: &str = include_str!("../../../fixtures/design-contract/extended-jacques/DESIGN.md");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "jacques-stitch-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("imports")).unwrap();
    fs::write(root.join("jacques.yaml"), "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: stitch-test\nversion: 0.1.0\nrepository:\n  role: application-system\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: app\n    adapter:\n      id: jacques/react-css-modules\n      version: ^0.1\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n").unwrap();
    fs::write(root.join("presentation-registry.yaml"), REGISTRY).unwrap();
    fs::write(root.join("DESIGN.md"), STRICT).unwrap();
    fs::write(root.join("imports/stitch.md"), STRICT).unwrap();
    root
}

#[test]
fn binds_matching_strict_source_target_manifest_and_registry_without_mutation() {
    let root = workspace();
    let registry_before = fs::read(root.join("presentation-registry.yaml")).unwrap();
    let plan = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(plan.classification, "lossless");
    assert_eq!(plan.candidates.len(), 1);
    assert!(plan.source_digest.is_some() && plan.target_digest.is_some());
    assert!(plan.manifest_digest.is_some() && plan.registry_digest.is_some());
    assert_eq!(
        registry_before,
        fs::read(root.join("presentation-registry.yaml")).unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn classifies_source_target_difference_as_manual_conflict() {
    let root = workspace();
    fs::write(
        root.join("DESIGN.md"),
        STRICT.replace("JACQUES Exchange Fixture", "Different System"),
    )
    .unwrap();
    let plan = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(plan.classification, "manual");
    assert_eq!(plan.conflicts[0].pointer, "/");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_undeclared_and_symlink_sources() {
    let root = workspace();
    let undeclared = plan_stitch_import(&root, "imports/stitch.md", "imports/stitch.md");
    assert_eq!(undeclared.classification, "unavailable");
    symlink(root.join("DESIGN.md"), root.join("imports/link.md")).unwrap();
    let symlinked = plan_stitch_import(&root, "imports/link.md", "DESIGN.md");
    assert_eq!(symlinked.classification, "unavailable");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_malformed_target_before_any_reconciliation() {
    let root = workspace();
    fs::write(root.join("DESIGN.md"), "---\nname: [\n---\n# Bad\n").unwrap();
    let plan = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(plan.classification, "unavailable");
    assert!(plan.diagnostics[0].starts_with("target:"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_unavailable_precedes_an_extended_target() {
    let root = workspace();
    fs::write(root.join("imports/stitch.md"), "---\nname: [\n---\n# Bad\n").unwrap();
    fs::write(root.join("DESIGN.md"), EXTENDED).unwrap();
    let plan = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(plan.classification, "unavailable");
    assert!(plan.candidates.is_empty());
    assert!(plan.conflicts.is_empty());
    assert!(plan.diagnostics[0].starts_with("source:"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_losses_survive_a_target_conflict_without_a_partial_candidate() {
    let root = workspace();
    fs::write(root.join("imports/stitch.md"), EXTENDED).unwrap();
    fs::write(
        root.join("DESIGN.md"),
        STRICT.replace("JACQUES Exchange Fixture", "Conflicting Target"),
    )
    .unwrap();
    let plan = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(plan.classification, "manual");
    assert!(plan.candidates.is_empty());
    assert_eq!(plan.conflicts[0].pointer, "/");
    assert_eq!(
        plan.losses
            .iter()
            .map(|loss| loss.pointer.as_str())
            .collect::<Vec<_>>(),
        vec!["/frontmatter/foreign-tool", "/frontmatter/x-jacques"]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_symbolic_linked_or_oversized_workspace_manifest_before_inspecting_input() {
    let root = workspace();
    let external = root.with_extension("outside-manifest");
    fs::write(&external, fs::read(root.join("jacques.yaml")).unwrap()).unwrap();
    fs::remove_file(root.join("jacques.yaml")).unwrap();
    symlink(&external, root.join("jacques.yaml")).unwrap();
    let linked = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(linked.classification, "unavailable");
    assert!(linked.diagnostics[0].starts_with("manifest:"));
    fs::remove_file(root.join("jacques.yaml")).unwrap();
    fs::write(root.join("jacques.yaml"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let oversized = plan_stitch_import(&root, "imports/stitch.md", "DESIGN.md");
    assert_eq!(oversized.classification, "unavailable");
    assert!(oversized.diagnostics[0].starts_with("manifest:"));
    fs::remove_dir_all(root).unwrap();
    fs::remove_file(external).unwrap();
}
