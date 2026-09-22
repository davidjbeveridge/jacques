#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jacques_core::content_digest;
use jacques_runtime::{
    AdapterConformanceInspection, AdapterConformanceInspectionOutcome, inspect_adapter_conformance,
};
use serde_json::Value;

const REPORT: &str =
    include_str!("../../../fixtures/adapter-conformance/v1/react-vite-report.json");
const MANIFEST: &str =
    include_str!("../../../fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json");
const DESCRIPTOR: &str =
    include_str!("../../../fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json");
const INSPECTION_SCHEMA: &str =
    include_str!("../../../schemas/jacques-adapter-conformance-inspection.schema.json");
const FIXTURE_INDEX: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/index.html");
const FIXTURE_PACKAGE_LOCK: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/package-lock.json");
const FIXTURE_PACKAGE: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/package.json");
const FIXTURE_SERVER: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/server.mjs");
const FIXTURE_APP: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/src/App.jsx");
const FIXTURE_APP_CSS: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/App.module.css");
const FIXTURE_BEHAVIOR_FRAME: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/BehaviorFrame.jsx");
const FIXTURE_BEHAVIOR_FRAME_CSS: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/BehaviorFrame.module.css");
const FIXTURE_ENTRY_CLIENT: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/entry-client.jsx");
const FIXTURE_ENTRY_SERVER: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/entry-server.jsx");
const FIXTURE_MAIN: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/src/main.jsx");
const FIXTURE_BRIDGE: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/jacques.dev-bridge.ts");
const FIXTURE_PRESENTATION: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/src/jacques.presentation.generated.css");
const FIXTURE_SSR_HTML: &[u8] = include_bytes!("../../../fixtures/react-vite-bindings/ssr.html");
const FIXTURE_SSR_VITE_CONFIG: &[u8] =
    include_bytes!("../../../fixtures/react-vite-bindings/vite.ssr-client.config.js");
static WORKSPACE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let sequence = WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("jacques-adapter-conformance-{nonce}-{sequence}"));
    write_capture(&root);
    root
}

