#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jacques_core::content_digest;
use jacques_runtime::{
    McpDesignSourceInspection, McpDesignSourceInspectionOutcome, inspect_mcp_design_source,
};
use serde_json::Value;

const INSPECTION_SCHEMA: &str =
    include_str!("../../../schemas/jacques-mcp-design-source-inspection.schema.json");
static WORKSPACE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let sequence = WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("jacques-mcp-source-{nonce}-{sequence}"));
    fs::create_dir_all(root.join("design/mcp")).expect("descriptor directory");
    fs::create_dir_all(root.join("design/snapshots")).expect("snapshot directory");
    write_valid_capture(
        &root,
        "design/mcp/local-source.yaml",
        "design/snapshots/capture.json",
    );
    root
}

fn write_valid_capture(root: &Path, descriptor: &str, snapshot: &str) {
    let payload = b"private captured design evidence";
    let snapshot_source = format!(
        concat!(
            "{{\n",
            "  \"schemaVersion\": \"1\",\n",
            "  \"kind\": \"jacques-mcp-design-source-snapshot\",\n",
            "  \"provider\": {{\"id\": \"private-provider\", \"version\": \"1.0\"}},\n",
            "  \"upstream\": {{\"sourceRefSha256\": \"sha256:{}\"}},\n",
            "  \"capture\": {{\"method\": \"resource\", \"protocolRevision\": \"2025-06-18\", \"capturedAt\": \"2026-08-27T12:00:00Z\"}},\n",
            "  \"trust\": \"external-unverified\",\n",
            "  \"artifacts\": [{{\"id\": \"private-artifact\", \"type\": \"design-md\", \"mediaType\": \"text/markdown\", \"sha256\": \"{}\", \"evidence\": {{\"kind\": \"base64\", \"payload\": \"cHJpdmF0ZSBjYXB0dXJlZCBkZXNpZ24gZXZpZGVuY2U=\"}}}}],\n",
            "  \"capabilities\": [{{\"id\": \"read-artifacts\", \"status\": \"manual\"}}],\n",
            "  \"losses\": []\n",
            "}}\n"
        ),
        "0".repeat(64),
        content_digest(payload),
    );
    let snapshot_path = root.join(snapshot);
    fs::create_dir_all(snapshot_path.parent().expect("snapshot parent")).expect("snapshot parent");
    fs::write(&snapshot_path, &snapshot_source).expect("snapshot");
    let descriptor_path = root.join(descriptor);
    fs::create_dir_all(descriptor_path.parent().expect("descriptor parent"))
        .expect("descriptor parent");
    fs::write(
        descriptor_path,
        format!(
            concat!(
                "schemaVersion: \"1\"\n",
                "kind: jacques-mcp-design-source-intake\n",
                "id: local-source\n",
                "provenance: external-mcp-declared-unverified\n",
                "snapshot:\n",
                "  path: {}\n",
                "  sha256: {}\n"
            ),
            snapshot,
            content_digest(snapshot_source.as_bytes())
        ),
    )
    .expect("descriptor");
}

