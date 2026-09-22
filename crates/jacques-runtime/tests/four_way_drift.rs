use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use jacques_core::{
    BrandSnapshotSnapshot, FourWayDriftState, FourWayDriftSubject, RegistrySnapshot,
    content_digest, design_frontmatter_digest, generate_local_lockfile_with_brand,
    validate_manifest_yaml,
};
use jacques_runtime::{LOCKFILE_FILE_NAME, inspect_workspace_four_way_drift_at_path};

const BRAND: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");
const REPORT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-four-way-drift-report.schema.json");
const DESIGN: &str = "---\nname: Runtime drift fixture\nx-jacques: {}\n---\n# Fixture\n";
const OUTPUT: &str = ":root { --jacques-canvas: #0F4C81; }\n";
const SECOND_OUTPUT: &str = ".jacques-canvas { color: #0F4C81; }\n";
const REGISTRY: &str = r#"schemaVersion: "1.1"
kind: jacques-presentation-registry
id: runtime-drift-fixture
version: 1.1.0
defaultMode: light
modes:
  - id: light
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
"#;

const MANIFEST_TEMPLATE: &str = r#"schemaVersion: "1.1"
kind: jacques-manifest
id: runtime-drift-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  driftBinding:
    schemaVersion: jacques-four-way-drift-binding/v1
    path: .jacques/drift/four-way.yaml
    sha256: {binding_digest}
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
  commands: []
"#;

static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

struct DriftWorkspace {
    root: PathBuf,
}

impl DriftWorkspace {
    fn create() -> Self {
        let root = temporary_directory("four-way-drift");
        fs::create_dir_all(root.join(".jacques/drift")).expect("binding directory");
        fs::create_dir_all(root.join("app/src/jacques")).expect("generated directory");
        fs::write(root.join("DESIGN.md"), DESIGN).expect("DESIGN");
        fs::write(root.join("presentation-registry.yaml"), REGISTRY).expect("registry");
        fs::write(root.join("brand-snapshot.yaml"), BRAND).expect("brand");
        fs::write(
            root.join("app/src/jacques/jacques.presentation.generated.css"),
            OUTPUT,
        )
        .expect("generated output");

        let binding = binding_source();
        let manifest_source =
            MANIFEST_TEMPLATE.replace("{binding_digest}", &content_digest(binding.as_bytes()));
        let manifest = validate_manifest_yaml(&manifest_source)
            .manifest
            .expect("v1.1 manifest");
        let lock = generate_local_lockfile_with_brand(
            &manifest,
            &content_digest(manifest_source.as_bytes()),
            Some(&RegistrySnapshot {
                path: "presentation-registry.yaml".to_owned(),
                contents: REGISTRY.to_owned(),
            }),
            Some(&BrandSnapshotSnapshot {
                path: "brand-snapshot.yaml".to_owned(),
                contents: BRAND.to_owned(),
            }),
        );
        assert!(lock.is_valid(), "{:#?}", lock.report.diagnostics());
        fs::write(root.join("jacques.yaml"), manifest_source).expect("manifest");
        fs::write(
            root.join(LOCKFILE_FILE_NAME),
            lock.canonical_json.expect("lockfile"),
        )
        .expect("lockfile write");
        fs::write(root.join(".jacques/drift/four-way.yaml"), binding).expect("binding");
        Self { root }
    }

    fn inspect(&self) -> jacques_core::FourWayDriftReport {
        inspect_workspace_four_way_drift_at_path(&self.root).expect("four-way drift report")
    }

    fn replace_authority(&self, manifest_source: String, binding: String) {
        let manifest = validate_manifest_yaml(&manifest_source)
            .manifest
            .expect("valid replacement manifest");
        let lock = generate_local_lockfile_with_brand(
            &manifest,
            &content_digest(manifest_source.as_bytes()),
            Some(&RegistrySnapshot {
                path: "presentation-registry.yaml".to_owned(),
                contents: REGISTRY.to_owned(),
            }),
            Some(&BrandSnapshotSnapshot {
                path: "brand-snapshot.yaml".to_owned(),
                contents: BRAND.to_owned(),
            }),
        );
        assert!(lock.is_valid(), "{:#?}", lock.report.diagnostics());
        fs::write(self.root.join("jacques.yaml"), manifest_source).expect("manifest");
        fs::write(
            self.root.join(LOCKFILE_FILE_NAME),
            lock.canonical_json.expect("lockfile"),
        )
        .expect("lockfile");
        fs::write(self.root.join(".jacques/drift/four-way.yaml"), binding).expect("binding");
    }
}

