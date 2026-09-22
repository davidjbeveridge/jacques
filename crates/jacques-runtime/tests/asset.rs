#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jacques_core::content_digest;
use jacques_runtime::{AssetIntakeOutcome, inspect_asset_intake};
use serde_json::Value;

const INSPECTION_SCHEMA: &str =
    include_str!("../../../schemas/jacques-asset-intake-inspection.schema.json");
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">\n  <defs>\n    <linearGradient id=\"accent\">\n      <stop offset=\"0\" stop-color=\"#102b3a\"/>\n      <stop offset=\"1\" stop-color=\"#f00000\"/>\n    </linearGradient>\n  </defs>\n  <rect width=\"24\" height=\"24\" fill=\"url(#accent)\"/>\n</svg>\n";
const SAFE_LOCAL_REFS_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n  <defs><path id=\"shape\" d=\"M0 0\"/><linearGradient id=\"accent\"><stop offset=\"0\"/></linearGradient></defs>\n  <use href=\"#shape\"/>\n  <rect fill=\"url(#accent)\"/>\n</svg>\n";
const PDF: &[u8] =
    b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
static WORKSPACE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let sequence = WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("jacques-asset-intake-{nonce}-{sequence}"));
    fs::create_dir_all(root.join("design/assets")).expect("descriptor directory");
    fs::create_dir_all(root.join("assets")).expect("asset directory");
    write_asset(
        &root,
        "design/assets/primary.asset.yaml",
        "assets/primary.svg",
        "svg",
        SVG.as_bytes(),
    );
    root
}

fn write_asset(root: &Path, descriptor: &str, asset: &str, format: &str, bytes: &[u8]) {
    let asset_path = root.join(asset);
    fs::create_dir_all(asset_path.parent().expect("asset parent")).expect("asset parent exists");
    fs::write(&asset_path, bytes).expect("asset bytes");
    let descriptor_path = root.join(descriptor);
    fs::create_dir_all(descriptor_path.parent().expect("descriptor parent"))
        .expect("descriptor parent exists");
    fs::write(
        descriptor_path,
        format!(
            "schemaVersion: \"1\"\nkind: jacques-asset-intake\nid: primary-logo\nprovenance: author-declared\nasset:\n  path: {asset}\n  format: {format}\n  sha256: {}\n",
            content_digest(bytes)
        ),
    )
    .expect("descriptor");
}