#[test]
fn accepts_one_exact_capture_deterministically_without_workspace_discovery_or_source_reflection() {
    let root = workspace();
    make_fifo(&root, "jacques.yaml");
    make_fifo(&root, "presentation-registry.yaml");

    let first = inspect_mcp_design_source(&root, "design/mcp/local-source.yaml");
    let second = inspect_mcp_design_source(&root, "design/mcp/local-source.yaml");
    assert!(first.is_valid(), "{:?}", first.report.diagnostics());
    assert_eq!(first, second);
    assert_eq!(first.outcome, McpDesignSourceInspectionOutcome::Valid);
    assert!(first.descriptor_digest.is_some());
    assert!(first.snapshot_digest.is_some());
    assert_eq!(
        first.summary.as_ref().map(|summary| summary.artifact_count),
        Some(1)
    );
    assert_eq!(first.limits.descriptor_bytes, 256 * 1024);
    assert_eq!(first.limits.snapshot_bytes, 1024 * 1024);
    assert_eq!(first.limits.artifacts, 16);
    assert_eq!(first.limits.artifact_payload_bytes, 256 * 1024);
    assert!(root.join("jacques.yaml").exists());
    assert!(root.join("presentation-registry.yaml").exists());

    let serialized = serde_json::to_string(&first).expect("inspection JSON");
    for forbidden in [
        "private-provider",
        "private-artifact",
        "private captured design evidence",
        "cHJpdmF0ZSBjYXB0dXJlZCBkZXNpZ24gZXZpZGVuY2U=",
        "design/mcp/local-source.yaml",
        "design/snapshots/capture.json",
        "2026-08-27T12:00:00Z",
    ] {
        assert!(
            !serialized.contains(forbidden),
            "must not reflect {forbidden}"
        );
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_bad_descriptor_or_capture_without_any_success_metadata_or_source_reflection() {
    let root = workspace();
    let descriptor = root.join("design/mcp/local-source.yaml");
    fs::write(
        &descriptor,
        "schemaVersion: \"1\"\nprivate: &secret [captured]\n",
    )
    .expect("hostile descriptor");
    let unsafe_descriptor = inspect_mcp_design_source(&root, "design/mcp/local-source.yaml");
    assert_invalid(&unsafe_descriptor);
    let serialized = serde_json::to_string(&unsafe_descriptor).expect("inspection JSON");
    assert!(!serialized.contains("secret"));
    assert!(!serialized.contains("captured"));

    write_valid_capture(
        &root,
        "design/mcp/local-source.yaml",
        "design/snapshots/capture.json",
    );
    fs::write(root.join("design/snapshots/capture.json"), "{}\n").expect("corrupt snapshot");
    let digest_mismatch = inspect_mcp_design_source(&root, "design/mcp/local-source.yaml");
    assert_invalid(&digest_mismatch);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_descriptor_or_snapshot_symlinks_nonregular_inputs_and_oversized_snapshots() {
    let root = workspace();
    let descriptor = "design/mcp/local-source.yaml";
    let descriptor_path = root.join(descriptor);
    let snapshot = root.join("design/snapshots/capture.json");
    let outside = root.with_extension("outside");
    fs::write(&outside, "outside").expect("outside target");

    fs::remove_file(&descriptor_path).expect("descriptor remove");
    symlink(&outside, &descriptor_path).expect("direct descriptor symlink");
    assert_refuses_within(&root, descriptor);
    fs::remove_file(&descriptor_path).expect("remove descriptor symlink");
    write_valid_capture(&root, descriptor, "design/snapshots/capture.json");

    fs::write(&snapshot, vec![b' '; 1024 * 1024 + 1]).expect("oversized snapshot");
    assert_refuses_within(&root, descriptor);
    write_valid_capture(&root, descriptor, "design/snapshots/capture.json");

    fs::remove_file(&snapshot).expect("snapshot remove");
    symlink(&outside, &snapshot).expect("direct snapshot symlink");
    assert_refuses_within(&root, descriptor);
    fs::remove_file(&snapshot).expect("remove snapshot symlink");
    write_valid_capture(&root, descriptor, "design/snapshots/capture.json");

    let original_parent = root.with_extension("snapshots-parent");
    fs::rename(root.join("design/snapshots"), &original_parent).expect("move snapshot parent");
    symlink(&original_parent, root.join("design/snapshots")).expect("intermediate symlink");
    assert_refuses_within(&root, descriptor);
    fs::remove_file(root.join("design/snapshots")).expect("remove intermediate symlink");
    fs::rename(&original_parent, root.join("design/snapshots")).expect("restore snapshot parent");

    fs::remove_file(&snapshot).expect("snapshot remove");
    make_fifo(&root.join("design/snapshots"), "capture.json");
    assert_refuses_within(&root, descriptor);
    fs::remove_file(&snapshot).expect("remove snapshot FIFO");
    write_valid_capture(&root, descriptor, "design/snapshots/capture.json");

    fs::remove_file(&descriptor_path).expect("descriptor remove");
    make_fifo(&root.join("design/mcp"), "local-source.yaml");
    assert_refuses_within(&root, descriptor);
    fs::remove_file(&descriptor_path).expect("remove descriptor FIFO");
    fs::remove_dir_all(root).expect("cleanup");
    fs::remove_file(outside).expect("outside cleanup");
}

#[test]
fn inspection_json_satisfies_the_closed_success_and_failure_schema() {
    let schema: Value = serde_json::from_str(INSPECTION_SCHEMA).expect("inspection schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("inspection schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema should compile");
    let root = workspace();
    let valid = serde_json::to_value(inspect_mcp_design_source(
        &root,
        "design/mcp/local-source.yaml",
    ))
    .expect("valid inspection JSON");
    assert!(validator.is_valid(&valid));

    let invalid = serde_json::to_value(inspect_mcp_design_source(&root, "design/mcp/missing.yaml"))
        .expect("invalid inspection JSON");
    assert!(validator.is_valid(&invalid));
    assert!(invalid.get("descriptorDigest").is_none());
    assert!(invalid.get("snapshotDigest").is_none());
    assert!(invalid.get("summary").is_none());

    let mut valid_without_limits = valid;
    valid_without_limits
        .as_object_mut()
        .expect("valid object")
        .remove("limits");
    assert!(!validator.is_valid(&valid_without_limits));
    fs::remove_dir_all(root).expect("cleanup");
}

fn assert_refuses_within(root: &Path, descriptor: &str) {
    let started = Instant::now();
    assert_invalid(&inspect_mcp_design_source(root, descriptor));
    assert!(started.elapsed() < Duration::from_secs(2));
}

fn assert_invalid(result: &McpDesignSourceInspection) {
    assert!(!result.is_valid());
    assert_eq!(result.outcome, McpDesignSourceInspectionOutcome::Invalid);
    assert!(result.descriptor_digest.is_none());
    assert!(result.snapshot_digest.is_none());
    assert!(result.summary.is_none());
    assert!(!result.report.diagnostics().is_empty());
}

fn make_fifo(directory: &Path, name: &str) {
    let status = Command::new("mkfifo")
        .arg(directory.join(name))
        .status()
        .expect("mkfifo should start");
    assert!(status.success());
}
