use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use jacques_core::content_digest;
use jacques_runtime::{inspect_penpot_export_bundle, load_workspace};

static SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn inspects_a_valid_bundle_deterministically_and_redacts_upstream_metadata() {
    let root = workspace("valid", valid_svg(), b"{\"shapes\":[]}");
    let workspace = load_workspace(&root).expect("workspace");
    let first = inspect_penpot_export_bundle(&workspace, "design/penpot/export-bundle.yaml");
    let second = inspect_penpot_export_bundle(&workspace, "design/penpot/export-bundle.yaml");
    assert!(first.is_valid(), "{:?}", first.report.diagnostics());
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap()
    );
    assert_eq!(
        first.source.as_ref().unwrap().path,
        "design/penpot/export.json"
    );
    assert_eq!(first.exports[0].path, "design/penpot/assets/logo.svg");
    let json = serde_json::to_string(&first).unwrap();
    assert!(!json.contains("private-project"));
    assert!(!json.contains("node-private"));
    assert!(!json.contains("do-not-leak"));
    cleanup(root);
}

#[test]
fn reports_digest_headers_and_path_failures() {
    let source_drift = workspace("source-drift", valid_svg(), b"{\"changed\":true}");
    fs::write(
        source_drift.join("design/penpot/export.json"),
        b"{\"changed\":false}",
    )
    .unwrap();
    assert_code(&inspect(&source_drift), "JACQUES-PEN-104");
    cleanup(source_drift);

    let invalid_json = workspace("invalid-json", valid_svg(), b"not json");
    assert_code(&inspect(&invalid_json), "JACQUES-PEN-105");
    cleanup(invalid_json);

    let invalid_svg = workspace("invalid-svg", "not svg", b"{\"shapes\":[]}");
    assert_code(&inspect(&invalid_svg), "JACQUES-PEN-105");
    cleanup(invalid_svg);

    let traversal = workspace("traversal", valid_svg(), b"{\"shapes\":[]}");
    rewrite_bundle(&traversal, |bundle| {
        bundle.replace("assets/logo.svg", "../../../outside.svg")
    });
    assert_code(&inspect(&traversal), "JACQUES-PEN-101");
    cleanup(traversal);

    let absolute = workspace("absolute", valid_svg(), b"{\"shapes\":[]}");
    rewrite_bundle(&absolute, |bundle| {
        bundle.replace("assets/logo.svg", "/tmp/logo.svg")
    });
    assert_code(&inspect(&absolute), "JACQUES-PEN-003");
    cleanup(absolute);
}

#[test]
fn rejects_unsafe_svg_references_and_duplicate_attributes() {
    for (name, svg) in [
        (
            "doctype",
            "<!DOCTYPE svg [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><svg viewBox=\"0 0 1 1\"/>",
        ),
        (
            "duplicate-attribute",
            "<svg viewBox=\"0 0 1 1\"><path fill=\"a\" fill=\"b\"/></svg>",
        ),
        (
            "external",
            "<svg viewBox=\"0 0 1 1\"><image href=\"https://example.invalid/x.png\"/></svg>",
        ),
        ("foreign", "<svg viewBox=\"0 0 1 1\"><foreignObject/></svg>"),
    ] {
        let root = workspace(name, svg, b"{\"shapes\":[]}");
        assert_code(&inspect(&root), "JACQUES-PEN-105");
        cleanup(root);
    }
}

