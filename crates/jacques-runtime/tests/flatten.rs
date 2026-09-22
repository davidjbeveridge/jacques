#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jacques_core::content_digest;
use jacques_runtime::{DesignContractFlattenClassification, flatten_design_contract};

const BASE: &str = "---\nname: Layered Example\ncolors:\n  primary: \"#102b3a\"\n---\n# Product\n";
const PARENT: &str =
    "---\nx-jacques:\n  extends: ../DESIGN.md\nspacing:\n  md: 16px\n---\n# Product\n";
const LEAF: &str = "---\nx-jacques:\n  extends: ../../design/shared.md\n  surface: web\ncomponents:\n  button:\n    backgroundColor: \"{colors.primary}\"\n---\n# Product\n";
const EXPECTED: &str = "---\nname: Layered Example\ncolors:\n  primary: \"#102b3a\"\nspacing:\n  md: 16px\nx-jacques:\n  extends: ../../design/shared.md\n  surface: web\ncomponents:\n  button:\n    backgroundColor: \"{colors.primary}\"\n---\n# Product\n";
const FLATTEN_SCHEMA: &str =
    include_str!("../../../schemas/jacques-design-contract-flatten.schema.json");
static WORKSPACE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sequence = WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("jacques-flatten-{nonce}-{sequence}"));
    fs::create_dir_all(root.join("design")).unwrap();
    fs::create_dir_all(root.join("apps/web")).unwrap();
    fs::write(root.join("jacques.yaml"), "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: layered-test\nversion: 0.1.0\nrepository:\n  role: application-system\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n    - design/shared.md\n    - apps/web/DESIGN.md\n  surfaceContracts:\n    web: apps/web/DESIGN.md\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: apps/web\n    adapter:\n      id: jacques/react-css-modules\n      version: ^0.1\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n").unwrap();
    fs::write(root.join("DESIGN.md"), BASE).unwrap();
    fs::write(root.join("design/shared.md"), PARENT).unwrap();
    fs::write(root.join("apps/web/DESIGN.md"), LEAF).unwrap();
    root
}

