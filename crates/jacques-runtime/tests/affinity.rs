use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use jacques_core::content_digest;
use jacques_runtime::{inspect_affinity_sidecar, load_workspace};

const MANIFEST: &str = include_str!("../../../fixtures/affinity-sidecar/jacques.yaml");
const SIDECAR_PATH: &str = "design/affinity/brand-system.affinity.yaml";
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[test]
fn inspects_the_checked_in_opaque_source_and_svg_export_deterministically() {
    let root = fixture_root();
    let workspace = load_workspace(&root).expect("fixture workspace should load");

    let first = inspect_affinity_sidecar(&workspace, SIDECAR_PATH);
    let second = inspect_affinity_sidecar(&workspace, SIDECAR_PATH);

    assert!(first.is_valid(), "{:?}", first.report.diagnostics());
    assert_eq!(
        serde_json::to_vec(&first).expect("inspection should serialize"),
        serde_json::to_vec(&second).expect("inspection should serialize"),
        "inspection JSON must be byte-stable"
    );
    assert_eq!(first.sidecar_path, SIDECAR_PATH);
    assert_eq!(
        first.source.expect("opaque source evidence").path,
        "sources/brand-system.afdesign"
    );
    let export = first.exports.first().expect("SVG export evidence");
    assert_eq!(export.path, "exports/svg/logo-primary.svg");
    assert_eq!(export.view_box.as_deref(), Some("0 0 24 24"));
    assert_eq!(export.title.as_deref(), Some("Brand logo"));
    assert_eq!(export.description.as_deref(), Some("Primary brand mark"));
}

#[test]
fn reports_digest_and_portable_type_failures_without_parsing_native_affinity_bytes() {
    let source_drift = svg_workspace("source-drift", valid_svg());
    fs::write(
        source_drift.join("sources/brand-system.afdesign"),
        b"different opaque source",
    )
    .expect("opaque source should drift");
    assert_has_code(
        &inspect(&source_drift),
        "JACQUES-AFF-103",
        "source hash drift should be reported",
    );
    remove_temporary_directory(&source_drift);

    let export_drift = svg_workspace("export-drift", valid_svg());
    fs::write(
        export_drift.join("exports/svg/logo-primary.svg"),
        valid_svg().replace("#102b3a", "#102b3b"),
    )
    .expect("portable export should drift");
    assert_has_code(
        &inspect(&export_drift),
        "JACQUES-AFF-104",
        "export hash drift should be reported",
    );
    remove_temporary_directory(&export_drift);

    let invalid_svg = svg_workspace("invalid-svg", "not an SVG document");
    assert_has_code(
        &inspect(&invalid_svg),
        "JACQUES-AFF-105",
        "declared SVG bytes must parse as an SVG root",
    );
    remove_temporary_directory(&invalid_svg);
}

#[test]
fn detects_svg_policy_failures_from_the_same_bytes_used_for_hashing() {
    assert_svg_failure(
        "duplicate-id",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path id=\"mark\" fill=\"#102b3a\"/><path id=\"mark\" fill=\"#102b3a\"/></svg>",
        "JACQUES-AFF-108",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "font",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><text font-family=\"Inter\">Brand</text></svg>",
        "JACQUES-AFF-109",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "raster",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><image href=\"data:image/png;base64,AAAA\"/></svg>",
        "JACQUES-AFF-110",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "raw-color",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path fill=\"#ef4444\"/></svg>",
        "JACQUES-AFF-111",
        |sidecar| sidecar,
    );
    assert_svg_failure("view-box", valid_svg(), "JACQUES-AFF-107", |sidecar| {
        sidecar.replace("viewBox: \"0 0 24 24\"", "viewBox: \"0 0 30 24\"")
    });
    assert_svg_failure("accessibility", valid_svg(), "JACQUES-AFF-113", |sidecar| {
        sidecar.replace("Primary brand mark", "Incorrect description")
    });
    assert_svg_failure(
        "doctype",
        "<!DOCTYPE svg [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path fill=\"#102b3a\"/></svg>",
        "JACQUES-AFF-105",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "duplicate-attribute",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path fill=\"#ef4444\" fill=\"#102b3a\"/></svg>",
        "JACQUES-AFF-105",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "external-image",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><image href=\"https://example.invalid/logo.png\"/></svg>",
        "JACQUES-AFF-112",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "external-style",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path style=\"fill: url(https://example.invalid/logo.svg)\"/></svg>",
        "JACQUES-AFF-112",
        |sidecar| sidecar,
    );
    assert_svg_failure(
        "foreign-object",
        "<svg viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><foreignObject><img src=\"https://example.invalid/logo.png\"/></foreignObject></svg>",
        "JACQUES-AFF-112",
        |sidecar| sidecar,
    );
}