#[test]
fn accepts_exact_svg_and_pdf_descriptors_deterministically_without_workspace_discovery() {
    let root = workspace();
    make_fifo(&root, "jacques.yaml");
    make_fifo(&root, "presentation-registry.yaml");

    let first = inspect_asset_intake(&root, "design/assets/primary.asset.yaml");
    let second = inspect_asset_intake(&root, "design/assets/primary.asset.yaml");
    assert!(first.is_valid());
    assert_eq!(first, second);
    assert_eq!(first.outcome, AssetIntakeOutcome::Valid);
    assert_eq!(
        first.descriptor_path.as_deref(),
        Some("design/assets/primary.asset.yaml")
    );
    assert_eq!(
        first.asset.as_ref().map(|asset| asset.path.as_str()),
        Some("assets/primary.svg")
    );
    assert_eq!(
        first
            .asset
            .as_ref()
            .map(|asset| asset.content_security.as_str()),
        Some("static-subset-validated")
    );
    assert_eq!(
        first
            .asset
            .as_ref()
            .and_then(|asset| asset.svg.as_ref())
            .map(|svg| svg.element_count),
        Some(6)
    );
    assert!(first.descriptor_digest.is_some());
    assert!(root.join("jacques.yaml").exists());
    assert!(root.join("presentation-registry.yaml").exists());

    write_asset(
        &root,
        "design/assets/guide.asset.yaml",
        "assets/guide.pdf",
        "pdf",
        PDF,
    );
    let pdf = inspect_asset_intake(&root, "design/assets/guide.asset.yaml");
    assert!(pdf.is_valid());
    let asset = pdf.asset.expect("PDF metadata");
    assert_eq!(asset.content_security, "unassessed");
    assert_eq!(
        asset.inspection_scope,
        ["path", "digest", "container-markers"]
    );
    assert_eq!(
        asset.pdf.as_ref().map(|evidence| evidence.version.as_str()),
        Some("1.7")
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn pdf_active_content_remains_unassessed_while_container_markers_are_checked() {
    let root = workspace();
    let javascript_pdf = b"%PDF-2.0\n1 0 obj\n<< /OpenAction << /S /JavaScript /JS (private-action) >> >>\nendobj\n%%EOF\n";
    write_asset(
        &root,
        "design/assets/active.asset.yaml",
        "assets/active.pdf",
        "pdf",
        javascript_pdf,
    );
    let result = inspect_asset_intake(&root, "design/assets/active.asset.yaml");
    assert!(result.is_valid());
    let asset = result.asset.as_ref().expect("PDF metadata");
    assert_eq!(asset.content_security, "unassessed");
    assert_eq!(
        asset.pdf.as_ref().map(|evidence| evidence.version.as_str()),
        Some("2.0")
    );
    assert!(
        !serde_json::to_string(&result)
            .expect("serialized result")
            .contains("private-action")
    );

    for bytes in [
        b"%PDF-1.8\n%%EOF\n".as_slice(),
        b"x%PDF-1.7\n%%EOF\n".as_slice(),
        b"%PDF-1.7-not-a-header\n%%EOF\n".as_slice(),
        b"%PDF-1.7\nno trailer\n".as_slice(),
        b"%PDF-1.7\n%%EOF\0".as_slice(),
    ] {
        write_asset(
            &root,
            "design/assets/invalid.asset.yaml",
            "assets/invalid.pdf",
            "pdf",
            bytes,
        );
        assert_invalid(inspect_asset_intake(
            &root,
            "design/assets/invalid.asset.yaml",
        ));
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rejects_untrusted_descriptor_syntax_before_metadata_or_digest_output() {
    let root = workspace();
    let descriptor_path = root.join("design/assets/primary.asset.yaml");
    for hostile in [
        "marker: &seed [value]\n",
        "marker: *seed\n",
        "marker: !private value\n",
        "<<: { marker: private }\n",
        "id: first\nid: second\n",
        "\u{feff}schemaVersion: \"1\"\n",
        "---\n",
        "schemaVersion: \"unterminated\n",
        "private\u{001b}[31m: value\n",
    ] {
        fs::write(&descriptor_path, hostile).expect("hostile descriptor");
        let result = inspect_asset_intake(&root, "design/assets/primary.asset.yaml");
        assert_invalid(result.clone());
        let serialized = serde_json::to_string(&result).expect("serialized result");
        assert!(!serialized.contains("private"));
        assert!(!serialized.contains('\u{001b}'));
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rejects_svg_execution_namespaces_resources_and_unresolved_references() {
    let root = workspace();
    for source in [
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><foreignObject/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><text>unsafe</text></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><style/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><animate/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><a/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><image/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"urn:private\"><rect/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xml:base=\"https://private.example\"><rect/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect style=\"fill:red\"/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect onload=\"private()\"/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><use href=\"https://private.example/a.svg\"/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect fill=\"data:image/svg+xml,private\"/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect id=\"same\"/><path id=\"same\"/></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect fill=\"url(#missing)\"/></svg>",
        "<!DOCTYPE svg><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "<?private value?><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"1\" width=\"2\"/></svg>",
    ] {
        write_asset(
            &root,
            "design/assets/invalid.asset.yaml",
            "assets/invalid.svg",
            "svg",
            source.as_bytes(),
        );
        let result = inspect_asset_intake(&root, "design/assets/invalid.asset.yaml");
        assert_invalid(result.clone());
        assert_eq!(result.report.diagnostics()[0].code, "JACQUES-ASSET-107");
        assert!(
            !serde_json::to_string(&result)
                .expect("serialized result")
                .contains("private")
        );
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn accepts_only_resolved_local_svg_references() {
    let root = workspace();
    write_asset(
        &root,
        "design/assets/local-refs.asset.yaml",
        "assets/local-refs.svg",
        "svg",
        SAFE_LOCAL_REFS_SVG.as_bytes(),
    );
    let result = inspect_asset_intake(&root, "design/assets/local-refs.asset.yaml");
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result
            .asset
            .as_ref()
            .and_then(|asset| asset.svg.as_ref())
            .map(|svg| svg.element_count),
        Some(7)
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn enforces_svg_bounds_and_path_format_agreement() {
    let root = workspace();
    let deep = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}{} </svg>",
        "<g>".repeat(64),
        "</g>".repeat(64)
    );
    write_asset(
        &root,
        "design/assets/deep.asset.yaml",
        "assets/deep.svg",
        "svg",
        deep.as_bytes(),
    );
    assert_invalid(inspect_asset_intake(&root, "design/assets/deep.asset.yaml"));

    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
        " ".repeat(64 * 1024 + 1)
    );
    write_asset(
        &root,
        "design/assets/text.asset.yaml",
        "assets/text.svg",
        "svg",
        text.as_bytes(),
    );
    assert_invalid(inspect_asset_intake(&root, "design/assets/text.asset.yaml"));

    write_asset(
        &root,
        "design/assets/suffix.asset.yaml",
        "assets/suffix.pdf",
        "svg",
        SVG.as_bytes(),
    );
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/suffix.asset.yaml",
    ));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
#[allow(clippy::too_many_lines)] // The no-follow matrix is intentionally kept in one ordered proof.
fn refuses_direct_and_intermediate_symlinks_nonregular_and_oversized_inputs() {
    let root = workspace();
    let outside = root.with_extension("outside");
    fs::write(&outside, "outside").expect("outside target");

    fs::remove_file(root.join("design/assets/primary.asset.yaml")).expect("descriptor remove");
    symlink(&outside, root.join("design/assets/primary.asset.yaml")).expect("descriptor symlink");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(root.join("design/assets/primary.asset.yaml"))
        .expect("descriptor symlink remove");
    write_asset(
        &root,
        "design/assets/primary.asset.yaml",
        "assets/primary.svg",
        "svg",
        SVG.as_bytes(),
    );

    fs::remove_file(root.join("assets/primary.svg")).expect("asset remove");
    symlink(&outside, root.join("assets/primary.svg")).expect("asset symlink");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(root.join("assets/primary.svg")).expect("asset symlink remove");

    let descriptor_parent = root.with_extension("descriptor-parent");
    fs::rename(root.join("design/assets"), &descriptor_parent).expect("move descriptor parent");
    symlink(&descriptor_parent, root.join("design/assets")).expect("descriptor parent symlink");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(root.join("design/assets")).expect("descriptor parent symlink cleanup");
    fs::rename(&descriptor_parent, root.join("design/assets")).expect("restore descriptor parent");

    let asset_parent = root.with_extension("asset-parent");
    fs::rename(root.join("assets"), &asset_parent).expect("move asset parent");
    symlink(&asset_parent, root.join("assets")).expect("asset parent symlink");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(root.join("assets")).expect("asset parent symlink cleanup");
    fs::rename(&asset_parent, root.join("assets")).expect("restore asset parent");

    fs::remove_file(root.join("design/assets/primary.asset.yaml")).expect("descriptor remove");
    fs::write(
        root.join("design/assets/primary.asset.yaml"),
        vec![b'x'; 256 * 1024 + 1],
    )
    .expect("oversized descriptor");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(root.join("design/assets/primary.asset.yaml"))
        .expect("oversized descriptor cleanup");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::create_dir(root.join("design/assets/primary.asset.yaml")).expect("nonregular descriptor");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_dir(root.join("design/assets/primary.asset.yaml"))
        .expect("nonregular descriptor cleanup");
    write_asset(
        &root,
        "design/assets/primary.asset.yaml",
        "assets/primary.svg",
        "svg",
        SVG.as_bytes(),
    );

    fs::remove_file(root.join("assets/primary.svg")).expect("asset remove");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::write(root.join("assets/primary.svg"), SVG).expect("asset restore");
    fs::write(
        root.join("assets/primary.svg"),
        vec![b'x'; 16 * 1024 * 1024 + 1],
    )
    .expect("oversized asset");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));

    fs::remove_file(root.join("assets/primary.svg")).expect("asset remove");
    fs::create_dir(root.join("assets/primary.svg")).expect("nonregular asset");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_dir(root.join("assets/primary.svg")).expect("nonregular cleanup");

    let moved = root.with_extension("moved");
    fs::rename(&root, &moved).expect("move root");
    symlink(&moved, &root).expect("root symlink");
    assert_invalid(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ));
    fs::remove_file(&root).expect("root symlink cleanup");
    fs::remove_dir_all(&moved).expect("moved cleanup");
    fs::remove_file(outside).expect("outside cleanup");
}

#[test]
fn fifo_inputs_refuse_with_bounded_completion_and_never_expose_partial_metadata() {
    let root = workspace();
    fs::remove_file(root.join("design/assets/primary.asset.yaml")).expect("descriptor remove");
    make_fifo(&root.join("design/assets"), "primary.asset.yaml");
    assert_refuses_within(&root, "design/assets/primary.asset.yaml");
    fs::remove_file(root.join("design/assets/primary.asset.yaml")).expect("fifo cleanup");
    write_asset(
        &root,
        "design/assets/primary.asset.yaml",
        "assets/primary.svg",
        "svg",
        SVG.as_bytes(),
    );
    fs::remove_file(root.join("assets/primary.svg")).expect("asset remove");
    make_fifo(&root.join("assets"), "primary.svg");
    assert_refuses_within(&root, "design/assets/primary.asset.yaml");
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn inspection_schema_enforces_valid_and_invalid_field_invariants() {
    let schema: Value = serde_json::from_str(INSPECTION_SCHEMA).expect("inspection schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("inspection schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema should compile");
    let root = workspace();
    let valid = serde_json::to_value(inspect_asset_intake(
        &root,
        "design/assets/primary.asset.yaml",
    ))
    .expect("valid inspection JSON");
    assert!(validator.is_valid(&valid));

    let invalid = serde_json::to_value(inspect_asset_intake(
        &root,
        "design/assets/missing.asset.yaml",
    ))
    .expect("invalid inspection JSON");
    assert!(validator.is_valid(&invalid));

    let mut valid_missing_asset = valid.clone();
    valid_missing_asset
        .as_object_mut()
        .expect("valid object")
        .remove("asset");
    assert!(!validator.is_valid(&valid_missing_asset));

    let mut invalid_with_digest = invalid.clone();
    invalid_with_digest
        .as_object_mut()
        .expect("invalid object")
        .insert(
            "descriptorDigest".to_owned(),
            Value::String(content_digest(b"should-not-be-present")),
        );
    assert!(!validator.is_valid(&invalid_with_digest));

    let mut invalid_empty_diagnostics = invalid;
    invalid_empty_diagnostics["report"]["diagnostics"] = Value::Array(Vec::new());
    assert!(!validator.is_valid(&invalid_empty_diagnostics));
    fs::remove_dir_all(root).expect("cleanup");
}

fn assert_refuses_within(root: &Path, descriptor: &str) {
    let started = Instant::now();
    assert_invalid(inspect_asset_intake(root, descriptor));
    assert!(started.elapsed() < Duration::from_secs(2));
}

fn assert_invalid(result: jacques_runtime::AssetIntakeInspection) {
    assert!(!result.is_valid());
    assert_eq!(result.outcome, AssetIntakeOutcome::Invalid);
    assert!(result.descriptor_path.is_none());
    assert!(result.descriptor_digest.is_none());
    assert!(result.asset.is_none());
    assert!(!result.report.diagnostics().is_empty());
    let json = serde_json::to_value(result).expect("inspection JSON");
    assert!(json.get("descriptorPath").is_none());
    assert!(json.get("descriptorDigest").is_none());
    assert!(json.get("asset").is_none());
}

fn make_fifo(directory: &Path, name: &str) {
    let status = Command::new("mkfifo")
        .arg(directory.join(name))
        .status()
        .expect("mkfifo should start");
    assert!(status.success());
}