fn write_capture(root: &Path) {
    let base = root.join("fixtures/adapter-conformance/v1");
    fs::create_dir_all(&base).expect("fixture directory");
    fs::write(base.join("react-vite-report.json"), REPORT).expect("report");
    fs::write(base.join("react-vite-fixture-manifest.json"), MANIFEST).expect("manifest");
    fs::write(base.join("react-vite-adapter-descriptor.json"), DESCRIPTOR).expect("descriptor");
    for (path, bytes) in [
        ("fixtures/react-vite-bindings/index.html", FIXTURE_INDEX),
        (
            "fixtures/react-vite-bindings/package-lock.json",
            FIXTURE_PACKAGE_LOCK,
        ),
        ("fixtures/react-vite-bindings/package.json", FIXTURE_PACKAGE),
        ("fixtures/react-vite-bindings/server.mjs", FIXTURE_SERVER),
        ("fixtures/react-vite-bindings/src/App.jsx", FIXTURE_APP),
        (
            "fixtures/react-vite-bindings/src/App.module.css",
            FIXTURE_APP_CSS,
        ),
        (
            "fixtures/react-vite-bindings/src/BehaviorFrame.jsx",
            FIXTURE_BEHAVIOR_FRAME,
        ),
        (
            "fixtures/react-vite-bindings/src/BehaviorFrame.module.css",
            FIXTURE_BEHAVIOR_FRAME_CSS,
        ),
        (
            "fixtures/react-vite-bindings/src/entry-client.jsx",
            FIXTURE_ENTRY_CLIENT,
        ),
        (
            "fixtures/react-vite-bindings/src/entry-server.jsx",
            FIXTURE_ENTRY_SERVER,
        ),
        ("fixtures/react-vite-bindings/src/main.jsx", FIXTURE_MAIN),
        (
            "fixtures/react-vite-bindings/src/jacques.dev-bridge.ts",
            FIXTURE_BRIDGE,
        ),
        (
            "fixtures/react-vite-bindings/src/jacques.presentation.generated.css",
            FIXTURE_PRESENTATION,
        ),
        ("fixtures/react-vite-bindings/ssr.html", FIXTURE_SSR_HTML),
        (
            "fixtures/react-vite-bindings/vite.ssr-client.config.js",
            FIXTURE_SSR_VITE_CONFIG,
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture parent");
        fs::write(path, bytes).expect("fixture source");
    }
}

#[test]
fn validates_one_explicit_static_report_and_evidence_without_source_reflection() {
    let root = workspace();
    fs::write(root.join("jacques.yaml"), "private ambient manifest").expect("ambient decoy");

    let first = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    let second = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert!(first.is_valid(), "{:?}", first.report.diagnostics());
    assert_eq!(first, second);
    assert_eq!(first.outcome, AdapterConformanceInspectionOutcome::Valid);
    assert!(first.report_digest.is_some());
    let summary = first.summary.as_ref().expect("summary");
    assert_eq!(summary.counts.passed, 10);
    assert_eq!(summary.counts.unsupported, 5);
    assert_eq!(first.limits.report_bytes, 256 * 1024);
    assert_eq!(first.limits.evidence_files, 122);
    assert_eq!(first.limits.evidence_bytes, 1024 * 1024);
    assert_eq!(first.limits.fixture_tree_files, 32);
    assert_eq!(first.limits.fixture_tree_depth, 8);
    assert_eq!(first.limits.fixture_tree_bytes, 4 * 1024 * 1024);

    let serialized = serde_json::to_string(&first).expect("inspection JSON");
    for forbidden in [
        "jacques/react",
        "react-vite",
        "fixture-manifest",
        "adapter-descriptor",
        "fixtures/adapter-conformance",
        "private ambient manifest",
    ] {
        assert!(
            !serialized.contains(forbidden),
            "must not reflect {forbidden}"
        );
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_invalid_reports_and_bound_evidence_without_success_metadata_or_reflection() {
    let root = workspace();
    let report = root.join("fixtures/adapter-conformance/v1/react-vite-report.json");
    fs::write(&report, "{\"private\":\"source\"}").expect("hostile report");
    let invalid_report = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&invalid_report);
    let serialized = serde_json::to_string(&invalid_report).expect("inspection JSON");
    assert!(!serialized.contains("private"));
    assert!(!serialized.contains("source"));

    write_capture(&root);
    fs::write(
        root.join("fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json"),
        "private evidence",
    )
    .expect("corrupt evidence");
    let digest_mismatch = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&digest_mismatch);

    write_capture(&root);
    fs::write(
        root.join("fixtures/react-vite-bindings/src/App.jsx"),
        "private fixture source",
    )
    .expect("corrupt fixture source");
    let fixture_mismatch = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&fixture_mismatch);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_a_digest_bound_descriptor_that_does_not_match_the_report_identity() {
    let root = workspace();
    let descriptor_path =
        root.join("fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json");
    let mut descriptor: Value = serde_json::from_str(DESCRIPTOR).expect("descriptor JSON");
    descriptor["adapter"]["id"] = Value::String("jacques/vue".to_owned());
    let descriptor_bytes = serde_json::to_vec(&descriptor).expect("descriptor serializes");
    fs::write(&descriptor_path, &descriptor_bytes).expect("wrong descriptor");

    let report_path = root.join("fixtures/adapter-conformance/v1/react-vite-report.json");
    let mut report: Value = serde_json::from_str(REPORT).expect("report JSON");
    report["adapter"]["descriptorSha256"] = Value::String(content_digest(&descriptor_bytes));
    fs::write(
        report_path,
        serde_json::to_vec(&report).expect("report serializes"),
    )
    .expect("rebound report");

    let result = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&result);
    assert_eq!(
        result.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-107"
    );
    let serialized = serde_json::to_string(&result).expect("inspection JSON");
    assert!(!serialized.contains("jacques/vue"));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_a_digest_rebound_fixture_when_its_declared_source_syntax_is_not_present() {
    let root = workspace();
    let app_path = root.join("fixtures/react-vite-bindings/src/App.jsx");
    let changed_source = b"export function App() { return 1; }\n";
    fs::write(&app_path, changed_source).expect("changed fixture source");

    let manifest_path =
        root.join("fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json");
    let mut manifest: Value = serde_json::from_str(MANIFEST).expect("manifest JSON");
    let changed_digest = content_digest(changed_source);
    for field in ["fixtureFiles", "sourceFacts"] {
        for entry in manifest[field].as_array_mut().expect("manifest entries") {
            if entry["path"] == "fixtures/react-vite-bindings/src/App.jsx" {
                entry["sha256"] = Value::String(changed_digest.clone());
            }
        }
    }
    let manifest_bytes = serde_json::to_vec(&manifest).expect("manifest serializes");
    fs::write(&manifest_path, &manifest_bytes).expect("rebound manifest");

    let report_path = root.join("fixtures/adapter-conformance/v1/react-vite-report.json");
    let mut report: Value = serde_json::from_str(REPORT).expect("report JSON");
    let manifest_digest = content_digest(&manifest_bytes);
    report["scope"]["fixtureManifest"]["sha256"] = Value::String(manifest_digest.clone());
    for check in report["checks"].as_array_mut().expect("report checks") {
        for evidence in check["evidence"].as_array_mut().expect("check evidence") {
            if evidence["path"]
                == "fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json"
            {
                evidence["sha256"] = Value::String(manifest_digest.clone());
            }
        }
    }
    fs::write(
        &report_path,
        serde_json::to_vec(&report).expect("report serializes"),
    )
    .expect("rebound report");

    let result = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&result);
    assert_eq!(
        result.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-111"
    );
    let serialized = serde_json::to_string(&result).expect("inspection JSON");
    assert!(!serialized.contains("export function App"));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refuses_report_and_evidence_symlinks_and_nonregular_inputs() {
    let root = workspace();
    let report_path = root.join("fixtures/adapter-conformance/v1/react-vite-report.json");
    let descriptor_path =
        root.join("fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json");
    let outside = root.with_extension("outside");
    fs::write(&outside, "outside").expect("outside target");

    fs::remove_file(&report_path).expect("remove report");
    symlink(&outside, &report_path).expect("report symlink");
    assert_invalid(&inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    ));
    fs::remove_file(&report_path).expect("remove report symlink");
    write_capture(&root);

    fs::remove_file(&descriptor_path).expect("remove descriptor");
    symlink(&outside, &descriptor_path).expect("descriptor symlink");
    assert_invalid(&inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    ));
    fs::remove_file(&descriptor_path).expect("remove descriptor symlink");
    write_capture(&root);

    fs::remove_file(&descriptor_path).expect("remove descriptor");
    let status = std::process::Command::new("mkfifo")
        .arg(&descriptor_path)
        .status()
        .expect("mkfifo starts");
    assert!(status.success());
    assert_invalid(&inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    ));
    fs::remove_file(&descriptor_path).expect("remove FIFO");
    fs::remove_dir_all(root).expect("cleanup");
    fs::remove_file(outside).expect("outside cleanup");
}