impl Drop for DriftWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn binding_source() -> String {
    let design_digest = design_frontmatter_digest(DESIGN)
        .expect("valid DESIGN")
        .expect("frontmatter");
    format!(
        "schemaVersion: jacques-four-way-drift-binding/v1\nkind: jacques-four-way-drift-binding\nworkspaceId: runtime-drift-fixture\ndesignFrontmatter:\n  path: DESIGN.md\n  sha256: {design_digest}\ngeneratedPlatformOutputs:\n  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.css\n    sha256: {}\n",
        content_digest(OUTPUT.as_bytes())
    )
}

fn two_root_manifest(binding_digest: &str) -> String {
    format!(
        r#"schemaVersion: "1.1"
kind: jacques-manifest
id: runtime-drift-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  driftBinding:
    schemaVersion: jacques-four-way-drift-binding/v1
    path: .jacques/drift/four-way.yaml
    sha256: {binding_digest}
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
  - id: docs
    path: site
    adapter:
      id: jacques/svelte-css-modules
      version: ^0.1
    capabilityProfile: full
generated:
  - path: app/src/jacques
    owner: web
  - path: site/src/jacques
    owner: docs
validation:
  commands: []
"#
    )
}

fn two_root_binding(include_second_root: bool) -> String {
    let design_digest = design_frontmatter_digest(DESIGN)
        .expect("valid DESIGN")
        .expect("frontmatter");
    let second = include_second_root.then(|| {
        format!(
            "  - surfaceId: docs\n    adapterId: jacques/svelte-css-modules\n    adapterVersion: ^0.1\n    path: site/src/jacques/jacques.presentation.generated.css\n    sha256: {}\n",
            content_digest(SECOND_OUTPUT.as_bytes())
        )
    });
    format!(
        "schemaVersion: jacques-four-way-drift-binding/v1\nkind: jacques-four-way-drift-binding\nworkspaceId: runtime-drift-fixture\ndesignFrontmatter:\n  path: DESIGN.md\n  sha256: {design_digest}\ngeneratedPlatformOutputs:\n{}  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.css\n    sha256: {}\n",
        second.unwrap_or_default(),
        content_digest(OUTPUT.as_bytes())
    )
}

fn configure_two_roots(workspace: &DriftWorkspace, include_second_root: bool) {
    fs::create_dir_all(workspace.root.join("site/src/jacques")).expect("second root");
    fs::write(
        workspace
            .root
            .join("site/src/jacques/jacques.presentation.generated.css"),
        SECOND_OUTPUT,
    )
    .expect("second generated output");
    let binding = two_root_binding(include_second_root);
    let manifest = two_root_manifest(&content_digest(binding.as_bytes()));
    workspace.replace_authority(manifest, binding);
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("jacques-{label}-{}-{sequence}", std::process::id()))
}

fn state_for(
    report: &jacques_core::FourWayDriftReport,
    subject: FourWayDriftSubject,
) -> FourWayDriftState {
    report
        .entries
        .iter()
        .find(|entry| entry.subject == subject)
        .expect("subject entry")
        .state
}