#[test]
fn reads_png_and_pdf_headers_and_rejects_wrong_data() {
    let root = workspace("png", valid_svg(), b"{\"shapes\":[]}");
    let png = png(24, 12);
    fs::write(root.join("design/penpot/assets/logo.svg"), &png).unwrap();
    rewrite_bundle(&root, |bundle| {
        bundle
            .replace("format: svg", "format: png")
            .replace("logo.svg", "logo.png")
            .replace(
                &content_digest(valid_svg().as_bytes()),
                &content_digest(&png),
            )
            .replace(
                "viewBox: 0 0 24 24\n",
                "dimensions: { width: 24, height: 12 }\n",
            )
    });
    fs::rename(
        root.join("design/penpot/assets/logo.svg"),
        root.join("design/penpot/assets/logo.png"),
    )
    .unwrap();
    assert!(inspect(&root).is_valid());
    cleanup(root);

    let root = workspace("pdf", valid_svg(), b"{\"shapes\":[]}");
    let pdf = b"%PDF-1.7\n% Penpot export\n";
    fs::write(root.join("design/penpot/assets/logo.svg"), pdf).unwrap();
    rewrite_bundle(&root, |bundle| {
        bundle
            .replace("format: svg", "format: pdf")
            .replace("logo.svg", "logo.pdf")
            .replace(
                &content_digest(valid_svg().as_bytes()),
                &content_digest(pdf),
            )
            .replace("        viewBox: 0 0 24 24\n", "")
    });
    fs::rename(
        root.join("design/penpot/assets/logo.svg"),
        root.join("design/penpot/assets/logo.pdf"),
    )
    .unwrap();
    assert!(inspect(&root).is_valid());
    cleanup(root);

    let root = workspace("invalid-pdf", valid_svg(), b"{\"shapes\":[]}");
    fs::write(root.join("design/penpot/assets/logo.svg"), b"not a PDF").unwrap();
    rewrite_bundle(&root, |bundle| {
        bundle
            .replace("format: svg", "format: pdf")
            .replace("logo.svg", "logo.pdf")
            .replace(
                &content_digest(valid_svg().as_bytes()),
                &content_digest(b"not a PDF"),
            )
            .replace("        viewBox: 0 0 24 24\n", "")
    });
    fs::rename(
        root.join("design/penpot/assets/logo.svg"),
        root.join("design/penpot/assets/logo.pdf"),
    )
    .unwrap();
    assert_code(&inspect(&root), "JACQUES-PEN-105");
    cleanup(root);
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_and_oversized_files_before_reading() {
    let root = workspace("symlink", valid_svg(), b"{\"shapes\":[]}");
    let target = root.join("outside.svg");
    fs::write(&target, valid_svg()).unwrap();
    fs::remove_file(root.join("design/penpot/assets/logo.svg")).unwrap();
    symlink(&target, root.join("design/penpot/assets/logo.svg")).unwrap();
    assert_code(&inspect(&root), "JACQUES-PEN-102");
    cleanup(root);

    let root = workspace("large", valid_svg(), b"{\"shapes\":[]}");
    fs::File::options()
        .write(true)
        .open(root.join("design/penpot/export.json"))
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    assert_code(&inspect(&root), "JACQUES-PEN-107");
    cleanup(root);
}

fn inspect(root: &Path) -> jacques_runtime::PenpotInspection {
    inspect_penpot_export_bundle(
        &load_workspace(root).unwrap(),
        "design/penpot/export-bundle.yaml",
    )
}
fn assert_code(inspection: &jacques_runtime::PenpotInspection, code: &str) {
    assert!(
        inspection
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == code),
        "expected {code}, got {:?}",
        inspection.report.diagnostics()
    );
}
fn workspace(label: &str, svg: &str, source: &[u8]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "jacques-penpot-{label}-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(root.join("design/penpot/assets")).unwrap();
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: 1\nname: penpot-test\ndesign: DESIGN.md\npresentation: presentation.yaml\n",
    )
    .unwrap();
    fs::write(root.join("DESIGN.md"), "# Test\n").unwrap();
    fs::write(root.join("presentation.yaml"), "schemaVersion: 1\n").unwrap();
    fs::write(root.join("design/penpot/export.json"), source).unwrap();
    fs::write(root.join("design/penpot/assets/logo.svg"), svg).unwrap();
    let bundle = format!(
        "schemaVersion: 1\nkind: jacques-penpot-export-bundle\nx-private: do-not-leak\nsource:\n  file: export.json\n  application: penpot\n  digest: {}\n  projectId: private-project\nassets:\n  - id: brand.logo\n    sourceName: Logo\n    semanticRole: brand-mark\n    exports:\n      - format: svg\n        path: assets/logo.svg\n        digest: {}\n        viewBox: 0 0 24 24\n        provenance: {{ nodeId: node-private }}\n",
        content_digest(source),
        content_digest(svg.as_bytes())
    );
    fs::write(root.join("design/penpot/export-bundle.yaml"), bundle).unwrap();
    root
}
fn rewrite_bundle(root: &Path, rewrite: impl FnOnce(String) -> String) {
    let path = root.join("design/penpot/export-bundle.yaml");
    fs::write(&path, rewrite(fs::read_to_string(&path).unwrap())).unwrap();
}
fn valid_svg() -> &'static str {
    "<svg viewBox=\"0 0 24 24\"><path id=\"logo\"/></svg>"
}
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::from(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice());
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes
}
fn cleanup(root: PathBuf) {
    let _ = fs::remove_dir_all(root);
}