#[test]
fn redacts_extensions_and_enforces_fixed_read_limits() {
    let redacted = svg_workspace("redacted-extension", valid_svg());
    let sidecar_path = redacted.join(SIDECAR_PATH);
    let sidecar = fs::read_to_string(&sidecar_path).expect("sidecar should read");
    fs::write(
        &sidecar_path,
        format!("x-secret: do-not-serialize\n{sidecar}"),
    )
    .expect("extended sidecar should write");
    let inspection = inspect(&redacted);
    assert!(
        inspection.is_valid(),
        "{:?}",
        inspection.report.diagnostics()
    );
    assert!(
        !serde_json::to_string(&inspection)
            .expect("inspection should serialize")
            .contains("do-not-serialize"),
        "arbitrary sidecar extensions must not cross the inspection JSON boundary"
    );
    remove_temporary_directory(&redacted);

    let too_large = svg_workspace("too-large-source", valid_svg());
    let source = fs::File::options()
        .write(true)
        .open(too_large.join("sources/brand-system.afdesign"))
        .expect("source should open for sparse sizing");
    source
        .set_len(64 * 1024 * 1024 + 1)
        .expect("source should exceed the fixed intake limit");
    assert_has_code(
        &inspect(&too_large),
        "JACQUES-AFF-114",
        "oversized opaque native sources must fail before allocation",
    );
    remove_temporary_directory(&too_large);
}

#[test]
fn inspects_png_headers_and_reports_dimension_drift() {
    let valid = png_workspace("valid", &png(48, 24), 48, 24);
    let inspection = inspect(&valid);
    assert!(
        inspection.is_valid(),
        "{:?}",
        inspection.report.diagnostics()
    );
    assert_eq!(
        inspection.exports[0]
            .dimensions
            .as_ref()
            .expect("PNG dimensions")
            .width,
        48
    );
    remove_temporary_directory(&valid);

    let wrong_dimensions = png_workspace("wrong-dimensions", &png(48, 24), 47, 24);
    assert_has_code(
        &inspect(&wrong_dimensions),
        "JACQUES-AFF-106",
        "sidecar PNG dimensions must agree with IHDR",
    );
    remove_temporary_directory(&wrong_dimensions);

    let invalid = png_workspace("invalid", b"not a PNG", 48, 24);
    assert_has_code(
        &inspect(&invalid),
        "JACQUES-AFF-105",
        "declared PNG bytes must contain a signature and IHDR header",
    );
    remove_temporary_directory(&invalid);
}

