use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use jacques_core::{
    BrandSnapshotSnapshot, RegistrySnapshot, content_digest, generate_local_lockfile_with_brand,
    validate_manifest_yaml,
};
use jacques_runtime::{
    LOCKFILE_FILE_NAME, ReadOnlyWorkspace, resolve_workspace_semantic_presentation,
    resolve_workspace_semantic_presentation_at_path, resolved_presentation_input,
};

const BRAND: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

const REGISTRY: &str = r##"schemaVersion: "1.1"
kind: jacques-presentation-registry
id: runtime-semantic-fixture
version: 1.1.0
defaultMode: light
modes:
  - id: light
  - id: dark
    extends: light
capabilityProfiles:
  - id: full
surfaces:
  - id: web
variables:
  - id: canvas
    type: color
    kind: color
    ownership: brand-derived
    derivesFrom: brand.color.canvas
    resolution:
      base: { kind: brand-color, id: brand-blue }
      modeOverrides:
        dark: { kind: brand-color, id: neutral-ink }
  - id: text
    type: color
    kind: color
    ownership: application-owned
    resolution:
      base: { kind: literal, value: "#ffffff" }
  - id: accent
    type: color
    kind: color
    ownership: application-owned
    resolution:
      base: { kind: literal, value: "#112233" }
      modeOverrides:
        dark: { kind: literal, value: "#334455" }
"##;

const MANIFEST: &str = r#"schemaVersion: "1.1"
kind: jacques-manifest
id: runtime-semantic-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
  brandSnapshot: brand-snapshot.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: app
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
    capabilityProfile: full
generated:
  - path: app/src/jacques
    owner: web
validation:
  commands:
    - id: test
      argv: [pnpm, test]
"#;

struct SemanticWorkspace {
    root: PathBuf,
}

impl SemanticWorkspace {
    fn create() -> Self {
        Self::create_with_registry(REGISTRY)
    }

    fn create_with_registry(registry: &str) -> Self {
        let root = temporary_directory("semantic-resolution");
        fs::create_dir_all(root.join("app/src/jacques")).expect("workspace directories");
        fs::write(root.join("DESIGN.md"), "# Fixture\n").expect("design entry point");
        fs::write(root.join("jacques.yaml"), MANIFEST).expect("manifest");
        fs::write(root.join("presentation-registry.yaml"), registry).expect("registry");
        fs::write(root.join("brand-snapshot.yaml"), BRAND).expect("brand");

        let manifest = validate_manifest_yaml(MANIFEST)
            .manifest
            .expect("v1.1 manifest should validate");
        let lock = generate_local_lockfile_with_brand(
            &manifest,
            &content_digest(MANIFEST.as_bytes()),
            Some(&RegistrySnapshot {
                path: "presentation-registry.yaml".to_owned(),
                contents: registry.to_owned(),
            }),
            Some(&BrandSnapshotSnapshot {
                path: "brand-snapshot.yaml".to_owned(),
                contents: BRAND.to_owned(),
            }),
        );
        assert!(lock.is_valid(), "{:#?}", lock.report.diagnostics());
        fs::write(
            root.join(LOCKFILE_FILE_NAME),
            lock.canonical_json.expect("canonical lockfile"),
        )
        .expect("lockfile");
        Self { root }
    }

    fn input_bytes(&self) -> Vec<Vec<u8>> {
        [
            "jacques.yaml",
            "presentation-registry.yaml",
            "brand-snapshot.yaml",
            LOCKFILE_FILE_NAME,
        ]
        .into_iter()
        .map(|path| fs::read(self.root.join(path)).expect("semantic input"))
        .collect()
    }
}

#[test]
fn refuses_effective_constraint_failures_without_returning_values() {
    let constrained = format!(
        "{REGISTRY}  - id: daylight-only\n    type: string\n    kind: enum\n    ownership: application-owned\n    resolution:\n      base: {{ kind: literal, value: daylight }}\n    constraints:\n      - kind: modes\n        allowed: [light]\n"
    );
    let workspace = SemanticWorkspace::create_with_registry(&constrained);
    assert_eq!(
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", Some("dark")),
        Err("semantic presentation resolution was refused by registry constraints".to_owned())
    );
}