#[test]
fn resolves_three_declared_layers_losslessly_with_exact_provenance() {
    let root = workspace();
    let first = flatten_design_contract(&root, "web");
    let second = flatten_design_contract(&root, "web");
    assert_eq!(first, second);
    assert_eq!(
        first.classification,
        DesignContractFlattenClassification::Lossless
    );
    assert_eq!(first.source.as_deref(), Some(EXPECTED));
    assert_eq!(first.layers.len(), 3);
    assert_eq!(
        first
            .layers
            .iter()
            .map(|layer| layer.role.as_str())
            .collect::<Vec<_>>(),
        vec!["base", "parent", "leaf"]
    );
    assert_eq!(
        first.surface.as_ref().map(|surface| surface.id.as_str()),
        Some("web")
    );
    assert!(first.output_digest.is_some() && first.manifest_digest.is_some());
    assert_eq!(
        first.output_digest.as_deref(),
        first
            .source
            .as_deref()
            .map(|source| content_digest(source.as_bytes()))
            .as_deref()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn does_not_open_or_mutate_the_declared_presentation_registry() {
    let root = workspace();
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    fs::write(
        root.join("jacques.yaml"),
        manifest.replace(
            "  surfaceContracts:\n    web: apps/web/DESIGN.md\n",
            "  surfaceContracts:\n    web: apps/web/DESIGN.md\n  registry: presentation-registry.yaml\n",
        ),
    )
    .unwrap();
    let registry = root.join("presentation-registry.yaml");
    fs::create_dir(&registry).unwrap();
    let result = flatten_design_contract(&root, "web");
    assert_eq!(
        result.classification,
        DesignContractFlattenClassification::Lossless
    );
    assert!(registry.is_dir());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn flatten_result_schema_accepts_complete_and_unavailable_results() {
    let schema: serde_json::Value = serde_json::from_str(FLATTEN_SCHEMA).unwrap();
    jsonschema::draft202012::meta::validate(&schema).unwrap();
    let validator = jsonschema::draft202012::options().build(&schema).unwrap();
    let root = workspace();
    let complete = serde_json::to_value(flatten_design_contract(&root, "web")).unwrap();
    assert!(validator.is_valid(&complete));
    let unavailable = serde_json::to_value(flatten_design_contract(&root, "unknown")).unwrap();
    assert!(validator.is_valid(&unavailable));

    let mut lossless_without_source = complete.clone();
    lossless_without_source["source"] = serde_json::Value::Null;
    assert!(!validator.is_valid(&lossless_without_source));

    let mut lossless_with_diagnostic = complete.clone();
    lossless_with_diagnostic["diagnostics"] = unavailable["diagnostics"].clone();
    assert!(!validator.is_valid(&lossless_with_diagnostic));

    let mut unavailable_with_source = unavailable.clone();
    unavailable_with_source["source"] = complete["source"].clone();
    assert!(!validator.is_valid(&unavailable_with_source));

    let mut unavailable_with_layers = unavailable.clone();
    unavailable_with_layers["layers"] = complete["layers"].clone();
    assert!(!validator.is_valid(&unavailable_with_layers));

    let mut unavailable_without_diagnostic = unavailable;
    unavailable_without_diagnostic["diagnostics"] = serde_json::Value::Array(Vec::new());
    assert!(!validator.is_valid(&unavailable_without_diagnostic));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_manifest_alias_fanout_before_manifest_deserialization() {
    let root = workspace();
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    let aliases = "*seed,".repeat(16_384);
    let source = format!("seed: &seed [value]\nfanout: [{aliases}]\n{manifest}");
    assert!(source.len() <= 1024 * 1024);
    fs::write(root.join("jacques.yaml"), source).unwrap();
    let result = flatten_design_contract(&root, "web");
    assert_unavailable(result.clone());
    assert_eq!(result.diagnostics[0].code, "JACQUES-DESIGN-FLATTEN-116");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_manifest_aliases_concealed_after_every_libyaml_line_break() {
    for line_break in ['\u{0085}', '\u{2028}', '\u{2029}'] {
        let root = workspace();
        let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
        fs::write(
            root.join("jacques.yaml"),
            format!(
                "list:\n  - dummy{line_break}  - &seed [value]{line_break}  - *seed\n{manifest}"
            ),
        )
        .unwrap();
        let result = flatten_design_contract(&root, "web");
        assert_unavailable(result.clone());
        assert_eq!(result.diagnostics[0].code, "JACQUES-DESIGN-FLATTEN-116");
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn refuses_manifest_document_and_bom_prefixed_adjacent_flow_fanout_before_parsing() {
    for prefix in [
        "--- {\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n",
        "\u{feff}{\"seed\":&seed [value],\"fanout\":[*seed,*seed]}\n",
    ] {
        let root = workspace();
        let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
        fs::write(root.join("jacques.yaml"), format!("{prefix}{manifest}")).unwrap();
        let result = flatten_design_contract(&root, "web");
        assert_unavailable(result.clone());
        assert_eq!(result.diagnostics[0].code, "JACQUES-DESIGN-FLATTEN-116");
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn malformed_or_over_nested_yaml_is_unavailable_without_echoing_source() {
    let root = workspace();
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    for hostile_prefix in [
        "private-malformed-marker: [unterminated\n".to_owned(),
        "%TAG !private!\nprivate-directive-marker: true\n".to_owned(),
        "private-nul-marker: \0\n".to_owned(),
        format!(
            "private-nesting-marker: {}value{}\n",
            "[".repeat(256),
            "]".repeat(256)
        ),
    ] {
        fs::write(
            root.join("jacques.yaml"),
            format!("{hostile_prefix}{manifest}"),
        )
        .unwrap();
        let result = flatten_design_contract(&root, "web");
        assert_unavailable(result.clone());
        assert!(!serde_json::to_string(&result).unwrap().contains("private-"));
    }

    fs::write(
        root.join("apps/web/DESIGN.md"),
        "---\nprivate-layer-marker: [unterminated\nx-jacques:\n  surface: web\n---\n# Product\n",
    )
    .unwrap();
    let layer = flatten_design_contract(&root, "web");
    assert_unavailable(layer.clone());
    assert!(
        !serde_json::to_string(&layer)
            .unwrap()
            .contains("private-layer-marker")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn accepts_manifest_command_argv_and_quoted_marker_text() {
    let root = workspace();
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    fs::write(
        root.join("jacques.yaml"),
        manifest.replace(
            "validation:\n  commands: []",
            "validation:\n  commands:\n    - id: marker-argv\n      argv:\n        - printf x > out\n        - \"literal ! * & |\"",
        ),
    )
    .unwrap();
    let result = flatten_design_contract(&root, "web");
    assert_eq!(
        result.classification,
        DesignContractFlattenClassification::Lossless
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_explicit_known_one_to_one_bindings_and_well_formed_parent_controls() {
    let root = workspace();
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    fs::write(
        root.join("jacques.yaml"),
        manifest.replace("  surfaceContracts:\n    web: apps/web/DESIGN.md\n", ""),
    )
    .unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(root.join("jacques.yaml"), manifest.clone()).unwrap();
    assert_unavailable(flatten_design_contract(&root, "unknown"));

    let shared_leaf_manifest = manifest
        .replace(
            "surfaces:\n  - id: web",
            "surfaces:\n  - id: native\n    path: apps/native\n    adapter:\n      id: jacques/swiftui\n      version: ^0.1\n    capabilityProfile: native-default\n  - id: web",
        )
        .replace(
            "  surfaceContracts:\n    web: apps/web/DESIGN.md",
            "  surfaceContracts:\n    native: apps/web/DESIGN.md\n    web: apps/web/DESIGN.md",
        );
    fs::write(root.join("jacques.yaml"), shared_leaf_manifest).unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(root.join("jacques.yaml"), manifest).unwrap();

    fs::write(
        root.join("design/shared.md"),
        PARENT.replace(
            "extends: ../DESIGN.md",
            "extends: ../DESIGN.md\n  surface: parent",
        ),
    )
    .unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace(
            "extends: ../DESIGN.md",
            "extends: ../DESIGN.md\n  unsupported: value",
        ),
    )
    .unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace(
            "x-jacques:\n  extends: ../DESIGN.md",
            "x-jacques: malformed",
        ),
    )
    .unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace("x-jacques:\n  extends: ../DESIGN.md", "x-jacques: {}"),
    )
    .unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::write(
        root.join("apps/web/DESIGN.md"),
        "---\nname: [private-layer-marker\n---\n# Product\n",
    )
    .unwrap();
    let malformed = flatten_design_contract(&root, "web");
    assert_unavailable(malformed.clone());
    assert!(
        !serde_json::to_string(&malformed)
            .unwrap()
            .contains("private-layer-marker")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_absolute_traversal_self_and_undeclared_nearby_parents_without_reading_them() {
    let root = workspace();
    for extends in [
        "/outside.md",
        "../../../outside.md",
        "DESIGN.md",
        "base?.md",
        "base#fragment.md",
    ] {
        fs::write(
            root.join("apps/web/DESIGN.md"),
            LEAF.replace("../../design/shared.md", extends),
        )
        .unwrap();
        assert_unavailable(flatten_design_contract(&root, "web"));
    }
    fs::write(root.join("nearby.md"), vec![0xff, 0xfe]).unwrap();
    fs::write(
        root.join("apps/web/DESIGN.md"),
        LEAF.replace("../../design/shared.md", "../../nearby.md"),
    )
    .unwrap();
    let undeclared = flatten_design_contract(&root, "web");
    assert_unavailable(undeclared.clone());
    assert_eq!(undeclared.diagnostics[0].code, "JACQUES-DESIGN-FLATTEN-113");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn accepts_exactly_sixteen_layers_and_refuses_seventeen() {
    let sixteen = chain_workspace(16);
    let result = flatten_design_contract(&sixteen, "web");
    assert_eq!(
        result.classification,
        DesignContractFlattenClassification::Lossless
    );
    assert_eq!(result.layers.len(), 16);
    fs::remove_dir_all(sixteen).unwrap();

    let seventeen = chain_workspace(17);
    assert_unavailable(flatten_design_contract(&seventeen, "web"));
    fs::remove_dir_all(seventeen).unwrap();
}

#[test]
fn refuses_root_manifest_intermediate_and_nonregular_inputs_without_output() {
    let root = workspace();
    let root_link = root.with_extension("root-link");
    symlink(&root, &root_link).unwrap();
    assert_unavailable(flatten_design_contract(&root_link, "web"));
    fs::remove_file(root_link).unwrap();
    fs::remove_dir_all(root).unwrap();

    let root = workspace();
    let external_manifest = root.with_extension("outside-manifest");
    fs::write(
        &external_manifest,
        fs::read(root.join("jacques.yaml")).unwrap(),
    )
    .unwrap();
    fs::remove_file(root.join("jacques.yaml")).unwrap();
    symlink(&external_manifest, root.join("jacques.yaml")).unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(external_manifest).unwrap();

    let root = workspace();
    let external_design = root.with_extension("outside-design");
    fs::create_dir_all(&external_design).unwrap();
    fs::write(external_design.join("shared.md"), PARENT).unwrap();
    fs::remove_dir_all(root.join("design")).unwrap();
    symlink(&external_design, root.join("design")).unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::remove_dir_all(&root).unwrap();
    fs::remove_dir_all(external_design).unwrap();

    let root = workspace();
    fs::remove_file(root.join("design/shared.md")).unwrap();
    fs::create_dir(root.join("design/shared.md")).unwrap();
    assert_unavailable(flatten_design_contract(&root, "web"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_manifest_and_layer_fifos_with_bounded_completion() {
    let root = workspace();
    fs::remove_file(root.join("jacques.yaml")).unwrap();
    make_fifo(&root, "jacques.yaml");
    assert_refuses_within(root.clone());
    fs::remove_dir_all(root).unwrap();

    let root = workspace();
    fs::remove_file(root.join("apps/web/DESIGN.md")).unwrap();
    make_fifo(&root.join("apps/web"), "DESIGN.md");
    assert_refuses_within(root.clone());
    fs::remove_dir_all(root).unwrap();
}

fn assert_unavailable(result: jacques_runtime::DesignContractFlattenResult) {
    let jacques_runtime::DesignContractFlattenResult {
        classification,
        source,
        output_digest,
        manifest_digest,
        surface,
        layers,
        diagnostics,
        ..
    } = result;
    assert_eq!(
        classification,
        DesignContractFlattenClassification::Unavailable
    );
    assert!(source.is_none());
    assert!(output_digest.is_none());
    assert!(manifest_digest.is_none());
    assert!(surface.is_none());
    assert!(layers.is_empty());
    assert!(!diagnostics.is_empty());
}

fn make_fifo(directory: &Path, name: &str) {
    let status = Command::new("mkfifo")
        .arg(directory.join(name))
        .status()
        .unwrap();
    assert!(status.success());
}

fn assert_refuses_within(root: PathBuf) {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(flatten_design_contract(&root, "web"));
    });
    let result = receiver
        .recv_timeout(Duration::from_secs(1))
        .expect("read-only flatten must not block on a FIFO");
    assert_unavailable(result);
}

fn chain_workspace(depth: usize) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("jacques-flatten-chain-{depth}-{nonce}"));
    fs::create_dir_all(root.join("chain")).unwrap();
    fs::create_dir_all(root.join("apps/web")).unwrap();
    let mut entry_points = String::new();
    for index in 0..depth {
        use std::fmt::Write as _;
        writeln!(&mut entry_points, "    - chain/{index}.md").unwrap();
    }
    fs::write(
        root.join("jacques.yaml"),
        format!(
            "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: layered-chain\nversion: 0.1.0\nrepository:\n  role: application-system\n  topology: embedded\ndesign:\n  entryPoints:\n{entry_points}  surfaceContracts:\n    web: chain/{}.md\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: apps/web\n    adapter:\n      id: jacques/react-css-modules\n      version: ^0.1\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n",
            depth - 1
        ),
    )
    .unwrap();
    fs::write(
        root.join("chain/0.md"),
        "---\nname: Chain\n---\n# Product\n",
    )
    .unwrap();
    for index in 1..depth {
        let leaf_control = if index + 1 == depth {
            "\n  surface: web"
        } else {
            ""
        };
        fs::write(
            root.join(format!("chain/{index}.md")),
            format!(
                "---\nx-jacques:\n  extends: {}.md{leaf_control}\nlayer{index}: true\n---\n# Product\n",
                index - 1
            ),
        )
        .unwrap();
    }
    root
}

#[test]
fn refuses_surface_mismatch_undeclared_parent_and_nonportable_extends() {
    let root = workspace();
    fs::write(
        root.join("apps/web/DESIGN.md"),
        LEAF.replace("surface: web", "surface: ios"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::write(
        root.join("apps/web/DESIGN.md"),
        LEAF.replace("../../design/shared.md", "../../nearby.md"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::write(
        root.join("apps/web/DESIGN.md"),
        LEAF.replace("../../design/shared.md", "https://example.test/base.md"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_cycles_unsupported_controls_body_differences_and_collisions() {
    let root = workspace();
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace("../DESIGN.md", "../apps/web/DESIGN.md"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    for unsupported in [
        "modes:\n  dark: {}\nspacing:",
        "profiles:\n  wide: {}\nspacing:",
        "mappings:\n  compact: wide\nspacing:",
    ] {
        fs::write(
            root.join("design/shared.md"),
            PARENT.replace("spacing:", unsupported),
        )
        .unwrap();
        assert_eq!(
            flatten_design_contract(&root, "web").classification,
            DesignContractFlattenClassification::Unavailable
        );
    }
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace(
            "x-jacques:\n  extends: ../DESIGN.md\nspacing:",
            "x-jacques:\n  extends: ../DESIGN.md\n  nested:\n    modes:\n      dark: {}\nspacing:",
        ),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace("# Product", "# Other"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::write(
        root.join("design/shared.md"),
        PARENT.replace("spacing:", "colors:\n  primary: \"#ffffff\"\nspacing:"),
    )
    .unwrap();
    assert_eq!(
        flatten_design_contract(&root, "web").classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_layer_and_workspace_symlinks_non_utf8_and_oversized_inputs_without_output() {
    let root = workspace();
    let external = root.with_extension("external");
    fs::write(&external, LEAF).unwrap();
    fs::remove_file(root.join("apps/web/DESIGN.md")).unwrap();
    symlink(&external, root.join("apps/web/DESIGN.md")).unwrap();
    let linked = flatten_design_contract(&root, "web");
    assert_eq!(
        linked.classification,
        DesignContractFlattenClassification::Unavailable
    );
    assert!(linked.source.is_none() && linked.output_digest.is_none() && linked.layers.is_empty());
    fs::remove_file(root.join("apps/web/DESIGN.md")).unwrap();
    fs::write(root.join("apps/web/DESIGN.md"), vec![0xff, 0xfe]).unwrap();
    let non_utf8 = flatten_design_contract(&root, "web");
    assert_eq!(
        non_utf8.classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::write(root.join("apps/web/DESIGN.md"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let oversized = flatten_design_contract(&root, "web");
    assert_eq!(
        oversized.classification,
        DesignContractFlattenClassification::Unavailable
    );
    fs::remove_dir_all(&root)
        .or_else(|_| fs::remove_dir_all(&root))
        .unwrap();
    fs::remove_file(external).unwrap();
}