#[test]
fn clean_receipt_is_stable_and_ignores_markdown_body_only_changes() {
    let workspace = DriftWorkspace::create();
    let first = workspace.inspect();
    assert!(first.is_clean(), "{first:#?}");
    assert_eq!(first.entries.len(), 4);
    assert_eq!(
        first
            .entries
            .iter()
            .map(|entry| entry.subject)
            .collect::<Vec<_>>(),
        vec![
            FourWayDriftSubject::DesignFrontmatter,
            FourWayDriftSubject::PresentationRegistry,
            FourWayDriftSubject::BrandContract,
            FourWayDriftSubject::GeneratedPlatformOutput,
        ]
    );
    assert_eq!(
        serde_json::to_string(&first).expect("serializable"),
        serde_json::to_string(&workspace.inspect()).expect("serializable")
    );
    let schema = serde_json::from_str(REPORT_SCHEMA).expect("report schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("report schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("report schema compiles");
    assert!(
        validator.is_valid(&serde_json::to_value(&first).expect("report value")),
        "report schema errors: {:#?}",
        validator
            .iter_errors(&serde_json::to_value(&first).expect("report value"))
            .collect::<Vec<_>>()
    );
    let mut false_clean = serde_json::to_value(&first).expect("report value");
    false_clean["entries"][0]["state"] = serde_json::Value::String("drifted".to_owned());
    assert!(
        !validator.is_valid(&false_clean),
        "a clean aggregate may not contain drifted evidence"
    );
    let mut incomplete = serde_json::to_value(&first).expect("report value");
    incomplete["entries"]
        .as_array_mut()
        .expect("report entries")
        .retain(|entry| entry["subject"] != "brand-contract");
    assert!(
        !validator.is_valid(&incomplete),
        "a four-way report must retain every required subject"
    );

    fs::write(
        workspace.root.join("DESIGN.md"),
        "---\nname: Runtime drift fixture\nx-jacques: {}\n---\n# Changed body\n",
    )
    .expect("body-only change");
    assert!(workspace.inspect().is_clean());
}

#[test]
fn detects_each_of_the_four_inputs_independently() {
    for (subject, path, contents) in [
        (
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            "---\nname: Changed frontmatter\nx-jacques: {}\n---\n# Fixture\n",
        ),
        (
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            "# registry drift\n",
        ),
        (
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            "# brand drift\n",
        ),
        (
            FourWayDriftSubject::GeneratedPlatformOutput,
            "app/src/jacques/jacques.presentation.generated.css",
            "/* generated drift */\n",
        ),
    ] {
        let workspace = DriftWorkspace::create();
        let original = fs::read_to_string(workspace.root.join(path)).expect("original source");
        let changed = if subject == FourWayDriftSubject::DesignFrontmatter {
            contents.to_owned()
        } else {
            format!("{original}{contents}")
        };
        fs::write(workspace.root.join(path), changed).expect("drift source");
        let report = workspace.inspect();
        assert_eq!(report.state, FourWayDriftState::Drifted, "{subject:?}");
        assert_eq!(state_for(&report, subject), FourWayDriftState::Drifted);
        assert_eq!(
            report
                .entries
                .iter()
                .filter(|entry| entry.subject != subject)
                .map(|entry| entry.state)
                .collect::<Vec<_>>(),
            vec![FourWayDriftState::Clean; 3],
            "{subject:?} must be isolated"
        );
    }
}

#[test]
fn missing_or_unbound_generated_output_cannot_produce_a_clean_receipt() {
    let missing = DriftWorkspace::create();
    fs::remove_file(
        missing
            .root
            .join("app/src/jacques/jacques.presentation.generated.css"),
    )
    .expect("remove generated output");
    let missing_report = missing.inspect();
    assert_eq!(missing_report.state, FourWayDriftState::Unavailable);
    assert_eq!(
        state_for(
            &missing_report,
            FourWayDriftSubject::GeneratedPlatformOutput
        ),
        FourWayDriftState::Unavailable
    );

    let extra = DriftWorkspace::create();
    fs::write(
        extra.root.join("app/src/jacques/unbound.generated.css"),
        "unbound\n",
    )
    .expect("extra generated output");
    let extra_report = extra.inspect();
    assert_eq!(extra_report.state, FourWayDriftState::Drifted);
    assert!(extra_report.entries.iter().any(|entry| {
        entry.subject == FourWayDriftSubject::GeneratedPlatformOutput
            && entry.expected.is_none()
            && entry.reason.as_deref()
                == Some("Manifest-generated root contains an unbound regular file.")
    }));
}

#[test]
fn two_generated_roots_produce_a_clean_multi_surface_receipt() {
    let workspace = DriftWorkspace::create();
    configure_two_roots(&workspace, true);

    let report = workspace.inspect();
    assert!(report.is_clean(), "{report:#?}");
    assert_eq!(report.entries.len(), 5);
    assert_eq!(
        report
            .entries
            .iter()
            .filter(|entry| entry.subject == FourWayDriftSubject::GeneratedPlatformOutput)
            .map(|entry| entry.surface_id.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("docs"), Some("web")]
    );
}

#[test]
fn missing_second_generated_root_binding_refuses_before_receipt() {
    let workspace = DriftWorkspace::create();
    configure_two_roots(&workspace, false);

    assert_eq!(
        inspect_workspace_four_way_drift_at_path(&workspace.root),
        Err("the four-way drift binding must cover every manifest-generated root".to_owned())
    );
}

#[test]
fn extra_file_in_second_generated_root_is_drifted() {
    let workspace = DriftWorkspace::create();
    configure_two_roots(&workspace, true);
    fs::write(
        workspace
            .root
            .join("site/src/jacques/unbound.generated.css"),
        "unbound\n",
    )
    .expect("unbound second-root output");

    let report = workspace.inspect();
    assert_eq!(report.state, FourWayDriftState::Drifted);
    assert!(report.entries.iter().any(|entry| {
        entry.subject == FourWayDriftSubject::GeneratedPlatformOutput
            && entry.surface_id.as_deref() == Some("docs")
            && entry.expected.is_none()
            && entry.reason.as_deref()
                == Some("Manifest-generated root contains an unbound regular file.")
    }));
}

#[test]
fn manifest_pinned_but_malformed_binding_refuses_before_receipt() {
    let workspace = DriftWorkspace::create();
    let malformed_binding = "schemaVersion: jacques-four-way-drift-binding/v1\nkind: jacques-four-way-drift-binding\nworkspaceId: runtime-drift-fixture\ndesignFrontmatter:\n  path: DESIGN.md\n  sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\ngeneratedPlatformOutputs: []\n";
    let manifest = MANIFEST_TEMPLATE.replace(
        "{binding_digest}",
        &content_digest(malformed_binding.as_bytes()),
    );
    workspace.replace_authority(manifest, malformed_binding.to_owned());

    assert_eq!(
        inspect_workspace_four_way_drift_at_path(&workspace.root),
        Err("the manifest-pinned four-way drift binding is invalid".to_owned())
    );
}

#[cfg(unix)]
#[test]
fn unsafe_declared_inputs_are_unavailable_through_the_no_follow_boundary() {
    for (subject, path, contents, target_name) in [
        (
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            DESIGN,
            "outside-design.md",
        ),
        (
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            REGISTRY,
            "outside-registry.yaml",
        ),
        (
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            BRAND,
            "outside-brand.yaml",
        ),
    ] {
        let workspace = DriftWorkspace::create();
        let target = workspace.root.join(target_name);
        fs::write(&target, contents).expect("outside declared input");
        let declared = workspace.root.join(path);
        fs::remove_file(&declared).expect("remove declared input");
        symlink(&target, &declared).expect("unsafe declared input link");

        let report = workspace.inspect();
        assert_eq!(report.state, FourWayDriftState::Unavailable, "{subject:?}");
        assert_eq!(
            state_for(&report, subject),
            FourWayDriftState::Unavailable,
            "{subject:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn unsafe_generated_output_is_unavailable_through_the_no_follow_boundary() {
    let workspace = DriftWorkspace::create();
    let target = workspace.root.join("outside.css");
    fs::write(&target, "outside\n").expect("outside source");
    let generated = workspace
        .root
        .join("app/src/jacques/jacques.presentation.generated.css");
    fs::remove_file(&generated).expect("remove generated source");
    symlink(&target, &generated).expect("unsafe generated link");
    let report = workspace.inspect();
    assert_eq!(report.state, FourWayDriftState::Unavailable);
    assert_eq!(
        state_for(&report, FourWayDriftSubject::GeneratedPlatformOutput),
        FourWayDriftState::Unavailable
    );
}

#[test]
fn refuses_unpinned_or_noncanonical_authority_before_claiming_a_receipt() {
    let binding_drift = DriftWorkspace::create();
    fs::write(
        binding_drift.root.join(".jacques/drift/four-way.yaml"),
        "schemaVersion: jacques-four-way-drift-binding/v1\n",
    )
    .expect("binding drift");
    assert_eq!(
        inspect_workspace_four_way_drift_at_path(&binding_drift.root),
        Err("the four-way drift binding digest does not match jacques.yaml".to_owned())
    );

    let lock_reformat = DriftWorkspace::create();
    let lock_path = lock_reformat.root.join(LOCKFILE_FILE_NAME);
    let lock = fs::read_to_string(&lock_path).expect("lock source");
    fs::write(&lock_path, lock.trim_end()).expect("noncanonical lock");
    assert_eq!(
        inspect_workspace_four_way_drift_at_path(&lock_reformat.root),
        Err("four-way drift inspection requires a canonical jacques.lock.json".to_owned())
    );
}