impl Drop for SemanticWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn rejects_malformed_request_identifiers_before_opening_the_workspace() {
    let root = temporary_directory("semantic-resolution-malformed-path");
    let missing = root.join("missing");

    for surface in ["a", "Web", "../web", &"w".repeat(65)] {
        assert_eq!(
            resolve_workspace_semantic_presentation_at_path(&missing, surface, None),
            Err("presentation resolve requires a lowercase surface identifier".to_owned())
        );
    }
    assert_eq!(
        resolve_workspace_semantic_presentation_at_path(&missing, "web", Some("Dark")),
        Err("presentation resolve requires a lowercase mode identifier".to_owned())
    );
    assert_eq!(
        resolve_workspace_semantic_presentation_at_path(&missing, "web", None),
        Err("read-only workspace root is missing, symbolic-linked, or unsafe".to_owned())
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_malformed_request_identifiers_before_reading_the_manifest() {
    let root = temporary_directory("semantic-resolution-malformed-descriptor");
    let workspace = ReadOnlyWorkspace::open(&root).expect("empty root should be safe to open");

    assert_eq!(
        resolve_workspace_semantic_presentation(&workspace, "../web", None),
        Err("presentation resolve requires a lowercase surface identifier".to_owned())
    );
    assert_eq!(
        resolve_workspace_semantic_presentation(&workspace, "web", Some("../dark")),
        Err("presentation resolve requires a lowercase mode identifier".to_owned())
    );
    assert_eq!(
        resolve_workspace_semantic_presentation(&workspace, "web", None),
        Err(
            "declared input is missing, symbolic-linked, non-regular, or has an unsafe parent"
                .to_owned()
        )
    );
    drop(workspace);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn projects_only_a_valid_bound_resolution_into_adapter_input() {
    let workspace = SemanticWorkspace::create();
    let resolution =
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", Some("dark"))
            .expect("bound semantic resolution");
    let input = resolved_presentation_input(&resolution).expect("adapter projection input");

    assert_eq!(resolution.adapter_version_requirement, "^0.1");
    assert_eq!(input.schema_version, "jacques-presentation-resolution/v1");
    assert_eq!(input.surface_id, "web");
    assert_eq!(input.capability_profile_id, "full");
    assert_eq!(input.mode_id, "dark");
    assert_eq!(
        input
            .values
            .iter()
            .map(|value| (value.variable_id.as_str(), value.value.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("accent", "#334455"),
            ("canvas", "#102B3A"),
            ("text", "#ffffff"),
        ]
    );
    assert!(
        !input
            .canonical_json()
            .expect("canonical adapter input")
            .contains("provenance")
    );
    assert_eq!(
        input.receipt().expect("first receipt"),
        input.receipt().expect("second receipt")
    );

    let mut altered = resolution;
    altered
        .values
        .get_mut("canvas")
        .expect("canvas value")
        .variable_id = "other".to_owned();
    assert_eq!(
        resolved_presentation_input(&altered),
        Err("semantic presentation resolution cannot be projected".to_owned())
    );
}

#[test]
fn resolves_bound_v11_semantics_for_default_and_explicit_mode_without_writes() {
    let workspace = SemanticWorkspace::create();
    let before = workspace.input_bytes();

    let default = resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None)
        .expect("default mode should resolve");
    assert!(
        default.report.is_valid(),
        "{:#?}",
        default.report.diagnostics()
    );
    assert_eq!(default.surface_id, "web");
    assert_eq!(default.adapter_id, "jacques/react-css-modules");
    assert_eq!(default.adapter_version_requirement, "^0.1");
    assert_eq!(default.capability_profile_id, "full");
    assert_eq!(default.mode_id, "light");
    assert_eq!(default.values["canvas"].value, "#0F4C81");
    assert_eq!(default.values["canvas"].provenance[0].layer, "base");
    assert_eq!(default.values["canvas"].provenance.len(), 1);
    assert_eq!(default.values["canvas"].provenance[0].layer, "base");
    assert!(
        default.values["canvas"].provenance[0]
            .source
            .contains("canvas")
    );

    let dark =
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", Some("dark"))
            .expect("explicit mode should resolve");
    assert!(dark.report.is_valid(), "{:#?}", dark.report.diagnostics());
    assert_eq!(dark.adapter_version_requirement, "^0.1");
    assert_eq!(dark.mode_id, "dark");
    assert_eq!(dark.values["canvas"].value, "#102B3A");
    assert_eq!(
        dark.values["canvas"]
            .provenance
            .last()
            .map(|item| item.layer.as_str()),
        Some("mode")
    );
    assert_eq!(
        workspace.input_bytes(),
        before,
        "resolution must not write inputs"
    );
}

#[test]
fn rejects_v1_unknown_surface_unknown_mode_and_lock_drift() {
    let workspace = SemanticWorkspace::create();
    fs::write(
        workspace.root.join("jacques.yaml"),
        MANIFEST.replacen("1.1", "1.0", 1),
    )
    .expect("v1 manifest");
    assert!(matches!(
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None),
        Err(reason) if reason == "workspace manifest is invalid" || reason == "presentation resolve requires a schemaVersion 1.1 manifest"
    ));

    let workspace = SemanticWorkspace::create();
    assert_eq!(
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "missing", None),
        Err("requested surface is not declared".to_owned())
    );
    assert_eq!(
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", Some("missing")),
        Err("semantic presentation resolution was refused by registry constraints".to_owned())
    );

    for (path, replacement) in [
        ("jacques.yaml", "runtime-semantic-fixture-drift"),
        (
            "presentation-registry.yaml",
            "runtime-semantic-fixture-drift",
        ),
        ("brand-snapshot.yaml", "fixture-brand-source-drift"),
    ] {
        let workspace = SemanticWorkspace::create();
        let target = workspace.root.join(path);
        let source = fs::read_to_string(&target).expect("input source");
        fs::write(
            &target,
            source.replacen(
                if path == "brand-snapshot.yaml" {
                    "fixture-brand-source"
                } else {
                    "runtime-semantic-fixture"
                },
                replacement,
                1,
            ),
        )
        .expect("drift input");
        assert_eq!(
            resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None),
            Err("workspace lockfile does not bind the current semantic inputs".to_owned()),
            "{path} drift must be refused"
        );
    }
}