#[test]
fn refuses_workspace_escapes_and_does_not_echo_an_absolute_sidecar_path() {
    let root = svg_workspace("escape", valid_svg());
    let sidecar = root.join(SIDECAR_PATH);
    let source = fs::read_to_string(&sidecar).expect("sidecar should read");
    fs::write(
        &sidecar,
        source.replace(
            "../../sources/brand-system.afdesign",
            "../../../outside.afdesign",
        ),
    )
    .expect("escaped sidecar should write");
    assert_has_code(
        &inspect(&root),
        "JACQUES-AFF-101",
        "sidecar-relative paths must remain within the workspace",
    );

    let workspace = load_workspace(&root).expect("workspace should load");
    let absolute = "/not-a-jacques-affinity-sidecar";
    let invalid_sidecar = inspect_affinity_sidecar(&workspace, absolute);
    assert_has_code(
        &invalid_sidecar,
        "JACQUES-AFF-101",
        "absolute selected sidecar paths must fail",
    );
    assert_eq!(invalid_sidecar.sidecar_path, "<invalid-sidecar-path>");
    assert!(
        !serde_json::to_string(&invalid_sidecar)
            .expect("invalid inspection should serialize")
            .contains(absolute),
        "inspection output must not echo an invalid absolute path"
    );
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn refuses_sidecar_source_and_parent_symbolic_links() {
    let sidecar_root = svg_workspace("sidecar-symlink", valid_svg());
    let sidecar_outside = temporary_directory("sidecar-outside");
    fs::create_dir_all(&sidecar_outside).expect("outside directory should create");
    let original = sidecar_root.join(SIDECAR_PATH);
    let outside_sidecar = sidecar_outside.join("outside.affinity.yaml");
    fs::copy(&original, &outside_sidecar).expect("sidecar should copy outside");
    fs::remove_file(&original).expect("local sidecar should remove");
    symlink(&outside_sidecar, &original).expect("sidecar symlink should create");
    assert_has_code(
        &inspect(&sidecar_root),
        "JACQUES-AFF-102",
        "a selected sidecar symlink must be refused",
    );
    remove_temporary_directory(&sidecar_root);
    remove_temporary_directory(&sidecar_outside);

    let source_root = svg_workspace("source-symlink", valid_svg());
    let source_outside = temporary_directory("source-outside");
    fs::create_dir_all(&source_outside).expect("outside directory should create");
    let original = source_root.join("sources/brand-system.afdesign");
    let outside_source = source_outside.join("brand-system.afdesign");
    fs::write(&outside_source, b"opaque outside source").expect("outside source should write");
    fs::remove_file(&original).expect("local source should remove");
    symlink(&outside_source, &original).expect("source symlink should create");
    assert_has_code(
        &inspect(&source_root),
        "JACQUES-AFF-102",
        "a native-source symlink must be refused",
    );
    remove_temporary_directory(&source_root);
    remove_temporary_directory(&source_outside);

    let parent_root = svg_workspace("parent-symlink", valid_svg());
    let parent_outside = temporary_directory("parent-outside");
    fs::create_dir_all(parent_outside.join("svg")).expect("outside exports should create");
    fs::write(parent_outside.join("svg/logo-primary.svg"), valid_svg())
        .expect("outside export should write");
    fs::remove_dir_all(parent_root.join("exports")).expect("local exports should remove");
    symlink(&parent_outside, parent_root.join("exports")).expect("parent symlink should create");
    assert_has_code(
        &inspect(&parent_root),
        "JACQUES-AFF-102",
        "a symlinked export parent must be refused",
    );
    remove_temporary_directory(&parent_root);
    remove_temporary_directory(&parent_outside);
}

fn assert_svg_failure(
    label: &str,
    svg: &str,
    expected_code: &str,
    sidecar_change: impl FnOnce(String) -> String,
) {
    let root = svg_workspace(label, svg);
    let sidecar_path = root.join(SIDECAR_PATH);
    let sidecar = fs::read_to_string(&sidecar_path).expect("sidecar should read");
    fs::write(&sidecar_path, sidecar_change(sidecar)).expect("sidecar should write");
    assert_has_code(&inspect(&root), expected_code, label);
    remove_temporary_directory(&root);
}

fn inspect(root: &Path) -> jacques_runtime::AffinityInspection {
    let workspace = load_workspace(root).expect("workspace should load");
    inspect_affinity_sidecar(&workspace, SIDECAR_PATH)
}

fn assert_has_code(inspection: &jacques_runtime::AffinityInspection, expected: &str, reason: &str) {
    assert!(
        inspection
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == expected),
        "{reason}: expected {expected}; got {:?}",
        inspection.report.diagnostics()
    );
}

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/affinity-sidecar")
}