#[test]
fn refuses_unlisted_or_unsafe_entries_in_the_complete_fixture_tree() {
    let root = workspace();
    let fixture_root = root.join("fixtures/react-vite-bindings");
    let outside = root.with_extension("fixture-tree-outside");
    fs::write(
        fixture_root.join("undeclared-private-source.js"),
        "private fixture source",
    )
    .expect("undeclared fixture file");
    let unlisted = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&unlisted);
    assert_eq!(
        unlisted.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-110"
    );
    let serialized = serde_json::to_string(&unlisted).expect("inspection JSON");
    assert!(!serialized.contains("undeclared-private-source"));
    assert!(!serialized.contains("private fixture source"));
    fs::remove_file(fixture_root.join("undeclared-private-source.js"))
        .expect("remove undeclared file");

    fs::write(&outside, "outside fixture source").expect("outside target");
    symlink(&outside, fixture_root.join("unlisted-link")).expect("unlisted link");
    let symlinked = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&symlinked);
    assert_eq!(
        symlinked.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-110"
    );
    fs::remove_file(fixture_root.join("unlisted-link")).expect("remove unlisted link");

    fs::create_dir(fixture_root.join("unlisted-empty-directory"))
        .expect("unlisted empty directory");
    let empty_directory = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&empty_directory);
    assert_eq!(
        empty_directory.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-110"
    );
    fs::remove_dir(fixture_root.join("unlisted-empty-directory"))
        .expect("remove unlisted empty directory");

    let fifo = fixture_root.join("unlisted-fifo");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo starts");
    assert!(status.success());
    let nonregular = inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_invalid(&nonregular);
    assert_eq!(
        nonregular.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-110"
    );
    fs::remove_file(fifo).expect("remove FIFO");
    fs::remove_dir_all(root).expect("cleanup");
    fs::remove_file(outside).expect("outside cleanup");
}

#[test]
fn inspection_json_satisfies_the_closed_success_and_failure_schema() {
    let schema: Value = serde_json::from_str(INSPECTION_SCHEMA).expect("inspection schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("inspection schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema compiles");
    let root = workspace();
    let valid = serde_json::to_value(inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    ))
    .expect("valid inspection JSON");
    assert!(validator.is_valid(&valid));

    let invalid = serde_json::to_value(inspect_adapter_conformance(
        &root,
        "fixtures/adapter-conformance/v1/missing.json",
    ))
    .expect("invalid inspection JSON");
    assert!(validator.is_valid(&invalid));
    assert!(invalid.get("reportDigest").is_none());
    assert!(invalid.get("summary").is_none());

    let mut missing_limits = valid;
    missing_limits
        .as_object_mut()
        .expect("inspection object")
        .remove("limits");
    assert!(!validator.is_valid(&missing_limits));
    fs::remove_dir_all(root).expect("cleanup");
}

fn assert_invalid(result: &AdapterConformanceInspection) {
    assert!(!result.is_valid());
    assert_eq!(result.outcome, AdapterConformanceInspectionOutcome::Invalid);
    assert!(result.report_digest.is_none());
    assert!(result.summary.is_none());
    assert!(!result.report.diagnostics().is_empty());
}