#[test]
fn refuses_manifest_contracts_that_cannot_authorize_semantic_inputs() {
    let workspace = SemanticWorkspace::create();
    let legacy = MANIFEST
        .replacen("1.1", "1.0", 1)
        .replace("  registry: presentation-registry.yaml\n", "");
    fs::write(workspace.root.join("jacques.yaml"), legacy).expect("legacy manifest");
    assert!(matches!(
        resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None),
        Err(reason) if reason == "workspace manifest is invalid" || reason == "presentation resolve requires a schemaVersion 1.1 manifest"
    ));

    for missing in [
        "  registry: presentation-registry.yaml\n",
        "  brandSnapshot: brand-snapshot.yaml\n",
    ] {
        let workspace = SemanticWorkspace::create();
        fs::write(
            workspace.root.join("jacques.yaml"),
            MANIFEST.replace(missing, ""),
        )
        .expect("incomplete manifest");
        assert!(
            resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None).is_err(),
            "a v1.1 manifest missing {missing:?} must be refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_registry_and_brand_inputs() {
    for path in ["presentation-registry.yaml", "brand-snapshot.yaml"] {
        let workspace = SemanticWorkspace::create();
        let target = workspace.root.join(path);
        let outside = temporary_directory("semantic-resolution-outside").join(path);
        fs::write(&outside, fs::read(&target).expect("input bytes")).expect("outside input");
        fs::remove_file(&target).expect("replace input with symlink");
        symlink(&outside, &target).expect("symlink input");
        let error = resolve_workspace_semantic_presentation_at_path(&workspace.root, "web", None)
            .expect_err("symlinked semantic input must be rejected");
        assert!(
            !error.contains(&outside.display().to_string()),
            "error must be redacted"
        );
        let _ = fs::remove_dir_all(outside.parent().expect("outside root"));
    }
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "jacques-runtime-{label}-{}-{sequence}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("temporary directory");
    root
}
