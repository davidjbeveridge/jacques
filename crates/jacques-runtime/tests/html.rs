use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use jacques_core::content_digest;
use jacques_runtime::{inspect_html_intake, load_workspace};

static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace_with_html(html: &[u8]) -> (PathBuf, jacques_runtime::Workspace) {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "jacques-html-test-{}-{suffix}-{sequence}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("design/html")).unwrap();
    fs::create_dir_all(root.join("artifacts")).unwrap();
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/html-intake/jacques.yaml"),
        root.join("jacques.yaml"),
    )
    .unwrap();
    fs::write(root.join("artifacts/capture.html"), html).unwrap();
    fs::write(root.join("design/html/capture.yaml"), format!("schemaVersion: 1\nkind: jacques-html-intake\nhtml:\n  path: artifacts/capture.html\n  contentType: text/html\n  digest: {}\n", content_digest(html))).unwrap();
    let workspace = load_workspace(&root).unwrap();
    (root, workspace)
}

#[test]
fn inspects_explicit_html_without_projecting_values_or_extensions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/html-intake");
    let workspace = load_workspace(&root).unwrap();
    let inspection = inspect_html_intake(&workspace, "design/html/local-capture.html.yaml");
    assert!(
        inspection.is_valid(),
        "{:?}",
        inspection.report.diagnostics()
    );
    let json = serde_json::to_string(&inspection).unwrap();
    assert!(json.contains("scripts-present"));
    assert!(!json.contains("secret.example"));
    assert!(!json.contains("redacted"));
    assert!(!json.contains("x-fixture"));
}

#[test]
fn rejects_malformed_utf8_digest_mismatch_and_path_traversal() {
    let (root, workspace) = workspace_with_html(b"<html><body><div");
    let malformed = inspect_html_intake(&workspace, "design/html/capture.yaml");
    assert_eq!(malformed.report.diagnostics()[0].code, "JACQUES-HTML-103");
    let traversal = inspect_html_intake(&workspace, "../capture.yaml");
    assert_eq!(traversal.report.diagnostics()[0].code, "JACQUES-HTML-101");
    fs::write(
        root.join("artifacts/capture.html"),
        "<html><body>changed</body></html>",
    )
    .unwrap();
    let mismatch = inspect_html_intake(&workspace, "design/html/capture.yaml");
    assert!(
        mismatch
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-HTML-104")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_invalid_utf8_content() {
    let (root, workspace) = workspace_with_html(&[0xff, 0xfe]);
    let inspection = inspect_html_intake(&workspace, "design/html/capture.yaml");
    assert_eq!(inspection.report.diagnostics()[0].code, "JACQUES-HTML-103");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_html_over_the_fixed_byte_limit() {
    let (root, workspace) = workspace_with_html(b"<html></html>");
    fs::write(
        root.join("artifacts/capture.html"),
        vec![b'a'; 2 * 1024 * 1024 + 1],
    )
    .unwrap();
    let inspection = inspect_html_intake(&workspace, "design/html/capture.yaml");
    assert_eq!(inspection.report.diagnostics()[0].code, "JACQUES-HTML-102");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn rejects_direct_html_symlink() {
    let (root, workspace) = workspace_with_html(b"<html></html>");
    fs::remove_file(root.join("artifacts/capture.html")).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", root.join("artifacts/capture.html")).unwrap();
    let inspection = inspect_html_intake(&workspace, "design/html/capture.yaml");
    assert_eq!(inspection.report.diagnostics()[0].code, "JACQUES-HTML-102");
    fs::remove_dir_all(root).unwrap();
}