fn svg_workspace(label: &str, svg: &str) -> PathBuf {
    let root = workspace_root(label);
    fs::create_dir_all(root.join("design/affinity")).expect("sidecar directory should create");
    fs::create_dir_all(root.join("sources")).expect("source directory should create");
    fs::create_dir_all(root.join("exports/svg")).expect("export directory should create");
    let source = b"opaque Affinity document; not parseable by this adapter\n";
    fs::write(root.join("sources/brand-system.afdesign"), source).expect("source should write");
    fs::write(root.join("exports/svg/logo-primary.svg"), svg).expect("SVG should write");
    let source_digest = content_digest(source);
    let export_digest = content_digest(svg.as_bytes());
    fs::write(
        root.join(SIDECAR_PATH),
        svg_sidecar(&source_digest, &export_digest),
    )
    .expect("sidecar should write");
    root
}

fn png_workspace(label: &str, bytes: &[u8], width: u32, height: u32) -> PathBuf {
    let root = workspace_root(label);
    fs::create_dir_all(root.join("design/affinity")).expect("sidecar directory should create");
    fs::create_dir_all(root.join("sources")).expect("source directory should create");
    fs::create_dir_all(root.join("exports/png")).expect("export directory should create");
    let source = b"opaque Affinity document; not parseable by this adapter\n";
    fs::write(root.join("sources/brand-system.afdesign"), source).expect("source should write");
    fs::write(root.join("exports/png/logo-primary.png"), bytes).expect("PNG should write");
    let source_digest = content_digest(source);
    let export_digest = content_digest(bytes);
    fs::write(
        root.join(SIDECAR_PATH),
        png_sidecar(&source_digest, &export_digest, width, height),
    )
    .expect("sidecar should write");
    root
}

fn workspace_root(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    fs::create_dir_all(&root).expect("workspace root should create");
    fs::write(root.join("jacques.yaml"), MANIFEST).expect("manifest should write");
    root
}

fn svg_sidecar(source_digest: &str, export_digest: &str) -> String {
    format!(
        "schemaVersion: 1\nkind: jacques-affinity-sidecar\nsource:\n  file: ../../sources/brand-system.afdesign\n  application: affinity\n  digest: {source_digest}\nassets:\n  - id: brand.logo.primary\n    sourceName: Primary Logo\n    semanticRole: brand-mark\n    requiredVariants: [default]\n    exports:\n      - variant: default\n        format: svg\n        path: ../../exports/svg/logo-primary.svg\n        digest: {export_digest}\n        viewBox: \"0 0 24 24\"\n        allowedFonts: []\n        allowedRawColors: [\"#102b3a\"]\n        allowRasterEmbedding: false\n        accessibility:\n          title: Brand logo\n          description: Primary brand mark\n"
    )
}

fn png_sidecar(source_digest: &str, export_digest: &str, width: u32, height: u32) -> String {
    format!(
        "schemaVersion: 1\nkind: jacques-affinity-sidecar\nsource:\n  file: ../../sources/brand-system.afdesign\n  application: affinity\n  digest: {source_digest}\nassets:\n  - id: brand.logo.primary\n    sourceName: Primary Logo\n    semanticRole: brand-mark\n    requiredVariants: [default]\n    exports:\n      - variant: default\n        format: png\n        path: ../../exports/png/logo-primary.png\n        digest: {export_digest}\n        scale: 2\n        dimensions:\n          width: {width}\n          height: {height}\n"
    )
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::from(&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..]);
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

fn valid_svg() -> &'static str {
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><title>Brand logo</title><desc>Primary brand mark</desc><path id=\"mark\" fill=\"#102b3a\" d=\"M0 0h24v24H0z\"/></svg>"
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "jacques-runtime-affinity-{label}-{}-{sequence}",
        std::process::id()
    ))
}

fn remove_temporary_directory(path: &Path) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary fixture should remove");
    }
}
