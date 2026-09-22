use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use jacques_runtime::{inspect_screenshot_intake, load_workspace};

fn workspace_with_image(image: &[u8], image_name: &str) -> (PathBuf, jacques_runtime::Workspace) {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jacques-screenshot-test-{}-{suffix}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("design/screenshot")).unwrap();
    fs::create_dir_all(root.join("artifacts")).unwrap();
    let fixture_root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/screenshot-intake");
    fs::copy(fixture_root.join("jacques.yaml"), root.join("jacques.yaml")).unwrap();
    fs::write(root.join("artifacts").join(image_name), image).unwrap();
    let descriptor = format!(
        "schemaVersion: 1\nkind: jacques-screenshot-intake\nscreenshot:\n  path: artifacts/{image_name}\n  format: jpeg\n  digest: sha256:{}\n  width: 1280\n  height: 720\n  provenance:\n    origin: local-manual\n",
        "0".repeat(64)
    );
    fs::write(root.join("design/screenshot/test.yaml"), descriptor).unwrap();
    let workspace = load_workspace(&root).unwrap();
    (root, workspace)
}

#[test]
fn inspects_the_explicit_checked_in_local_jpeg_without_a_visual_claim() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/screenshot-intake");
    let workspace = load_workspace(&root).expect("fixture workspace should load");
    let inspection = inspect_screenshot_intake(
        &workspace,
        "design/screenshot/local-preview.screenshot.yaml",
    );

    assert!(
        inspection.is_valid(),
        "{:?}",
        inspection.report.diagnostics()
    );
    let metadata = inspection.metadata.expect("metadata should be available");
    assert_eq!(metadata.path, "artifacts/local-preview.jpg");
    assert_eq!(metadata.format, "jpeg");
    assert_eq!((metadata.width, metadata.height), (1280, 720));
    assert_eq!(metadata.provenance.origin, "local-manual");
}

#[test]
fn rejects_malformed_image_and_descriptor_path_traversal() {
    let (root, workspace) = workspace_with_image(b"\x89PNG\r\n\x1a\n", "bad.png");
    let malformed = inspect_screenshot_intake(&workspace, "design/screenshot/test.yaml");
    assert!(!malformed.is_valid());
    assert!(
        malformed
            .report
            .diagnostics()
            .iter()
            .any(|d| d.code == "JACQUES-SCR-103")
    );
    let traversal = inspect_screenshot_intake(&workspace, "../test.yaml");
    assert_eq!(traversal.report.diagnostics()[0].code, "JACQUES-SCR-101");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reports_digest_dimension_and_format_mismatches() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/screenshot-intake/artifacts/local-preview.jpg");
    let (root, workspace) = workspace_with_image(&fs::read(fixture).unwrap(), "image.jpg");
    let descriptor_path = root.join("design/screenshot/test.yaml");
    let descriptor = fs::read_to_string(&descriptor_path)
        .unwrap()
        .replace("format: jpeg", "format: png")
        .replace("width: 1280", "width: 1279");
    fs::write(descriptor_path, descriptor).unwrap();
    let inspection = inspect_screenshot_intake(&workspace, "design/screenshot/test.yaml");
    let has = |code: &str| {
        inspection
            .report
            .diagnostics()
            .iter()
            .any(|d| d.code == code)
    };
    assert!(has("JACQUES-SCR-104"));
    assert!(has("JACQUES-SCR-105"));
    assert!(has("JACQUES-SCR-106"));
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn rejects_direct_image_symlink() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/screenshot-intake/artifacts/local-preview.jpg");
    let (root, workspace) = workspace_with_image(&[], "image.jpg");
    fs::remove_file(root.join("artifacts/image.jpg")).unwrap();
    std::os::unix::fs::symlink(fixture, root.join("artifacts/image.jpg")).unwrap();
    let inspection = inspect_screenshot_intake(&workspace, "design/screenshot/test.yaml");
    assert_eq!(inspection.report.diagnostics()[0].code, "JACQUES-SCR-102");
    fs::remove_dir_all(root).unwrap();
}
