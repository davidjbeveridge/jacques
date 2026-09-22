use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use sha2::{Digest, Sha256};

static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

const GRAPH_LOCK_MANIFEST: &str = r#"schemaVersion: "1.1"
kind: jacques-manifest
id: graph-lock-fixture
version: 1.0.0
repository:
  role: mixed
  topology: monorepo
repositories:
  - id: design-repo
    role: design-system
    topology: monorepo
    location:
      type: workspace
      path: packages/design
  - id: remote-repo
    role: mixed
    topology: microfrontend
    location:
      type: workspace
      path: apps/remotes
systems:
  - id: primitives
    kind: design-contract
    version: 1.2.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/contracts
  - id: ui-kit
    kind: design-system
    version: 1.3.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/ui
    dependencies:
      - system: primitives
        version: ^1.2
design:
  entryPoints: [DESIGN.md]
  registry: presentation-registry.yaml
  brandSnapshot: brand-snapshot.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: apps/web
    adapter: { id: jacques/react-css-modules, version: ^0.1 }
    capabilityProfile: web-default
    consumes:
      - system: ui-kit
        version: ^1.3
  - id: remote
    path: apps/remotes/catalog
    adapter: { id: jacques/vue-css-modules, version: ^0.1 }
    capabilityProfile: web-default
    consumes:
      - system: primitives
        version: ^1.2
generated: []
validation:
  commands: []
"#;

struct CatalogCliFixture {
    root: PathBuf,
    catalog_path: PathBuf,
}

impl CatalogCliFixture {
    fn create() -> Self {
        let root = temporary_directory("provider-catalog");
        let provider_root = root.join("providers/user-catalog-review");
        fs::create_dir_all(&provider_root).expect("provider root");
        let skill_source = "# Catalog review\n";
        let descriptor_source = "schemaVersion: 1\nskill: catalog-review\nprovides:\n  - review.catalog\nmutatesRepository: false\nsupportedHosts:\n  - codex\n";
        fs::write(provider_root.join("SKILL.md"), skill_source).expect("skill source");
        fs::write(provider_root.join("jacques-skill.yaml"), descriptor_source)
            .expect("descriptor source");
        let catalog = format!(
            "schemaVersion: 1\nkind: jacques-skill-provider-catalog\nproviders:\n  - source: user\n    skill: catalog-review\n    skillPath: providers/user-catalog-review/SKILL.md\n    skillSha256: {:x}\n    descriptorPath: providers/user-catalog-review/jacques-skill.yaml\n    descriptorSha256: {:x}\n",
            Sha256::digest(skill_source.as_bytes()),
            Sha256::digest(descriptor_source.as_bytes()),
        );
        let catalog_path = root.join("catalog.yaml");
        fs::write(&catalog_path, catalog).expect("catalog source");
        Self { root, catalog_path }
    }

    fn catalog_path(&self) -> &str {
        self.catalog_path.to_str().expect("catalog path")
    }
}

impl Drop for CatalogCliFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn run_cli(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute")
}

fn run_cli_from_workspace(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jacques"))
        .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(arguments)
        .output()
        .expect("jacques binary should execute from workspace root")
}

#[test]
fn apply_recover_reconciles_each_canonical_journal_state_without_overwrite() {
    let root = temporary_directory("apply-recover-json");
    fs::create_dir_all(&root).expect("workspace root should create");
    let workspace = root.to_str().expect("workspace path should be UTF-8");
    assert_recovery_json(workspace, "no-active-recovery");
    assert!(!root.join(".jacques/recovery/active-v1.json").exists());
    assert!(!root.join(".jacques/recovery/active-v1.json.tmp").exists());

    for (operation, target, plan_hex) in [
        ("design-replace", "DESIGN.md", 'a'),
        (
            "generated-presentation-bindings",
            "src/jacques.presentation.generated.css",
            'b',
        ),
    ] {
        for state in [
            "not-applied-clean",
            "not-applied-cleaned",
            "applied-reconciled",
            "conflict-no-overwrite",
        ] {
            let target_path = root.join(target);
            fs::create_dir_all(target_path.parent().expect("target parent should exist"))
                .expect("target parent should create");
            fs::write(&target_path, "before\n").expect("before target should write");

            let plan_id = format!("sha256:{}", plan_hex.to_string().repeat(64));
            let after = "after\n";
            let temporary_basename = format!(".jacques-apply-v1-{}", &plan_id[7..]);
            let journal_path = root.join(".jacques/recovery/active-v1.json");
            fs::create_dir_all(journal_path.parent().expect("recovery parent should exist"))
                .expect("recovery parent should create");
            fs::write(
                &journal_path,
                canonical_recovery_journal(
                    operation,
                    target,
                    &plan_id,
                    &temporary_basename,
                    "before\n",
                    after,
                ),
            )
            .expect("canonical journal should write");
            let temporary_path = target_path
                .parent()
                .expect("target parent should exist")
                .join(&temporary_basename);

            match state {
                "not-applied-clean" => {}
                "not-applied-cleaned" => {
                    fs::write(&temporary_path, after).expect("pending temporary should write");
                }
                "applied-reconciled" => {
                    fs::write(&target_path, after).expect("committed target should write");
                }
                "conflict-no-overwrite" => {
                    fs::write(&target_path, after).expect("committed target should write");
                    fs::write(&temporary_path, after).expect("ambiguous temporary should write");
                }
                _ => unreachable!(),
            }

            assert_recovery_json(workspace, state);
            match state {
                "not-applied-clean" | "not-applied-cleaned" => {
                    assert_eq!(
                        fs::read_to_string(&target_path).expect("target should survive"),
                        "before\n"
                    );
                    assert!(!journal_path.exists());
                    assert!(!temporary_path.exists());
                }
                "applied-reconciled" => {
                    assert_eq!(
                        fs::read_to_string(&target_path).expect("target should survive"),
                        after
                    );
                    assert!(!journal_path.exists());
                    assert!(!temporary_path.exists());
                }
                "conflict-no-overwrite" => {
                    assert_eq!(
                        fs::read_to_string(&target_path).expect("target should not restore"),
                        after
                    );
                    assert_eq!(
                        fs::read_to_string(&temporary_path).expect("temporary should preserve"),
                        after
                    );
                    assert!(journal_path.exists());
                    fs::remove_file(&journal_path)
                        .expect("conflict journal should clean after receipt");
                    fs::remove_file(&temporary_path)
                        .expect("conflict temporary should clean after receipt");
                }
                _ => unreachable!(),
            }
        }
    }

    let _ = fs::remove_dir_all(root);
}

#[test]
fn apply_recover_preserves_malformed_and_orphan_conflicts() {
    let root = temporary_directory("apply-recover-conflicts");
    fs::create_dir_all(&root).expect("workspace root should create");
    let workspace = root.to_str().expect("workspace path should be UTF-8");
    assert_recovery_json(workspace, "no-active-recovery");
    let target_path = root.join("DESIGN.md");
    fs::write(&target_path, "before\n").expect("target should write");
    let journal_path = root.join(".jacques/recovery/active-v1.json");
    fs::write(&journal_path, "not-json\n").expect("malformed journal should write");
    assert_recovery_json(workspace, "conflict-no-overwrite");
    assert_eq!(
        fs::read_to_string(&target_path).expect("target should preserve"),
        "before\n"
    );
    assert_eq!(
        fs::read_to_string(&journal_path).expect("malformed journal should preserve"),
        "not-json\n"
    );
    fs::remove_file(&journal_path).expect("malformed journal should clean after receipt");

    let orphan_path = root.join(".jacques/recovery/active-v1.json.tmp");
    fs::write(&orphan_path, "orphan\n").expect("orphan temporary should write");
    assert_recovery_json(workspace, "conflict-no-overwrite");
    assert_eq!(
        fs::read_to_string(&target_path).expect("target should preserve"),
        "before\n"
    );
    assert_eq!(
        fs::read_to_string(&orphan_path).expect("orphan temporary should preserve"),
        "orphan\n"
    );
    let _ = fs::remove_dir_all(root);
}

fn assert_recovery_json(workspace: &str, outcome: &str) {
    let recovery = run_cli(&["apply", "recover", "--workspace", workspace, "--json"]);
    assert!(recovery.status.success());
    assert!(recovery.stderr.is_empty());
    assert_eq!(
        String::from_utf8(recovery.stdout).expect("JSON stdout"),
        format!("{{\"outcome\":\"{outcome}\"}}\n")
    );
}

fn canonical_recovery_journal(
    operation: &str,
    target_path: &str,
    plan_id: &str,
    temporary_basename: &str,
    before: &str,
    after: &str,
) -> String {
    format!(
        concat!(
            "{{\n",
            "  \"schemaVersion\": \"jacques-apply-recovery/v1\",\n",
            "  \"operation\": \"{}\",\n",
            "  \"planId\": \"{}\",\n",
            "  \"targetPath\": \"{}\",\n",
            "  \"temporaryBasename\": \"{}\",\n",
            "  \"before\": {{\n",
            "    \"kind\": \"digest\",\n",
            "    \"sha256\": \"sha256:{}\"\n",
            "  }},\n",
            "  \"afterSha256\": \"sha256:{}\"\n",
            "}}\n"
        ),
        operation,
        plan_id,
        target_path,
        temporary_basename,
        sha256_hex(before.as_bytes()),
        sha256_hex(after.as_bytes()),
    )
}

#[test]
fn presentation_resolve_rejects_malformed_grammar_before_workspace_io() {
    let root = temporary_directory("presentation-resolve-grammar");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    for (arguments, expected_error) in [
        (
            vec![
                "presentation",
                "resolve",
                "--workspace",
                workspace,
                "--surface",
                "Web",
                "--json",
            ],
            "presentation resolve --surface must be a lowercase identifier",
        ),
        (
            vec![
                "presentation",
                "resolve",
                "--workspace",
                workspace,
                "--surface",
                "web",
                "--mode",
                "Dark",
                "--json",
            ],
            "presentation resolve --mode must be a lowercase identifier",
        ),
        (
            vec![
                "presentation",
                "resolve",
                "--workspace",
                workspace,
                "--surface",
                "web",
                "--unknown",
                "--json",
            ],
            "unknown presentation resolve option '--unknown'",
        ),
    ] {
        let output = run_cli(&arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected_error));
    }
    let _ = fs::remove_dir_all(root);
}

#[allow(clippy::too_many_lines)] // One table keeps all seven authority projections readable together.
#[test]
fn adapter_projection_is_lock_bound_deterministic_and_explicitly_nonconformant() {
    let workspace = "../../fixtures/semantic-runtime-projection/v1";
    for (surface, adapter, format, expected_gutter, expected_duration) in [
        (
            "react-web",
            "jacques/react-css-modules",
            "css",
            "24px",
            "200ms",
        ),
        ("vue-web", "jacques/vue-css-modules", "css", "22px", "200ms"),
        (
            "solid-web",
            "jacques/solid-css-modules",
            "css",
            "20px",
            "200ms",
        ),
        (
            "svelte-web",
            "jacques/svelte-css-modules",
            "css",
            "18px",
            "200ms",
        ),
        (
            "react-native",
            "jacques/react-native",
            "typescript",
            "16px",
            "180ms",
        ),
        ("swiftui-ios", "jacques/swiftui", "swift", "17px", "220ms"),
        (
            "compose-android",
            "jacques/compose",
            "kotlin",
            "19px",
            "210ms",
        ),
    ] {
        let arguments = [
            "adapter",
            "projection",
            "--workspace",
            workspace,
            "--surface",
            surface,
            "--mode",
            "dark",
            "--json",
        ];
        let first = run_cli(&arguments);
        let second = run_cli(&arguments);
        assert!(first.status.success(), "{surface}: {first:?}");
        assert_eq!(
            first.stdout, second.stdout,
            "{surface} must be deterministic"
        );
        assert!(first.stderr.is_empty(), "{surface}");
        let rendered = String::from_utf8(first.stdout).expect("projection JSON is UTF-8");
        let projection: serde_json::Value =
            serde_json::from_str(&rendered).expect("one projection JSON object");
        assert_eq!(
            projection["schemaVersion"],
            "jacques-adapter-semantic-projection/v1"
        );
        assert_eq!(projection["outcome"], "static-bound-projection");
        assert_eq!(projection["adapterId"], adapter);
        assert_eq!(projection["surfaceId"], surface);
        assert_eq!(projection["modeId"], "dark");
        assert_eq!(projection["artifact"]["format"], format);
        assert_eq!(projection["releaseEligible"], false);
        assert_eq!(
            projection["resolvedInput"]["sha256"],
            projection["projectionReceipt"]["sha256"]
        );
        let contents = projection["artifact"]["contents"]
            .as_str()
            .expect("generated projection content");
        assert!(contents.contains(expected_gutter), "{surface}: {contents}");
        assert!(
            contents.contains(expected_duration),
            "{surface}: {contents}"
        );
        assert!(contents.contains("#102B3A"), "{surface}: {contents}");
        assert!(!rendered.contains("fixtures/semantic-runtime-projection"));
        assert!(projection["limitations"].as_array().is_some_and(|items| {
            items
                .iter()
                .any(|item| item == "does not establish adapter conformance")
        }));
    }

    let light = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        workspace,
        "--surface",
        "react-web",
        "--json",
    ]);
    let dark = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        workspace,
        "--surface",
        "react-web",
        "--mode",
        "dark",
        "--json",
    ]);
    assert!(light.status.success());
    assert!(dark.status.success());
    let light: serde_json::Value = serde_json::from_slice(&light.stdout).expect("light JSON");
    let dark: serde_json::Value = serde_json::from_slice(&dark.stdout).expect("dark JSON");
    assert_ne!(
        light["resolvedInput"]["sha256"],
        dark["resolvedInput"]["sha256"]
    );
    assert_ne!(light["artifact"]["sha256"], dark["artifact"]["sha256"]);
}

#[test]
#[allow(clippy::too_many_lines)] // One receipt covers every declared semantic adapter boundary.
fn each_declared_surface_is_resolved_and_projected_by_its_semantic_adapter() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/semantic-runtime-projection/v1");
    let expected = [
        ("react-web", "jacques/react-css-modules", "^0.1"),
        ("vue-web", "jacques/vue-css-modules", "^0.1"),
        ("solid-web", "jacques/solid-css-modules", "^0.1"),
        ("svelte-web", "jacques/svelte-css-modules", "^0.1"),
        ("react-native", "jacques/react-native", "^0.1"),
        ("swiftui-ios", "jacques/swiftui", "^0.1"),
        ("compose-android", "jacques/compose", "^0.1"),
    ]
    .into_iter()
    .map(|(surface, adapter, version)| {
        (surface.to_owned(), (adapter.to_owned(), version.to_owned()))
    })
    .collect::<std::collections::BTreeMap<_, _>>();
    // The public manifest retains the CSS Modules aliases; each implementation
    // descriptor has its canonical adapter identity. Keep this mapping explicit
    // so a test cannot route one declared surface through another framework.
    let projection_adapter_ids = [
        ("react-web", "jacques/react"),
        ("vue-web", "jacques/vue"),
        ("solid-web", "jacques/solid"),
        ("svelte-web", "jacques/svelte"),
        ("react-native", "jacques/react-native"),
        ("swiftui-ios", "jacques/swiftui"),
        ("compose-android", "jacques/compose"),
    ]
    .into_iter()
    .collect::<std::collections::BTreeMap<_, _>>();
    let manifest_source =
        fs::read_to_string(workspace.join("jacques.yaml")).expect("semantic fixture manifest");
    let manifest = jacques_core::validate_manifest_yaml(&manifest_source)
        .manifest
        .expect("semantic fixture manifest should validate");
    let declared = manifest
        .surfaces
        .iter()
        .map(|surface| {
            (
                surface.id.clone(),
                (surface.adapter.id.clone(), surface.adapter.version.clone()),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        declared, expected,
        "fixture semantic surfaces must stay complete"
    );

    let resolved_input = |surface| {
        let (adapter_id, adapter_version) = expected
            .get(surface)
            .expect("projection must use a declared semantic surface");
        let resolution = jacques_runtime::resolve_workspace_semantic_presentation_at_path(
            &workspace,
            surface,
            Some("dark"),
        )
        .expect("locked semantic resolution");
        assert_eq!(&resolution.adapter_id, adapter_id);
        assert_eq!(&resolution.adapter_version_requirement, adapter_version);
        jacques_runtime::resolved_presentation_input(&resolution)
            .expect("adapter-neutral resolved presentation input")
    };

    let react_input = resolved_input("react-web");
    assert_eq!(
        jacques_adapter_react::descriptor().adapter.id,
        projection_adapter_ids["react-web"]
    );
    let react_receipt = react_input.receipt().expect("React resolved input receipt");
    let react = jacques_adapter_react::project_resolved_presentation_bindings(&react_input)
        .expect("React projection");
    assert_eq!(
        react,
        jacques_adapter_react::project_resolved_presentation_bindings(&react_input)
            .expect("repeat React projection")
    );
    assert!(react.contents.contains(&react_receipt.sha256));
    for (label, value) in [
        ("schemaVersion", react_input.schema_version.as_str()),
        ("surfaceId", react_input.surface_id.as_str()),
        (
            "capabilityProfileId",
            react_input.capability_profile_id.as_str(),
        ),
        ("modeId", react_input.mode_id.as_str()),
    ] {
        assert!(react.contents.contains(&format!("{label}: {value}")));
    }
    for value in &react_input.values {
        assert!(react.contents.contains(&value.value));
    }

    for (surface, framework) in [
        ("vue-web", jacques_adapter_web::Framework::Vue),
        ("solid-web", jacques_adapter_web::Framework::Solid),
        ("svelte-web", jacques_adapter_web::Framework::Svelte),
    ] {
        let input = resolved_input(surface);
        assert_eq!(
            jacques_adapter_web::descriptor(framework).adapter.id,
            projection_adapter_ids[surface]
        );
        let receipt = input.receipt().expect("web resolved input receipt");
        let projection =
            jacques_adapter_web::project_resolved_presentation_bindings(framework, &input)
                .expect("web semantic projection");
        assert_eq!(
            projection,
            jacques_adapter_web::project_resolved_presentation_bindings(framework, &input)
                .expect("repeat web semantic projection")
        );
        assert!(projection.contents.contains(&receipt.sha256));
        for (label, value) in [
            ("schemaVersion", input.schema_version.as_str()),
            ("surfaceId", input.surface_id.as_str()),
            ("capabilityProfileId", input.capability_profile_id.as_str()),
            ("modeId", input.mode_id.as_str()),
        ] {
            assert!(projection.contents.contains(&format!("{label}: {value}")));
        }
        for value in &input.values {
            assert!(projection.contents.contains(&value.value));
        }
    }

    let react_native_input = resolved_input("react-native");
    assert_eq!(
        jacques_adapter_react_native::descriptor().adapter.id,
        projection_adapter_ids["react-native"]
    );
    let react_native_receipt = react_native_input
        .receipt()
        .expect("React Native resolved input receipt");
    let react_native =
        jacques_adapter_react_native::project_resolved_presentation(&react_native_input)
            .expect("React Native projection");
    assert_eq!(
        react_native,
        jacques_adapter_react_native::project_resolved_presentation(&react_native_input)
            .expect("repeat React Native projection")
    );
    assert_eq!(react_native.receipt.sha256, react_native_receipt.sha256);
    assert_eq!(
        react_native.receipt.schema_version,
        "jacques-react-native-presentation-projection/v1"
    );
    assert_eq!(
        react_native.receipt.surface_id,
        react_native_input.surface_id
    );
    assert_eq!(
        react_native.receipt.capability_profile_id,
        react_native_input.capability_profile_id
    );
    assert_eq!(react_native.receipt.mode_id, react_native_input.mode_id);
    for value in &react_native_input.values {
        assert!(react_native.bindings.contains(&value.value));
    }

    for (surface, framework) in [
        (
            "swiftui-ios",
            jacques_adapter_native::NativeFramework::SwiftUi,
        ),
        (
            "compose-android",
            jacques_adapter_native::NativeFramework::Compose,
        ),
    ] {
        let input = resolved_input(surface);
        assert_eq!(
            jacques_adapter_native::descriptor(framework).adapter.id,
            projection_adapter_ids[surface]
        );
        let receipt = input.receipt().expect("native resolved input receipt");
        let projection = jacques_adapter_native::project_resolved_presentation(&input, framework)
            .expect("native semantic projection");
        assert_eq!(
            projection,
            jacques_adapter_native::project_resolved_presentation(&input, framework)
                .expect("repeat native semantic projection")
        );
        assert_eq!(projection.receipt.sha256, receipt.sha256);
        assert_eq!(
            projection.receipt.schema_version,
            "jacques-native-presentation-projection/v1"
        );
        assert_eq!(projection.receipt.surface_id, input.surface_id);
        assert_eq!(
            projection.receipt.capability_profile_id,
            input.capability_profile_id
        );
        assert_eq!(projection.receipt.mode_id, input.mode_id);
        for value in &input.values {
            assert!(projection.bindings.contains(&value.value));
        }
    }

    let tauri = jacques_adapter_tauri::descriptor();
    assert_eq!(
        tauri.surfaces,
        vec![jacques_adapter_api::SurfaceFamily::Tauri]
    );
    assert!(
        !tauri
            .capabilities
            .contains(&jacques_adapter_api::AdapterCapability::GeneratePresentationBindings)
    );

    let assert_refused_by_all_semantic_adapters =
        |invalid: &jacques_adapter_api::ResolvedPresentationInput| {
            assert!(
                jacques_adapter_react::project_resolved_presentation_bindings(invalid).is_err()
            );
            for framework in [
                jacques_adapter_web::Framework::Vue,
                jacques_adapter_web::Framework::Solid,
                jacques_adapter_web::Framework::Svelte,
            ] {
                assert!(
                    jacques_adapter_web::project_resolved_presentation_bindings(framework, invalid)
                        .is_err()
                );
            }
            assert!(jacques_adapter_react_native::project_resolved_presentation(invalid).is_err());
            for framework in [
                jacques_adapter_native::NativeFramework::SwiftUi,
                jacques_adapter_native::NativeFramework::Compose,
            ] {
                assert!(
                    jacques_adapter_native::project_resolved_presentation(invalid, framework)
                        .is_err()
                );
            }
        };
    let mut unsupported_schema = react_input.clone();
    unsupported_schema.schema_version = "jacques-presentation-resolution/v999".to_owned();
    assert_refused_by_all_semantic_adapters(&unsupported_schema);
    let mut empty_value = react_input.clone();
    empty_value.values[0].value.clear();
    assert_refused_by_all_semantic_adapters(&empty_value);
    let mut control_value = react_input.clone();
    control_value.values[0].value.push('\u{0007}');
    assert_refused_by_all_semantic_adapters(&control_value);
    let mut duplicate_id = react_input.clone();
    duplicate_id.values[1].variable_id = duplicate_id.values[0].variable_id.clone();
    assert_refused_by_all_semantic_adapters(&duplicate_id);
    let mut out_of_order = react_input.clone();
    out_of_order.values.reverse();
    assert_refused_by_all_semantic_adapters(&out_of_order);
    let mut invalid_identity = react_input;
    invalid_identity.surface_id = "React-web".to_owned();
    assert_refused_by_all_semantic_adapters(&invalid_identity);

    let stale_workspace = semantic_projection_workspace("semantic-adapter-stale-lock");
    stage_semantic_projection_lock(&stale_workspace);
    let stale_registry = fs::read_to_string(stale_workspace.join("presentation-registry.yaml"))
        .expect("fixture registry should read")
        .replacen(
            "semantic-runtime-projection",
            "semantic-runtime-projection-drift",
            1,
        );
    fs::write(
        stale_workspace.join("presentation-registry.yaml"),
        stale_registry,
    )
    .expect("fixture registry should drift");
    assert_eq!(
        jacques_runtime::resolve_workspace_semantic_presentation_at_path(
            &stale_workspace,
            "react-web",
            Some("dark"),
        ),
        Err("workspace lockfile does not bind the current semantic inputs".to_owned())
    );
    fs::remove_dir_all(stale_workspace).expect("stale lock fixture should remove");
}

#[test]
fn adapter_projection_rejects_malformed_and_unresolvable_requests_without_values() {
    let root = temporary_directory("adapter-projection-grammar");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let malformed = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        workspace,
        "--surface",
        "Web",
        "--json",
    ]);
    assert_eq!(malformed.status.code(), Some(2));
    assert!(malformed.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&malformed.stderr)
            .contains("adapter projection --surface must be a lowercase identifier")
    );

    let refused = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        "../../fixtures/semantic-runtime-projection/v1",
        "--surface",
        "missing",
        "--json",
    ]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stderr.is_empty());
    let refusal: serde_json::Value = serde_json::from_slice(&refused.stdout).expect("refusal JSON");
    assert_eq!(refusal["outcome"], "refused");
    assert_eq!(refusal["reason"], "resolution-refused");
    assert!(refusal.get("artifact").is_none());
    assert!(refusal.get("values").is_none());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn adapter_projection_enforces_the_lock_bound_adapter_version_for_compatible_aliases() {
    let root = semantic_projection_workspace("adapter-projection-version");
    stage_semantic_projection_lock(&root);
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let compatible = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        workspace,
        "--surface",
        "react-web",
        "--mode",
        "dark",
        "--json",
    ]);
    assert!(compatible.status.success(), "{compatible:?}");
    let compatible: serde_json::Value =
        serde_json::from_slice(&compatible.stdout).expect("compatible projection JSON");
    assert_eq!(compatible["adapterId"], "jacques/react-css-modules");
    assert_eq!(compatible["adapterVersionRequirement"], "^0.1");
    assert_eq!(compatible["adapterVersion"], "0.1.0");

    let manifest = fs::read_to_string(root.join("jacques.yaml"))
        .expect("semantic projection manifest should read")
        .replacen(
            "adapter: { id: jacques/react-css-modules, version: ^0.1 }",
            "adapter: { id: jacques/react-css-modules, version: ^1.0 }",
            1,
        );
    fs::write(root.join("jacques.yaml"), manifest).expect("manifest version should update");
    stage_semantic_projection_lock(&root);

    let refused = run_cli(&[
        "adapter",
        "projection",
        "--workspace",
        workspace,
        "--surface",
        "react-web",
        "--mode",
        "dark",
        "--json",
    ]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stderr.is_empty());
    let rendered = String::from_utf8(refused.stdout).expect("refusal JSON is UTF-8");
    let refusal: serde_json::Value = serde_json::from_str(&rendered).expect("refusal JSON");
    assert_eq!(refusal["outcome"], "refused");
    assert_eq!(refusal["reason"], "projection-refused");
    assert!(refusal.get("artifact").is_none());
    assert!(refusal.get("values").is_none());
    assert!(!rendered.contains(workspace));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn validates_the_minimal_fixture_as_jacques() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "validate",
            "--profile",
            "jacques",
            "../../fixtures/minimal/DESIGN.md",
        ])
        .output()
        .expect("jacques binary should execute");

    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "valid");
}

#[test]
fn resolves_checked_in_review_evidence_as_single_sanitized_deterministic_json() {
    let args = [
        "review",
        "evidence",
        "--workspace",
        "../..",
        "--descriptor",
        "fixtures/minimal/review-evidence-strategy-results.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(args)
        .output()
        .expect("evidence command should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(args)
        .output()
        .expect("evidence command should execute again");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let result: serde_json::Value = serde_json::from_slice(&first.stdout).expect("one JSON object");
    assert_eq!(result["outcome"], "valid");
    assert_eq!(result["materials"].as_array().map(Vec::len), Some(14));
    let output = String::from_utf8(first.stdout).expect("JSON is UTF-8");
    assert!(!output.contains("fixture-accessibility-report"));
    assert!(!output.contains("fixture-code-diff"));
}

#[test]
fn inspects_the_checked_in_context_packet_as_redacted_deterministic_json() {
    let args = [
        "design",
        "context",
        "inspect",
        "--workspace",
        "../..",
        "--packet",
        "fixtures/context-packet/v1/context.packet.yaml",
        "--json",
    ];
    let first = run_cli(&args);
    let second = run_cli(&args);
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let output = String::from_utf8(first.stdout).expect("JSON is UTF-8");
    let result: serde_json::Value = serde_json::from_str(&output).expect("one JSON object");
    assert_eq!(result["outcome"], "valid");
    assert_eq!(result["summary"]["materialCount"], 1);
    assert!(!output.contains("interaction-principles.md"));
    assert!(!output.contains("local-ui-context"));
}

#[test]
fn context_packet_validate_requires_packet_and_refuses_unsafe_paths() {
    let missing = run_cli(&["design", "context", "validate", "--workspace", "../.."]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("requires --packet"));
    let unsafe_packet = run_cli(&[
        "design",
        "inspect",
        "context",
        "--workspace",
        "../..",
        "--packet",
        "../context.yaml",
        "--json",
    ]);
    assert_eq!(unsafe_packet.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unsafe_packet.stdout).contains("JACQUES-CONTEXT-101"));
}

#[test]
fn help_lists_the_bounded_vite_generated_binding_commands() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .output()
        .expect("jacques binary should execute");

    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("jacques generate react-bindings plan"));
    assert!(help.contains("jacques generate react-bindings apply"));
    assert!(help.contains("jacques generate react-bindings validate"));
    assert!(help.contains("jacques generate vue-bindings plan"));
    assert!(help.contains("jacques generate vue-bindings apply"));
    assert!(help.contains("jacques generate vue-bindings validate"));
    assert!(help.contains("jacques generate react-dev-bridge plan|apply|validate"));
    assert!(help.contains("jacques generate vue-dev-bridge plan|apply|validate"));
    assert!(help.contains("jacques generate solid-dev-bridge plan|apply|validate"));
    assert!(help.contains("jacques generate svelte-dev-bridge plan|apply|validate"));
    assert!(help.contains("jacques design inspect affinity"));
    assert!(help.contains("jacques design validate affinity"));
    assert!(help.contains("jacques design affinity inspect|validate"));
    assert!(help.contains("jacques design inspect penpot"));
    assert!(help.contains("jacques design validate penpot"));
    assert!(help.contains("jacques design penpot inspect|validate"));
    assert!(help.contains("jacques design inspect figma"));
    assert!(help.contains("jacques design validate figma"));
    assert!(help.contains("jacques design figma inspect|validate"));
    assert!(help.contains("jacques design inspect html"));
    assert!(help.contains("jacques design html inspect|validate"));
    assert!(help.contains(
        "jacques design inspect asset --workspace <dir> --descriptor <repository-relative-path>"
    ));
    assert!(help.contains(
        "jacques design validate asset --workspace <dir> --descriptor <repository-relative-path>"
    ));
    assert!(help.contains("jacques design asset inspect|validate"));
    assert!(help.contains(
        "jacques design inspect mcp-source --workspace <dir> --descriptor <repository-relative-path>"
    ));
    assert!(help.contains(
        "jacques design validate mcp-source --workspace <dir> --descriptor <repository-relative-path>"
    ));
    assert!(help.contains("jacques design mcp-source inspect|validate"));
    assert!(help.contains("jacques design context inspect"));
    assert!(help.contains("jacques design context validate"));
    assert!(help.contains(
        "jacques adapter conformance inspect --workspace <dir> --report <repository-relative-path>"
    ));
    assert!(help.contains(
        "jacques adapter phase4a validate --workspace <dir> --receipt <repository-relative-json> --json"
    ));
    assert!(help.contains(
        "jacques adapter conformance validate --workspace <dir> --report <repository-relative-path>"
    ));
    assert!(
        help.contains("jacques design contract flatten --workspace <dir> --surface <declared-id>")
    );
    assert!(help.contains("jacques registry persist plan --workspace <dir>"));
    assert!(help.contains("jacques registry persist apply --workspace <dir>"));
    assert!(help.contains("--presentation-registry-plan-file <repo-relative-plan>"));
}

#[test]
#[allow(clippy::too_many_lines)] // One public-contract proof keeps command-option refusals together.
fn mcp_rejects_reviewed_design_apply_and_requires_a_complete_registry_capability_pair() {
    let root = temporary_directory("mcp-reviewed-apply-options");
    fs::create_dir_all(&root).expect("empty current directory should create");
    for arguments in [
        ["mcp", "--plan-file", "private-plan.json"].as_slice(),
        ["mcp", "--review-evidence", "review-evidence.yaml"].as_slice(),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .current_dir(&root)
            .output()
            .expect("jacques binary should execute");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .expect("stderr should be UTF-8")
                .contains("mcp does not expose reviewed DESIGN apply")
        );
    }
    for arguments in [
        [
            "mcp",
            "--presentation-registry-plan-file",
            "private-registry-plan.json",
        ]
        .as_slice(),
        [
            "mcp",
            "--presentation-registry-review-evidence",
            "registry-review-evidence.yaml",
        ]
        .as_slice(),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .current_dir(&root)
            .output()
            .expect("jacques binary should execute");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .expect("stderr should be UTF-8")
                .contains(
                    "mcp requires --presentation-registry-plan-file and --presentation-registry-review-evidence together"
                )
        );
    }
    for (arguments, expected_error) in [
        (
            vec![
                "mcp",
                "--presentation-registry-plan-file",
                "first-registry-plan.json",
                "--presentation-registry-plan-file",
                "second-registry-plan.json",
                "--presentation-registry-review-evidence",
                "registry-review-evidence.yaml",
            ],
            "mcp --presentation-registry-plan-file may be supplied only once",
        ),
        (
            vec![
                "mcp",
                "--presentation-registry-plan-file",
                "private-registry-plan.json",
                "--presentation-registry-review-evidence",
                "first-registry-review-evidence.yaml",
                "--presentation-registry-review-evidence",
                "second-registry-review-evidence.yaml",
            ],
            "mcp --presentation-registry-review-evidence may be supplied only once",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .current_dir(&root)
            .output()
            .expect("jacques binary should execute");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .expect("stderr should be UTF-8")
                .contains(expected_error)
        );
    }
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "mcp",
            "--presentation-registry-plan-file",
            "private-registry-plan.json",
            "--presentation-registry-review-evidence",
            "registry-review-evidence.yaml",
        ])
        .current_dir(&root)
        .output()
        .expect("jacques binary should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("stderr should be UTF-8");
    assert!(
        !stderr.contains("does not expose reviewed DESIGN apply")
            && !stderr.contains("requires --presentation-registry-plan-file"),
        "the complete registry pair must pass option parsing: {stderr}"
    );
    fs::remove_dir_all(root).expect("empty current directory should remove");
}

#[test]
#[allow(clippy::too_many_lines)] // Canonical/nested/plain/validation output is one public-contract proof.
fn inspects_and_validates_one_explicit_asset_without_manifest_or_registry_loading() {
    let workspace = "../../fixtures/asset-intake";
    let inspect_arguments = [
        "design",
        "inspect",
        "asset",
        "--workspace",
        workspace,
        "--descriptor",
        "design/assets/primary-logo.asset.yaml",
        "--json",
    ];
    let canonical = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("asset inspect should execute");
    let nested = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "asset",
            "inspect",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--json",
        ])
        .output()
        .expect("nested asset inspect should execute");
    assert!(canonical.status.success());
    assert!(canonical.stderr.is_empty());
    assert_eq!(canonical.stdout, nested.stdout);
    let inspection: serde_json::Value =
        serde_json::from_slice(&canonical.stdout).expect("asset inspection JSON");
    assert_eq!(inspection["outcome"], "valid");
    assert_eq!(
        inspection["descriptorPath"],
        "design/assets/primary-logo.asset.yaml"
    );
    assert_eq!(inspection["asset"]["path"], "assets/primary-logo.svg");
    assert_eq!(inspection["asset"]["format"], "svg");
    assert_eq!(
        inspection["asset"]["contentSecurity"],
        "static-subset-validated"
    );
    assert!(
        inspection["descriptorDigest"]
            .as_str()
            .is_some_and(|value| value.starts_with("sha256:"))
    );
    let inspection_text = String::from_utf8(canonical.stdout).expect("inspection UTF-8");
    assert!(!inspection_text.contains("linearGradient"));
    assert!(!inspection_text.contains("jacques.yaml"));
    assert!(!inspection_text.contains("presentation-registry"));

    let plain = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
        ])
        .output()
        .expect("plain asset inspect should execute");
    assert!(plain.status.success());
    assert!(plain.stderr.is_empty());
    assert_eq!(
        String::from_utf8(plain.stdout).expect("plain UTF-8"),
        "descriptor: design/assets/primary-logo.asset.yaml\nasset: assets/primary-logo.svg (svg)\ncontent-security: static-subset-validated\nvalid\n"
    );

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--json",
        ])
        .output()
        .expect("asset validation should execute");
    let nested_validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "asset",
            "validate",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--json",
        ])
        .output()
        .expect("nested asset validation should execute");
    assert!(validate.status.success());
    assert!(validate.stderr.is_empty());
    assert_eq!(validate.stdout, nested_validate.stdout);
    assert_eq!(
        String::from_utf8(validate.stdout).expect("validation UTF-8"),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"valid\",\"diagnostics\":[],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}\n"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // Every early CLI refusal must precede an ambient workspace read.
fn asset_commands_require_explicit_nonrepeated_options_before_any_workspace_read() {
    let root = temporary_directory("asset-cli-option-errors");
    fs::create_dir_all(root.join("--json/design/assets")).expect("ambient decoy should create");
    fs::create_dir(root.join("jacques.yaml")).expect("hostile ambient manifest directory");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let base = [
        "design",
        "inspect",
        "asset",
        "--descriptor",
        "design/assets/primary-logo.asset.yaml",
        "--json",
    ];
    assert_asset_usage_error(&root, &base, "requires --workspace <dir>");

    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            "--json",
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
        ],
        "--workspace requires a directory",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "--json",
        ],
        "--descriptor requires a repository-relative descriptor path",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
        ],
        "--workspace may be specified only once",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--descriptor",
            "design/assets/other.asset.yaml",
        ],
        "--descriptor may be specified only once",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--json",
            "--json",
        ],
        "--json may be specified only once",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "--unexpected",
        ],
        "unknown design asset option",
    );
    assert_asset_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "asset",
            "--workspace",
            workspace,
            "--descriptor",
            "design/assets/primary-logo.asset.yaml",
            "unexpected",
        ],
        "unexpected design asset inspect argument",
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn asset_plain_invalid_result_does_not_echo_hostile_descriptor_content() {
    let root = temporary_directory("asset-cli-hostile-descriptor");
    fs::create_dir_all(root.join("design/assets")).expect("descriptor directory should create");
    fs::write(
        root.join("design/assets/hostile.asset.yaml"),
        "private\u{001b}[31m-value: value\n",
    )
    .expect("hostile descriptor should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "asset",
            "--workspace",
            root.to_str().expect("temporary path should be UTF-8"),
            "--descriptor",
            "design/assets/hostile.asset.yaml",
        ])
        .output()
        .expect("asset inspect should execute");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let plain = String::from_utf8(output.stdout).expect("plain output should be UTF-8");
    assert!(plain.contains("JACQUES-ASSET-103"));
    assert!(!plain.contains("private"));
    assert!(!plain.contains('\u{001b}'));
    fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(unix)]
#[test]
#[allow(clippy::too_many_lines)] // Canonical/nested/plain/validation output is one public-contract proof.
fn inspects_and_validates_one_explicit_offline_mcp_source_without_source_reflection() {
    let workspace = "../../fixtures/mcp-design-source";
    let inspect_arguments = [
        "design",
        "inspect",
        "mcp-source",
        "--workspace",
        workspace,
        "--descriptor",
        "design/mcp/source.intake.yaml",
        "--json",
    ];
    let canonical = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("MCP source inspect should execute");
    let nested = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "mcp-source",
            "inspect",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--json",
        ])
        .output()
        .expect("nested MCP source inspect should execute");
    assert!(canonical.status.success());
    assert!(canonical.stderr.is_empty());
    assert_eq!(canonical.stdout, nested.stdout);
    let inspection: serde_json::Value =
        serde_json::from_slice(&canonical.stdout).expect("MCP source inspection JSON");
    assert_eq!(inspection["outcome"], "valid");
    assert_eq!(inspection["summary"]["artifactCount"], 1);
    assert_eq!(
        inspection["summary"]["artifacts"][0]["evidenceStatus"],
        "verified"
    );
    assert!(
        inspection["descriptorDigest"]
            .as_str()
            .is_some_and(|value| value.starts_with("sha256:"))
    );
    assert!(
        inspection["snapshotDigest"]
            .as_str()
            .is_some_and(|value| value.starts_with("sha256:"))
    );
    assert!(inspection.get("descriptorPath").is_none());
    let rendered = String::from_utf8(canonical.stdout).expect("inspection UTF-8");
    for forbidden in [
        "redacted-provider",
        "design-document",
        "source.snapshot.json",
        "aGVsbG8=",
        "2026-08-27T12:34:56Z",
    ] {
        assert!(
            !rendered.contains(forbidden),
            "must not reflect {forbidden}"
        );
    }

    let plain = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
        ])
        .output()
        .expect("plain MCP source inspect should execute");
    assert!(plain.status.success());
    assert!(plain.stderr.is_empty());
    assert_eq!(
        String::from_utf8(plain.stdout).expect("plain UTF-8"),
        "artifacts: 1\npayload-verification: verified\nvalid\n"
    );

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "mcp-source",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--json",
        ])
        .output()
        .expect("MCP source validation should execute");
    assert!(validate.status.success());
    assert!(validate.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&validate.stdout).expect("validation JSON")["outcome"],
        "valid"
    );
}

#[cfg(not(unix))]
#[test]
fn mcp_source_refuses_secure_reads_when_the_no_follow_reader_is_unavailable() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            "../../fixtures/mcp-design-source",
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--json",
        ])
        .output()
        .expect("MCP source inspect should execute");

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let inspection: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("MCP source inspection JSON");
    assert_eq!(inspection["outcome"], "invalid");
    assert_eq!(
        inspection["report"]["diagnostics"][0]["code"],
        "JACQUES-MCP-SOURCE-102"
    );
    assert!(inspection.get("descriptorDigest").is_none());
    assert!(inspection.get("snapshotDigest").is_none());
    assert!(inspection.get("summary").is_none());
}

#[test]
fn mcp_source_options_are_strict_before_any_workspace_read() {
    let root = temporary_directory("mcp-source-cli-option-errors");
    fs::create_dir_all(root.join("--json/design/mcp")).expect("ambient decoy should create");
    fs::create_dir(root.join("jacques.yaml")).expect("hostile ambient manifest directory");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    assert_mcp_source_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "mcp-source",
            "--descriptor",
            "design/mcp/source.intake.yaml",
        ],
        "requires --workspace <dir>",
    );
    assert_mcp_source_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            "--json",
            "--descriptor",
            "design/mcp/source.intake.yaml",
        ],
        "--workspace requires a directory",
    );
    assert_mcp_source_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--descriptor",
            "design/mcp/other.intake.yaml",
        ],
        "--descriptor may be specified only once",
    );
    assert_mcp_source_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--json",
            "--json",
        ],
        "--json may be specified only once",
    );
    assert_mcp_source_usage_error(
        &root,
        &[
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            workspace,
            "--descriptor",
            "design/mcp/source.intake.yaml",
            "--unexpected",
        ],
        "unknown design mcp-source option",
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn mcp_source_plain_invalid_result_does_not_echo_hostile_descriptor_content() {
    let root = temporary_directory("mcp-source-cli-hostile-descriptor");
    fs::create_dir_all(root.join("design/mcp")).expect("descriptor directory should create");
    fs::write(
        root.join("design/mcp/hostile.intake.yaml"),
        "private\u{001b}[31m-value: value\n",
    )
    .expect("hostile descriptor should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "mcp-source",
            "--workspace",
            root.to_str().expect("temporary path should be UTF-8"),
            "--descriptor",
            "design/mcp/hostile.intake.yaml",
        ])
        .output()
        .expect("MCP source inspect should execute");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let plain = String::from_utf8(output.stdout).expect("plain output should be UTF-8");
    assert!(plain.contains("JACQUES-MCP-SOURCE-104"));
    assert!(!plain.contains("private"));
    assert!(!plain.contains('\u{001b}'));
    fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(unix)]
#[test]
#[allow(clippy::too_many_lines)] // JSON/plain/validate output is one public evidence-integrity contract proof.
fn validates_scoped_adapter_conformance_evidence_without_claiming_conformance() {
    let workspace = "../..";
    let arguments = [
        "adapter",
        "conformance",
        "inspect",
        "--workspace",
        workspace,
        "--report",
        "fixtures/adapter-conformance/v1/react-vite-report.json",
        "--json",
    ];
    let canonical = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("adapter conformance inspect should execute");
    assert!(canonical.status.success());
    assert!(canonical.stderr.is_empty());
    let inspection: serde_json::Value =
        serde_json::from_slice(&canonical.stdout).expect("adapter conformance JSON");
    assert_eq!(inspection["outcome"], "valid");
    assert_eq!(inspection["summary"]["baselineVerdict"], "nonConformant");
    assert_eq!(inspection["summary"]["runner"], "not-implemented");
    assert_eq!(inspection["summary"]["counts"]["passed"], 10);
    assert_eq!(inspection["summary"]["counts"]["unsupported"], 5);
    assert_eq!(inspection["limits"]["reportBytes"], 262_144);
    assert!(
        inspection["reportDigest"]
            .as_str()
            .is_some_and(|value| value.starts_with("sha256:"))
    );
    let rendered = String::from_utf8(canonical.stdout).expect("inspection UTF-8");
    for forbidden in [
        "jacques/react",
        "react-vite",
        "fixtures/adapter-conformance",
        "adapter-descriptor",
    ] {
        assert!(
            !rendered.contains(forbidden),
            "must not reflect {forbidden}"
        );
    }

    let plain = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "inspect",
            "--workspace",
            workspace,
            "--report",
            "fixtures/adapter-conformance/v1/react-vite-report.json",
        ])
        .output()
        .expect("plain adapter conformance inspect should execute");
    assert!(plain.status.success());
    assert!(plain.stderr.is_empty());
    assert_eq!(
        String::from_utf8(plain.stdout).expect("plain UTF-8"),
        "baseline-verdict: nonConformant\nrunner: not-implemented\npassed: 10\nfailed: 0\nunsupported: 5\nnot-run: 0\nvalid\n"
    );

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "validate",
            "--workspace",
            workspace,
            "--report",
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            "--json",
        ])
        .output()
        .expect("adapter conformance validate should execute");
    assert!(validate.status.success());
    assert!(validate.stderr.is_empty());
    assert_eq!(validate.stdout, rendered.as_bytes());
}

#[test]
#[allow(clippy::too_many_lines)] // Exact pinned-file and read-only checks are intentionally kept together.
fn runs_the_pinned_react_vite_fixture_in_memory_without_promoting_conformance() {
    let fixture_paths = [
        "fixtures/react-vite-bindings/index.html",
        "fixtures/react-vite-bindings/package-lock.json",
        "fixtures/react-vite-bindings/package.json",
        "fixtures/react-vite-bindings/server.mjs",
        "fixtures/react-vite-bindings/src/App.jsx",
        "fixtures/react-vite-bindings/src/App.module.css",
        "fixtures/react-vite-bindings/src/BehaviorFrame.jsx",
        "fixtures/react-vite-bindings/src/BehaviorFrame.module.css",
        "fixtures/react-vite-bindings/src/entry-client.jsx",
        "fixtures/react-vite-bindings/src/entry-server.jsx",
        "fixtures/react-vite-bindings/src/main.jsx",
        "fixtures/react-vite-bindings/src/jacques.dev-bridge.ts",
        "fixtures/react-vite-bindings/src/jacques.presentation.generated.css",
        "fixtures/react-vite-bindings/ssr.html",
        "fixtures/react-vite-bindings/vite.ssr-client.config.js",
    ];
    let before = fixture_paths
        .iter()
        .map(|path| fs::read(Path::new("../..").join(path)).expect("fixture should read"))
        .collect::<Vec<_>>();
    let arguments = [
        "adapter",
        "conformance",
        "run-react-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/react-vite-report.json",
        "--json",
    ];
    let output = run_cli(&arguments);
    let repeated = run_cli(&arguments);
    assert!(output.status.success());
    assert_eq!(
        output.stdout, repeated.stdout,
        "runner JSON must be deterministic"
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).expect("run JSON");
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/jacques-adapter-conformance-run.schema.json"
    ))
    .expect("run schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("run schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("run schema compiles");
    assert!(
        validator.is_valid(&result),
        "run result satisfies closed schema"
    );
    assert_eq!(result["outcome"], "completed");
    assert_eq!(result["baselineVerdict"], "nonConformant");
    assert_eq!(result["runner"]["releaseEligible"], false);
    assert_eq!(result["counts"]["observedPassed"], 10);
    assert_eq!(result["counts"]["unsupported"], 5);
    assert_eq!(result["checks"][9]["status"], "observedPassed");
    assert_eq!(result["receipts"][2]["operation"], "screenshot-plan");
    assert_eq!(result["receipts"][3]["operation"], "test-plan");
    assert_eq!(
        result["checks"]
            .as_array()
            .expect("closed checks")
            .iter()
            .find(|check| check["requirement"] == "component-inspection")
            .map(|check| &check["status"]),
        Some(&serde_json::json!("unsupported"))
    );
    assert_eq!(
        result["checks"]
            .as_array()
            .expect("closed checks")
            .iter()
            .find(|check| check["requirement"] == "idempotent-installation")
            .map(|check| &check["status"]),
        Some(&serde_json::json!("unsupported"))
    );
    let rendered = String::from_utf8(output.stdout).expect("run result UTF-8");
    assert!(!rendered.contains("fixtures/react-vite-bindings"));
    assert!(!rendered.contains("src/App.jsx"));
    let after = fixture_paths
        .iter()
        .map(|path| {
            fs::read(Path::new("../..").join(path)).expect("fixture should remain readable")
        })
        .collect::<Vec<_>>();
    assert_eq!(before, after, "runner must not write the fixture");

    let wrong_scope = run_cli(&[
        "adapter",
        "conformance",
        "run-react-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/react-vite-fixture-manifest.json",
        "--json",
    ]);
    assert_eq!(wrong_scope.status.code(), Some(2));
    assert!(wrong_scope.stdout.is_empty());
    assert!(
        String::from_utf8(wrong_scope.stderr)
            .expect("scope refusal UTF-8")
            .contains("accepts only the checked-in React/Vite v1 report")
    );
}

#[test]
#[allow(clippy::too_many_lines)] // Exact pinned-file and read-only checks are intentionally kept together.
fn runs_the_pinned_vue_vite_fixture_in_memory_without_promoting_conformance() {
    let fixture_paths = [
        "fixtures/vue-css-modules/index.html",
        "fixtures/vue-css-modules/package-lock.json",
        "fixtures/vue-css-modules/package.json",
        "fixtures/vue-css-modules/server.mjs",
        "fixtures/vue-css-modules/src/App.vue",
        "fixtures/vue-css-modules/src/components/AccountSummary.module.css",
        "fixtures/vue-css-modules/src/components/AccountSummary.vue",
        "fixtures/vue-css-modules/src/components/BehaviorFrame.module.css",
        "fixtures/vue-css-modules/src/components/BehaviorFrame.vue",
        "fixtures/vue-css-modules/src/entry-client.ts",
        "fixtures/vue-css-modules/src/entry-server.ts",
        "fixtures/vue-css-modules/src/main.ts",
        "fixtures/vue-css-modules/src/jacques.dev-bridge.ts",
        "fixtures/vue-css-modules/src/jacques.presentation.generated.css",
        "fixtures/vue-css-modules/ssr.html",
        "fixtures/vue-css-modules/vite.config.ts",
        "fixtures/vue-css-modules/vite.ssr-client.config.ts",
    ];
    let before = fixture_paths
        .iter()
        .map(|path| fs::read(Path::new("../..").join(path)).expect("fixture should read"))
        .collect::<Vec<_>>();
    let arguments = [
        "adapter",
        "conformance",
        "run-vue-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/vue-vite-report.json",
        "--json",
    ];
    let output = run_cli(&arguments);
    let repeated = run_cli(&arguments);
    assert!(output.status.success());
    assert_eq!(
        output.stdout, repeated.stdout,
        "runner JSON must be deterministic"
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).expect("run JSON");
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/jacques-adapter-conformance-run.schema.json"
    ))
    .expect("run schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("run schema compiles");
    assert!(
        validator.is_valid(&result),
        "run result satisfies closed schema"
    );
    let mut mixed_profile = result.clone();
    mixed_profile["runner"]["id"] = serde_json::json!("jacques/react-vite-in-memory-static");
    assert!(
        !validator.is_valid(&mixed_profile),
        "the closed schema rejects a Vue scope with a React runner"
    );
    assert_eq!(result["scope"], "vue-vite-fixture-v1");
    assert_eq!(result["baselineVerdict"], "nonConformant");
    assert_eq!(result["runner"]["releaseEligible"], false);
    assert_eq!(result["counts"]["observedPassed"], 10);
    assert_eq!(result["counts"]["unsupported"], 5);
    assert_eq!(result["checks"][9]["status"], "observedPassed");
    assert_eq!(result["receipts"][2]["operation"], "screenshot-plan");
    assert_eq!(result["receipts"][3]["operation"], "test-plan");
    assert_eq!(
        result["receipts"]
            .as_array()
            .expect("closed receipts")
            .first()
            .map(|receipt| &receipt["componentCount"]),
        Some(&serde_json::json!(3))
    );
    let rendered = String::from_utf8(output.stdout).expect("run result UTF-8");
    assert!(!rendered.contains("fixtures/vue-css-modules"));
    assert!(!rendered.contains("src/App.vue"));
    let after = fixture_paths
        .iter()
        .map(|path| {
            fs::read(Path::new("../..").join(path)).expect("fixture should remain readable")
        })
        .collect::<Vec<_>>();
    assert_eq!(before, after, "runner must not write the fixture");

    let wrong_scope = run_cli(&[
        "adapter",
        "conformance",
        "run-vue-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/vue-vite-fixture-manifest.json",
        "--json",
    ]);
    assert_eq!(wrong_scope.status.code(), Some(2));
    assert!(wrong_scope.stdout.is_empty());
    assert!(
        String::from_utf8(wrong_scope.stderr)
            .expect("scope refusal UTF-8")
            .contains("accepts only the checked-in Vue/Vite v1 report")
    );
}

#[test]
#[allow(clippy::too_many_lines)] // Exact pinned-file and read-only checks are intentionally kept together.
fn runs_the_pinned_solid_vite_fixture_in_memory_without_promoting_conformance() {
    let fixture_paths = [
        "fixtures/solid-css-modules/index.html",
        "fixtures/solid-css-modules/package-lock.json",
        "fixtures/solid-css-modules/package.json",
        "fixtures/solid-css-modules/server.mjs",
        "fixtures/solid-css-modules/src/App.tsx",
        "fixtures/solid-css-modules/src/components/AccountSummary.module.css",
        "fixtures/solid-css-modules/src/components/AccountSummary.tsx",
        "fixtures/solid-css-modules/src/components/BehaviorBoundary.tsx",
        "fixtures/solid-css-modules/src/entry-client.tsx",
        "fixtures/solid-css-modules/src/entry-server.tsx",
        "fixtures/solid-css-modules/src/main.tsx",
        "fixtures/solid-css-modules/src/jacques.dev-bridge.ts",
        "fixtures/solid-css-modules/src/jacques.presentation.generated.css",
        "fixtures/solid-css-modules/ssr.html",
        "fixtures/solid-css-modules/vite.config.ts",
        "fixtures/solid-css-modules/vite.ssr-client.config.ts",
        "fixtures/solid-css-modules/vite.ssr-server.config.ts",
    ];
    let before = fixture_paths
        .iter()
        .map(|path| fs::read(Path::new("../..").join(path)).expect("fixture should read"))
        .collect::<Vec<_>>();
    let arguments = [
        "adapter",
        "conformance",
        "run-solid-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/solid-vite-report.json",
        "--json",
    ];
    let output = run_cli(&arguments);
    let repeated = run_cli(&arguments);
    assert!(output.status.success());
    assert_eq!(
        output.stdout, repeated.stdout,
        "runner JSON must be deterministic"
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).expect("run JSON");
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/jacques-adapter-conformance-run.schema.json"
    ))
    .expect("run schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("run schema compiles");
    assert!(
        validator.is_valid(&result),
        "run result satisfies closed schema"
    );
    assert_eq!(result["scope"], "solid-vite-fixture-v1");
    assert_eq!(result["baselineVerdict"], "nonConformant");
    assert_eq!(result["runner"]["releaseEligible"], false);
    assert_eq!(result["counts"]["observedPassed"], 10);
    assert_eq!(result["counts"]["unsupported"], 5);
    assert_eq!(result["checks"][9]["status"], "observedPassed");
    assert_eq!(result["receipts"][2]["operation"], "screenshot-plan");
    assert_eq!(result["receipts"][3]["operation"], "test-plan");
    assert_eq!(
        result["receipts"]
            .as_array()
            .expect("closed receipts")
            .first()
            .map(|receipt| &receipt["componentCount"]),
        Some(&serde_json::json!(3))
    );
    let rendered = String::from_utf8(output.stdout).expect("run result UTF-8");
    assert!(!rendered.contains("fixtures/solid-css-modules"));
    assert!(!rendered.contains("src/App.tsx"));
    let after = fixture_paths
        .iter()
        .map(|path| {
            fs::read(Path::new("../..").join(path)).expect("fixture should remain readable")
        })
        .collect::<Vec<_>>();
    assert_eq!(before, after, "runner must not write the fixture");

    let wrong_scope = run_cli(&[
        "adapter",
        "conformance",
        "run-solid-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/solid-vite-fixture-manifest.json",
        "--json",
    ]);
    assert_eq!(wrong_scope.status.code(), Some(2));
    assert!(wrong_scope.stdout.is_empty());
    assert!(
        String::from_utf8(wrong_scope.stderr)
            .expect("scope refusal UTF-8")
            .contains("accepts only the checked-in Solid/Vite v1 report")
    );
}

#[test]
fn runs_the_pinned_svelte_vite_fixture_in_memory_without_promoting_conformance() {
    let fixture_paths = [
        "fixtures/svelte-css-modules/index.html",
        "fixtures/svelte-css-modules/package-lock.json",
        "fixtures/svelte-css-modules/package.json",
        "fixtures/svelte-css-modules/server.mjs",
        "fixtures/svelte-css-modules/src/App.svelte",
        "fixtures/svelte-css-modules/src/entry-client.ts",
        "fixtures/svelte-css-modules/src/entry-server.ts",
        "fixtures/svelte-css-modules/src/lib/AccountSummary.module.css",
        "fixtures/svelte-css-modules/src/lib/AccountSummary.svelte",
        "fixtures/svelte-css-modules/src/lib/BehaviorBoundary.svelte",
        "fixtures/svelte-css-modules/src/main.ts",
        "fixtures/svelte-css-modules/src/jacques.dev-bridge.ts",
        "fixtures/svelte-css-modules/src/jacques.presentation.generated.css",
        "fixtures/svelte-css-modules/ssr.html",
        "fixtures/svelte-css-modules/vite.config.ts",
        "fixtures/svelte-css-modules/vite.ssr-client.config.ts",
        "fixtures/svelte-css-modules/vite.ssr-server.config.ts",
    ];
    let before = fixture_paths
        .iter()
        .map(|path| fs::read(Path::new("../..").join(path)).expect("fixture should read"))
        .collect::<Vec<_>>();
    let arguments = [
        "adapter",
        "conformance",
        "run-svelte-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/svelte-vite-report.json",
        "--json",
    ];
    let output = run_cli(&arguments);
    let repeated = run_cli(&arguments);
    assert!(output.status.success());
    assert_eq!(
        output.stdout, repeated.stdout,
        "runner JSON must be deterministic"
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).expect("run JSON");
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/jacques-adapter-conformance-run.schema.json"
    ))
    .expect("run schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("run schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("run schema compiles");
    assert!(
        validator.is_valid(&result),
        "Svelte run result satisfies its closed schema profile"
    );
    let mut mixed_profile = result.clone();
    mixed_profile["runner"]["id"] = serde_json::json!("jacques/solid-vite-in-memory-static");
    assert!(
        !validator.is_valid(&mixed_profile),
        "the closed schema rejects a Svelte scope with another runner"
    );
    assert_eq!(result["scope"], "svelte-vite-fixture-v1");
    assert_eq!(result["baselineVerdict"], "nonConformant");
    assert_eq!(result["runner"]["releaseEligible"], false);
    assert_eq!(result["counts"]["observedPassed"], 10);
    assert_eq!(result["counts"]["unsupported"], 5);
    assert_eq!(result["checks"][9]["status"], "observedPassed");
    assert_eq!(result["receipts"][2]["operation"], "screenshot-plan");
    assert_eq!(result["receipts"][3]["operation"], "test-plan");
    assert_eq!(result["receipts"][0]["componentCount"], 3);
    let rendered = String::from_utf8(output.stdout).expect("run result UTF-8");
    assert!(!rendered.contains("fixtures/svelte-css-modules"));
    let after = fixture_paths
        .iter()
        .map(|path| {
            fs::read(Path::new("../..").join(path)).expect("fixture should remain readable")
        })
        .collect::<Vec<_>>();
    assert_eq!(before, after, "runner must not write the fixture");
    let wrong_scope = run_cli(&[
        "adapter",
        "conformance",
        "run-svelte-vite",
        "--workspace",
        "../..",
        "--report",
        "fixtures/adapter-conformance/v1/svelte-vite-fixture-manifest.json",
        "--json",
    ]);
    assert_eq!(wrong_scope.status.code(), Some(2));
    assert!(wrong_scope.stdout.is_empty());
    assert!(
        String::from_utf8(wrong_scope.stderr)
            .expect("scope refusal UTF-8")
            .contains("accepts only the checked-in Svelte/Vite v1 report")
    );
}

#[test]
fn adapter_conformance_options_are_strict_before_any_workspace_read() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "inspect",
            "--report",
            "fixtures/adapter-conformance/v1/react-vite-report.json",
        ])
        .output()
        .expect("adapter conformance usage check should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stdout)
            .expect("stdout UTF-8")
            .is_empty()
    );
    assert!(
        String::from_utf8(output.stderr)
            .expect("stderr UTF-8")
            .contains("adapter conformance requires --workspace <dir>")
    );

    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "inspect",
            "--workspace",
            "../..",
            "--report",
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            "--report",
            "fixtures/adapter-conformance/v1/other.json",
        ])
        .output()
        .expect("adapter conformance duplicate option check should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stdout)
            .expect("stdout UTF-8")
            .is_empty()
    );
    assert!(
        String::from_utf8(output.stderr)
            .expect("stderr UTF-8")
            .contains("adapter conformance --report may be specified only once")
    );
}

#[cfg(unix)]
#[test]
#[allow(clippy::too_many_lines)] // One public refusal-contract proof keeps all safe-read cases together.
fn phase_4a_receipt_validation_is_safe_canonical_and_nonconformant() {
    let root = temporary_directory("phase-4a-receipt-cli");
    fs::create_dir_all(root.join("receipts")).expect("receipt directory should create");
    let receipt = phase_4a_receipt(
        "react-vite",
        "jacques/react",
        "web",
        "scripts/validate-react-vite-ssr-fixture.sh",
    );
    let core_validation = jacques_core::validate_phase_4a_receipt_json(&receipt);
    assert!(
        core_validation.is_valid(),
        "test receipt must satisfy the current core schema: {:?}",
        core_validation.errors
    );
    fs::write(root.join("receipts/react.json"), &receipt).expect("receipt should write");

    let args = [
        "adapter",
        "phase4a",
        "validate",
        "--workspace",
        root.to_str().expect("temporary path should be UTF-8"),
        "--receipt",
        "receipts/react.json",
        "--json",
    ];
    let first = run_cli(&args);
    let second = run_cli(&args);
    assert!(first.status.success(), "{first:?}");
    assert_eq!(
        first.stdout, second.stdout,
        "response must be deterministic"
    );
    assert!(first.stderr.is_empty());
    let response: serde_json::Value = serde_json::from_slice(&first.stdout).expect("valid JSON");
    assert_eq!(
        response["schemaVersion"],
        "jacques-phase-4a-receipt-validation/v1"
    );
    assert_eq!(response["outcome"], "valid");
    assert_eq!(response["receipt"]["target"], "react-vite");
    assert_eq!(response["receipt"]["adapterId"], "jacques/react");
    assert_eq!(response["receipt"]["targetStatus"], "passed");
    assert_eq!(response["releaseEligible"], false);
    assert!(response["limitations"].as_array().is_some_and(|items| {
        items
            .iter()
            .any(|item| item == "does not establish adapter conformance or release eligibility")
    }));

    let invalid = run_cli(&[
        "adapter",
        "phase4a",
        "validate",
        "--workspace",
        root.to_str().expect("temporary path should be UTF-8"),
        "--receipt",
        "receipts/missing.json",
        "--json",
    ]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&invalid.stdout).expect("invalid JSON")["reason"],
        "receipt-unavailable"
    );

    let unsafe_path = run_cli(&[
        "adapter",
        "phase4a",
        "validate",
        "--workspace",
        root.to_str().expect("temporary path should be UTF-8"),
        "--receipt",
        "../outside.json",
        "--json",
    ]);
    assert_eq!(unsafe_path.status.code(), Some(2));
    assert!(unsafe_path.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&unsafe_path.stderr)
            .contains("--receipt must be a safe repository-relative JSON path")
    );

    let external = temporary_directory("phase-4a-receipt-external");
    fs::write(&external, receipt).expect("external receipt should write");
    symlink(&external, root.join("receipts/symlink.json")).expect("receipt symlink should create");
    let symlinked = run_cli(&[
        "adapter",
        "phase4a",
        "validate",
        "--workspace",
        root.to_str().expect("temporary path should be UTF-8"),
        "--receipt",
        "receipts/symlink.json",
        "--json",
    ]);
    assert_eq!(symlinked.status.code(), Some(1));
    assert!(symlinked.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&symlinked.stdout)
            .expect("symlink refusal JSON")["reason"],
        "receipt-unavailable"
    );
    fs::remove_dir_all(root).expect("workspace cleanup");
    fs::remove_file(external).expect("external receipt cleanup");
}

#[cfg(unix)]
#[test]
fn adapter_conformance_invalid_result_does_not_echo_hostile_report_content() {
    let root = temporary_directory("adapter-conformance-cli-hostile-report");
    fs::create_dir_all(root.join("reports")).expect("report directory should create");
    fs::write(
        root.join("reports/hostile.json"),
        "{\"private\":\"secret-value\\u001b[31m\"}",
    )
    .expect("hostile report should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "inspect",
            "--workspace",
            root.to_str().expect("temporary path should be UTF-8"),
            "--report",
            "reports/hostile.json",
            "--json",
        ])
        .output()
        .expect("adapter conformance inspect should execute");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let rendered = String::from_utf8(output.stdout).expect("JSON output should be UTF-8");
    assert!(rendered.contains("JACQUES-ADAPTER-CONFORMANCE-104"));
    assert!(!rendered.contains("secret-value"));
    assert!(!rendered.contains("private"));
    assert!(!rendered.contains(''));
    fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(not(unix))]
#[test]
fn adapter_conformance_refuses_secure_reads_when_the_no_follow_reader_is_unavailable() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "adapter",
            "conformance",
            "inspect",
            "--workspace",
            "../..",
            "--report",
            "fixtures/adapter-conformance/v1/react-vite-report.json",
            "--json",
        ])
        .output()
        .expect("adapter conformance inspect should execute");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let inspection: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("adapter conformance JSON");
    assert_eq!(inspection["outcome"], "invalid");
    assert_eq!(
        inspection["report"]["diagnostics"][0]["code"],
        "JACQUES-ADAPTER-CONFORMANCE-102"
    );
    assert!(inspection.get("reportDigest").is_none());
    assert!(inspection.get("summary").is_none());
}

#[test]
fn inspects_and_validates_one_explicit_html_capture_without_leaking_values() {
    let workspace = "../../fixtures/html-intake";
    let arguments = [
        "design",
        "inspect",
        "html",
        "--workspace",
        workspace,
        "--descriptor",
        "design/html/local-capture.html.yaml",
        "--json",
    ];
    let canonical = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .unwrap();
    let nested = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "html",
            "inspect",
            "--workspace",
            workspace,
            "--descriptor",
            "design/html/local-capture.html.yaml",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(canonical.status.success());
    assert_eq!(canonical.stdout, nested.stdout);
    let json = String::from_utf8(canonical.stdout).unwrap();
    assert!(json.contains("scripts-present"));
    assert!(!json.contains("secret.example"));
    assert!(!json.contains("redacted"));
    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "html",
            "--workspace",
            workspace,
            "--descriptor",
            "design/html/local-capture.html.yaml",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(validate.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&validate.stdout).unwrap()["outcome"],
        "valid"
    );
}

#[test]
fn inspects_and_validates_the_explicit_affinity_sidecar_fixture() {
    let workspace = "../../fixtures/affinity-sidecar";
    let inspect_arguments = [
        "design",
        "affinity",
        "inspect",
        "--workspace",
        workspace,
        "--sidecar",
        "design/affinity/brand-system.affinity.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Affinity inspect should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Affinity inspect should execute again");
    assert!(first.status.success());
    assert_eq!(
        first.stdout, second.stdout,
        "inspection JSON must be stable"
    );
    let inspection: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("inspection should be JSON");
    assert_eq!(
        inspection["sidecarPath"],
        "design/affinity/brand-system.affinity.yaml"
    );
    assert_eq!(
        inspection["source"]["path"],
        "sources/brand-system.afdesign"
    );
    assert_eq!(
        inspection["exports"][0]["path"],
        "exports/svg/logo-primary.svg"
    );
    assert!(
        inspection["report"]["diagnostics"]
            .as_array()
            .expect("inspection diagnostics")
            .is_empty()
    );

    let canonical = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "inspect",
            "affinity",
            "--workspace",
            workspace,
            "--sidecar",
            "design/affinity/brand-system.affinity.yaml",
            "--json",
        ])
        .output()
        .expect("canonical Affinity inspect should execute");
    assert!(canonical.status.success());
    assert_eq!(canonical.stdout, first.stdout);

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "affinity",
            "validate",
            "--workspace",
            workspace,
            "--sidecar",
            "design/affinity/brand-system.affinity.yaml",
            "--json",
        ])
        .output()
        .expect("Affinity validate should execute");
    assert!(validate.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&validate.stdout).expect("validation report should be JSON");
    assert_eq!(report["outcome"], "valid");

    let canonical_validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "affinity",
            "--workspace",
            workspace,
            "--sidecar",
            "design/affinity/brand-system.affinity.yaml",
            "--json",
        ])
        .output()
        .expect("canonical Affinity validate should execute");
    assert!(canonical_validate.status.success());
    assert_eq!(canonical_validate.stdout, validate.stdout);
}

#[test]
fn affinity_sidecar_commands_require_explicit_safe_selection() {
    let missing = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "affinity",
            "validate",
            "--workspace",
            "../../fixtures/affinity-sidecar",
        ])
        .output()
        .expect("Affinity validate should execute");
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("requires --sidecar"),
        "missing selected sidecar must be a parse error"
    );

    let unsupported = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["design", "affinity", "package"])
        .output()
        .expect("unsupported Affinity command should execute");
    assert_eq!(unsupported.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&unsupported.stderr)
            .contains("not implemented in the read-only v1 sidecar slice")
    );

    let canonical_unsupported = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["design", "package", "affinity"])
        .output()
        .expect("canonical unsupported Affinity command should execute");
    assert_eq!(canonical_unsupported.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&canonical_unsupported.stderr)
            .contains("not implemented in the read-only v1 sidecar slice")
    );
}

#[test]
fn inspects_and_validates_the_explicit_penpot_export_fixture() {
    let workspace = "../../fixtures/penpot-export";
    let inspect_arguments = [
        "design",
        "inspect",
        "penpot",
        "--workspace",
        workspace,
        "--bundle",
        "design/penpot/brand-export.penpot.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Penpot inspect should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Penpot inspect should execute again");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let inspection: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("inspection should be JSON");
    assert_eq!(
        inspection["bundlePath"],
        "design/penpot/brand-export.penpot.yaml"
    );
    assert_eq!(inspection["source"]["path"], "sources/penpot-export.json");
    assert_eq!(inspection["exports"].as_array().map(Vec::len), Some(3));
    let serialized = String::from_utf8_lossy(&first.stdout);
    assert!(!serialized.contains("project.redacted"));
    assert!(!serialized.contains("node.redacted"));
    assert!(!serialized.contains("do-not-serialize"));

    let nested = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "penpot",
            "inspect",
            "--workspace",
            workspace,
            "--bundle",
            "design/penpot/brand-export.penpot.yaml",
            "--json",
        ])
        .output()
        .expect("nested Penpot inspect should execute");
    assert!(nested.status.success());
    assert_eq!(nested.stdout, first.stdout);

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "penpot",
            "--workspace",
            workspace,
            "--bundle",
            "design/penpot/brand-export.penpot.yaml",
            "--json",
        ])
        .output()
        .expect("Penpot validate should execute");
    assert!(validate.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&validate.stdout).expect("validation report should be JSON");
    assert_eq!(report["outcome"], "valid");
}

#[test]
fn penpot_export_bundle_commands_require_explicit_safe_selection() {
    let missing = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "penpot",
            "--workspace",
            "../../fixtures/penpot-export",
        ])
        .output()
        .expect("Penpot validate should execute");
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("requires --bundle"),
        "missing selected bundle must be a parse error"
    );

    let unsupported = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["design", "package", "penpot"])
        .output()
        .expect("unsupported Penpot command should execute");
    assert_eq!(unsupported.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&unsupported.stderr)
            .contains("not implemented in the read-only v1 export-bundle slice")
    );
}

#[test]
fn inspects_and_validates_the_explicit_figma_export_fixture() {
    let workspace = "../../fixtures/figma-export";
    let inspect_arguments = [
        "design",
        "inspect",
        "figma",
        "--workspace",
        workspace,
        "--bundle",
        "design/figma/brand-export.figma.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Figma inspect should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(inspect_arguments)
        .output()
        .expect("Figma inspect should execute again");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let inspection: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("inspection should be JSON");
    assert_eq!(
        inspection["bundlePath"],
        "design/figma/brand-export.figma.yaml"
    );
    assert_eq!(inspection["source"]["path"], "sources/figma-export.json");
    assert_eq!(inspection["exports"].as_array().map(Vec::len), Some(3));
    let serialized = String::from_utf8_lossy(&first.stdout);
    assert!(!serialized.contains("project.redacted"));
    assert!(!serialized.contains("node.redacted"));
    assert!(!serialized.contains("do-not-serialize"));

    let nested = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "figma",
            "inspect",
            "--workspace",
            workspace,
            "--bundle",
            "design/figma/brand-export.figma.yaml",
            "--json",
        ])
        .output()
        .expect("nested Figma inspect should execute");
    assert!(nested.status.success());
    assert_eq!(nested.stdout, first.stdout);

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "figma",
            "--workspace",
            workspace,
            "--bundle",
            "design/figma/brand-export.figma.yaml",
            "--json",
        ])
        .output()
        .expect("Figma validate should execute");
    assert!(validate.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&validate.stdout).expect("validation report should be JSON");
    assert_eq!(report["outcome"], "valid");
}

#[test]
fn figma_export_bundle_commands_require_explicit_safe_selection() {
    let missing = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "validate",
            "figma",
            "--workspace",
            "../../fixtures/figma-export",
        ])
        .output()
        .expect("Figma validate should execute");
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("requires --bundle"),
        "missing selected bundle must be a parse error"
    );

    let unsupported = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["design", "package", "figma"])
        .output()
        .expect("unsupported Figma command should execute");
    assert_eq!(unsupported.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&unsupported.stderr)
            .contains("not implemented in the read-only v1 export-bundle slice")
    );
}

#[test]
fn exports_design_contract_profiles_with_explicit_loss_and_no_write() {
    let input = "../../fixtures/design-contract/extended-jacques/DESIGN.md";
    let bytes_before = fs::read(input).expect("input fixture should be readable");
    let expected_strict =
        include_str!("../../../fixtures/design-contract/strict-stitch/expected-DESIGN.md");
    let expected_extended =
        include_str!("../../../fixtures/design-contract/extended-jacques/DESIGN.md");

    let extended = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "export",
            "--profile",
            "extended-jacques",
            input,
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(extended.status.success());
    assert_eq!(String::from_utf8_lossy(&extended.stdout), expected_extended);

    let strict = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "export",
            "--profile",
            "strict-stitch",
            input,
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(strict.status.success());
    assert_eq!(String::from_utf8_lossy(&strict.stdout), expected_strict);
    assert!(String::from_utf8_lossy(&strict.stderr).contains("/frontmatter/foreign-tool"));

    let arguments = [
        "design",
        "contract",
        "export",
        "--profile",
        "strict-stitch",
        "--json",
        input,
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let result: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("strict export should produce JSON");
    assert_eq!(result["classification"], "lossy");
    assert_eq!(result["source"], expected_strict);
    assert_eq!(
        result["losses"]
            .as_array()
            .expect("losses should be an array")
            .iter()
            .map(|item| item["pointer"].as_str().expect("loss pointer"))
            .collect::<Vec<_>>(),
        vec!["/frontmatter/foreign-tool", "/frontmatter/x-jacques"]
    );
    assert_eq!(
        fs::read(input).expect("input fixture should remain readable"),
        bytes_before,
        "read-only exchange commands must not modify their input"
    );
}

#[test]
fn flattens_only_the_explicit_lossless_declared_layer_chain() {
    let workspace = "../../fixtures/layered-design";
    let expected = include_str!("../../../fixtures/layered-design/expected-DESIGN.md");
    let tracked = [
        "DESIGN.md",
        "design/shared.md",
        "apps/web/DESIGN.md",
        "jacques.yaml",
    ]
    .into_iter()
    .map(|path| (path, fs::read(format!("{workspace}/{path}")).unwrap()))
    .collect::<Vec<_>>();
    let plain = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--workspace",
            workspace,
            "--surface",
            "web",
        ])
        .output()
        .expect("flatten command should execute");
    assert!(plain.status.success());
    assert_eq!(String::from_utf8_lossy(&plain.stdout), expected);
    assert!(plain.stderr.is_empty());
    let args = [
        "design",
        "contract",
        "flatten",
        "--workspace",
        workspace,
        "--surface",
        "web",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(args)
        .output()
        .expect("flatten command should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(args)
        .output()
        .expect("flatten command should execute again");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let value: serde_json::Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(value["kind"], "jacques-design-contract-flatten");
    assert_eq!(value["classification"], "lossless");
    assert_eq!(value["source"], expected);
    assert_eq!(value["layers"].as_array().map(Vec::len), Some(3));
    for (path, bytes) in tracked {
        assert_eq!(fs::read(format!("{workspace}/{path}")).unwrap(), bytes);
    }
}

#[test]
fn flatten_unavailable_json_never_emits_partial_source_or_digests() {
    let root = layered_design_workspace("flatten-unavailable");
    let manifest = fs::read_to_string(root.join("jacques.yaml")).unwrap();
    fs::write(
        root.join("jacques.yaml"),
        manifest.replace("  surfaceContracts:\n    web: apps/web/DESIGN.md\n", ""),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--workspace",
            root.to_str().unwrap(),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("flatten command should execute");
    assert!(!output.status.success());
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["classification"], "unavailable");
    assert!(value["source"].is_null());
    assert!(value["outputDigest"].is_null());
    assert!(value["manifestDigest"].is_null());
    assert!(value["surface"].is_null());
    assert_eq!(value["layers"].as_array().map(Vec::len), Some(0));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn flatten_requires_an_explicit_workspace_before_reading_the_ambient_directory() {
    let root = layered_design_workspace("flatten-no-ambient-workspace");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--surface",
            "web",
            "--json",
        ])
        .current_dir(&root)
        .output()
        .expect("flatten command should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires --workspace <dir>"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn flatten_rejects_flag_tokens_as_required_option_values_before_workspace_reads() {
    let root = layered_design_workspace("flatten-flag-value");
    let nested = root.join("--json");
    fs::create_dir_all(nested.join("design")).unwrap();
    fs::create_dir_all(nested.join("apps/web")).unwrap();
    for relative in [
        "jacques.yaml",
        "DESIGN.md",
        "design/shared.md",
        "apps/web/DESIGN.md",
    ] {
        fs::copy(root.join(relative), nested.join(relative)).unwrap();
    }

    let workspace_flag = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--workspace",
            "--json",
            "--surface",
            "web",
        ])
        .current_dir(&root)
        .output()
        .expect("flatten command should execute");
    assert_eq!(workspace_flag.status.code(), Some(2));
    assert!(workspace_flag.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&workspace_flag.stderr)
            .contains("--workspace requires a directory")
    );

    let surface_flag = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--workspace",
            root.to_str().unwrap(),
            "--surface",
            "--json",
        ])
        .output()
        .expect("flatten command should execute");
    assert_eq!(surface_flag.status.code(), Some(2));
    assert!(surface_flag.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&surface_flag.stderr)
            .contains("--surface requires a declared surface id")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn flatten_plain_unavailable_never_emits_hostile_nested_yaml_keys() {
    let long_key = "x".repeat(300);
    let cases = vec![
        ("control", "\\u001b[31m".to_owned()),
        ("bidi", "\\u202e".to_owned()),
        ("long", long_key.clone()),
    ];
    for (label, key) in cases {
        let root = layered_design_workspace(&format!("flatten-hostile-key-{label}"));
        let leaf_path = root.join("apps/web/DESIGN.md");
        let leaf = fs::read_to_string(&leaf_path).unwrap();
        fs::write(
            &leaf_path,
            leaf.replace(
                "components:\n  button:",
                &format!("components:\n  \"{key}\":\n    modes:\n      dark: true\n  button:"),
            ),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "design",
                "contract",
                "flatten",
                "--workspace",
                root.to_str().unwrap(),
                "--surface",
                "web",
            ])
            .output()
            .expect("flatten command should execute");
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty());
        assert!(!has_terminal_control(&output.stdout));
        let plain = String::from_utf8(output.stdout).unwrap();
        assert!(plain.contains("JACQUES-DESIGN-FLATTEN-007"));
        assert!(plain.contains("/frontmatter"));
        assert!(!plain.contains('\u{202e}'));
        assert!(!plain.contains(&long_key));

        let json = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "design",
                "contract",
                "flatten",
                "--workspace",
                root.to_str().unwrap(),
                "--surface",
                "web",
                "--json",
            ])
            .output()
            .expect("flatten JSON command should execute");
        assert_eq!(json.status.code(), Some(1));
        assert!(json.stderr.is_empty());
        assert!(!has_terminal_control(&json.stdout));
        let json_text = String::from_utf8(json.stdout).unwrap();
        assert!(!json_text.contains('\u{202e}'));
        assert!(!json_text.contains(&long_key));
        let result: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(result["diagnostics"][0]["pointer"], "/frontmatter");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn flatten_public_entry_refuses_manifest_symlinks_and_oversized_manifests() {
    let root = layered_design_workspace("flatten-manifest-symlink");
    let external = root.with_extension("external-manifest");
    fs::write(
        &external,
        fs::read(root.join("jacques.yaml")).expect("manifest should read"),
    )
    .unwrap();
    fs::remove_file(root.join("jacques.yaml")).unwrap();
    symlink(&external, root.join("jacques.yaml")).unwrap();
    assert_flatten_public_unavailable(&root);
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(external).unwrap();

    let root = layered_design_workspace("flatten-manifest-oversized");
    fs::write(root.join("jacques.yaml"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    assert_flatten_public_unavailable(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn strict_profile_rejects_malformed_recognized_design_fields() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "export",
            "--profile",
            "strict-stitch",
            "--json",
            "../../fixtures/design-contract/malformed-known-fields.md",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!output.status.success());
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("strict failure should produce JSON");
    assert_eq!(result["classification"], "unavailable");
    assert!(result["source"].is_null());
    assert!(
        result["report"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-DESIGN-CONTRACT-005")
    );
}

#[test]
fn reports_invalid_jacques_extension_without_emitting_an_export() {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "export",
            "--profile",
            "extended-jacques",
            "--json",
            "../../fixtures/design-contract/invalid-x-jacques.md",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!output.status.success());
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid export should produce JSON");
    assert_eq!(result["classification"], "unavailable");
    assert!(result["source"].is_null());
    assert!(
        result["report"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-DESIGN-CONTRACT-003")
    );
}

#[test]
fn invalid_jacques_extension_refusal_is_deterministic_and_source_free() {
    let input = "../../fixtures/design-contract/invalid-x-jacques.md";
    let bytes_before = fs::read(input).expect("invalid fixture should be readable");
    let arguments = [
        "design",
        "contract",
        "export",
        "--profile",
        "extended-jacques",
        "--json",
        input,
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(!first.status.success());
    assert!(!second.status.success());
    assert_eq!(
        first.stdout, second.stdout,
        "refusal JSON must be byte-stable"
    );
    assert_eq!(
        first.stderr, second.stderr,
        "refusal diagnostics must be byte-stable"
    );

    let result: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("refusal should produce JSON");
    assert_eq!(result["classification"], "unavailable");
    assert!(
        result["source"].is_null(),
        "refusal must not emit export material"
    );
    assert!(
        result["report"]["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-DESIGN-CONTRACT-003"),
        "invalid x-jacques refusal must retain its stable diagnostic code"
    );
    assert_eq!(
        fs::read(input).expect("invalid fixture should remain readable"),
        bytes_before,
        "refusal must not write material to its input fixture"
    );
}

#[test]
fn exports_real_dtcg_or_returns_explicit_unavailable_issues() {
    assert_dtcg_successful_export();
    assert_dtcg_alias_refusal();
}

fn assert_dtcg_successful_export() {
    let arguments = [
        "design",
        "contract",
        "export",
        "--target",
        "dtcg",
        "--json",
        "../../fixtures/dtcg/simple-presentation-registry.yaml",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let result: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("DTCG export should produce JSON");
    assert_eq!(result["classification"], "lossy");
    assert_eq!(
        result["losses"]
            .as_array()
            .expect("successful DTCG output reports its metadata losses")
            .len(),
        6
    );
    let raw = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "export",
            "--target",
            "dtcg",
            "../../fixtures/dtcg/simple-presentation-registry.yaml",
        ])
        .output()
        .expect("raw DTCG export should execute");
    assert!(raw.status.success());
    assert_eq!(
        String::from_utf8_lossy(&raw.stdout),
        result["source"].as_str().expect("DTCG source")
    );
    assert!(String::from_utf8_lossy(&raw.stderr).contains("JACQUES-DTCG-014"));
    let document: serde_json::Value = serde_json::from_str(
        result["source"]
            .as_str()
            .expect("DTCG document should be a string"),
    )
    .expect("DTCG document should be JSON");
    assert_eq!(
        document["$schema"],
        "https://www.designtokens.org/schemas/2025.10/format.json"
    );
    assert_eq!(
        document["color"]["brand"]["primary"]["$value"]["colorSpace"],
        "srgb"
    );
    assert_eq!(
        document["space"]["layout"]["md"]["$value"],
        serde_json::json!({"value": 16.0, "unit": "px"})
    );
}

fn assert_dtcg_alias_refusal() {
    let alias_input = "../../fixtures/dtcg/alias-presentation-registry.yaml";
    let alias_before = fs::read(alias_input).expect("alias fixture should be readable");
    let alias_arguments = [
        "design",
        "contract",
        "export",
        "--target",
        "dtcg",
        "--json",
        alias_input,
    ];
    let unavailable = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(alias_arguments)
        .output()
        .expect("jacques binary should execute");
    let unavailable_repeat = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(alias_arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(!unavailable.status.success());
    assert!(!unavailable_repeat.status.success());
    assert_eq!(unavailable.stdout, unavailable_repeat.stdout);
    assert_eq!(unavailable.stderr, unavailable_repeat.stderr);
    let unavailable: serde_json::Value =
        serde_json::from_slice(&unavailable.stdout).expect("unavailable DTCG should produce JSON");
    assert_eq!(unavailable["classification"], "unavailable");
    assert!(unavailable["source"].is_null());
    let issues = unavailable["issues"]
        .as_array()
        .expect("issues should be an array");
    assert_eq!(issues.len(), 1);
    assert_eq!(
        issues[0],
        serde_json::json!({
            "code": "JACQUES-DTCG-004",
            "pointer": "/variables/1/values/base",
            "message": "DTCG restricted projection does not flatten JACQUES variable aliases."
        })
    );
    assert_eq!(
        fs::read(alias_input).expect("alias fixture should remain readable"),
        alias_before
    );
}

#[test]
fn emits_a_deterministic_structured_invalid_report() {
    let temporary_path = std::env::temp_dir().join(format!(
        "jacques-invalid-design-{}-{}.md",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::write(&temporary_path, "## Overview\n").expect("temporary fixture should write");

    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "validate",
            "--json",
            temporary_path.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "validate",
            "--json",
            temporary_path.to_str().expect("utf8 path"),
        ])
        .output()
        .expect("jacques binary should execute");

    let _ = std::fs::remove_file(&temporary_path);
    assert!(!first_output.status.success());
    assert_eq!(first_output.status, second_output.status);
    assert_eq!(first_output.stdout, second_output.stdout);
    assert_eq!(
        String::from_utf8_lossy(&first_output.stdout),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"invalid\",\"diagnostics\":[{\"code\":\"JACQUES-DESIGN-002\",\"severity\":\"error\",\"message\":\"DESIGN.md must begin with a level-one title after optional YAML frontmatter.\"}],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}\n"
    );
}

#[test]
fn component_registry_inspect_and_validate_have_distinct_stable_json_contracts() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/minimal/component-registry.yaml");
    let inspect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "registry",
            "inspect",
            "--json",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("component registry inspect should execute");
    let inspect_again = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "registry",
            "inspect",
            "--json",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("component registry inspect should execute");
    assert!(inspect.status.success());
    assert_eq!(inspect.stdout, inspect_again.stdout);
    let inspection: serde_json::Value =
        serde_json::from_slice(&inspect.stdout).expect("inspection should be one JSON object");
    assert_eq!(inspection["operation"], "inspect");
    assert_eq!(inspection["outcome"], "valid");
    assert_eq!(inspection["registry"]["id"], "product-components");
    assert_eq!(inspection["diagnostics"], serde_json::json!([]));
    assert!(!String::from_utf8_lossy(&inspect.stdout).contains("operation\\\":\\\"validate"));

    let validate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "registry",
            "validate",
            "--json",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("component registry validate should execute");
    assert!(validate.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&validate.stdout).expect("validation should be valid JSON");
    assert_eq!(report["operation"], "validate");
    assert_eq!(report["outcome"], "valid");
}

#[test]
fn component_promotion_dry_run_is_json_only_and_read_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "promote",
            "--workspace",
            root.to_str().unwrap(),
            "--request",
            "fixtures/minimal/component-promotion-request.yaml",
            "--dry-run",
            "--json",
        ])
        .output()
        .expect("component promotion dry run should execute");
    assert!(output.status.success());
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one JSON result");
    assert_eq!(result["operation"], "dry-run");
    assert_eq!(result["proposal"]["outcome"], "planned");
    assert!(
        result["proposal"]["limitations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line.as_str().unwrap().contains("does not promote"))
    );
}

#[test]
fn component_registry_validate_rejects_incompatible_feature_foundation_pair() {
    let root = temporary_directory("component-registry-incompatible-layer");
    fs::create_dir_all(&root).expect("temporary registry directory should create");
    let path = root.join("component-registry.yaml");
    fs::write(
        &path,
        include_str!("../../../fixtures/minimal/component-registry.yaml")
            .replace("    ownership: shared", "    ownership: feature")
            .replace("    layer: interactive-primitive", "    layer: foundation"),
    )
    .expect("temporary registry should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "registry",
            "validate",
            "--json",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("component registry validate should execute");
    let _ = fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid validation should be JSON");
    let diagnostic = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["code"] == "JACQUES-COMPONENT-REGISTRY-019")
        .expect("ownership/layer diagnostic");
    assert_eq!(diagnostic["pointer"], "/components/0/layer");
    assert_eq!(diagnostic["location"]["line"], 11);
}

#[test]
fn component_registry_json_reports_the_precise_nested_list_location() {
    let root = temporary_directory("component-registry-impact-root-location");
    fs::create_dir_all(&root).expect("temporary registry directory should create");
    let path = root.join("component-registry.yaml");
    fs::write(
        &path,
        include_str!("../../../fixtures/minimal/component-registry.yaml")
            .replace("      - presentation.action", "      - invalid/root"),
    )
    .expect("temporary registry should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "registry",
            "validate",
            "--json",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("component registry validate should execute");
    let _ = fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid validation should be JSON");
    let diagnostic = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["code"] == "JACQUES-COMPONENT-REGISTRY-010")
        .expect("invalid impact root diagnostic");
    assert_eq!(diagnostic["pointer"], "/components/0/impactRoots/0");
    assert_eq!(diagnostic["location"]["path"], path.to_str().unwrap());
    assert_eq!(diagnostic["location"]["line"], 16);
    assert_eq!(diagnostic["location"]["column"], 7);
}

#[test]
fn validates_a_workspace_through_its_manifest_and_design_entry_point() {
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["validate", "--workspace", "../../", "--json"])
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["validate", "--workspace", "../../", "--json"])
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    let envelope: serde_json::Value =
        serde_json::from_slice(&first_output.stdout).expect("output should be JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");
    assert_eq!(envelope["diagnostics"], serde_json::json!([]));
}

#[test]
fn runs_the_current_foundation_check_deterministically_in_ci_mode() {
    let arguments = ["check", "--workspace", "../../", "--ci", "--json"];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let envelope: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("check output should be JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");
    assert_eq!(envelope["diagnostics"], serde_json::json!([]));
}

#[test]
fn plans_and_runs_the_bounded_fast_tier_deterministically_for_declared_design_changes() {
    let plan_arguments = [
        "check",
        "plan",
        "--workspace",
        "../../",
        "--tier",
        "fast",
        "--changed",
        "DESIGN.md",
        "--json",
    ];
    let first_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(plan_arguments)
        .output()
        .expect("check plan should execute");
    let second_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(plan_arguments)
        .output()
        .expect("check plan should execute again");

    assert!(first_plan.status.success());
    assert_eq!(first_plan.stdout, second_plan.stdout);
    let plan: serde_json::Value =
        serde_json::from_slice(&first_plan.stdout).expect("check plan should be JSON");
    assert_eq!(plan["schemaVersion"], "jacques-check-plan/v1");
    assert_eq!(plan["tier"], "fast");
    assert_eq!(plan["changedPaths"], serde_json::json!(["DESIGN.md"]));
    assert_eq!(
        plan["checks"]
            .as_array()
            .expect("planned checks")
            .iter()
            .map(|check| check["id"].as_str())
            .collect::<Vec<_>>(),
        [Some("manifest"), Some("design")]
    );
    assert_eq!(plan["diagnostics"], serde_json::json!([]));

    let run_arguments = [
        "check",
        "run",
        "--workspace",
        "../../",
        "--tier",
        "fast",
        "--changed",
        "DESIGN.md",
        "--json",
    ];
    let first_run = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(run_arguments)
        .output()
        .expect("check run should execute");
    let second_run = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(run_arguments)
        .output()
        .expect("check run should execute again");

    assert!(first_run.status.success());
    assert_eq!(first_run.stdout, second_run.stdout);
    let run: serde_json::Value =
        serde_json::from_slice(&first_run.stdout).expect("check run should be JSON");
    assert_eq!(run["schemaVersion"], "jacques-check-run/v2");
    assert_eq!(run["plan"], plan);
    assert_eq!(
        run["checks"]
            .as_array()
            .expect("executed checks")
            .iter()
            .map(|check| (check["id"].as_str(), check["status"].as_str()))
            .collect::<Vec<_>>(),
        [
            (Some("manifest"), Some("passed")),
            (Some("design"), Some("passed"))
        ]
    );
    assert_eq!(run["diagnostics"], serde_json::json!([]));
}

#[test]
fn check_run_projects_only_deterministic_sarif_diagnostics() {
    let arguments = [
        "check",
        "run",
        "--workspace",
        "../../",
        "--tier",
        "fast",
        "--changed",
        "DESIGN.md",
        "--sarif",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("SARIF check run should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("SARIF check run should execute again");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("SARIF check run should be JSON");
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(sarif["runs"][0]["tool"]["driver"]["name"], "JACQUES");
    assert_eq!(sarif["runs"][0]["results"], serde_json::json!([]));
    assert!(sarif.get("plan").is_none());
    assert!(sarif.get("checks").is_none());
    assert!(sarif.get("diagnostics").is_none());
}

#[test]
fn malformed_workspace_graph_has_stable_json_and_sarif_diagnostics_with_manifest_location() {
    let root = temporary_directory("check-workspace-graph-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    let malformed =
        GRAPH_LOCK_MANIFEST.replace("  - id: design-repo", "  - id: graph-lock-fixture");
    fs::write(root.join("jacques.yaml"), malformed).expect("malformed graph manifest");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic["code"].as_str())
            .collect::<Vec<_>>(),
        vec![
            Some("JACQUES-GRAPH-002"),
            Some("JACQUES-GRAPH-006"),
            Some("JACQUES-GRAPH-006"),
        ]
    );
    for diagnostic in diagnostics {
        assert_eq!(
            diagnostic["location"],
            serde_json::json!({"path": "jacques.yaml", "line": 1, "column": 1})
        );
    }

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(
        results
            .iter()
            .map(|result| result["ruleId"].as_str())
            .collect::<Vec<_>>(),
        vec![
            Some("JACQUES-GRAPH-002"),
            Some("JACQUES-GRAPH-006"),
            Some("JACQUES-GRAPH-006"),
        ]
    );
    for result in results {
        assert_eq!(
            result["locations"][0]["physicalLocation"],
            serde_json::json!({
                "artifactLocation": {"uri": "jacques.yaml"},
                "region": {"startLine": 1, "startColumn": 1},
            })
        );
    }

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn invalid_declared_registry_has_stable_json_and_sarif_diagnostics_with_registry_location() {
    let root = temporary_directory("check-registry-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        r#"schemaVersion: "1.0"
kind: jacques-presentation-registry
id: registry-fixture
version: 0.1.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.canvas
    type: color
    values: {}
"#,
    )
    .expect("registry should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "presentation-registry.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-REGISTRY-008");
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "presentation-registry.yaml", "line": 11, "column": 5})
    );
    assert_eq!(diagnostics[0]["pointer"], "/variables/0/values");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "presentation-registry.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-REGISTRY-008");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "presentation-registry.yaml"},
            "region": {"startLine": 11, "startColumn": 5},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn unsupported_manifest_schema_has_stable_json_and_sarif_diagnostics_with_manifest_location() {
    let root = temporary_directory("check-unsupported-manifest-schema-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    let unsupported_manifest = include_str!("../../../fixtures/minimal/jacques.yaml")
        .replace("schemaVersion: \"1.0\"", "schemaVersion: \"9.9\"");
    fs::write(root.join("jacques.yaml"), unsupported_manifest)
        .expect("unsupported manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-MANIFEST-003");
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "jacques.yaml", "line": 1, "column": 1})
    );
    assert_eq!(diagnostics[0]["pointer"], "/schemaVersion");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-MANIFEST-003");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "jacques.yaml"},
            "region": {"startLine": 1, "startColumn": 1},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn invalid_policy_deviation_rule_has_stable_json_and_sarif_diagnostics_with_manifest_location() {
    let root = temporary_directory("check-policy-deviation-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    let manifest = include_str!("../../../fixtures/minimal/jacques.yaml").replace(
        "  releaseChannel: development\n",
        "  releaseChannel: development\n  deviations:\n    schemaVersion: jacques-policy-deviations/v1\n    policyId: strict-simple\n    items:\n      - id: unsupported-rule\n        ruleId: strict-simple.not-a-rule\n        surfaceIds: [web]\n        reason: Temporary migration exception.\n",
    );
    fs::write(root.join("jacques.yaml"), manifest).expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-MANIFEST-015");
    assert_eq!(
        diagnostics[0]["pointer"],
        "/policy/deviations/items/0/ruleId"
    );
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "jacques.yaml", "line": 1, "column": 1})
    );

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-MANIFEST-015");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "jacques.yaml"},
            "region": {"startLine": 1, "startColumn": 1},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn unsupported_presentation_registry_schema_has_stable_json_and_sarif_diagnostics_with_registry_location()
 {
    let root = temporary_directory("check-unsupported-presentation-registry-schema-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    let unsupported_registry = include_str!("../../../fixtures/minimal/presentation-registry.yaml")
        .replace("schemaVersion: \"1.0\"", "schemaVersion: \"9.9\"");
    fs::write(
        root.join("presentation-registry.yaml"),
        unsupported_registry,
    )
    .expect("unsupported registry should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "presentation-registry.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-REGISTRY-003");
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "presentation-registry.yaml", "line": 1, "column": 1})
    );
    assert_eq!(diagnostics[0]["pointer"], "/schemaVersion");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "presentation-registry.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-REGISTRY-003");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "presentation-registry.yaml"},
            "region": {"startLine": 1, "startColumn": 1},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn unsupported_lockfile_schema_has_stable_json_and_sarif_diagnostics_with_lockfile_location() {
    let root = temporary_directory("check-unsupported-lockfile-schema-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let unsupported_lockfile = include_str!("../../../fixtures/minimal/jacques.lock.json")
        .replace("\"schemaVersion\": \"1.0\"", "\"schemaVersion\": \"9.9\"");
    fs::write(root.join("jacques.lock.json"), unsupported_lockfile)
        .expect("unsupported lockfile should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.lock.json",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-LOCK-006");
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "jacques.lock.json", "line": 1, "column": 1})
    );
    assert_eq!(diagnostics[0]["pointer"], "/");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.lock.json",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-LOCK-006");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "jacques.lock.json"},
            "region": {"startLine": 1, "startColumn": 1},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn incompatible_declared_graph_dependency_has_stable_fast_check_json_and_sarif_receipts() {
    let root = temporary_directory("check-incompatible-graph-dependency-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    let incompatible = GRAPH_LOCK_MANIFEST.replace("version: ^1.3", "version: ^9");
    fs::write(root.join("jacques.yaml"), incompatible).expect("incompatible graph manifest");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert!(!second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "JACQUES-GRAPH-013");
    assert_eq!(diagnostics[0]["pointer"], "/surfaces/0/consumes/0/version");
    assert_eq!(
        diagnostics[0]["location"],
        serde_json::json!({"path": "jacques.yaml", "line": 1, "column": 1})
    );

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.yaml",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert!(!second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["ruleId"], "JACQUES-GRAPH-013");
    assert_eq!(
        results[0]["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": "jacques.yaml"},
            "region": {"startLine": 1, "startColumn": 1},
        })
    );

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
#[allow(clippy::too_many_lines)] // JSON and SARIF receipts assert independent stable projections.
fn stale_lockfile_has_stable_fast_check_json_and_sarif_receipts() {
    let root = temporary_directory("check-stale-lockfile-diagnostics");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let generated = run_cli(&["lock", "generate", "--workspace", workspace]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stdout)
    );
    let stale_lockfile = String::from_utf8(generated.stdout)
        .expect("generated lockfile should be UTF-8")
        .replacen(
            "\"versionRequirement\": \"^0.1\"",
            "\"versionRequirement\": \"^9.0\"",
            1,
        );
    assert!(stale_lockfile.contains("\"versionRequirement\": \"^9.0\""));
    fs::write(root.join("jacques.lock.json"), stale_lockfile).expect("stale lockfile should stage");

    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.lock.json",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert!(!second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("check run JSON should parse");
    let diagnostics = json["diagnostics"].as_array().expect("JSON diagnostics");
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| (diagnostic["code"].as_str(), diagnostic["pointer"].as_str()))
            .collect::<Vec<_>>(),
        vec![
            (Some("JACQUES-LOCK-005"), Some("/adapterVersions")),
            (Some("JACQUES-LOCK-007"), Some("/")),
        ]
    );
    for diagnostic in diagnostics {
        assert_eq!(
            diagnostic["location"],
            serde_json::json!({"path": "jacques.lock.json", "line": 1, "column": 1})
        );
    }

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--changed",
        "jacques.lock.json",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert!(!second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("SARIF check run should parse");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results");
    assert_eq!(
        results
            .iter()
            .map(|result| result["ruleId"].as_str())
            .collect::<Vec<_>>(),
        vec![Some("JACQUES-LOCK-005"), Some("JACQUES-LOCK-007")]
    );
    for result in results {
        assert_eq!(
            result["locations"][0]["physicalLocation"],
            serde_json::json!({
                "artifactLocation": {"uri": "jacques.lock.json"},
                "region": {"startLine": 1, "startColumn": 1},
            })
        );
    }

    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn standalone_authored_contract_validation_has_stable_json_and_sarif_diagnostics() {
    struct Case {
        command: &'static [&'static str],
        path: &'static str,
        expected: &'static [(&'static str, &'static str, usize, usize)],
    }

    let cases = [
        Case {
            command: &["change", "validate"],
            path: "fixtures/minimal/ui-change-packet-missing-state.yaml",
            expected: &[(
                "JACQUES-CHANGE-PACKET-009",
                "/fixtureRequirements/0/stateIds/0",
                39,
                5,
            )],
        },
        Case {
            command: &["component", "validate"],
            path: "fixtures/minimal/component-contract-diagnostic-invalid.yaml",
            expected: &[
                ("JACQUES-COMPONENT-006", "/schemaVersion", 1, 1),
                ("JACQUES-COMPONENT-007", "/ownership", 6, 1),
            ],
        },
        Case {
            command: &["component", "registry", "validate"],
            path: "fixtures/minimal/component-registry-diagnostic-invalid.yaml",
            expected: &[("JACQUES-COMPONENT-REGISTRY-003", "/schemaVersion", 1, 1)],
        },
    ];

    for case in cases {
        let mut json_arguments = case.command.to_vec();
        json_arguments.extend(["--json", case.path]);
        let first_json = run_cli_from_workspace(&json_arguments);
        let second_json = run_cli_from_workspace(&json_arguments);
        assert!(!first_json.status.success(), "{}", case.path);
        assert_eq!(first_json.stdout, second_json.stdout, "{}", case.path);
        let json: serde_json::Value =
            serde_json::from_slice(&first_json.stdout).expect("standalone JSON should parse");

        let mut sarif_arguments = case.command.to_vec();
        sarif_arguments.extend(["--sarif", case.path]);
        let first_sarif = run_cli_from_workspace(&sarif_arguments);
        let second_sarif = run_cli_from_workspace(&sarif_arguments);
        assert!(!first_sarif.status.success(), "{}", case.path);
        assert_eq!(first_sarif.stdout, second_sarif.stdout, "{}", case.path);
        let sarif: serde_json::Value =
            serde_json::from_slice(&first_sarif.stdout).expect("standalone SARIF should parse");

        for (code, pointer, line, column) in case.expected {
            let diagnostic = json["diagnostics"]
                .as_array()
                .expect("JSON diagnostics")
                .iter()
                .find(|diagnostic| diagnostic["code"] == *code && diagnostic["pointer"] == *pointer)
                .expect("expected JSON diagnostic");
            assert_eq!(
                diagnostic["location"],
                serde_json::json!({
                    "path": case.path, "line": line, "column": column,
                })
            );

            let result = sarif["runs"][0]["results"]
                .as_array()
                .expect("SARIF results")
                .iter()
                .find(|result| result["ruleId"] == *code)
                .expect("expected SARIF diagnostic");
            assert_eq!(
                result["locations"][0]["physicalLocation"],
                serde_json::json!({
                    "artifactLocation": {"uri": case.path},
                    "region": {"startLine": line, "startColumn": column},
                })
            );
        }
    }
}

#[test]
fn component_contract_undeclared_fixture_state_has_stable_nested_json_and_sarif_receipts() {
    const PATH: &str = "fixtures/minimal/component-contract-undeclared-fixture-state.yaml";
    const CODE: &str = "JACQUES-COMPONENT-009";
    const POINTER: &str = "/fixtures/1/states/0";
    let location = serde_json::json!({
        "path": PATH,
        "line": 78,
        "column": 7,
    });

    let json_arguments = ["component", "validate", "--json", PATH];
    let first_json = run_cli_from_workspace(&json_arguments);
    let second_json = run_cli_from_workspace(&json_arguments);
    assert!(!first_json.status.success());
    assert!(!second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("component JSON should parse");
    let diagnostic = json["diagnostics"]
        .as_array()
        .expect("component JSON diagnostics")
        .iter()
        .find(|diagnostic| diagnostic["code"] == CODE && diagnostic["pointer"] == POINTER)
        .expect("undeclared fixture state JSON diagnostic");
    assert_eq!(diagnostic["location"], location);

    let sarif_arguments = ["component", "validate", "--sarif", PATH];
    let first_sarif = run_cli_from_workspace(&sarif_arguments);
    let second_sarif = run_cli_from_workspace(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert!(!second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("component SARIF should parse");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("component SARIF results")
        .iter()
        .find(|result| result["ruleId"] == CODE)
        .expect("undeclared fixture state SARIF diagnostic");
    assert_eq!(
        result["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": PATH},
            "region": {"startLine": 78, "startColumn": 7},
        })
    );
}

#[test]
fn component_contract_uncovered_state_has_stable_exact_json_and_sarif_receipts() {
    const PATH: &str = "fixtures/minimal/component-contract-uncovered-state.yaml";
    const CODE: &str = "JACQUES-COMPONENT-010";
    const POINTER: &str = "/states/1/id";
    let location = serde_json::json!({
        "path": PATH,
        "line": 28,
        "column": 5,
    });

    let json_arguments = ["component", "validate", "--json", PATH];
    let first_json = run_cli_from_workspace(&json_arguments);
    let second_json = run_cli_from_workspace(&json_arguments);
    assert!(!first_json.status.success());
    assert!(!second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("component JSON should parse");
    let diagnostic = json["diagnostics"]
        .as_array()
        .expect("component JSON diagnostics")
        .iter()
        .find(|diagnostic| diagnostic["code"] == CODE && diagnostic["pointer"] == POINTER)
        .expect("uncovered state JSON diagnostic");
    assert_eq!(diagnostic["location"], location);

    let sarif_arguments = ["component", "validate", "--sarif", PATH];
    let first_sarif = run_cli_from_workspace(&sarif_arguments);
    let second_sarif = run_cli_from_workspace(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert!(!second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("component SARIF should parse");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("component SARIF results")
        .iter()
        .find(|result| result["ruleId"] == CODE)
        .expect("uncovered state SARIF diagnostic");
    assert_eq!(
        result["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": PATH},
            "region": {"startLine": 28, "startColumn": 5},
        })
    );
}

#[test]
fn standalone_authored_contract_validation_rejects_duplicate_or_mixed_output_flags() {
    for (arguments, expected_error) in [
        (
            [
                "change",
                "validate",
                "--sarif",
                "--sarif",
                "fixtures/minimal/ui-change-packet-missing-state.yaml",
            ]
            .as_slice(),
            "change validate --sarif may be specified only once",
        ),
        (
            [
                "component",
                "validate",
                "--json",
                "--sarif",
                "fixtures/minimal/component-contract-diagnostic-invalid.yaml",
            ]
            .as_slice(),
            "component validate --json and --sarif are mutually exclusive",
        ),
        (
            [
                "change",
                "validate",
                "--json",
                "--json",
                "fixtures/minimal/ui-change-packet-missing-state.yaml",
            ]
            .as_slice(),
            "change validate --json may be specified only once",
        ),
        (
            [
                "change",
                "validate",
                "--json",
                "--sarif",
                "fixtures/minimal/ui-change-packet-missing-state.yaml",
            ]
            .as_slice(),
            "change validate --json and --sarif are mutually exclusive",
        ),
        (
            [
                "component",
                "registry",
                "validate",
                "--json",
                "--json",
                "fixtures/minimal/component-registry-diagnostic-invalid.yaml",
            ]
            .as_slice(),
            "component registry --json may be specified only once",
        ),
        (
            [
                "component",
                "registry",
                "inspect",
                "--sarif",
                "fixtures/minimal/component-registry.yaml",
            ]
            .as_slice(),
            "--sarif is supported only by 'jacques component registry validate'",
        ),
    ] {
        let output = run_cli_from_workspace(arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected_error));
    }
}

#[test]
fn standalone_sarif_refuses_unsafe_cwd_relative_inputs_without_output() {
    for arguments in [
        ["change", "validate", "--sarif", "../Cargo.toml"].as_slice(),
        ["component", "validate", "--sarif", "../Cargo.toml"].as_slice(),
        [
            "component",
            "registry",
            "validate",
            "--sarif",
            "../Cargo.toml",
        ]
        .as_slice(),
    ] {
        let output = run_cli_from_workspace(arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("safe CWD-relative"));
    }
}

#[test]
fn change_plan_preserves_json_request_refusal_when_sarif_is_present() {
    let output = run_cli_from_workspace(&["change", "plan", "--json", "--sarif"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let response: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("change plan refusal JSON");
    assert_eq!(response["outcome"], "refused");
}

#[cfg(unix)]
#[test]
fn standalone_sarif_refuses_symbolic_link_input_without_output() {
    let root = temporary_directory("standalone-sarif-symlink");
    fs::create_dir_all(&root).expect("symlink fixture directory");
    fs::write(root.join("target.yaml"), "not a component contract").expect("symlink target");
    symlink("target.yaml", root.join("link.yaml")).expect("test symlink");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .current_dir(&root)
        .args(["component", "validate", "--sarif", "link.yaml"])
        .output()
        .expect("symlink refusal command should execute");
    let _ = fs::remove_dir_all(root);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("safe CWD-relative"));
}

#[test]
fn sarif_is_limited_to_check_run_and_cannot_mix_with_json() {
    for arguments in [
        ["check", "--workspace", "../../", "--sarif"].as_slice(),
        ["check", "plan", "--workspace", "../../", "--sarif"].as_slice(),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .output()
            .expect("unsupported SARIF command should execute");
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("--sarif is supported only by 'jacques check run'")
        );
        assert!(output.stdout.is_empty());
    }

    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["check", "run", "--workspace", "../../", "--json", "--sarif"])
        .output()
        .expect("mixed SARIF and JSON command should execute");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("--sarif and --json are mutually exclusive")
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn check_plan_refuses_unsafe_change_paths_and_unimplemented_tiers_without_fallback() {
    for (arguments, expected_code) in [
        (
            [
                "check",
                "plan",
                "--workspace",
                "../../",
                "--tier",
                "fast",
                "--changed",
                "../DESIGN.md",
                "--json",
            ]
            .as_slice(),
            "JACQUES-CHECK-001",
        ),
        (
            [
                "check",
                "plan",
                "--workspace",
                "../../",
                "--tier",
                "release",
                "--changed",
                "DESIGN.md",
                "--json",
            ]
            .as_slice(),
            "JACQUES-CHECK-002",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .output()
            .expect("check plan refusal should execute");
        assert!(!output.status.success());
        let plan: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("refusal should be JSON");
        assert_eq!(plan["checks"], serde_json::json!([]));
        assert!(
            plan["diagnostics"]
                .as_array()
                .expect("plan diagnostics")
                .iter()
                .any(|diagnostic| diagnostic["code"] == expected_code)
        );
    }
}

#[test]
fn invalid_manifests_produce_a_manifest_only_plan_and_fail_the_fast_run() {
    let root = temporary_directory("check-invalid-manifest");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: invalid-workspace\n",
    )
    .expect("invalid manifest should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["check", "plan", "--workspace", workspace, "--json"])
        .output()
        .expect("invalid manifest check plan should execute");
    assert!(!plan.status.success());
    let plan: serde_json::Value =
        serde_json::from_slice(&plan.stdout).expect("invalid manifest plan should be JSON");
    assert_eq!(
        plan["checks"]
            .as_array()
            .expect("planned checks")
            .iter()
            .map(|check| check["id"].as_str())
            .collect::<Vec<_>>(),
        [Some("manifest")]
    );
    assert!(
        plan["diagnostics"]
            .as_array()
            .expect("plan diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-MANIFEST-005")
    );

    let run = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["check", "run", "--workspace", workspace, "--json"])
        .output()
        .expect("invalid manifest check run should execute");
    let _ = fs::remove_dir_all(&root);
    assert!(!run.status.success());
    let run: serde_json::Value =
        serde_json::from_slice(&run.stdout).expect("invalid manifest run should be JSON");
    assert_eq!(
        run["checks"]
            .as_array()
            .expect("executed checks")
            .iter()
            .map(|check| (check["id"].as_str(), check["status"].as_str()))
            .collect::<Vec<_>>(),
        [(Some("manifest"), Some("failed"))]
    );
    assert!(
        run["diagnostics"]
            .as_array()
            .expect("run diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-MANIFEST-005")
    );
}

#[test]
fn plans_and_runs_the_static_ui_tier_without_executing_declared_commands() {
    let root = temporary_directory("check-ui-tier-static");
    fs::create_dir_all(root.join("app/src")).expect("surface directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: ui-static\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: app\n    adapter:\n      id: jacques/react-css-modules\n      version: ^0.1\n    capabilityProfile: web-default\ngenerated:\n  - path: app/src/jacques\n    owner: web\nvalidation:\n  commands:\n    - id: must-not-run\n      argv:\n        - definitely-not-a-real-command\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    fs::write(
        root.join("app/package.json"),
        "{\"dependencies\":{\"react\":\"^19.0.0\",\"vite\":\"^6.0.0\"}}\n",
    )
    .expect("package should write");
    fs::write(
        root.join("app/src/App.tsx"),
        "export function App() { return <main>JACQUES</main>; }\n",
    )
    .expect("source should write");

    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--changed",
        "app/src/App.tsx",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("ui check should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("ui check should execute again");
    let _ = fs::remove_dir_all(&root);

    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);
    let run: serde_json::Value = serde_json::from_slice(&first.stdout).expect("ui run JSON");
    assert_eq!(run["plan"]["tier"], "ui");
    assert_eq!(
        run["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .map(|check| (check["id"].as_str(), check["status"].as_str()))
            .collect::<Vec<_>>(),
        [
            (Some("manifest"), Some("passed")),
            (Some("presentation-registry"), Some("passed")),
            (Some("ui-static-surface:web"), Some("passed")),
        ]
    );
}

#[test]
#[allow(clippy::too_many_lines)] // This receipt intentionally covers the closed proposal boundary.
fn strict_simple_baseline_proposal_is_deterministic_read_only_and_fail_closed() {
    let root = temporary_directory("strict-simple-proposal");
    fs::create_dir_all(root.join("app/src")).expect("React source directory should create");
    fs::create_dir_all(root.join("vue/src")).expect("Vue source directory should create");
    let manifest = |profile: &str| {
        format!(
            "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: strict-simple-proposal\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\npolicy:\n  profile: {profile}\n  releaseChannel: development\n  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\nsurfaces:\n  - id: web\n    path: app\n    adapter: {{ id: jacques/react-css-modules, version: ^0.1 }}\n    capabilityProfile: web-default\n  - id: vue\n    path: vue\n    adapter: {{ id: jacques/vue, version: ^0.1 }}\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n"
        )
    };
    fs::write(root.join("jacques.yaml"), manifest("jacques")).expect("manifest should write");
    fs::create_dir_all(root.join(".jacques/policy")).expect("baseline directory should create");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        "this must not be read or changed\n",
    )
    .expect("baseline should write");
    fs::write(
        root.join("app/src/App.tsx"),
        "import styled from 'styled-components';\nexport const App = styled.main``;\n",
    )
    .expect("React source should write");
    fs::write(
        root.join("vue/src/App.vue"),
        "import styled from 'styled-components';\n",
    )
    .expect("Vue source should write");
    let manifest_before = fs::read(root.join("jacques.yaml")).expect("manifest snapshot");
    let baseline_before = fs::read(root.join(".jacques/policy/strict-simple-baseline.json"))
        .expect("baseline snapshot");
    let invoke = |json: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_jacques"));
        command.args(["policy", "baseline", "propose", "--workspace"]);
        command.arg(&root);
        if json {
            command.arg("--json");
        }
        command.output().expect("proposal should execute")
    };
    let first = invoke(false);
    let second = invoke(false);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);
    let baseline_source = String::from_utf8(first.stdout).expect("proposal is UTF-8");
    let baseline = jacques_core::parse_canonical_strict_simple_baseline_json(&baseline_source)
        .expect("proposal is canonical baseline JSON");
    assert_eq!(baseline.surface_bindings.len(), 1);
    assert_eq!(baseline.surface_bindings[0].id, "web");
    assert_eq!(baseline.findings.len(), 1);
    assert_eq!(baseline.findings[0].path, "src/App.tsx");
    assert_eq!(
        fs::read(root.join("jacques.yaml")).unwrap(),
        manifest_before
    );
    assert_eq!(
        fs::read(root.join(".jacques/policy/strict-simple-baseline.json")).unwrap(),
        baseline_before
    );
    let json = invoke(true);
    let json_again = invoke(true);
    assert!(json.status.success());
    assert_eq!(json.stdout, json_again.stdout, "JSON proposal receipt");
    let envelope: serde_json::Value = serde_json::from_slice(&json.stdout).expect("envelope JSON");
    assert_eq!(envelope["kind"], "jacques-strict-simple-baseline-proposal");
    assert_eq!(
        envelope["baseline"]["findings"].as_array().unwrap().len(),
        1
    );
    let envelope_baseline: jacques_core::StrictSimpleBaseline =
        serde_json::from_value(envelope["baseline"].clone()).expect("proposal baseline");
    let envelope_source = jacques_core::serialize_strict_simple_baseline_json(&envelope_baseline)
        .expect("proposal baseline should serialize");
    assert_eq!(
        envelope["baselineSha256"],
        jacques_core::content_digest(envelope_source.as_bytes())
    );

    let duplicate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["policy", "baseline", "propose", "--workspace"])
        .arg(&root)
        .args(["--workspace"])
        .arg(&root)
        .output()
        .expect("duplicate option should execute");
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("accepts --workspace once"));
    fs::write(root.join("jacques.yaml"), manifest("portable")).unwrap();
    assert!(
        !invoke(false).status.success(),
        "portable profile must refuse"
    );
    fs::write(root.join("jacques.yaml"), manifest("jacques")).unwrap();
    fs::write(
        root.join("app/src/App.tsx"),
        "export const App = () => null;\n",
    )
    .unwrap();
    assert!(
        !invoke(false).status.success(),
        "empty detector result must refuse"
    );
    #[cfg(unix)]
    {
        let external = temporary_directory("strict-simple-proposal-external");
        fs::create_dir_all(external.join("src")).unwrap();
        fs::write(
            external.join("src/App.tsx"),
            "import styled from 'styled-components';\n",
        )
        .unwrap();
        fs::remove_dir_all(root.join("app")).unwrap();
        symlink(&external, root.join("app")).unwrap();
        assert!(
            !invoke(false).status.success(),
            "symlinked React surface must refuse"
        );
        fs::remove_file(root.join("app")).unwrap();
        fs::remove_dir_all(external).unwrap();
    }
    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
fn strict_simple_baseline_proposal_supports_a_workspace_root_react_surface() {
    let root = temporary_directory("strict-simple-root-proposal");
    fs::create_dir_all(root.join("src")).expect("React source directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: strict-simple-root-proposal\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: .\n    adapter: { id: jacques/react-css-modules, version: ^0.1 }\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("package.json"),
        "{\"dependencies\":{\"react\":\"^19.0.0\"}}\n",
    )
    .expect("package should write");
    fs::write(
        root.join("src/App.tsx"),
        "import styled from 'styled-components';\nexport const App = styled.main``;\n",
    )
    .expect("React source should write");
    let invoke = || {
        Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(["policy", "baseline", "propose", "--workspace"])
            .arg(&root)
            .output()
            .expect("proposal should execute")
    };

    let first = invoke();
    let second = invoke();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        first.stdout, second.stdout,
        "root proposal should be stable"
    );
    let baseline = jacques_core::parse_canonical_strict_simple_baseline_json(
        &String::from_utf8(first.stdout).expect("proposal is UTF-8"),
    )
    .expect("proposal is canonical baseline JSON");
    assert_eq!(baseline.surface_bindings[0].path, ".");
    assert_eq!(baseline.findings[0].path, "src/App.tsx");

    // A root candidate reserves one composite snapshot entry for package.json.
    // At 512 `src` files, proposal must refuse instead of producing a baseline
    // which `jacques check run` could not later inspect.
    for index in 0..511 {
        fs::write(
            root.join(format!("src/probe-{index:03}.ts")),
            "export const probe = 1;\n",
        )
        .expect("probe source should write");
    }
    let over_limit = invoke();
    assert!(
        !over_limit.status.success(),
        "a root proposal must reserve the package descriptor snapshot entry"
    );
    assert!(String::from_utf8_lossy(&over_limit.stderr).contains("exceeds fixed snapshot limits"));
    fs::remove_dir_all(root).expect("workspace should remove");
}

#[test]
#[allow(clippy::too_many_lines)] // One root fixture proves proposal and enforcement share the hostile-root boundary.
fn strict_simple_root_react_baseline_is_enforced_by_ui_check() {
    let root = temporary_directory("strict-simple-root-check");
    fs::create_dir_all(root.join("src")).expect("React source directory should create");
    fs::create_dir_all(root.join("unrelated/empty")).expect("unrelated empty tree should create");
    fs::write(
        root.join("unrelated/large.bin"),
        vec![b'x'; 3 * 1024 * 1024],
    )
    .expect("unrelated oversized file should write");
    let external = temporary_directory("strict-simple-root-check-external");
    fs::create_dir_all(&external).expect("external directory should create");
    fs::write(external.join("outside.txt"), "outside\n").expect("external file should write");
    symlink(&external, root.join("unrelated-link")).expect("unrelated symlink should create");
    let manifest = |baseline: &str| {
        format!(
            "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: strict-simple-root-check\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development{baseline}\nsurfaces:\n  - id: web\n    path: .\n    adapter: {{ id: jacques/react-css-modules, version: ^0.1 }}\n    capabilityProfile: web-default\ngenerated: []\nvalidation:\n  commands: []\n"
        )
    };
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    fs::write(
        root.join("package.json"),
        "{\"dependencies\":{\"react\":\"^19.0.0\"}}\n",
    )
    .expect("package should write");
    let legacy = "import styled from 'styled-components';\nexport const App = styled.main``;\n";
    fs::write(root.join("src/App.tsx"), legacy).expect("legacy source should write");
    for index in 0..510 {
        fs::write(
            root.join(format!("src/probe-{index:03}.ts")),
            "export const probe = 1;\n",
        )
        .expect("probe source should write");
    }
    fs::write(root.join("jacques.yaml"), manifest("")).expect("manifest should write");

    let proposal = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["policy", "baseline", "propose", "--workspace"])
        .arg(&root)
        .output()
        .expect("baseline proposal should execute");
    assert!(proposal.status.success());
    let proposed_baseline = jacques_core::parse_canonical_strict_simple_baseline_json(
        &String::from_utf8(proposal.stdout.clone()).expect("proposal is UTF-8"),
    )
    .expect("proposal is canonical baseline JSON");
    assert_eq!(proposed_baseline.findings[0].path, "src/App.tsx");
    fs::create_dir_all(root.join(".jacques/policy")).expect("baseline directory should create");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &proposal.stdout,
    )
    .expect("generated baseline should write");
    let binding = format!(
        "\n  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: {}",
        jacques_core::content_digest(&proposal.stdout)
    );
    fs::write(root.join("jacques.yaml"), manifest(&binding)).expect("bound manifest should write");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(["check", "run", "--workspace"])
            .arg(&root)
            .args(["--tier", "ui", "--json"])
            .output()
            .expect("UI check should execute")
    };

    let legacy_run = run();
    assert!(legacy_run.status.success());
    let legacy_receipt: serde_json::Value =
        serde_json::from_slice(&legacy_run.stdout).expect("legacy receipt should parse");
    assert_eq!(
        legacy_receipt["checks"]
            .as_array()
            .expect("checks should be an array")
            .iter()
            .find(|check| check["id"] == "ui-static-surface:web")
            .expect("root static check should be present")["status"],
        "passed"
    );
    let legacy_diagnostic = legacy_receipt["diagnostics"]
        .as_array()
        .expect("diagnostics should be an array")
        .iter()
        .find(|diagnostic| diagnostic["code"] == "JACQUES-POLICY-004")
        .expect("legacy policy diagnostic should be present");
    assert_eq!(legacy_diagnostic["location"]["path"], "src/App.tsx");
    assert!(!String::from_utf8_lossy(&legacy_run.stdout).contains("./src/App.tsx"));

    fs::write(root.join("src/App.tsx"), format!("// changed\n{legacy}"))
        .expect("changed source should write");
    let new_run = run();
    assert!(!new_run.status.success());
    let new_receipt: serde_json::Value =
        serde_json::from_slice(&new_run.stdout).expect("new receipt should parse");
    let codes = new_receipt["diagnostics"]
        .as_array()
        .expect("diagnostics should be an array")
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str())
        .collect::<Vec<_>>();
    assert!(
        codes.contains(&Some("JACQUES-POLICY-002")) && codes.contains(&Some("JACQUES-POLICY-003"))
    );
    fs::remove_dir_all(root).expect("workspace should remove");
    fs::remove_dir_all(external).expect("external directory should remove");
}

#[test]
#[allow(clippy::too_many_lines)] // One vertical CLI receipt keeps its state transitions together.
fn strict_simple_react_baselines_are_enforced_deterministically() {
    let root = temporary_directory("strict-simple-cli");
    fs::create_dir_all(root.join("app/src")).expect("surface directory should create");
    let manifest = |baseline: &str| {
        format!(
            "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: strict-simple-cli\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development{baseline}\nsurfaces:\n  - id: web\n    path: app\n    adapter: {{ id: jacques/react-css-modules, version: ^0.1 }}\n    capabilityProfile: web-default\ngenerated:\n  - path: app/src/jacques\n    owner: web\nvalidation:\n  commands: []\n"
        )
    };
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    fs::write(
        root.join("app/package.json"),
        "{\"dependencies\":{\"react\":\"^19.0.0\"}}\n",
    )
    .expect("package should write");
    let clean = "export function App() { return <main>JACQUES</main>; }\n";
    let legacy = "import styled from 'styled-components';\nexport const App = styled.main``;\n";
    fs::write(root.join("jacques.yaml"), manifest("")).expect("manifest should write");
    fs::write(root.join("app/src/App.tsx"), clean).expect("clean source should write");
    let args = |json: bool, sarif: bool| {
        let mut values = vec![
            "check",
            "run",
            "--workspace",
            root.to_str().unwrap(),
            "--tier",
            "ui",
            "--changed",
            "app/src/App.tsx",
        ];
        if json {
            values.push("--json");
        }
        if sarif {
            values.push("--sarif");
        }
        Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(values)
            .output()
            .expect("jacques should execute")
    };
    let assert_receipts = |case: &str, should_succeed: bool| {
        let first_json = args(true, false);
        let second_json = args(true, false);
        assert_eq!(
            first_json.status.success(),
            should_succeed,
            "{case} JSON status: {}",
            String::from_utf8_lossy(&first_json.stderr)
        );
        assert_eq!(first_json.stdout, second_json.stdout, "{case} JSON receipt");

        let first_sarif = args(false, true);
        let second_sarif = args(false, true);
        assert_eq!(
            first_sarif.status.success(),
            should_succeed,
            "{case} SARIF status: {}",
            String::from_utf8_lossy(&first_sarif.stderr)
        );
        assert_eq!(
            first_sarif.stdout, second_sarif.stdout,
            "{case} SARIF receipt"
        );
        (first_json, first_sarif)
    };
    assert_receipts("clean unbaselined source", true);
    fs::write(root.join("app/src/App.tsx"), legacy).expect("legacy source should write");
    let (unbaselined, _) = assert_receipts("unbaselined legacy source", false);
    assert!(!unbaselined.status.success());
    assert!(String::from_utf8_lossy(&unbaselined.stdout).contains("JACQUES-POLICY-002"));

    let surface = jacques_core::DeclaredReactSurface {
        id: "web".into(),
        path: "app".into(),
        adapter_id: "jacques/react-css-modules".into(),
        adapter_version: "^0.1".into(),
    };
    let findings = jacques_core::detect_strict_simple_runtime_css_in_js(
        &surface,
        &[jacques_core::StrictSimpleSnapshot {
            path: "src/App.tsx".into(),
            content: legacy.into(),
        }],
    )
    .into_iter()
    .map(|item| item.finding)
    .collect();
    let baseline = jacques_core::StrictSimpleBaseline {
        schema_version: "jacques-strict-simple-baseline/v1".into(),
        kind: "jacques-strict-simple-baseline".into(),
        policy_id: "strict-simple".into(),
        detector_version: "strict-simple-managed-react/v1".into(),
        workspace_id: "strict-simple-cli".into(),
        surface_bindings: vec![jacques_core::StrictSimpleSurfaceBinding {
            id: "web".into(),
            path: "app".into(),
            adapter_id: "jacques/react-css-modules".into(),
            adapter_version: "^0.1".into(),
        }],
        findings,
    };
    let baseline_source = jacques_core::serialize_strict_simple_baseline_json(&baseline)
        .expect("baseline should serialize");
    fs::create_dir_all(root.join(".jacques/policy")).expect("baseline directory should create");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &baseline_source,
    )
    .expect("baseline should write");
    let binding = format!(
        "\n  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: {}",
        jacques_core::content_digest(baseline_source.as_bytes())
    );
    fs::write(root.join("jacques.yaml"), manifest(&binding)).expect("bound manifest should write");
    let (matched, first_sarif) = assert_receipts("matching legacy baseline", true);
    assert!(matched.status.success());
    let matched_json: serde_json::Value =
        serde_json::from_slice(&matched.stdout).expect("run json");
    assert!(
        matched_json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "JACQUES-POLICY-004")
    );
    let sarif: serde_json::Value = serde_json::from_slice(&first_sarif.stdout).expect("SARIF");
    assert!(
        sarif["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|result| {
                result["ruleId"] == "JACQUES-POLICY-004"
                    && result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                        == "app/src/App.tsx"
            })
    );

    fs::write(
        root.join("app/src/App.tsx"),
        format!("// changed\n{legacy}"),
    )
    .expect("edited source should write");
    let (edited, _) = assert_receipts("source changed with new and stale findings", false);
    assert!(!edited.status.success());
    let edited_json: serde_json::Value = serde_json::from_slice(&edited.stdout).expect("run json");
    let codes = edited_json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str())
        .collect::<Vec<_>>();
    assert!(
        codes.contains(&Some("JACQUES-POLICY-002")) && codes.contains(&Some("JACQUES-POLICY-003"))
    );

    fs::write(root.join("app/src/App.tsx"), legacy).expect("source should restore");
    assert_receipts("restored matching legacy baseline", true);

    fs::write(root.join("jacques.yaml"), manifest("\n  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: sha256:0000000000000000000000000000000000000000000000000000000000000000")).expect("wrong binding should write");
    let (wrong_digest, _) = assert_receipts("tampered baseline digest", false);
    assert!(String::from_utf8_lossy(&wrong_digest.stdout).contains("JACQUES-POLICY-001"));

    let write_bound_manifest = |source: &str| {
        let binding = format!(
            "\n  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: {}",
            jacques_core::content_digest(source.as_bytes())
        );
        fs::write(root.join("jacques.yaml"), manifest(&binding))
            .expect("bound manifest should write");
    };
    let noncanonical = format!("\n{baseline_source}");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &noncanonical,
    )
    .expect("noncanonical baseline should write");
    write_bound_manifest(&noncanonical);
    let (noncanonical_result, _) = assert_receipts("digest-valid noncanonical baseline", false);
    assert!(String::from_utf8_lossy(&noncanonical_result.stdout).contains("JACQUES-POLICY-001"));

    let mut workspace_mismatch = baseline.clone();
    workspace_mismatch.workspace_id = "another-workspace".into();
    let workspace_mismatch_source =
        jacques_core::serialize_strict_simple_baseline_json(&workspace_mismatch)
            .expect("workspace-mismatched baseline should serialize");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &workspace_mismatch_source,
    )
    .expect("workspace-mismatched baseline should write");
    write_bound_manifest(&workspace_mismatch_source);
    let (workspace_identity_mismatch, _) = assert_receipts("workspace identity mismatch", false);
    assert!(
        String::from_utf8_lossy(&workspace_identity_mismatch.stdout).contains("JACQUES-POLICY-001")
    );

    let mut surface_mismatch = baseline.clone();
    surface_mismatch.surface_bindings[0].path = "another-app".into();
    let surface_mismatch_source =
        jacques_core::serialize_strict_simple_baseline_json(&surface_mismatch)
            .expect("surface-mismatched baseline should serialize");
    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &surface_mismatch_source,
    )
    .expect("surface-mismatched baseline should write");
    write_bound_manifest(&surface_mismatch_source);
    let (surface_identity_mismatch, _) = assert_receipts("surface identity mismatch", false);
    assert!(
        String::from_utf8_lossy(&surface_identity_mismatch.stdout).contains("JACQUES-POLICY-001")
    );

    fs::write(
        root.join(".jacques/policy/strict-simple-baseline.json"),
        &baseline_source,
    )
    .expect("baseline should restore");
    write_bound_manifest(&baseline_source);
    #[cfg(unix)]
    {
        let external = temporary_directory("strict-simple-baseline-external");
        fs::write(&external, &baseline_source).expect("external baseline should write");
        fs::remove_file(root.join(".jacques/policy/strict-simple-baseline.json"))
            .expect("baseline should remove before symlink");
        symlink(
            &external,
            root.join(".jacques/policy/strict-simple-baseline.json"),
        )
        .expect("baseline symlink should create");
        let (symlinked, _) = assert_receipts("symlinked baseline", false);
        assert!(String::from_utf8_lossy(&symlinked.stdout).contains("JACQUES-POLICY-001"));
        fs::remove_file(root.join(".jacques/policy/strict-simple-baseline.json"))
            .expect("baseline symlink should remove");
        fs::remove_file(external).expect("external baseline should remove");
    }

    fs::write(root.join("jacques.yaml"), manifest("\n  deviations:\n    schemaVersion: jacques-policy-deviations/v1\n    policyId: strict-simple\n    items:\n      - id: allow-runtime-css-in-js\n        ruleId: strict-simple.runtime-css-in-js\n        surfaceIds: [web]\n        reason: Required temporarily while the owned editor surface is migrated."))
        .expect("deviation manifest should write");
    let (deviation, _) = assert_receipts(
        "matching deviation declaration cannot waive enforcement",
        false,
    );
    assert!(String::from_utf8_lossy(&deviation.stdout).contains("JACQUES-POLICY-002"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ui_tier_refuses_static_adapter_versions_before_snapshot_or_dispatch() {
    let root = temporary_directory("check-ui-tier-static-adapter-version");
    fs::create_dir_all(root.join("app/src")).expect("surface directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: ui-static-version\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: app\n    adapter:\n      id: jacques/react-css-modules\n      version: ^9.0\n    capabilityProfile: web-default\ngenerated:\n  - path: app/src/jacques\n    owner: web\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");

    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert!(!first_json.status.success());
    assert_eq!(first_json.status.success(), second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    let _ = fs::remove_dir_all(&root);
    assert!(!first_sarif.status.success());
    assert_eq!(first_sarif.status.success(), second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);

    let run: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("UI version refusal JSON should parse");
    assert!(
        run["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .any(|check| check["id"] == "ui-static-surface:web" && check["status"] == "failed")
    );
    assert!(
        run["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| {
                diagnostic["code"] == "JACQUES-CHECK-009"
                    && diagnostic["pointer"] == "/surfaces/0/adapter/version"
                    && diagnostic["location"]
                        == serde_json::json!({
                            "path": "jacques.yaml",
                            "line": 1,
                            "column": 1,
                        })
            })
    );
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("UI version refusal SARIF should parse");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .find(|result| result["ruleId"] == "JACQUES-CHECK-009")
        .expect("static adapter version SARIF result");
    assert_eq!(
        result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "jacques.yaml"
    );
    assert_eq!(
        result["locations"][0]["physicalLocation"]["region"],
        serde_json::json!({"startLine": 1, "startColumn": 1})
    );
}

#[test]
fn ui_check_run_keeps_multi_surface_json_and_sarif_byte_stable_in_plan_order() {
    let json_arguments = [
        "check",
        "run",
        "--workspace",
        "../../fixtures/semantic-runtime-projection/v1",
        "--tier",
        "ui",
        "--json",
    ];
    let first_json = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert_eq!(first_json.status.success(), second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("multi-surface UI JSON should parse");
    assert_eq!(json["schemaVersion"], "jacques-check-run/v2");
    assert_eq!(
        json["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .map(|check| check["id"].as_str())
            .collect::<Vec<_>>(),
        [
            Some("manifest"),
            Some("design"),
            Some("presentation-registry"),
            Some("ui-static-surface:compose-android"),
            Some("ui-static-surface:react-native"),
            Some("ui-static-surface:react-web"),
            Some("ui-static-surface:solid-web"),
            Some("ui-static-surface:svelte-web"),
            Some("ui-static-surface:swiftui-ios"),
            Some("ui-static-surface:vue-web"),
        ]
    );
    assert_eq!(json["checks"][0]["status"], "passed");
    assert_eq!(json["checks"][2]["status"], "passed");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        "../../fixtures/semantic-runtime-projection/v1",
        "--tier",
        "ui",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert_eq!(first_sarif.status.success(), second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("multi-surface SARIF should parse");
    assert_eq!(sarif["version"], "2.1.0");
}

#[test]
fn ui_tier_refuses_unsupported_declared_adapters_without_skipping_them() {
    let root = temporary_directory("check-ui-tier-unsupported");
    fs::create_dir_all(root.join("native")).expect("surface directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: ui-unsupported\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: native\n    path: native\n    adapter:\n      id: jacques/swiftui\n      version: ^0.1\n    capabilityProfile: native-default\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    fs::write(root.join("native/source.swift"), "struct Screen {}\n").expect("source should write");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let json_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--json",
    ];
    let output = run_cli(&json_arguments);
    let second_json = run_cli(&json_arguments);
    assert_eq!(output.status.success(), second_json.status.success());
    assert_eq!(output.stdout, second_json.stdout);

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--sarif",
    ];
    let first_sarif = run_cli(&sarif_arguments);
    let second_sarif = run_cli(&sarif_arguments);
    assert_eq!(first_sarif.status.success(), second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);

    let _ = fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let run: serde_json::Value = serde_json::from_slice(&output.stdout).expect("ui run JSON");
    assert!(
        run["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .any(|check| {
                check["id"] == "ui-static-surface:native" && check["status"] == "failed"
            })
    );
    assert!(
        run["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| {
                diagnostic["code"] == "JACQUES-CHECK-004"
                    && diagnostic["pointer"] == "/surfaces/0/adapter/id"
                    && diagnostic["location"]
                        == serde_json::json!({
                            "path": "jacques.yaml",
                            "line": 1,
                            "column": 1,
                        })
            })
    );
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("UI SARIF should parse");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .find(|result| result["ruleId"] == "JACQUES-CHECK-004")
        .expect("unsupported adapter SARIF result");
    assert_eq!(
        result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "jacques.yaml"
    );
    assert_eq!(
        result["locations"][0]["physicalLocation"]["region"],
        serde_json::json!({"startLine": 1, "startColumn": 1})
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn ui_tier_plans_tauri_configuration_without_execution_and_binds_the_receipt_to_config_bytes() {
    let root = temporary_directory("check-ui-tier-tauri-static");
    fs::create_dir_all(root.join("app/src-tauri")).expect("Tauri config directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: ui-tauri-static\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints:\n    - DESIGN.md\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: desktop\n    path: app\n    adapter:\n      id: jacques/tauri\n      version: ^0.1\n    capabilityProfile: desktop-default\nvalidation:\n  commands:\n    - id: must-not-run\n      argv:\n        - definitely-not-a-real-command\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let config_path = root.join("app/src-tauri/tauri.conf.json");
    let config = include_str!("../../../fixtures/tauri-react-static/src-tauri/tauri.conf.json");
    fs::write(&config_path, config).expect("existing Tauri fixture config should stage");
    let workspace = root.to_str().expect("temporary path should be UTF-8");

    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "check",
            "plan",
            "--workspace",
            workspace,
            "--tier",
            "ui",
            "--changed",
            "app/src-tauri/tauri.conf.json",
            "--json",
        ])
        .output()
        .expect("Tauri UI plan should execute");
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&plan.stdout).expect("Tauri plan JSON");
    assert_eq!(plan["tier"], "ui");
    assert!(
        plan["checks"]
            .as_array()
            .expect("planned checks")
            .iter()
            .any(|check| check["id"] == "ui-static-surface:desktop")
    );

    let arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "ui",
        "--changed",
        "app/src-tauri/tauri.conf.json",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("Tauri UI run should execute");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first: serde_json::Value = serde_json::from_slice(&first.stdout).expect("Tauri run JSON");
    let first_receipt = first["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|check| check["id"] == "ui-static-surface:desktop")
        .expect("Tauri static check")["evidence"]
        .clone();
    assert_eq!(first_receipt["target"], "desktop");
    assert_eq!(first_receipt["execution"], "in-memory-plan-only");
    assert_eq!(first_receipt["artifacts"].as_array().map(Vec::len), Some(2));
    assert!(!root.join("app/.jacques").exists());

    fs::write(
        &config_path,
        config.replace(
            "JACQUES Tauri React Static Fixture",
            "JACQUES Tauri Mutated Fixture",
        ),
    )
    .expect("mutated config should write");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("mutated Tauri UI run should execute");
    let _ = fs::remove_dir_all(&root);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let second: serde_json::Value =
        serde_json::from_slice(&second.stdout).expect("mutated Tauri run JSON");
    let second_receipt = second["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|check| check["id"] == "ui-static-surface:desktop")
        .expect("Tauri static check")["evidence"]
        .clone();
    assert_ne!(
        first_receipt["configSha256"],
        second_receipt["configSha256"]
    );
    assert_ne!(first_receipt["artifacts"], second_receipt["artifacts"]);
}

#[test]
fn component_contract_missing_dynamic_text_stress_mode_has_stable_json_and_sarif_receipts() {
    const PATH: &str = "fixtures/minimal/component-contract-missing-long-word.yaml";
    const CODE: &str = "JACQUES-COMPONENT-015";
    const POINTER: &str = "/fixtures";
    let location = serde_json::json!({
        "path": PATH,
        "line": 57,
        "column": 1,
    });

    let json_arguments = ["component", "validate", "--json", PATH];
    let first_json = run_cli_from_workspace(&json_arguments);
    let second_json = run_cli_from_workspace(&json_arguments);
    assert!(!first_json.status.success());
    assert!(!second_json.status.success());
    assert_eq!(first_json.stdout, second_json.stdout);
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("component JSON should parse");
    let diagnostic = json["diagnostics"]
        .as_array()
        .expect("component JSON diagnostics")
        .iter()
        .find(|diagnostic| diagnostic["code"] == CODE && diagnostic["pointer"] == POINTER)
        .expect("missing stress mode JSON diagnostic");
    assert_eq!(diagnostic["location"], location);

    let sarif_arguments = ["component", "validate", "--sarif", PATH];
    let first_sarif = run_cli_from_workspace(&sarif_arguments);
    let second_sarif = run_cli_from_workspace(&sarif_arguments);
    assert!(!first_sarif.status.success());
    assert!(!second_sarif.status.success());
    assert_eq!(first_sarif.stdout, second_sarif.stdout);
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("component SARIF should parse");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .find(|result| result["ruleId"] == CODE)
        .expect("missing stress mode SARIF diagnostic");
    assert_eq!(
        result["locations"][0]["physicalLocation"],
        serde_json::json!({
            "artifactLocation": {"uri": PATH},
            "region": {"startLine": 57, "startColumn": 1},
        })
    );
}

fn assert_stable_tauri_config_refusal(workspace: &str, code: &str) {
    let run = |output_flag| {
        Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "check",
                "run",
                "--workspace",
                workspace,
                "--tier",
                "ui",
                "--changed",
                "app/src-tauri/tauri.conf.json",
                output_flag,
            ])
            .output()
            .expect("Tauri diagnostics run should execute")
    };
    let first_json = run("--json");
    let second_json = run("--json");
    assert!(!first_json.status.success(), "{code} JSON must refuse");
    assert!(
        !second_json.status.success(),
        "{code} JSON repeat must refuse"
    );
    assert_eq!(first_json.stdout, second_json.stdout, "{code} JSON receipt");
    let json: serde_json::Value =
        serde_json::from_slice(&first_json.stdout).expect("Tauri diagnostic JSON");
    let diagnostic = json["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|diagnostic| diagnostic["code"] == code)
        .expect("expected Tauri diagnostic");
    assert_eq!(diagnostic["code"], code);
    assert_eq!(diagnostic["pointer"], "/surfaces");
    assert!(
        diagnostic.get("location").is_none(),
        "{code} static adapter diagnostic must not invent a source location"
    );

    let first_sarif = run("--sarif");
    let second_sarif = run("--sarif");
    assert!(!first_sarif.status.success(), "{code} SARIF must refuse");
    assert!(
        !second_sarif.status.success(),
        "{code} SARIF repeat must refuse"
    );
    assert_eq!(
        first_sarif.stdout, second_sarif.stdout,
        "{code} SARIF receipt"
    );
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("Tauri diagnostic SARIF");
    let result = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .find(|result| result["ruleId"] == code)
        .expect("expected Tauri SARIF diagnostic");
    assert_eq!(result["ruleId"], code);
    assert!(
        result.get("locations").is_none(),
        "{code} static adapter SARIF diagnostic must not invent a source location"
    );
}

#[test]
fn ui_tier_reports_stable_tauri_config_diagnostics() {
    let root = temporary_directory("check-ui-tier-tauri-diagnostics");
    fs::create_dir_all(root.join("app/src-tauri")).expect("Tauri config directory should create");
    fs::write(
        root.join("jacques.yaml"),
        "schemaVersion: \"1.0\"\nkind: jacques-manifest\nid: ui-tauri-diagnostics\nversion: 0.1.0\nrepository:\n  role: surface\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: desktop\n    path: app\n    adapter: { id: jacques/tauri, version: ^0.1 }\n    capabilityProfile: desktop-default\n",
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");
    let config_path = root.join("app/src-tauri/tauri.conf.json");
    let valid = include_str!("../../../fixtures/tauri-react-static/src-tauri/tauri.conf.json");
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    for (source, code) in [
        (
            valid.replace(
                "https://schema.tauri.app/config/2",
                "https://schema.tauri.app/config/1",
            ),
            "JACQUES-TAURI-004",
        ),
        (
            valid.replace("../dist", "../../escape"),
            "JACQUES-TAURI-006",
        ),
        (
            valid.replace("http://127.0.0.1:5173", "https://example.invalid:5173"),
            "JACQUES-TAURI-007",
        ),
    ] {
        fs::write(&config_path, source).expect("invalid config should write");
        assert_stable_tauri_config_refusal(workspace, code);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stale_lockfile_blocks_runtime_fixtures_before_they_can_spawn() {
    let root = temporary_directory("check-runtime-fixture-stale-lock");
    fs::create_dir_all(root.join("design/presentation"))
        .expect("runtime fixture registry directory should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../jacques.yaml"),
    )
    .expect("runtime fixture manifest should write");
    fs::write(root.join("DESIGN.md"), include_str!("../../../DESIGN.md"))
        .expect("runtime fixture design document should write");
    fs::write(
        root.join("design/presentation/registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml"),
    )
    .expect("runtime fixture registry should write");

    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "check",
            "run",
            "--workspace",
            root.to_str().expect("temporary path should be UTF-8"),
            "--tier",
            "ui",
            "--changed",
            "scripts/validate-vite-keyboard-accessibility.mjs",
            "--json",
        ])
        .output()
        .expect("runtime fixture check should execute");
    let _ = fs::remove_dir_all(&root);

    assert!(!output.status.success());
    let run: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime fixture run should be JSON");
    let checks = run["checks"].as_array().expect("executed checks");
    assert!(
        checks
            .iter()
            .any(|check| check["id"] == "lockfile" && check["status"] == "failed")
    );
    let runtime_checks = checks
        .iter()
        .filter(|check| {
            check["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("ui-runtime-fixture:"))
        })
        .collect::<Vec<_>>();
    assert_eq!(runtime_checks.len(), 4);
    assert!(
        runtime_checks
            .iter()
            .all(|check| { check["status"] == "blocked" && check["blockedBy"] == "lockfile" })
    );
    assert!(
        !run["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-CHECK-006")
    );
}

#[test]
fn foundation_check_reports_a_missing_fixed_lockfile() {
    let root = temporary_directory("check-missing-lockfile");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");

    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "check",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--ci",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    let _ = fs::remove_dir_all(&root);

    assert!(!output.status.success());
    let envelope: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("check output should be JSON");
    assert_eq!(envelope["outcome"], "invalid");
    assert!(
        envelope["diagnostics"]
            .as_array()
            .expect("diagnostics should be an array")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "JACQUES-LOCK-008")
    );
}

#[test]
fn validates_the_checked_in_requirements_ledger_deterministically() {
    let arguments = [
        "requirements",
        "validate",
        "../../docs/JACQUES-SPEC.md",
        "../../docs/requirements.yaml",
        "--json",
    ];
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    assert_eq!(
        String::from_utf8_lossy(&first_output.stdout),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"valid\",\"diagnostics\":[],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}\n"
    );
}

#[test]
fn reconciles_the_unmodified_specification_as_deterministic_json() {
    let arguments = [
        "requirements",
        "reconcile",
        "../../docs/JACQUES-SPEC.md",
        "--json",
    ];
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    let requirements: serde_json::Value =
        serde_json::from_slice(&first_output.stdout).expect("output should be JSON");
    assert!(
        requirements
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );
    assert_eq!(requirements[0]["id"], "SPEC-001");
    assert!(requirements[0]["sourceStartLine"].is_number());
    assert!(requirements[0]["sourceEndLine"].is_number());
    assert!(
        requirements[0]["sourceHash"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("sha256:"))
    );
    assert!(requirements[0]["headingPath"].is_array());
    assert!(requirements[0]["source"].is_string());
}

#[test]
fn reconciles_implicit_normativity_candidates_as_deterministic_json() {
    let arguments = [
        "requirements",
        "candidates",
        "reconcile",
        "../../docs/JACQUES-SPEC.md",
        "--json",
    ];
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    let candidates: serde_json::Value =
        serde_json::from_slice(&first_output.stdout).expect("output should be JSON");
    assert_eq!(candidates.as_array().map(Vec::len), Some(30));
    assert_eq!(candidates[0]["id"], "CAND-001");
    assert!(
        candidates[0]["rawSourceHash"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("sha256:"))
    );
    assert!(candidates[0]["triggers"].is_array());
}

#[test]
fn validates_the_checked_in_implicit_normativity_ledger_deterministically() {
    let arguments = [
        "requirements",
        "candidates",
        "validate",
        "../../docs/JACQUES-SPEC.md",
        "../../docs/requirements.yaml",
        "../../docs/RELEASE-GATES.md",
        "../../docs/normativity-classifications.yaml",
        "--json",
    ];
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    assert_eq!(
        String::from_utf8_lossy(&first_output.stdout),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"valid\",\"diagnostics\":[],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}\n"
    );
}

#[test]
fn validates_the_presentation_registry_deterministically() {
    let arguments = [
        "registry",
        "validate",
        "../../fixtures/minimal/presentation-registry.yaml",
        "--json",
    ];
    let first_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first_output.status.success());
    assert_eq!(first_output.stdout, second_output.stdout);
    assert_eq!(
        String::from_utf8_lossy(&first_output.stdout),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"valid\",\"diagnostics\":[],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}\n"
    );
}

#[test]
fn resolves_registry_values_with_mode_and_provenance_as_deterministic_json() {
    let arguments = [
        "registry",
        "resolve",
        "../../fixtures/minimal/presentation-registry.yaml",
        "--mode",
        "dark",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let output: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("resolution should be JSON");
    assert_eq!(output["mode"], "dark");
    assert_eq!(output["values"]["color.canvas"]["value"], "#102b3a");
    assert_eq!(output["values"]["color.canvas"]["sourceMode"], "dark");
    assert_eq!(
        output["values"]["color.canvas"]["aliasChain"],
        serde_json::json!(["color.canvas"])
    );
    assert_eq!(output["report"]["outcome"], "valid");
}

#[test]
fn validates_and_inspects_the_checked_in_component_contract() {
    let arguments = [
        "component",
        "validate",
        "../../fixtures/minimal/component-contract-button.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let envelope: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("component validation should be JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");

    let inspect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "component",
            "inspect",
            "../../fixtures/minimal/component-contract-button.yaml",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(inspect.status.success());
    let output = String::from_utf8_lossy(&inspect.stdout);
    assert!(output.contains("id: button"));
    assert!(output.contains("- loading (Loading)"));
}

#[test]
fn validates_and_inspects_the_checked_in_ui_change_packet() {
    let arguments = [
        "change",
        "validate",
        "../../fixtures/minimal/ui-change-packet-strategy-results.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let envelope: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("change validation should be JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");

    let inspect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "inspect",
            "../../fixtures/minimal/ui-change-packet-strategy-results.yaml",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(inspect.status.success());
    let output = String::from_utf8_lossy(&inspect.stdout);
    assert!(output.contains("id: strategy-results"));
    assert!(output.contains("- web (Primary)"));
}

#[test]
#[allow(clippy::too_many_lines)]
fn review_bound_change_plan_is_private_and_json_refusals_are_sanitized() {
    let root = review_bound_change_workspace("private-plan");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let sentinel = "PROPOSED-DESIGN-CONTENT-MUST-NOT-REACH-STDOUT";
    fs::write(
        root.join("proposed.md"),
        format!(
            "{}\n\n<!-- {sentinel} -->\n",
            include_str!("../../../fixtures/minimal/DESIGN.md")
        ),
    )
    .expect("proposed document should write");
    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--path",
            "DESIGN.md",
            "--contents-file",
            "proposed.md",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(planned.status.success());
    assert!(planned.stderr.is_empty());
    let stdout = String::from_utf8(planned.stdout).expect("plan JSON should be UTF-8");
    assert!(!stdout.contains(sentinel));
    let result: serde_json::Value = serde_json::from_str(&stdout).expect("plan should be JSON");
    assert_eq!(result["outcome"], "planned");
    let private_path = result["privatePlan"]["path"]
        .as_str()
        .expect("private plan path should be present");
    assert!(private_path.starts_with(".jacques/plans/"));
    let repeated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--path",
            "DESIGN.md",
            "--contents-file",
            "proposed.md",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(repeated.status.success());
    assert_eq!(stdout.as_bytes(), repeated.stdout.as_slice());
    assert!(
        fs::read_to_string(root.join(private_path))
            .expect("private plan should be readable by its owner")
            .contains(sentinel),
        "only the private artifact may contain proposed bytes"
    );
    write_review_evidence_for_plan(&root, private_path, "pending");
    let pending = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            private_path,
            "--review-evidence",
            "review-evidence.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!pending.status.success());
    assert!(pending.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&pending.stdout)
            .expect("pending refusal should be JSON")["reason"],
        "review not accepted"
    );
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design should remain readable"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
        "a pending review must not write"
    );
    write_review_evidence_for_plan(&root, private_path, "accepted");
    let saved_plan = fs::read(root.join(private_path)).expect("private plan should read");
    fs::write(root.join(private_path), "{}\n").expect("plan should tamper");
    let tampered_plan = change_apply_json(workspace, private_path);
    assert!(!tampered_plan.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&tampered_plan.stdout)
            .expect("tampered-plan refusal should be JSON")["reason"],
        "invalid plan"
    );
    fs::write(root.join(private_path), saved_plan).expect("plan should restore");
    fs::write(root.join("DESIGN.md"), "# Independent drift\n").expect("target should drift");
    let drifted_target = change_apply_json(workspace, private_path);
    assert!(!drifted_target.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&drifted_target.stdout)
            .expect("target-drift refusal should be JSON")["reason"],
        "revision drift"
    );
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("target should restore");
    let registry = root.join("presentation-registry.yaml");
    let saved_registry = fs::read(&registry).expect("registry should read");
    fs::write(&registry, "# Independent registry drift\n").expect("registry should drift");
    let drifted_registry = change_apply_json(workspace, private_path);
    assert!(!drifted_registry.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&drifted_registry.stdout)
            .expect("registry-drift refusal should be JSON")["reason"],
        "revision drift"
    );
    fs::write(&registry, saved_registry).expect("registry should restore");
    let applied = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            private_path,
            "--review-evidence",
            "review-evidence.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(applied.status.success());
    assert!(applied.stderr.is_empty());
    let applied_stdout = String::from_utf8(applied.stdout).expect("apply JSON should be UTF-8");
    assert!(!applied_stdout.contains(sentinel));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&applied_stdout).expect("apply should be JSON")["outcome"],
        "applied"
    );
    assert!(
        fs::read_to_string(root.join("DESIGN.md"))
            .expect("applied document should read")
            .contains(sentinel)
    );
    let repeated_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            private_path,
            "--review-evidence",
            "review-evidence.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(repeated_apply.status.success());
    assert!(!String::from_utf8_lossy(&repeated_apply.stdout).contains(sentinel));
    fs::write(root.join("broken.json"), "{not JSON\n").expect("broken plan should write");

    for arguments in [
        vec![
            "change",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--path",
            "DESIGN.md",
            "--contents-file",
            "missing.md",
            "--json",
        ],
        vec![
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            "missing.json",
            "--review-evidence",
            "missing.yaml",
            "--json",
        ],
        vec![
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            "broken.json",
            "--review-evidence",
            "missing.yaml",
            "--json",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .output()
            .expect("jacques binary should execute");
        assert!(!output.status.success());
        assert!(output.stderr.is_empty());
        let refusal: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("refusal should be one JSON object");
        assert_eq!(refusal["outcome"], "refused");
    }
    let evidence_refusal = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            private_path,
            "--review-evidence",
            "missing.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!evidence_refusal.status.success());
    assert!(evidence_refusal.stderr.is_empty());
    let evidence_stdout = String::from_utf8(evidence_refusal.stdout).expect("JSON should be UTF-8");
    assert!(!evidence_stdout.contains(sentinel));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&evidence_stdout)
            .expect("refusal should be JSON")["outcome"],
        "refused"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[allow(clippy::too_many_lines)]
fn reviewed_registry_value_plan_is_private_and_requires_accepted_evidence() {
    let root = review_bound_change_workspace("registry-private-plan");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let sentinel = "PRIVATE-REGISTRY-CONTENT-MUST-NOT-REACH-STDOUT";
    let registry_path = root.join("presentation-registry.yaml");
    let registry = fs::read_to_string(&registry_path).expect("registry should read");
    fs::write(&registry_path, format!("{registry}\n# {sentinel}\n"))
        .expect("registry sentinel should write");

    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "persist",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--variable",
            "color.canvas",
            "--mode",
            "light",
            "--value",
            "#fefefe",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(planned.status.success());
    assert!(planned.stderr.is_empty());
    let stdout = String::from_utf8(planned.stdout).expect("plan JSON should be UTF-8");
    assert!(!stdout.contains(sentinel));
    let result: serde_json::Value = serde_json::from_str(&stdout).expect("plan should be JSON");
    assert_eq!(result["outcome"], "planned");
    assert_eq!(
        result["plan"]["operation"]["contents"],
        serde_json::Value::Null
    );
    let private_path = result["privatePlan"]["path"]
        .as_str()
        .expect("private plan path should be present");
    let private_plan =
        fs::read_to_string(root.join(private_path)).expect("private plan should read");
    assert!(private_plan.contains(sentinel));
    assert!(private_plan.contains("#fefefe"));

    write_review_evidence_for_plan(&root, private_path, "pending");
    let pending = registry_persist_apply_json(workspace, private_path);
    assert!(!pending.status.success());
    assert!(pending.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&pending.stdout)
            .expect("pending refusal should be JSON")["reason"],
        "review not accepted"
    );
    assert!(
        fs::read_to_string(&registry_path)
            .expect("registry should remain readable")
            .contains("#ffffff"),
        "pending review must not write"
    );

    write_review_evidence_for_plan(&root, private_path, "accepted");
    let applied = registry_persist_apply_json(workspace, private_path);
    assert!(applied.status.success());
    assert!(applied.stderr.is_empty());
    let applied_stdout = String::from_utf8(applied.stdout).expect("apply JSON should be UTF-8");
    assert!(!applied_stdout.contains(sentinel));
    let applied_json: serde_json::Value =
        serde_json::from_str(&applied_stdout).expect("apply should be JSON");
    assert_eq!(
        applied_json["schemaVersion"],
        "jacques-reviewed-presentation-registry-apply/v1"
    );
    assert_eq!(applied_json["outcome"], "changed");
    assert!(
        fs::read_to_string(&registry_path)
            .expect("changed registry should read")
            .contains("#fefefe")
    );
    let repeated = registry_persist_apply_json(workspace, private_path);
    assert!(repeated.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeated.stdout)
            .expect("repeat apply should be JSON")["outcome"],
        "unchanged"
    );

    let drifted = fs::read_to_string(&registry_path)
        .expect("changed registry should read")
        .replace("#fefefe", "#eeeeee");
    fs::write(&registry_path, &drifted).expect("registry should drift");
    let drifted_apply = registry_persist_apply_json(workspace, private_path);
    assert!(!drifted_apply.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&drifted_apply.stdout)
            .expect("drift refusal should be JSON")["reason"],
        "revision drift"
    );
    assert_eq!(
        fs::read_to_string(&registry_path).expect("drifted registry should remain"),
        drifted
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[allow(clippy::too_many_lines)] // One child-process transcript proves the bounded MCP launch contract.
fn mcp_can_apply_only_one_launch_bound_reviewed_registry_plan_after_exact_preview() {
    let root = review_bound_change_workspace("mcp-reviewed-registry-apply");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let sentinel = "MCP-REVIEWED-REGISTRY-PRIVATE-SOURCE";
    let registry_path = root.join("presentation-registry.yaml");
    let registry = fs::read_to_string(&registry_path).expect("registry should read");
    fs::write(&registry_path, format!("{registry}\n# {sentinel}\n"))
        .expect("registry sentinel should write");

    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "persist",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--variable",
            "color.canvas",
            "--mode",
            "light",
            "--value",
            "#fefefe",
            "--json",
        ])
        .output()
        .expect("reviewed registry plan should run");
    assert!(planned.status.success());
    let planned: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("plan JSON should decode");
    let private_path = planned["privatePlan"]["path"]
        .as_str()
        .expect("private plan path")
        .to_owned();
    write_review_evidence_for_plan(&root, &private_path, "accepted");
    let private_plan: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join(&private_path)).expect("private plan should read"),
    )
    .expect("private plan JSON should decode");
    let confirmation = serde_json::json!({
        "planId": private_plan["id"],
        "variableId": private_plan["operation"]["variableId"],
        "mode": private_plan["operation"]["mode"],
        "beforeDigest": private_plan["operation"]["beforeDigest"],
        "afterDigest": private_plan["operation"]["afterDigest"],
    });

    let requests = vec![
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "mcp-reviewed-registry-test", "version": "1"}
            }
        }),
        serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        serde_json::json!({"jsonrpc": "2.0", "id": 3, "method": "resources/list"}),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {"name": "ui.presentation.persist.get", "arguments": {}}
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "ui.presentation.preview",
                "arguments": {
                    "kind": "set-variable",
                    "variableId": "color.canvas",
                    "value": "#fefefe"
                }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {"name": "ui.presentation.persist", "arguments": {"confirmation": confirmation}}
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {"name": "ui.presentation.preview.get", "arguments": {}}
        }),
        serde_json::json!({"jsonrpc": "2.0", "id": 8, "method": "tools/list"}),
    ];
    let input = format!(
        "{}\n",
        requests
            .iter()
            .map(serde_json::to_string)
            .collect::<Result<Vec<_>, _>>()
            .expect("MCP requests should serialize")
            .join("\n")
    );
    let stdout_path = root.join("mcp-stdout.jsonl");
    let stderr_path = root.join("mcp-stderr.log");
    let mut child = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "mcp",
            "--workspace",
            workspace,
            "--presentation-registry-plan-file",
            &private_path,
            "--presentation-registry-review-evidence",
            "review-evidence.yaml",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::from(
            fs::File::create(&stdout_path).expect("MCP stdout file should create"),
        ))
        .stderr(Stdio::from(
            fs::File::create(&stderr_path).expect("MCP stderr file should create"),
        ))
        .spawn()
        .expect("MCP host should start");
    let mut stdin = child.stdin.take().expect("MCP stdin");
    stdin
        .write_all(input.as_bytes())
        .expect("MCP transcript should write");
    drop(stdin);
    let status = child.wait().expect("MCP host should exit");
    let stderr = fs::read_to_string(&stderr_path).expect("stderr should be UTF-8");
    assert!(status.success(), "stderr: {stderr}");
    assert!(stderr.starts_with("Presentation Studio: http://127.0.0.1:"));
    let stdout = fs::read_to_string(&stdout_path).expect("MCP stdout should be UTF-8");
    assert!(!stdout.contains(sentinel));
    assert!(!stdout.contains(&private_path));
    let responses = stdout
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("MCP response JSON"))
        .collect::<Vec<_>>();
    assert_eq!(
        responses.len(),
        8,
        "only MCP request responses reach stdout"
    );
    assert!(
        responses[0]["result"]["instructions"]
            .as_str()
            .is_some_and(|value| value.contains("launch-bound accepted reviewed registry change"))
    );
    assert!(
        responses[1]["result"]["tools"]
            .to_string()
            .contains("ui.presentation.persist")
    );
    assert!(
        responses[2]["result"]["resources"]
            .to_string()
            .contains("ui://reviewed-presentation-registry")
    );
    let summary = &responses[3]["result"]["structuredContent"];
    assert_eq!(summary["reviewStatus"], "accepted");
    for forbidden in ["targetPath", "beforeValue", "afterValue", "path", "value"] {
        assert!(
            summary.get(forbidden).is_none(),
            "summary leaked {forbidden}"
        );
    }
    assert_eq!(
        responses[5]["result"]["structuredContent"]["outcome"],
        "changed"
    );
    assert_eq!(
        responses[5]["result"]["structuredContent"]["restartRequired"],
        true
    );
    assert_eq!(responses[6]["error"]["code"], -32004);
    assert!(
        !responses[7]["result"]["tools"]
            .to_string()
            .contains("ui.presentation.persist"),
        "a source change closes the shared preview and withdraws persistence"
    );
    let updated = fs::read_to_string(&registry_path).expect("registry should read after MCP apply");
    assert!(updated.contains("#fefefe"));
    assert!(updated.contains(sentinel));
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn reviewed_registry_plan_accepts_dash_prefixed_literals_and_refuses_duplicate_options() {
    let root = review_bound_change_workspace("registry-dash-literal");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let registry_path = root.join("presentation-registry.yaml");
    let registry = fs::read_to_string(&registry_path).expect("registry should read");
    fs::write(
        &registry_path,
        registry.replace(
            "x-example-vendor:",
            "  - id: space.offset\n    type: dimension\n    values:\n      light: \"0px\"\n    editable: true\nx-example-vendor:",
        ),
    )
    .expect("registry should add a direct dimension literal");

    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "persist",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--variable",
            "space.offset",
            "--mode",
            "light",
            "--value",
            "-1px",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(planned.status.success());
    let planned: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("plan should be JSON");
    assert_eq!(planned["outcome"], "planned");
    assert_eq!(planned["plan"]["operation"]["afterValue"], "-1px");

    let duplicate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "persist",
            "plan",
            "--workspace",
            workspace,
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--variable",
            "space.offset",
            "--mode",
            "light",
            "--value",
            "-1px",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!duplicate.status.success());
    assert!(duplicate.stderr.is_empty());
    let duplicate: serde_json::Value =
        serde_json::from_slice(&duplicate.stdout).expect("duplicate refusal should be JSON");
    assert_eq!(duplicate["outcome"], "refused");
    assert_eq!(duplicate["reason"], "invalid request");
    let _ = fs::remove_dir_all(&root);
}

fn change_apply_json(workspace: &str, plan_path: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path,
            "--review-evidence",
            "review-evidence.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute")
}

fn registry_persist_apply_json(workspace: &str, plan_path: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "persist",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path,
            "--review-evidence",
            "review-evidence.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute")
}

#[cfg(unix)]
#[test]
fn review_bound_change_json_refuses_symlinked_inputs_without_stderr() {
    let root = review_bound_change_workspace("symlink-refusal");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    symlink(root.join("DESIGN.md"), root.join("proposed.md")).expect("symlink should create");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "plan",
            "--workspace",
            workspace,
            "--packet",
            "ui-change-packet.yaml",
            "--path",
            "DESIGN.md",
            "--contents-file",
            "proposed.md",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!output.status.success());
    assert!(output.stderr.is_empty());
    let refusal: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("refusal should be one JSON object");
    assert_eq!(refusal["outcome"], "refused");

    let private_plan = root.join(".jacques/plans/placeholder.json");
    fs::create_dir_all(
        private_plan
            .parent()
            .expect("private plan parent should exist"),
    )
    .expect("private plan parent should create");
    symlink(root.join("DESIGN.md"), &private_plan).expect("plan symlink should create");
    let plan_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "change",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            ".jacques/plans/placeholder.json",
            "--review-evidence",
            "missing.yaml",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!plan_output.status.success());
    assert!(plan_output.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&plan_output.stdout)
            .expect("refusal should be one JSON object")["outcome"],
        "refused"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn validates_and_inspects_the_checked_in_review_bundle() {
    let arguments = [
        "review",
        "validate",
        "../../fixtures/minimal/review-bundle-strategy-results.yaml",
        "--json",
    ];
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(output.status.success());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).expect("review JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");

    let inspect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "review",
            "inspect",
            "../../fixtures/minimal/review-bundle-strategy-results.yaml",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(inspect.status.success());
    let stdout = String::from_utf8_lossy(&inspect.stdout);
    assert!(stdout.contains("id: strategy-results-review"));
    assert!(stdout.contains("screenshots: 1 before, 1 after"));
}

#[test]
fn discovers_and_resolves_only_repository_local_skills() {
    let discover = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "skills",
            "discover",
            "--workspace",
            "../../fixtures/minimal",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(discover.status.success());
    let discovery: serde_json::Value =
        serde_json::from_slice(&discover.stdout).expect("JSON discovery");
    assert_eq!(discovery["skills"][0]["name"], "interface-intuition-audit");
    assert_eq!(discovery["skills"][1]["name"], "jacques-review");
    assert!(
        discovery["unavailableSources"]
            .as_array()
            .expect("sources")
            .iter()
            .any(|source| source == "user-installed-skills:not-inspected")
    );

    let resolve = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "skills",
            "resolve",
            "review.novice-usability",
            "--workspace",
            "../../fixtures/minimal",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(resolve.status.success());
    let resolution: serde_json::Value =
        serde_json::from_slice(&resolve.stdout).expect("JSON resolution");
    assert_eq!(resolution["selected"], "interface-intuition-audit");

    let capabilities = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "skills",
            "capabilities",
            "--workspace",
            "../../fixtures/minimal",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(capabilities.status.success());
    let capabilities: serde_json::Value =
        serde_json::from_slice(&capabilities.stdout).expect("JSON capabilities");
    assert_eq!(
        capabilities["review.novice-usability"],
        serde_json::json!(["interface-intuition-audit"])
    );

    let bindings = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "skills",
            "bindings",
            "--workspace",
            "../../fixtures/minimal",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(bindings.status.success());
    let bindings: serde_json::Value =
        serde_json::from_slice(&bindings.stdout).expect("JSON bindings");
    assert_eq!(
        bindings["review.novice-usability"]["fallback"],
        serde_json::json!(["jacques-review"])
    );
}

#[test]
fn honors_host_compatibility_for_repository_local_skills_before_fallback() {
    let output = run_cli(&[
        "skills",
        "resolve",
        "review.novice-usability",
        "--workspace",
        "../../fixtures/minimal",
        "--host",
        "other-host",
        "--json",
    ]);
    assert!(output.status.success());
    let resolution: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("resolution JSON");
    assert_eq!(resolution["selected"], "jacques-review");
}

#[test]
fn rejects_skill_option_values_that_are_other_flags() {
    let missing_host = run_cli(&[
        "skills",
        "resolve",
        "review.novice-usability",
        "--host",
        "--json",
    ]);
    assert_eq!(missing_host.status.code(), Some(2));
    assert!(missing_host.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing_host.stderr).contains("--host requires a host name"));

    let missing_catalog = run_cli(&["skills", "discover", "--provider-catalog", "--json"]);
    assert_eq!(missing_catalog.status.code(), Some(2));
    assert!(missing_catalog.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&missing_catalog.stderr)
            .contains("--provider-catalog requires a catalog path")
    );
}

#[test]
fn discovers_explicit_provider_catalogs_without_disclosing_catalog_paths() {
    let fixture = CatalogCliFixture::create();
    let discover = run_cli(&[
        "skills",
        "discover",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--json",
    ]);
    assert!(discover.status.success());
    let discovery: serde_json::Value =
        serde_json::from_slice(&discover.stdout).expect("discovery JSON");
    assert_eq!(discovery["catalogProviders"][0]["name"], "catalog-review");
    assert_eq!(discovery["catalogProviders"][0]["origin"], "user");
    let serialized = String::from_utf8(discover.stdout).expect("discovery UTF-8");
    assert!(!serialized.contains(fixture.catalog_path()));

    let capabilities = run_cli(&[
        "skills",
        "capabilities",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--json",
    ]);
    assert!(capabilities.status.success());
    let capabilities: serde_json::Value =
        serde_json::from_slice(&capabilities.stdout).expect("capabilities JSON");
    assert_eq!(
        capabilities["review.catalog"],
        serde_json::json!(["catalog-review"])
    );

    let bindings = run_cli(&[
        "skills",
        "bindings",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--json",
    ]);
    assert!(bindings.status.success());
    let bindings: serde_json::Value =
        serde_json::from_slice(&bindings.stdout).expect("bindings JSON");
    assert_eq!(
        bindings["review.novice-usability"]["fallback"],
        serde_json::json!(["jacques-review"])
    );
}

#[test]
fn resolves_explicit_provider_catalogs_with_host_checks_and_strict_options() {
    let fixture = CatalogCliFixture::create();
    let resolve = run_cli(&[
        "skills",
        "resolve",
        "review.catalog",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--json",
    ]);
    assert!(resolve.status.success());
    let resolution: serde_json::Value =
        serde_json::from_slice(&resolve.stdout).expect("resolution JSON");
    assert_eq!(resolution["selected"], "catalog-review");
    assert_eq!(resolution["selectedProvider"]["origin"], "user");

    let unsupported_host = run_cli(&[
        "skills",
        "resolve",
        "review.catalog",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--host",
        "other-host",
        "--json",
    ]);
    assert!(!unsupported_host.status.success());
    let resolution: serde_json::Value =
        serde_json::from_slice(&unsupported_host.stdout).expect("resolution JSON");
    assert!(resolution["selected"].is_null());

    let invalid = run_cli(&[
        "skills",
        "discover",
        "--workspace",
        "../../fixtures/minimal",
        "--provider-catalog",
        fixture.catalog_path(),
        "--host",
        "codex",
    ]);
    assert!(!invalid.status.success());
    assert!(!String::from_utf8_lossy(&invalid.stderr).contains(fixture.catalog_path()));
}

#[test]
fn validates_and_inspects_the_checked_in_brand_snapshot() {
    let arguments = [
        "brand",
        "validate",
        "../../fixtures/minimal/brand-snapshot.yaml",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let envelope: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("brand validation should be JSON");
    assert_eq!(envelope["operation"], "validate");
    assert_eq!(envelope["outcome"], "valid");

    let inspect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "brand",
            "inspect",
            "../../fixtures/minimal/brand-snapshot.yaml",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(inspect.status.success());
    let output = String::from_utf8_lossy(&inspect.stdout);
    assert!(output.contains("id: example-brand"));
    assert!(output.contains("colors: 2"));
}

#[test]
fn generates_and_validates_a_canonical_local_lockfile_without_writing_it() {
    let root = temporary_directory("lockfile-generate-validate");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");

    let arguments = [
        "lock",
        "generate",
        "--workspace",
        root.to_str().expect("temporary path is UTF-8"),
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");

    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    assert!(first.stdout.ends_with(b"\n"));
    assert!(!root.join("jacques.lock.json").exists());
    let generated: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("lockfile output should be JSON");
    assert_eq!(generated["kind"], "jacques-lockfile");
    assert_eq!(generated["brandSnapshot"], serde_json::Value::Null);
    assert_eq!(
        generated["lastSuccessfulSynchronization"],
        serde_json::Value::Null
    );

    fs::write(root.join("jacques.lock.json"), &first.stdout)
        .expect("generated lockfile should be staged by the test");
    let valid = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(valid.status.success());
    let valid_envelope: serde_json::Value =
        serde_json::from_slice(&valid.stdout).expect("validation output should be JSON");
    assert_eq!(valid_envelope["outcome"], "valid");

    let noncanonical = String::from_utf8(first.stdout.clone())
        .expect("generated lockfile is UTF-8")
        .replacen("\n  \"schemaVersion\"", "\n    \"schemaVersion\"", 1);
    fs::write(root.join("jacques.lock.json"), noncanonical)
        .expect("noncanonical lockfile should write");
    let noncanonical_validation = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!noncanonical_validation.status.success());
    assert!(String::from_utf8_lossy(&noncanonical_validation.stdout).contains("JACQUES-LOCK-007"));

    fs::write(root.join("jacques.lock.json"), &first.stdout)
        .expect("canonical lockfile should restore");
    let drifted_manifest = include_str!("../../../fixtures/minimal/jacques.yaml")
        .replace("version: 0.1.0", "version: 0.1.1");
    fs::write(root.join("jacques.yaml"), drifted_manifest).expect("manifest drift should write");
    let drifted = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    let _ = fs::remove_dir_all(&root);

    assert!(!drifted.status.success());
    assert!(String::from_utf8_lossy(&drifted.stdout).contains("JACQUES-LOCK-005"));
}

#[test]
#[allow(clippy::too_many_lines)] // End-to-end lock generation, validation, resolution, and drift proof.
fn generates_validates_and_resolves_a_brand_bound_v11_lockfile() {
    let root = temporary_directory("lockfile-v11-brand-bound");
    fs::create_dir_all(root.join("app/src/jacques")).expect("workspace fixture should create");
    let manifest = r#"schemaVersion: "1.1"
kind: jacques-manifest
id: lock-v11-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints: [DESIGN.md]
  registry: presentation-registry.yaml
  brandSnapshot: brand-snapshot.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: app
    adapter: { id: jacques/react-css-modules, version: ^0.1 }
    capabilityProfile: full
generated:
  - path: app/src/jacques
    owner: web
validation:
  commands:
    - id: test
      argv: [pnpm, test]
"#;
    let registry = r#"schemaVersion: "1.1"
kind: jacques-presentation-registry
id: lock-v11-registry
version: 0.1.0
defaultMode: light
modes: [{ id: light }]
capabilityProfiles: [{ id: full }]
surfaces: [{ id: web }]
variables:
  - id: canvas
    type: color
    kind: color
    ownership: brand-derived
    derivesFrom: brand.color.canvas
    resolution: { base: { kind: brand-color, id: brand-blue } }
"#;
    fs::write(root.join("jacques.yaml"), manifest).expect("manifest should write");
    fs::write(root.join("presentation-registry.yaml"), registry).expect("registry should write");
    fs::write(
        root.join("brand-snapshot.yaml"),
        include_str!("../../../fixtures/minimal/brand-snapshot.yaml"),
    )
    .expect("brand should write");

    let generated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "generate",
            "--workspace",
            root.to_str().expect("path"),
        ])
        .output()
        .expect("lock generation should execute");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let generated_value: serde_json::Value =
        serde_json::from_slice(&generated.stdout).expect("generated JSON");
    assert_eq!(generated_value["schemaVersion"], "1.0");
    assert_eq!(generated_value["contractVersions"]["manifest"], "1.1");
    assert_eq!(
        generated_value["presentationRegistry"]["schemaVersion"],
        "1.1"
    );
    assert_eq!(
        generated_value["brandSnapshot"]["path"],
        "brand-snapshot.yaml"
    );
    fs::write(root.join("jacques.lock.json"), &generated.stdout).expect("lock should stage");

    let valid = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("lock validation should execute");
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stdout)
    );
    let resolved = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "presentation",
            "resolve",
            "--workspace",
            root.to_str().expect("path"),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("presentation resolution should execute");
    assert!(
        resolved.status.success(),
        "{}",
        String::from_utf8_lossy(&resolved.stdout)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&resolved.stdout).expect("resolution JSON")["values"]
            ["canvas"]["value"],
        "#0F4C81"
    );

    let brand = fs::read_to_string(root.join("brand-snapshot.yaml")).expect("brand source");
    fs::write(
        root.join("brand-snapshot.yaml"),
        brand.replacen("fixture-brand-source", "drifted-brand-source", 1),
    )
    .expect("brand drift");
    let drifted = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("path"),
            "--json",
        ])
        .output()
        .expect("drift validation should execute");
    let _ = fs::remove_dir_all(&root);
    assert!(!drifted.status.success());
    assert!(String::from_utf8_lossy(&drifted.stdout).contains("JACQUES-LOCK-005"));
}

#[cfg(unix)]
#[test]
fn generates_and_validates_a_graph_bound_v11_lockfile_with_no_follow_roots() {
    let root = temporary_directory("lockfile-v11-graph-bound");
    for path in [
        "packages/design/contracts",
        "packages/design/ui",
        "apps/web",
        "apps/remotes/catalog",
    ] {
        fs::create_dir_all(root.join(path)).expect("workspace graph root should create");
    }
    fs::write(root.join("jacques.yaml"), GRAPH_LOCK_MANIFEST).expect("graph manifest should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml"),
    )
    .expect("graph registry should write");
    fs::write(
        root.join("brand-snapshot.yaml"),
        include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml"),
    )
    .expect("graph brand snapshot should write");

    let generated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "generate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("graph lock generation should execute");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stdout)
    );
    let generated_value: serde_json::Value =
        serde_json::from_slice(&generated.stdout).expect("graph lockfile should be JSON");
    assert_eq!(generated_value["schemaVersion"], "1.1");
    assert_eq!(
        generated_value["resolvedRepositories"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    assert_eq!(
        generated_value["resolvedSystems"].as_array().map(Vec::len),
        Some(3)
    );
    assert_eq!(
        generated_value["consumerRelationships"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    fs::write(root.join("jacques.lock.json"), &generated.stdout)
        .expect("generated graph lockfile should stage");

    let valid = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("graph lock validation should execute");
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stdout)
    );

    fs::rename(
        root.join("packages/design"),
        root.join("packages/design-safe"),
    )
    .expect("declared graph repository should move");
    symlink("design-safe", root.join("packages/design"))
        .expect("declared graph repository symlink should create");

    for command in ["generate", "validate"] {
        let refused = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "lock",
                command,
                "--workspace",
                root.to_str().expect("temporary path is UTF-8"),
                "--json",
            ])
            .output()
            .expect("unsafe graph lock command should execute");
        assert!(
            !refused.status.success(),
            "{command} unexpectedly succeeded"
        );
        assert!(
            String::from_utf8_lossy(&refused.stdout).contains("JACQUES-LOCK-008"),
            "{command} did not identify its safe-read refusal: {}",
            String::from_utf8_lossy(&refused.stdout)
        );
    }

    fs::remove_dir_all(root).expect("temporary graph workspace should remove");
}

#[test]
#[allow(clippy::too_many_lines)] // End-to-end graph lock drift receipts and no-write proof.
fn graph_bound_v11_lock_validation_refuses_presentation_registry_source_drift_without_writing() {
    let root = temporary_directory("lockfile-v11-graph-registry-drift");
    for path in [
        "packages/design/contracts",
        "packages/design/ui",
        "apps/web",
        "apps/remotes/catalog",
    ] {
        fs::create_dir_all(root.join(path)).expect("workspace graph root should create");
    }
    fs::write(root.join("jacques.yaml"), GRAPH_LOCK_MANIFEST).expect("graph manifest should write");
    let registry_path = root.join("presentation-registry.yaml");
    fs::write(
        &registry_path,
        include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml"),
    )
    .expect("graph registry should write");
    fs::write(
        root.join("brand-snapshot.yaml"),
        include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml"),
    )
    .expect("graph brand snapshot should write");

    let workspace = root.to_str().expect("temporary path is UTF-8");
    let generated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["lock", "generate", "--workspace", workspace])
        .output()
        .expect("graph lock generation should execute");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stdout)
    );
    let generated_lockfile: serde_json::Value =
        serde_json::from_slice(&generated.stdout).expect("graph lockfile should be JSON");
    assert_eq!(generated_lockfile["schemaVersion"], "1.1");
    fs::write(root.join("jacques.lock.json"), &generated.stdout)
        .expect("generated graph lockfile should stage");

    let manifest_before = fs::read(root.join("jacques.yaml")).expect("manifest should read");
    let lockfile_before = fs::read(root.join("jacques.lock.json")).expect("lockfile should read");
    let brand_before = fs::read(root.join("brand-snapshot.yaml")).expect("brand should read");
    let drifted_registry = fs::read_to_string(&registry_path)
        .expect("registry should read")
        .replacen(
            "semantic-runtime-projection",
            "semantic-runtime-projection-drift",
            1,
        );
    fs::write(&registry_path, &drifted_registry).expect("registry drift should write");

    let arguments = ["lock", "validate", "--workspace", workspace, "--json"];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("drift validation should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("drift validation should execute again");

    let sarif_arguments = [
        "check",
        "run",
        "--workspace",
        workspace,
        "--tier",
        "fast",
        "--sarif",
    ];
    let first_sarif = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(sarif_arguments)
        .output()
        .expect("drift SARIF validation should execute");
    let second_sarif = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(sarif_arguments)
        .output()
        .expect("drift SARIF validation should execute again");

    assert!(!first.status.success());
    assert!(!second.status.success());
    assert_eq!(first.stdout, second.stdout, "drift JSON must be stable");
    assert!(!first_sarif.status.success());
    assert_eq!(
        first_sarif.stdout, second_sarif.stdout,
        "drift SARIF must be stable"
    );
    let receipt: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("drift refusal should be JSON");
    let diagnostic = receipt["diagnostics"]
        .as_array()
        .expect("drift diagnostics")
        .iter()
        .find(|diagnostic| diagnostic["code"] == "JACQUES-LOCK-005")
        .expect("presentation registry drift diagnostic");
    assert_eq!(diagnostic["pointer"], "/presentationRegistry");
    assert!(
        diagnostic["location"].is_null(),
        "digest comparison has no source location"
    );
    let sarif: serde_json::Value =
        serde_json::from_slice(&first_sarif.stdout).expect("drift refusal should be SARIF");
    let sarif_result = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .find(|result| result["ruleId"] == "JACQUES-LOCK-005")
        .expect("presentation registry drift SARIF result");
    assert_eq!(
        sarif_result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "jacques.lock.json"
    );
    assert_eq!(
        sarif_result["locations"][0]["physicalLocation"]["region"],
        serde_json::json!({"startLine": 1, "startColumn": 1})
    );
    assert_eq!(
        fs::read(root.join("jacques.yaml")).expect("manifest should reread"),
        manifest_before
    );
    assert_eq!(
        fs::read(root.join("jacques.lock.json")).expect("lockfile should reread"),
        lockfile_before
    );
    assert_eq!(
        fs::read(root.join("brand-snapshot.yaml")).expect("brand should reread"),
        brand_before
    );
    assert_eq!(
        fs::read_to_string(&registry_path).expect("registry should reread"),
        drifted_registry
    );

    fs::remove_dir_all(root).expect("temporary graph workspace should remove");
}

#[test]
fn reports_a_missing_fixed_workspace_lockfile_without_accepting_a_substitute_path() {
    let root = temporary_directory("missing-lockfile");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
    )
    .expect("registry should write");

    let missing = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    let substitute = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "lock",
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "elsewhere.lock.json",
        ])
        .output()
        .expect("jacques binary should execute");
    let _ = fs::remove_dir_all(&root);

    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stdout).contains("JACQUES-LOCK-008"));
    assert!(!substitute.status.success());
    assert!(
        String::from_utf8_lossy(&substitute.stderr).contains("unexpected lock validate argument")
    );
}

#[test]
fn plans_then_explicitly_applies_a_declared_design_document_replacement() {
    let root = temporary_directory("design-plan-apply");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    let original = include_str!("../../../fixtures/minimal/DESIGN.md");
    fs::write(root.join("DESIGN.md"), original).expect("design document should write");
    let proposed = format!("{original}\n\nPlanned through the CLI.\n");
    let proposed_path = root.join("proposed.md");
    fs::write(&proposed_path, &proposed).expect("proposed source should write");

    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--path",
            "DESIGN.md",
            "--contents-file",
            proposed_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");

    assert!(planned.status.success());
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design document should read"),
        original
    );
    let planned_envelope: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("plan should emit JSON");
    assert_eq!(planned_envelope["operation"], "plan");
    assert_eq!(planned_envelope["outcome"], "planned");
    let plan_path = root.join("plan.json");
    fs::write(&plan_path, &planned.stdout).expect("plan JSON should write");

    let applied = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "apply",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");

    let persisted =
        fs::read_to_string(root.join("DESIGN.md")).expect("applied design document should read");
    let _ = fs::remove_dir_all(&root);
    assert!(applied.status.success());
    assert_eq!(persisted, proposed);
    let applied_envelope: serde_json::Value =
        serde_json::from_slice(&applied.stdout).expect("apply should emit JSON");
    assert_eq!(applied_envelope["operation"], "apply");
    assert_eq!(applied_envelope["outcome"], "applied");
    assert_eq!(applied_envelope["evidence"][0]["status"], "changed");
}

#[test]
fn rejects_plan_envelopes_with_an_unsupported_schema_or_broken_invariants() {
    let root = temporary_directory("invalid-plan-envelope");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    let original = include_str!("../../../fixtures/minimal/DESIGN.md");
    fs::write(root.join("DESIGN.md"), original).expect("design document should write");
    let proposed_path = root.join("proposed.md");
    fs::write(
        &proposed_path,
        format!("{original}\n\nCLI plan validation.\n"),
    )
    .expect("proposed source should write");

    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--path",
            "DESIGN.md",
            "--contents-file",
            proposed_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(planned.status.success());
    let planned_envelope: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("plan should emit JSON");

    let unsupported_path = root.join("unsupported-plan.json");
    let mut unsupported = planned_envelope.clone();
    unsupported["schemaVersion"] = serde_json::Value::String("2.0".to_owned());
    fs::write(
        &unsupported_path,
        serde_json::to_vec(&unsupported).expect("unsupported plan should serialize"),
    )
    .expect("unsupported plan should write");
    let unsupported_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "apply",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--plan-file",
            unsupported_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!unsupported_apply.status.success());
    assert!(String::from_utf8_lossy(&unsupported_apply.stderr).contains("schemaVersion"));

    let invariant_path = root.join("invariant-plan.json");
    let mut invalid_invariant = planned_envelope;
    invalid_invariant["diagnostics"] = serde_json::json!([{
        "code": "JACQUES-TEST-001",
        "severity": "error",
        "message": "A planned envelope cannot contain an error."
    }]);
    fs::write(
        &invariant_path,
        serde_json::to_vec(&invalid_invariant).expect("invalid plan should serialize"),
    )
    .expect("invalid plan should write");
    let invariant_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "apply",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--plan-file",
            invariant_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!invariant_apply.status.success());
    assert!(String::from_utf8_lossy(&invariant_apply.stderr).contains("invariants"));
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("design document should read"),
        original
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn accepts_a_current_bare_changeset_for_compatibility() {
    let root = temporary_directory("bare-changeset-plan");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("manifest should write");
    let original = include_str!("../../../fixtures/minimal/DESIGN.md");
    fs::write(root.join("DESIGN.md"), original).expect("design document should write");
    let proposed = format!("{original}\n\nBare changeset compatibility.\n");
    let proposed_path = root.join("proposed.md");
    fs::write(&proposed_path, &proposed).expect("proposed source should write");
    let planned = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--path",
            "DESIGN.md",
            "--contents-file",
            proposed_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(planned.status.success());
    let planned_envelope: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("plan should emit JSON");
    let changeset_path = root.join("changeset.json");
    fs::write(
        &changeset_path,
        serde_json::to_vec(&planned_envelope["changeset"]).expect("changeset should serialize"),
    )
    .expect("bare changeset should write");

    let applied = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "apply",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--plan-file",
            changeset_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(applied.status.success());
    assert_eq!(
        fs::read_to_string(root.join("DESIGN.md")).expect("applied design should read"),
        proposed
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[allow(clippy::too_many_lines)]
fn plans_applies_and_validates_react_vite_bindings_with_idempotence() {
    let root = react_vite_workspace("react-bindings-flow");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let expected_css = fs::read_to_string(
        react_vite_fixture_root().join("src/jacques.presentation.generated.css"),
    )
    .expect("checked-in generated fixture should read");

    let arguments = [
        "generate",
        "react-bindings",
        "plan",
        "--workspace",
        workspace,
        "--surface",
        "web",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(first.status.success());
    assert_eq!(
        first.stdout, second.stdout,
        "planning should be deterministic"
    );
    assert!(
        !target.exists(),
        "planning must not write the generated target"
    );

    let plan: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("plan should be JSON");
    assert_eq!(
        plan["schemaVersion"],
        "jacques-generated-presentation-bindings-plan/v3"
    );
    assert_eq!(
        plan["targetPath"],
        "apps/web/src/jacques.presentation.generated.css"
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["path"].as_str().expect("input path"))
            .collect::<Vec<_>>(),
        [
            "apps/web/package.json",
            "apps/web/src/main.jsx",
            "apps/web/src/main.tsx",
            "apps/web/vite.config.js",
            "apps/web/vite.config.ts",
        ]
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["state"]["kind"].as_str().expect("input state"))
            .collect::<Vec<_>>(),
        ["digest", "digest", "absent", "absent", "absent"]
    );
    assert_eq!(plan["before"]["kind"], "absent");
    let plan_path = root.join("react-bindings-plan.json");
    fs::write(&plan_path, &first.stdout).expect("plan should write");

    let apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(apply.status.success());
    let applied: serde_json::Value =
        serde_json::from_slice(&apply.stdout).expect("apply should be JSON");
    assert_eq!(applied["outcome"], "changed");
    assert_eq!(
        fs::read_to_string(&target).expect("generated CSS should read"),
        expected_css
    );

    let validation = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "validate",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(validation.status.success());
    let validation: serde_json::Value =
        serde_json::from_slice(&validation.stdout).expect("validation should be JSON");
    assert_eq!(validation["valid"], true);

    let repeated_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(repeated_apply.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeated_apply.stdout)
            .expect("repeat apply should be JSON")["outcome"],
        "unchanged"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
#[allow(clippy::too_many_lines)]
fn plans_applies_validates_and_refuses_drift_for_descriptor_bound_vite_dev_bridges() {
    let root = react_vite_workspace("react-dev-bridge-flow");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let target = root.join("apps/web/src/jacques.dev-bridge.ts");
    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-dev-bridge",
            "plan",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("bridge plan should execute");
    assert!(plan.status.success());
    assert!(!target.exists(), "planning must not write a bridge");
    let plan_value: serde_json::Value =
        serde_json::from_slice(&plan.stdout).expect("bridge plan JSON");
    assert_eq!(
        plan_value["targetPath"],
        "apps/web/src/jacques.dev-bridge.ts"
    );
    assert_eq!(plan_value["targetFilename"], "jacques.dev-bridge.ts");
    let plan_path = root.join("react-dev-bridge-plan.json");
    fs::write(&plan_path, &plan.stdout).expect("plan should write");
    let mut forged: serde_json::Value =
        serde_json::from_slice(&plan.stdout).expect("bridge plan JSON");
    forged["targetFilename"] = serde_json::Value::String("arbitrary.ts".to_owned());
    let forged_path = root.join("forged-dev-bridge-plan.json");
    fs::write(
        &forged_path,
        serde_json::to_vec(&forged).expect("forged plan should serialize"),
    )
    .expect("forged plan should write");
    let forged_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-dev-bridge",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            forged_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("forged bridge apply should execute");
    assert!(!forged_apply.status.success());
    assert!(!target.exists(), "a forged target must not be created");

    let apply_arguments = [
        "generate",
        "react-dev-bridge",
        "apply",
        "--workspace",
        workspace,
        "--plan-file",
        plan_path.to_str().expect("temporary path is UTF-8"),
        "--json",
    ];
    let applied = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(apply_arguments)
        .output()
        .expect("bridge apply");
    assert!(applied.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&applied.stdout).expect("apply JSON")["outcome"],
        "changed"
    );
    let repeated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(apply_arguments)
        .output()
        .expect("repeat bridge apply");
    assert!(repeated.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeated.stdout).expect("repeat JSON")["outcome"],
        "unchanged"
    );

    let validation = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-dev-bridge",
            "validate",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("bridge validation");
    assert!(validation.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&validation.stdout).expect("validation JSON")["valid"],
        true
    );

    let applied_bridge = fs::read_to_string(&target).expect("applied bridge should read");
    fs::write(
        root.join("apps/web/src/App.jsx"),
        "export const App = () => <main>drifted component</main>;\n",
    )
    .expect("component should drift");
    let component_drift = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(apply_arguments)
        .output()
        .expect("component-drift bridge apply");
    assert!(!component_drift.status.success());
    assert_eq!(
        fs::read_to_string(&target).expect("bridge should read"),
        applied_bridge
    );

    fs::write(
        root.join("apps/web/src/App.jsx"),
        fs::read_to_string(react_vite_fixture_root().join("src/App.jsx"))
            .expect("fixture component should read"),
    )
    .expect("component should restore");
    fs::write(
        root.join("apps/web/src/NewComponent.jsx"),
        "export const NewComponent = () => <aside>new</aside>;\n",
    )
    .expect("new component should write");
    let added_component = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(apply_arguments)
        .output()
        .expect("added-component bridge apply");
    assert!(!added_component.status.success());
    assert_eq!(
        fs::read_to_string(&target).expect("bridge should read"),
        applied_bridge
    );

    fs::write(
        root.join("apps/web/src/main.jsx"),
        "export const App = () => null;\n",
    )
    .expect("entry should drift");
    let drifted = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(apply_arguments)
        .output()
        .expect("drifted bridge apply");
    assert!(!drifted.status.success());
    assert!(String::from_utf8_lossy(&drifted.stderr).contains("JACQUES-REACT-109"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn every_supported_vite_adapter_plans_the_fixed_dev_bridge_target() {
    let workspaces = [
        (
            "react-dev-bridge",
            react_vite_workspace("react-dev-bridge-plan"),
            react_vite_fixture_root(),
        ),
        (
            "vue-dev-bridge",
            vue_vite_workspace("vue-dev-bridge-plan"),
            vue_vite_fixture_root(),
        ),
        (
            "solid-dev-bridge",
            executable_web_vite_workspace(WebBindingsFixture::Solid, "solid-dev-bridge-plan"),
            executable_web_fixture_root(WebBindingsFixture::Solid),
        ),
        (
            "svelte-dev-bridge",
            executable_web_vite_workspace(WebBindingsFixture::Svelte, "svelte-dev-bridge-plan"),
            executable_web_fixture_root(WebBindingsFixture::Svelte),
        ),
    ];
    for (command, root, fixture) in workspaces {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "generate",
                command,
                "plan",
                "--workspace",
                root.to_str().expect("temporary path is UTF-8"),
                "--surface",
                "web",
                "--json",
            ])
            .output()
            .expect("bridge plan should execute");
        assert!(
            output.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("bridge plan JSON");
        assert!(
            plan["targetPath"]
                .as_str()
                .is_some_and(|path| path.ends_with("/src/jacques.dev-bridge.ts"))
        );
        assert_eq!(plan["targetFilename"], "jacques.dev-bridge.ts");
        assert_eq!(
            plan["css"],
            fs::read_to_string(fixture.join("src/jacques.dev-bridge.ts"))
                .expect("checked-in bridge fixture should read")
        );
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn generated_vite_parsers_reject_duplicate_authority_options() {
    let root = temporary_directory("generated-vite-duplicate-options");
    fs::create_dir_all(&root).expect("temporary root should create");
    for (arguments, expected) in [
        (
            vec![
                "generate",
                "react-dev-bridge",
                "plan",
                "--workspace",
                ".",
                "--workspace",
                ".",
                "--surface",
                "web",
            ],
            "--workspace may be specified only once",
        ),
        (
            vec![
                "generate",
                "react-dev-bridge",
                "plan",
                "--surface",
                "web",
                "--surface",
                "web",
            ],
            "--surface may be specified only once",
        ),
        (
            vec![
                "generate",
                "react-dev-bridge",
                "plan",
                "--surface",
                "web",
                "--json",
                "--json",
            ],
            "--json may be specified only once",
        ),
        (
            vec![
                "generate",
                "react-dev-bridge",
                "apply",
                "--workspace",
                ".",
                "--workspace",
                ".",
                "--plan-file",
                "plan.json",
            ],
            "--workspace may be specified only once",
        ),
        (
            vec![
                "generate",
                "react-dev-bridge",
                "apply",
                "--plan-file",
                "one.json",
                "--plan-file",
                "two.json",
            ],
            "--plan-file may be specified only once",
        ),
        (
            vec![
                "generate",
                "react-dev-bridge",
                "apply",
                "--plan-file",
                "plan.json",
                "--json",
                "--json",
            ],
            "--json may be specified only once",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args(arguments)
            .current_dir(&root)
            .output()
            .expect("CLI should execute");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn vite_dev_bridge_component_intake_caps_fail_closed() {
    for (label, setup, expected) in [
        ("depth", 0usize, "maximum depth"),
        ("oversize", 1usize, "source-byte limit"),
    ] {
        let root = react_vite_workspace(&format!("bridge-cap-{label}"));
        let src = root.join("apps/web/src");
        if setup == 0 {
            let mut nested = src.clone();
            for part in 0..16 {
                nested.push(format!("d{part}"));
            }
            fs::create_dir_all(&nested).expect("deep source directory should create");
            fs::write(nested.join("Deep.jsx"), "export const Deep = () => null;\n")
                .expect("deep component should write");
        } else {
            fs::write(src.join("Large.jsx"), vec![b'x'; 256 * 1024 + 1])
                .expect("large component should write");
        }
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "generate",
                "react-dev-bridge",
                "plan",
                "--workspace",
                root.to_str().expect("temporary path is UTF-8"),
                "--surface",
                "web",
            ])
            .output()
            .expect("bridge plan should execute");
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn refuses_react_vite_binding_apply_after_input_or_target_drift() {
    let root = react_vite_workspace("react-bindings-drift");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let plan_path = root.join("react-bindings-plan.json");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "plan",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(plan.status.success());
    fs::write(&plan_path, &plan.stdout).expect("plan should write");

    let entry = root.join("apps/web/src/main.jsx");
    fs::write(&entry, "export const App = () => null;\n").expect("entry should drift");
    let stale_input = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_input.status.success());
    assert!(String::from_utf8_lossy(&stale_input.stderr).contains("JACQUES-REACT-109"));
    assert!(!target.exists(), "stale input must not create the target");

    fs::write(
        &entry,
        fs::read_to_string(react_vite_fixture_root().join("src/main.jsx"))
            .expect("fixture entry should read"),
    )
    .expect("entry should restore");
    fs::write(&target, "/* human-owned content */\n").expect("target should drift");
    let stale_target = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_target.status.success());
    assert!(
        String::from_utf8_lossy(&stale_target.stderr).contains("target precondition"),
        "target drift should be explicit"
    );
    assert_eq!(
        fs::read_to_string(&target).expect("drifted target should remain readable"),
        "/* human-owned content */\n"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn accepts_root_react_vite_surfaces_and_refuses_unsatisfied_adapter_versions() {
    let root = root_react_vite_workspace("root-react-bindings");
    let root_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(root_plan.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&root_plan.stdout)
            .expect("root plan should be JSON")["targetPath"],
        "src/jacques.presentation.generated.css"
    );

    let mismatched = react_vite_workspace("react-version-mismatch");
    let manifest_path = mismatched.join("jacques.yaml");
    let manifest = fs::read_to_string(&manifest_path).expect("manifest should read");
    fs::write(
        &manifest_path,
        manifest.replace(
            "      version: 0.1.0\n    capabilityProfile",
            "      version: ^9.0\n    capabilityProfile",
        ),
    )
    .expect("manifest should change");
    let mismatch_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "react-bindings",
            "plan",
            "--workspace",
            mismatched.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!mismatch_plan.status.success());
    assert!(
        String::from_utf8_lossy(&mismatch_plan.stderr).contains("requires adapter version '^9.0'")
    );

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&mismatched);
}

#[test]
#[allow(clippy::too_many_lines)]
fn plans_applies_and_validates_vue_vite_bindings_with_idempotence() {
    let root = vue_vite_workspace("vue-bindings-flow");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let expected_css =
        fs::read_to_string(vue_vite_fixture_root().join("src/jacques.presentation.generated.css"))
            .expect("checked-in generated fixture should read");

    let arguments = [
        "generate",
        "vue-bindings",
        "plan",
        "--workspace",
        workspace,
        "--surface",
        "web",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(first.status.success());
    assert_eq!(
        first.stdout, second.stdout,
        "planning should be deterministic"
    );
    assert!(
        !target.exists(),
        "planning must not write the generated target"
    );

    let plan: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("plan should be JSON");
    assert_eq!(
        plan["schemaVersion"],
        "jacques-generated-presentation-bindings-plan/v3"
    );
    assert_eq!(
        plan["targetPath"],
        "apps/web/src/jacques.presentation.generated.css"
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["path"].as_str().expect("input path"))
            .collect::<Vec<_>>(),
        [
            "apps/web/package.json",
            "apps/web/src/main.js",
            "apps/web/src/main.ts",
            "apps/web/vite.config.js",
            "apps/web/vite.config.ts",
        ]
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["state"]["kind"].as_str().expect("input state"))
            .collect::<Vec<_>>(),
        ["digest", "absent", "digest", "absent", "digest"]
    );
    assert_eq!(plan["before"]["kind"], "absent");
    let plan_path = root.join("vue-bindings-plan.json");
    fs::write(&plan_path, &first.stdout).expect("plan should write");

    let apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(apply.status.success());
    let applied: serde_json::Value =
        serde_json::from_slice(&apply.stdout).expect("apply should be JSON");
    assert_eq!(applied["outcome"], "changed");
    assert_eq!(
        fs::read_to_string(&target).expect("generated CSS should read"),
        expected_css
    );

    let validation = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "validate",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(validation.status.success());
    let validation: serde_json::Value =
        serde_json::from_slice(&validation.stdout).expect("validation should be JSON");
    assert_eq!(
        validation["schemaVersion"],
        "jacques-vue-bindings-validation/v1"
    );
    assert_eq!(validation["valid"], true);

    let repeated_apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(repeated_apply.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeated_apply.stdout)
            .expect("repeat apply should be JSON")["outcome"],
        "unchanged"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn refuses_vue_vite_binding_apply_after_input_or_target_drift() {
    let root = vue_vite_workspace("vue-bindings-drift");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let plan_path = root.join("vue-bindings-plan.json");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "plan",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(plan.status.success());
    fs::write(&plan_path, &plan.stdout).expect("plan should write");

    let entry = root.join("apps/web/src/main.ts");
    fs::write(&entry, "export {};\n").expect("entry should drift");
    let stale_input = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_input.status.success());
    assert!(String::from_utf8_lossy(&stale_input.stderr).contains("JACQUES-WEB-109"));
    assert!(!target.exists(), "stale input must not create the target");

    fs::write(
        &entry,
        fs::read_to_string(vue_vite_fixture_root().join("src/main.ts"))
            .expect("fixture entry should read"),
    )
    .expect("entry should restore");
    let alternate_entry = root.join("apps/web/src/main.js");
    fs::write(&alternate_entry, "export {};\n")
        .expect("previously absent alternate entry should appear");
    let stale_absent_input = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_absent_input.status.success());
    assert!(String::from_utf8_lossy(&stale_absent_input.stderr).contains("JACQUES-WEB-108"));
    assert!(
        !target.exists(),
        "an alternate entry that appeared after planning must not create the target"
    );
    fs::remove_file(&alternate_entry).expect("alternate entry should remove");
    fs::write(&target, "/* human-owned content */\n").expect("target should drift");
    let stale_target = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_target.status.success());
    assert!(String::from_utf8_lossy(&stale_target.stderr).contains("target precondition"));
    assert_eq!(
        fs::read_to_string(&target).expect("drifted target should remain readable"),
        "/* human-owned content */\n"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn accepts_root_vue_vite_surfaces_and_refuses_unsatisfied_adapter_versions() {
    let root = root_vue_vite_workspace("root-vue-bindings");
    let root_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(root_plan.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&root_plan.stdout)
            .expect("root plan should be JSON")["targetPath"],
        "src/jacques.presentation.generated.css"
    );

    let mismatched = vue_vite_workspace("vue-version-mismatch");
    let manifest_path = mismatched.join("jacques.yaml");
    let manifest = fs::read_to_string(&manifest_path).expect("manifest should read");
    fs::write(
        &manifest_path,
        manifest.replace(
            "      version: 0.1.0\n    capabilityProfile",
            "      version: ^9.0\n    capabilityProfile",
        ),
    )
    .expect("manifest should change");
    let mismatch_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "plan",
            "--workspace",
            mismatched.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!mismatch_plan.status.success());
    assert!(
        String::from_utf8_lossy(&mismatch_plan.stderr).contains("requires adapter version '^9.0'")
    );

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&mismatched);
}

#[test]
fn refuses_vue_2_before_planning_or_writing_bindings() {
    let root = vue_vite_workspace("vue-2-bindings");
    let package_path = root.join("apps/web/package.json");
    let package = fs::read_to_string(&package_path).expect("fixture package should read");
    fs::write(
        &package_path,
        package.replace("\"vue\": \"3.5.13\"", "\"vue\": \"^2.7.16\""),
    )
    .expect("fixture package should change");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            "vue-bindings",
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("JACQUES-WEB-002"));
    assert!(
        !root
            .join("apps/web/src/jacques.presentation.generated.css")
            .exists(),
        "unsupported Vue versions must not create a binding"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn plans_applies_and_validates_solid_vite_bindings_with_idempotence() {
    assert_executable_web_bindings_flow(WebBindingsFixture::Solid);
}

#[test]
fn plans_applies_and_validates_svelte_vite_bindings_with_idempotence() {
    assert_executable_web_bindings_flow(WebBindingsFixture::Svelte);
}

#[test]
fn refuses_solid_vite_binding_apply_after_input_or_target_drift() {
    assert_executable_web_bindings_drift(WebBindingsFixture::Solid);
}

#[test]
fn refuses_svelte_vite_binding_apply_after_input_or_target_drift() {
    assert_executable_web_bindings_drift(WebBindingsFixture::Svelte);
}

#[test]
fn accepts_root_solid_vite_surfaces_and_refuses_unsatisfied_adapter_versions() {
    assert_executable_web_bindings_root_and_version(WebBindingsFixture::Solid);
}

#[test]
fn accepts_root_svelte_vite_surfaces_and_refuses_unsatisfied_adapter_versions() {
    assert_executable_web_bindings_root_and_version(WebBindingsFixture::Svelte);
}

#[test]
fn refuses_solid_vite_binding_missing_or_ambiguous_entries_before_writing() {
    assert_executable_web_bindings_entry_errors(WebBindingsFixture::Solid);
}

#[test]
fn refuses_svelte_vite_binding_missing_or_ambiguous_entries_before_writing() {
    assert_executable_web_bindings_entry_errors(WebBindingsFixture::Svelte);
}

#[test]
fn refuses_malformed_solid_framework_dependency_evidence_before_writing() {
    assert_executable_web_bindings_invalid_dependency_values(WebBindingsFixture::Solid);
}

#[test]
fn refuses_malformed_svelte_framework_dependency_evidence_before_writing() {
    assert_executable_web_bindings_invalid_dependency_values(WebBindingsFixture::Svelte);
}

#[test]
fn refuses_solid_vite_bindings_without_vite_evidence_before_writing() {
    assert_executable_web_bindings_missing_vite_evidence(WebBindingsFixture::Solid);
}

#[test]
fn refuses_svelte_vite_bindings_without_vite_evidence_before_writing() {
    assert_executable_web_bindings_missing_vite_evidence(WebBindingsFixture::Svelte);
}

#[test]
fn workspace_validation_reports_an_invalid_declared_registry() {
    let root = temporary_directory("invalid-registry");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::write(
        root.join("jacques.yaml"),
        r#"schemaVersion: "1.0"
kind: jacques-manifest
id: registry-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: app
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
    capabilityProfile: web-default
"#,
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        r#"schemaVersion: "1.0"
kind: jacques-presentation-registry
id: registry-fixture
version: 0.1.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.canvas
    type: color
    values: {}
"#,
    )
    .expect("registry should write");

    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "validate",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    let _ = fs::remove_dir_all(&root);

    assert!(!output.status.success());
    let envelope: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output should be JSON");
    assert_eq!(envelope["outcome"], "invalid");
    let diagnostic = envelope["diagnostics"]
        .as_array()
        .expect("diagnostics should be an array")
        .iter()
        .find(|diagnostic| diagnostic["code"] == "JACQUES-REGISTRY-008")
        .expect("the missing mode value should be reported");
    assert_eq!(diagnostic["location"]["path"], "presentation-registry.yaml");
    assert_eq!(diagnostic["location"]["line"], 11);
    assert_eq!(diagnostic["pointer"], "/variables/0/values");
}

#[test]
fn harness_dry_run_is_read_only_and_emits_stable_codex_plan_json() {
    let workspace = "../../fixtures/minimal";

    let detect = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(["harness", "detect", "--workspace", workspace, "--json"])
        .output()
        .expect("jacques binary should execute");
    assert!(detect.status.success());
    let detection: serde_json::Value =
        serde_json::from_slice(&detect.stdout).expect("detection should be JSON");
    assert_eq!(detection["noHarness"], true);
    assert_eq!(detection["detectedHarnesses"], serde_json::json!([]));

    let arguments = [
        "harness",
        "integrate",
        "--target",
        "codex",
        "--dry-run",
        "--workspace",
        workspace,
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    let plan: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("plan should be JSON");
    assert_eq!(plan["writesSupported"], true);
    assert_eq!(plan["dryRunOnly"], false);
    assert!(plan["revision"].as_str().is_some());
    assert_eq!(plan["patches"][0]["path"], "AGENTS.md");
    assert!(
        plan["patches"][0]["patch"]
            .as_str()
            .expect("patch is text")
            .contains("$jacques")
    );
    assert!(!std::path::Path::new(workspace).join("AGENTS.md").exists());

    let rejected = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "harness",
            "integrate",
            "--target",
            "codex",
            "--workspace",
            workspace,
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("requires exactly one of --dry-run or --write")
    );
}

#[test]
fn harness_write_requires_the_dry_run_revision_and_preserves_existing_instructions() {
    let root = temporary_directory("harness-write");
    fs::create_dir_all(&root).expect("workspace root should create");
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal/jacques.yaml"),
        root.join("jacques.yaml"),
    )
    .expect("manifest should copy");
    fs::write(root.join("AGENTS.md"), "# Existing\n\nPreserve this.\n")
        .expect("instruction should write");
    let workspace = root.to_string_lossy().to_string();
    let dry_run = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "harness",
            "integrate",
            "--target",
            "codex",
            "--dry-run",
            "--workspace",
            &workspace,
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(dry_run.status.success());
    let plan: serde_json::Value =
        serde_json::from_slice(&dry_run.stdout).expect("plan should be JSON");
    let revision = plan["revision"]
        .as_str()
        .expect("plan revision should exist");

    let missing_revision = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "harness",
            "integrate",
            "--target",
            "codex",
            "--write",
            "--workspace",
            &workspace,
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!missing_revision.status.success());
    assert!(
        String::from_utf8_lossy(&missing_revision.stderr).contains("requires --expected-revision")
    );

    let written = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "harness",
            "integrate",
            "--target",
            "codex",
            "--expected-revision",
            revision,
            "--write",
            "--workspace",
            &workspace,
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(written.status.success());
    let result: serde_json::Value =
        serde_json::from_slice(&written.stdout).expect("apply result should be JSON");
    assert_eq!(result["outcome"], "changed");
    let instructions = fs::read_to_string(root.join("AGENTS.md")).expect("instruction should read");
    assert!(instructions.starts_with("# Existing\n\nPreserve this.\n"));
    assert_eq!(instructions.matches("## JACQUES interface work").count(), 1);

    let stale = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "harness",
            "integrate",
            "--target",
            "codex",
            "--expected-revision",
            revision,
            "--write",
            "--workspace",
            &workspace,
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("JACQUES-HARNESS-APPLY-002"));
    fs::remove_dir_all(root).expect("workspace should remove");
}

#[cfg(unix)]
#[test]
fn stitch_import_refuses_linked_or_oversized_manifest_before_generic_workspace_loading() {
    let root = temporary_directory("stitch-secure-manifest");
    let external = temporary_directory("stitch-external-manifest");
    fs::create_dir_all(&root).expect("workspace root should create");
    fs::write(
        &external,
        include_str!("../../../fixtures/minimal/jacques.yaml"),
    )
    .expect("external manifest should write");
    symlink(&external, root.join("jacques.yaml")).expect("manifest symlink should create");

    let linked = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "import",
            "stitch",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--source",
            "imports/stitch.md",
            "--target",
            "DESIGN.md",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!linked.status.success());
    assert!(linked.stderr.is_empty());
    let linked_json: serde_json::Value =
        serde_json::from_slice(&linked.stdout).expect("linked refusal should be JSON");
    assert_eq!(linked_json["classification"], "unavailable");
    assert!(
        linked_json["diagnostics"][0]
            .as_str()
            .expect("diagnostic should be a string")
            .starts_with("manifest:")
    );

    fs::remove_file(root.join("jacques.yaml")).expect("symlink should remove");
    fs::write(root.join("jacques.yaml"), vec![b'x'; 1024 * 1024 + 1])
        .expect("oversized manifest should write");
    let oversized = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "import",
            "stitch",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--source",
            "imports/stitch.md",
            "--target",
            "DESIGN.md",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!oversized.status.success());
    assert!(oversized.stderr.is_empty());
    let oversized_json: serde_json::Value =
        serde_json::from_slice(&oversized.stdout).expect("oversized refusal should be JSON");
    assert_eq!(oversized_json["classification"], "unavailable");
    assert!(
        oversized_json["diagnostics"][0]
            .as_str()
            .expect("diagnostic should be a string")
            .starts_with("manifest:")
    );
    fs::remove_dir_all(root).expect("workspace should remove");
    fs::remove_file(external).expect("external manifest should remove");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "One sequential plan/apply/drift lifecycle scenario"
)]
fn next_bindings_plan_apply_validate_reapply_and_drift_refusal() {
    let root = next_bindings_workspace("next-bindings");
    let workspace = root.to_str().expect("workspace path");
    let plan_path = root.join("plan.json");
    let plan = run_cli(&[
        "generate",
        "next-bindings",
        "plan",
        "--workspace",
        workspace,
        "--surface",
        "web",
        "--json",
    ]);
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let plan_json: serde_json::Value = serde_json::from_slice(&plan.stdout).expect("plan JSON");
    assert_eq!(
        plan_json["targetPath"],
        "apps/web/app/jacques.presentation.generated.css"
    );
    assert_eq!(plan_json["inputs"].as_array().expect("inputs").len(), 12);
    fs::write(&plan_path, &plan.stdout).expect("plan write");
    let apply = run_cli(&[
        "generate",
        "next-bindings",
        "apply",
        "--workspace",
        workspace,
        "--plan-file",
        plan_path.to_str().expect("plan path"),
        "--json",
    ]);
    assert!(apply.status.success());
    let repeat = run_cli(&[
        "generate",
        "next-bindings",
        "apply",
        "--workspace",
        workspace,
        "--plan-file",
        plan_path.to_str().expect("plan path"),
        "--json",
    ]);
    assert!(repeat.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeat.stdout).expect("repeat JSON")["outcome"],
        "unchanged"
    );
    assert!(
        run_cli(&[
            "generate",
            "next-bindings",
            "validate",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json"
        ])
        .status
        .success()
    );
    fs::write(
        root.join("apps/web/app/layout.tsx"),
        "export default function RootLayout() {}\n",
    )
    .expect("layout drift");
    assert!(
        !run_cli(&[
            "generate",
            "next-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("plan path"),
            "--json"
        ])
        .status
        .success()
    );
    fs::write(
        root.join("apps/web/app/layout.tsx"),
        "import './jacques.presentation.generated.css';\nexport default function RootLayout() {}\n",
    )
    .expect("layout restore");
    fs::create_dir_all(root.join("apps/web/src/app")).expect("src app");
    fs::write(
        root.join("apps/web/src/app/layout.tsx"),
        "import './jacques.presentation.generated.css';\n",
    )
    .expect("mixed layout");
    assert!(
        !run_cli(&[
            "generate",
            "next-bindings",
            "plan",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json"
        ])
        .status
        .success()
    );
    fs::remove_dir_all(root.join("apps/web/src")).expect("remove mixed layout");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml")
            .replace("defaultMode: light", "defaultMode: dark"),
    )
    .expect("registry drift");
    assert!(
        !run_cli(&[
            "generate",
            "next-bindings",
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("plan path"),
            "--json"
        ])
        .status
        .success()
    );
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "jacques-cli-{label}-{}-{sequence}",
        std::process::id()
    ))
}

#[test]
fn migration_plan_json_is_byte_stable_and_read_only() {
    let root = migration_plan_workspace("read-only");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let canonical_before = migration_canonical_sources(&root);

    let first = run_cli(&[
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "migration-input.json",
        "--json",
    ]);
    let second = run_cli(&[
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "migration-input.json",
        "--json",
    ]);

    assert!(first.status.success());
    assert!(second.status.success());
    assert!(first.stderr.is_empty());
    assert!(second.stderr.is_empty());
    assert_eq!(
        first.stdout, second.stdout,
        "review JSON must be byte-stable"
    );
    let review: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("review output should be valid JSON");
    assert_eq!(review["schemaVersion"], "jacques-migration-review/v1");
    assert_eq!(review["valid"], true);
    assert_eq!(
        review["plan"]["operations"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(review["reviewDiffs"].as_array().map(Vec::len), Some(2));
    assert_eq!(review["reviewDiffs"][0]["path"], "jacques.lock.json");
    assert_eq!(review["reviewDiffs"][1]["path"], "jacques.yaml");
    assert_eq!(migration_canonical_sources(&root), canonical_before);
    assert!(
        !root.join(".jacques").exists(),
        "no-save planning must not create private state"
    );
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_plan_save_is_stable_and_only_persists_a_private_plan() {
    let root = migration_plan_workspace("save-private");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let canonical_before = migration_canonical_sources(&root);
    let arguments = [
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "migration-input.json",
        "--save",
        "--json",
    ];

    let first = run_cli(&arguments);
    let second = run_cli(&arguments);
    assert!(first.status.success());
    assert!(second.status.success());
    assert!(first.stderr.is_empty());
    assert!(second.stderr.is_empty());
    assert_eq!(
        first.stdout, second.stdout,
        "saved review must remain stable"
    );
    let review: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("saved review should be JSON");
    let private_path = review["artifact"]["path"]
        .as_str()
        .expect("saved review should identify a private plan");
    assert!(private_path.starts_with(".jacques/plans/"));
    let private_plan: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join(private_path)).expect("private plan should exist"),
    )
    .expect("private plan should be JSON");
    assert_eq!(private_plan, review["plan"]);
    assert_eq!(migration_canonical_sources(&root), canonical_before);
    let plans = fs::read_dir(root.join(".jacques/plans"))
        .expect("private plan directory should exist")
        .collect::<Result<Vec<_>, _>>()
        .expect("private plans should list");
    assert_eq!(plans.len(), 1, "repeated saves must be idempotent");
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_plan_refuses_an_unsafe_input_path_without_creating_private_state() {
    let root = migration_plan_workspace("unsafe-input");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let output = run_cli(&[
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "../migration-input.json",
        "--json",
    ]);

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("input cannot be read safely"),
        "unsafe paths must be refused before planning"
    );
    assert!(!root.join(".jacques").exists());
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_apply_uses_only_a_saved_plan_and_recovery_is_repeatable() {
    let root = migration_plan_workspace("apply-and-recover");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let planned = run_cli(&[
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "migration-input.json",
        "--save",
        "--json",
    ]);
    assert!(planned.status.success());
    let review: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("saved review should be JSON");
    let plan_path = review["artifact"]["path"]
        .as_str()
        .expect("saved review should identify private plan");
    let plan = &review["plan"];

    let applied = run_cli(&[
        "migration",
        "apply",
        "--workspace",
        workspace,
        "--plan",
        plan_path,
        "--json",
    ]);
    assert!(applied.status.success());
    let receipt: serde_json::Value =
        serde_json::from_slice(&applied.stdout).expect("apply receipt should be JSON");
    assert_eq!(receipt["schemaVersion"], "jacques-migration-apply/v1");
    assert_eq!(receipt["outcome"], "applied");
    assert_eq!(
        receipt["changedFiles"],
        serde_json::json!(["jacques.lock.json", "jacques.yaml"])
    );
    assert_eq!(
        fs::read_to_string(root.join("jacques.lock.json")).expect("lockfile should read"),
        plan["operations"][0]["afterContents"]
            .as_str()
            .expect("planned lockfile target should be text")
    );
    assert_eq!(
        fs::read_to_string(root.join("jacques.yaml")).expect("manifest should read"),
        plan["operations"][1]["afterContents"]
            .as_str()
            .expect("planned manifest target should be text")
    );

    for _ in 0..2 {
        let recovered = run_cli(&["migration", "recover", "--workspace", workspace, "--json"]);
        assert!(recovered.status.success());
        let receipt: serde_json::Value =
            serde_json::from_slice(&recovered.stdout).expect("recovery receipt should be JSON");
        assert_eq!(receipt["schemaVersion"], "jacques-migration-recovery/v1");
        assert_eq!(receipt["outcome"], "no-active-recovery");
        assert_eq!(receipt["changedFiles"], serde_json::json!([]));
    }
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_apply_refuses_reapplying_completed_plan_without_mutation() {
    let root = migration_plan_workspace("reapply-completed-plan");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let planned = run_cli(&[
        "migration",
        "plan",
        "--workspace",
        workspace,
        "--input",
        "migration-input.json",
        "--save",
        "--json",
    ]);
    assert!(planned.status.success());
    let review: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("saved review should be JSON");
    let plan_path = review["artifact"]["path"]
        .as_str()
        .expect("saved review should identify private plan");
    let arguments = [
        "migration",
        "apply",
        "--workspace",
        workspace,
        "--plan",
        plan_path,
        "--json",
    ];

    let first = run_cli(&arguments);
    assert!(first.status.success());
    let first_receipt: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("first apply receipt should be JSON");
    assert_eq!(first_receipt["outcome"], "applied");

    let manifest_after_apply =
        fs::read(root.join("jacques.yaml")).expect("applied manifest should read");
    let lockfile_after_apply =
        fs::read(root.join("jacques.lock.json")).expect("applied lockfile should read");
    let private_state_after_apply = migration_private_state(&root);

    let repeated_one = run_cli(&arguments);
    let repeated_two = run_cli(&arguments);
    for repeated in [&repeated_one, &repeated_two] {
        assert!(!repeated.status.success());
        assert!(
            repeated.stdout.is_empty(),
            "refusal must not emit a success receipt"
        );
        assert_eq!(
            String::from_utf8_lossy(&repeated.stderr).trim(),
            "jacques: migration apply refused: migration source or target drifted before apply"
        );
    }
    assert_eq!(
        repeated_one.stderr, repeated_two.stderr,
        "reapplying the same completed plan must refuse byte-identically"
    );
    assert_eq!(
        fs::read(root.join("jacques.yaml")).expect("manifest should remain readable"),
        manifest_after_apply,
        "reapplying a completed plan must not change the manifest"
    );
    assert_eq!(
        fs::read(root.join("jacques.lock.json")).expect("lockfile should remain readable"),
        lockfile_after_apply,
        "reapplying a completed plan must not change the lockfile"
    );
    assert_eq!(
        migration_private_state(&root),
        private_state_after_apply,
        "reapplying a completed plan must not change private plan or recovery state"
    );

    let recovered = run_cli(&["migration", "recover", "--workspace", workspace, "--json"]);
    assert!(recovered.status.success());
    let recovery_receipt: serde_json::Value =
        serde_json::from_slice(&recovered.stdout).expect("recovery receipt should be JSON");
    assert_eq!(
        recovery_receipt["schemaVersion"],
        "jacques-migration-recovery/v1"
    );
    assert_eq!(recovery_receipt["outcome"], "no-active-recovery");
    assert_eq!(recovery_receipt["changedFiles"], serde_json::json!([]));
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_apply_refuses_missing_or_unsafe_plan_without_mutation() {
    let root = migration_plan_workspace("apply-plan-refusal");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let before = migration_canonical_sources(&root);
    for plan in [".jacques/plans/missing.json", "../migration-input.json"] {
        let output = run_cli(&[
            "migration",
            "apply",
            "--workspace",
            workspace,
            "--plan",
            plan,
            "--json",
        ]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("migration apply refused"));
        assert_eq!(migration_canonical_sources(&root), before);
        assert!(!root.join(".jacques").exists());
    }
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

#[test]
fn migration_recover_reports_conflict_without_claiming_an_apply() {
    let root = migration_plan_workspace("recover-conflict");
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let before = migration_canonical_sources(&root);
    let initial = run_cli(&["migration", "recover", "--workspace", workspace, "--json"]);
    assert!(initial.status.success());
    let journal_temp = root.join(".jacques/migration-recovery/active-v1.json.tmp");
    fs::write(&journal_temp, "orphaned journal").expect("orphaned journal should write");

    let recovered = run_cli(&["migration", "recover", "--workspace", workspace, "--json"]);
    assert_eq!(recovered.status.code(), Some(1));
    let receipt: serde_json::Value =
        serde_json::from_slice(&recovered.stdout).expect("conflict receipt should be JSON");
    assert_eq!(receipt["schemaVersion"], "jacques-migration-recovery/v1");
    assert_eq!(receipt["outcome"], "conflict-no-overwrite");
    assert_eq!(receipt["changedFiles"], serde_json::json!([]));
    assert_eq!(migration_canonical_sources(&root), before);
    assert!(journal_temp.exists(), "conflict evidence must remain");
    fs::remove_dir_all(root).expect("temporary workspace should remove");
}

fn migration_plan_workspace(label: &str) -> PathBuf {
    let root = temporary_directory(&format!("migration-plan-{label}"));
    fs::create_dir_all(&root).expect("migration workspace should create");
    let source_manifest = include_str!("../../../fixtures/minimal/jacques.yaml");
    let source_lockfile = include_str!("../../../fixtures/minimal/jacques.lock.json");
    let source_registry = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
    let registry =
        include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
    let brand_snapshot =
        include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");
    let target_manifest = source_manifest
        .replacen("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"", 1)
        .replacen("design:\n", "repositories:\n  - id: design-local\n    role: design-system\n    topology: monorepo\n    location:\n      type: workspace\n      path: packages/design\nsystems:\n  - id: primitives\n    kind: design-contract\n    version: 0.1.0\n    repository: design-local\n    location:\n      type: workspace\n      path: packages/design/contracts\ndesign:\n", 1)
        .replacen("  registry: presentation-registry.yaml\n", "  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml\n", 1)
        .replacen("    capabilityProfile: web-default\n", "    capabilityProfile: web-default\n    consumes:\n      - system: primitives\n        version: ^0.1\n", 1);
    let input = |path: &str, contents: &str| {
        serde_json::json!({
            "path": path,
            "contents": contents,
            "expectedDigest": jacques_core::content_digest(contents.as_bytes()),
        })
    };
    let structural = serde_json::json!({
        "schemaVersion": "jacques-structural-migration-input/v1.1",
        "sourceManifest": input("jacques.yaml", source_manifest),
        "targetManifest": input("jacques.yaml", &target_manifest),
        "sourceRegistry": input("presentation-registry.yaml", source_registry),
        "registry": input("presentation-registry.yaml", registry),
        "brandSnapshot": input("brand-snapshot.yaml", brand_snapshot),
    });
    fs::write(root.join("jacques.yaml"), source_manifest).expect("source manifest should write");
    fs::write(root.join("jacques.lock.json"), source_lockfile)
        .expect("source lockfile should write");
    fs::write(root.join("presentation-registry.yaml"), registry)
        .expect("target registry should write");
    fs::write(root.join("brand-snapshot.yaml"), brand_snapshot)
        .expect("brand snapshot should write");
    fs::write(
        root.join("migration-input.json"),
        serde_json::to_vec(&structural).expect("structural input should serialize"),
    )
    .expect("structural input should write");
    root
}

fn migration_canonical_sources(root: &Path) -> Vec<(String, Vec<u8>)> {
    [
        "jacques.yaml",
        "jacques.lock.json",
        "presentation-registry.yaml",
        "brand-snapshot.yaml",
        "migration-input.json",
    ]
    .into_iter()
    .map(|path| {
        (
            path.to_owned(),
            fs::read(root.join(path)).expect("canonical migration source should read"),
        )
    })
    .collect()
}

fn migration_private_state(root: &Path) -> Vec<(String, Vec<u8>)> {
    let private_root = root.join(".jacques");
    if !private_root.exists() {
        return Vec::new();
    }
    let mut state = Vec::new();
    collect_migration_private_files(root, &private_root, &mut state);
    state.sort_by(|left, right| left.0.cmp(&right.0));
    state
}

fn collect_migration_private_files(
    workspace_root: &Path,
    directory: &Path,
    state: &mut Vec<(String, Vec<u8>)>,
) {
    for entry in fs::read_dir(directory)
        .expect("private migration state directory should list")
        .collect::<Result<Vec<_>, _>>()
        .expect("private migration state entries should read")
    {
        let path = entry.path();
        let file_type = entry
            .file_type()
            .expect("private migration state file type should read");
        if file_type.is_dir() {
            collect_migration_private_files(workspace_root, &path, state);
        } else {
            state.push((
                path.strip_prefix(workspace_root)
                    .expect("private state should remain within workspace")
                    .to_string_lossy()
                    .into_owned(),
                fs::read(&path).expect("private migration state file should read"),
            ));
        }
    }
}

fn phase_4a_receipt(
    target: &str,
    adapter_id: &str,
    runtime_kind: &str,
    runtime_evidence: &str,
) -> String {
    let root = match target {
        "react-vite" => "fixtures/react-vite-bindings",
        _ => panic!("test fixture must use a known Phase 4A target"),
    };
    let runtime_result = r#"{"schemaVersion":"jacques-phase-4a-runtime-result/v1","target":"react-vite","runId":"cccccccccccccccccccccccccccccccc","outcome":"passed"}"#;
    let runtime_receipt = serde_json::json!({
        "result": serde_json::from_str::<serde_json::Value>(runtime_result)
            .expect("runtime result fixture parses"),
        "resultTranscriptSha256": jacques_core::content_digest(
            format!("JACQUES_PHASE_4A_RUNTIME_RESULT {runtime_result}").as_bytes(),
        ),
        "hostPlatform": "darwin",
    });
    serde_json::to_string(&serde_json::json!({
        "schemaVersion": "jacques-phase-4a-receipt/v1",
        "kind": "jacques-phase-4a-receipt",
        "target": target,
        "adapter": {"id": adapter_id, "version": "0.1.0"},
        "surface": runtime_kind,
        "fixture": {
            "id": target,
            "root": root,
            "inputDigest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        },
        "execution": {
            "commandId": "phase-4a.receipt.react-vite.v1",
            "command": "bash scripts/validate-react-vite-ssr-fixture.sh",
            "runner": runtime_evidence,
            "runnerSha256": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "hostProfile": "vite",
            "runtimeEvidence": runtime_receipt,
        },
        "commonContract": {
            "controlled-toggle-input-retention": {"status": "passed"},
            "css-modules-frame": {"status": "passed"},
            "keyboard-accessible-control": {"status": "passed"},
            "keyboard-enter": {"status": "passed"},
            "keyboard-space": {"status": "passed"},
            "semantic-token-variant-state": {"status": "passed"},
            "child-slot-event": {"status": "passed"},
        },
        "keyboardCapability": "supported",
        "platformCapabilities": {"darwin": "supported", "linux": "supported", "win32": "unsupported"},
        "targetResult": {"status": "passed", "verifier": "scripts/validate-react-vite-ssr-fixture.sh"},
        "explicitDeviations": [],
        "outcome": "passed",
    }))
    .expect("Phase 4A receipt fixture serializes")
}

fn semantic_projection_workspace(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/semantic-runtime-projection/v1");
    fs::create_dir_all(&root).expect("semantic projection workspace should create");
    for relative_path in [
        "DESIGN.md",
        "brand-snapshot.yaml",
        "presentation-registry.yaml",
        "jacques.yaml",
    ] {
        fs::copy(fixture.join(relative_path), root.join(relative_path))
            .expect("semantic projection fixture source should copy");
    }
    root
}

fn stage_semantic_projection_lock(root: &Path) {
    let workspace = root.to_str().expect("temporary path should be UTF-8");
    let generated = run_cli(&["lock", "generate", "--workspace", workspace]);
    assert!(generated.status.success(), "{generated:?}");
    fs::write(root.join("jacques.lock.json"), generated.stdout)
        .expect("semantic projection lockfile should stage");
}

fn assert_asset_usage_error(root: &Path, arguments: &[&str], expected: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .current_dir(root)
        .output()
        .expect("asset usage command should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("stderr should be UTF-8");
    assert!(stderr.contains(expected), "{stderr}");
    assert!(!stderr.contains('\u{001b}'));
}

fn assert_mcp_source_usage_error(root: &Path, arguments: &[&str], expected: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .current_dir(root)
        .output()
        .expect("MCP source usage command should execute");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("stderr should be UTF-8");
    assert!(stderr.contains(expected), "{stderr}");
    assert!(!stderr.contains('\u{001b}'));
}

fn layered_design_workspace(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/layered-design");
    fs::create_dir_all(root.join("design")).unwrap();
    fs::create_dir_all(root.join("apps/web")).unwrap();
    for relative in [
        "jacques.yaml",
        "DESIGN.md",
        "design/shared.md",
        "apps/web/DESIGN.md",
    ] {
        fs::copy(fixture.join(relative), root.join(relative)).unwrap();
    }
    root
}

fn assert_flatten_public_unavailable(root: &std::path::Path) {
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "design",
            "contract",
            "flatten",
            "--workspace",
            root.to_str().unwrap(),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("flatten command should execute");
    assert!(!output.status.success());
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["classification"], "unavailable");
    assert!(value["source"].is_null());
    assert!(value["outputDigest"].is_null());
    assert_eq!(value["layers"].as_array().map(Vec::len), Some(0));
}

fn has_terminal_control(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .any(|byte| *byte == 0x1b || (*byte < 0x20 && *byte != b'\n'))
}

fn review_bound_change_workspace(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    fs::create_dir_all(&root).expect("workspace root should create");
    for relative in ["jacques.yaml", "DESIGN.md", "presentation-registry.yaml"] {
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/minimal")
                .join(relative),
            root.join(relative),
        )
        .expect("minimal workspace file should copy");
    }
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/minimal/ui-change-packet-strategy-results.yaml"),
        root.join("ui-change-packet.yaml"),
    )
    .expect("change packet should copy");
    root
}

fn write_review_evidence_for_plan(root: &std::path::Path, plan_path: &str, verdict: &str) {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let review = root.join("review/strategy-results");
    fs::create_dir_all(&review).expect("review material directory should create");
    for name in [
        "code.diff",
        "presentation.diff",
        "component-contract.diff",
        "before-wide.png",
        "after-wide.png",
        "wide.diff.png",
        "accessibility.md",
        "overflow.md",
        "content-quality.md",
        "responsive.md",
        "consumer-impact.md",
        "novice-audit.md",
    ] {
        fs::copy(
            fixture.join("review/strategy-results").join(name),
            review.join(name),
        )
        .expect("review material should copy");
    }
    let bundle = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml")
        .replace(
            "fixtures/minimal/ui-change-packet-strategy-results.yaml",
            "ui-change-packet.yaml",
        )
        .replace("docs/BUILD-PLAN.md", plan_path)
        .replace("status: pending", &format!("status: {verdict}"));
    fs::write(root.join("review-bundle.yaml"), &bundle).expect("review bundle should write");
    let bundle_digest = sha256_hex(bundle.as_bytes());
    let packet_digest =
        sha256_hex(&fs::read(root.join("ui-change-packet.yaml")).expect("packet should read"));
    let plan_digest = sha256_hex(&fs::read(root.join(plan_path)).expect("plan should read"));
    let checked_in_plan_digest = sha256_hex(include_bytes!("../../../docs/BUILD-PLAN.md"));
    let evidence = include_str!("../../../fixtures/minimal/review-evidence-strategy-results.yaml")
        .replace(
            "fixtures/minimal/review-bundle-strategy-results.yaml",
            "review-bundle.yaml",
        )
        .replace(
            "432dc504da98ab2444fe40838069909d83b043c437605b22f0081a1787816830",
            &bundle_digest,
        )
        .replace(
            "fixtures/minimal/ui-change-packet-strategy-results.yaml",
            "ui-change-packet.yaml",
        )
        .replace(
            "475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c",
            &packet_digest,
        )
        .replace("docs/BUILD-PLAN.md", plan_path)
        .replace(&checked_in_plan_digest, &plan_digest);
    fs::write(root.join("review-evidence.yaml"), evidence).expect("review evidence should write");
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn react_vite_fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/react-vite-bindings")
}

fn react_vite_workspace(label: &str) -> PathBuf {
    react_vite_workspace_at(label, "apps/web", "apps/web/src")
}

fn root_react_vite_workspace(label: &str) -> PathBuf {
    react_vite_workspace_at(label, ".", "src")
}

fn react_vite_workspace_at(label: &str, surface_path: &str, generated_root: &str) -> PathBuf {
    let root = temporary_directory(label);
    let surface = root.join(surface_path);
    fs::create_dir_all(surface.join("src")).expect("React surface should create");
    fs::write(
        root.join("jacques.yaml"),
        format!(
            r#"schemaVersion: "1.0"
kind: jacques-manifest
id: react-vite-bindings-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: {surface_path}
    adapter:
      id: jacques/react
      version: 0.1.0
    capabilityProfile: web-default
generated:
  - path: {generated_root}
    owner: web
"#,
        ),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml"),
    )
    .expect("registry should write");

    let fixture = react_vite_fixture_root();
    for relative_path in [
        "package.json",
        "index.html",
        "src/main.jsx",
        "src/App.jsx",
        "src/App.module.css",
        "src/BehaviorFrame.jsx",
        "src/BehaviorFrame.module.css",
    ] {
        let destination = surface.join(relative_path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).expect("fixture parent should create");
        }
        fs::copy(fixture.join(relative_path), destination).expect("fixture source should copy");
    }
    root
}

fn next_bindings_workspace(label: &str) -> PathBuf {
    let root = temporary_directory(label);
    let surface = root.join("apps/web");
    fs::create_dir_all(surface.join("app")).expect("app directory");
    fs::write(
        root.join("jacques.yaml"),
        r#"schemaVersion: "1.0"
kind: jacques-manifest
id: next-bindings-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: apps/web
    adapter:
      id: jacques/react
      version: 0.1.0
    capabilityProfile: web-default
generated:
  - path: apps/web/app
    owner: web
"#,
    )
    .expect("manifest");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml"),
    )
    .expect("registry");
    fs::write(
        surface.join("package.json"),
        r#"{"dependencies":{"next":"15","react":"19"}}"#,
    )
    .expect("package");
    fs::write(
        surface.join("app/layout.tsx"),
        "import './jacques.presentation.generated.css';\nexport default function RootLayout() {}\n",
    )
    .expect("layout");
    root
}

fn vue_vite_fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vue-css-modules")
}

fn vue_vite_workspace(label: &str) -> PathBuf {
    vue_vite_workspace_at(label, "apps/web", "apps/web/src")
}

fn root_vue_vite_workspace(label: &str) -> PathBuf {
    vue_vite_workspace_at(label, ".", "src")
}

fn vue_vite_workspace_at(label: &str, surface_path: &str, generated_root: &str) -> PathBuf {
    let root = temporary_directory(label);
    let surface = root.join(surface_path);
    fs::create_dir_all(surface.join("src/components")).expect("Vue surface should create");
    fs::write(
        root.join("jacques.yaml"),
        format!(
            r#"schemaVersion: "1.0"
kind: jacques-manifest
id: vue-vite-bindings-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: {surface_path}
    adapter:
      id: jacques/vue
      version: 0.1.0
    capabilityProfile: web-default
generated:
  - path: {generated_root}
    owner: web
"#,
        ),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml"),
    )
    .expect("registry should write");

    let fixture = vue_vite_fixture_root();
    for relative_path in [
        "package.json",
        "index.html",
        "vite.config.ts",
        "src/main.ts",
        "src/App.vue",
        "src/components/AccountSummary.vue",
        "src/components/AccountSummary.module.css",
        "src/components/BehaviorFrame.vue",
        "src/components/BehaviorFrame.module.css",
    ] {
        let destination = surface.join(relative_path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).expect("fixture parent should create");
        }
        fs::copy(fixture.join(relative_path), destination).expect("fixture source should copy");
    }
    root
}

#[derive(Clone, Copy)]
enum WebBindingsFixture {
    Solid,
    Svelte,
}

impl WebBindingsFixture {
    const fn command_target(self) -> &'static str {
        match self {
            Self::Solid => "solid-bindings",
            Self::Svelte => "svelte-bindings",
        }
    }

    const fn adapter_id(self) -> &'static str {
        match self {
            Self::Solid => "jacques/solid",
            Self::Svelte => "jacques/svelte",
        }
    }

    const fn framework_dependency(self) -> &'static str {
        match self {
            Self::Solid => "solid-js",
            Self::Svelte => "svelte",
        }
    }

    const fn validation_schema(self) -> &'static str {
        match self {
            Self::Solid => "jacques-solid-bindings-validation/v1",
            Self::Svelte => "jacques-svelte-bindings-validation/v1",
        }
    }

    const fn primary_entry(self) -> &'static str {
        match self {
            Self::Solid => "src/main.tsx",
            Self::Svelte => "src/main.ts",
        }
    }

    const fn alternate_entry(self) -> &'static str {
        match self {
            Self::Solid => "src/main.jsx",
            Self::Svelte => "src/main.js",
        }
    }

    const fn fixture_root(self) -> &'static str {
        match self {
            Self::Solid => "../../fixtures/solid-css-modules",
            Self::Svelte => "../../fixtures/svelte-css-modules",
        }
    }

    const fn copied_files(self) -> &'static [&'static str] {
        match self {
            Self::Solid => &[
                "package.json",
                "index.html",
                "vite.config.ts",
                "src/main.tsx",
                "src/App.tsx",
                "src/components/AccountSummary.tsx",
                "src/components/AccountSummary.module.css",
                "src/components/BehaviorBoundary.tsx",
            ],
            Self::Svelte => &[
                "package.json",
                "index.html",
                "vite.config.ts",
                "src/main.ts",
                "src/App.svelte",
                "src/lib/AccountSummary.svelte",
                "src/lib/AccountSummary.module.css",
                "src/lib/BehaviorBoundary.svelte",
            ],
        }
    }

    const fn input_paths(self) -> &'static [&'static str] {
        match self {
            Self::Solid => &[
                "apps/web/package.json",
                "apps/web/src/main.jsx",
                "apps/web/src/main.tsx",
                "apps/web/vite.config.js",
                "apps/web/vite.config.ts",
            ],
            Self::Svelte => &[
                "apps/web/package.json",
                "apps/web/src/main.js",
                "apps/web/src/main.ts",
                "apps/web/vite.config.js",
                "apps/web/vite.config.ts",
            ],
        }
    }

    const fn input_state_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Solid | Self::Svelte => &["digest", "absent", "digest", "absent", "digest"],
        }
    }
}

fn executable_web_fixture_root(kind: WebBindingsFixture) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(kind.fixture_root())
}

fn executable_web_vite_workspace(kind: WebBindingsFixture, label: &str) -> PathBuf {
    executable_web_vite_workspace_at(kind, label, "apps/web", "apps/web/src")
}

fn root_executable_web_vite_workspace(kind: WebBindingsFixture, label: &str) -> PathBuf {
    executable_web_vite_workspace_at(kind, label, ".", "src")
}

fn executable_web_vite_workspace_at(
    kind: WebBindingsFixture,
    label: &str,
    surface_path: &str,
    generated_root: &str,
) -> PathBuf {
    let root = temporary_directory(label);
    let surface = root.join(surface_path);
    fs::create_dir_all(surface.join("src")).expect("web surface should create");
    fs::write(
        root.join("jacques.yaml"),
        format!(
            r#"schemaVersion: "1.0"
kind: jacques-manifest
id: executable-web-vite-bindings-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: {surface_path}
    adapter:
      id: {}
      version: 0.1.0
    capabilityProfile: web-default
generated:
  - path: {generated_root}
    owner: web
"#,
            kind.adapter_id(),
        ),
    )
    .expect("manifest should write");
    fs::write(
        root.join("DESIGN.md"),
        include_str!("../../../fixtures/minimal/DESIGN.md"),
    )
    .expect("design document should write");
    fs::write(
        root.join("presentation-registry.yaml"),
        include_str!("../../../design/presentation/registry.yaml"),
    )
    .expect("registry should write");

    let fixture = executable_web_fixture_root(kind);
    for relative_path in kind.copied_files() {
        let destination = surface.join(relative_path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).expect("fixture parent should create");
        }
        fs::copy(fixture.join(relative_path), destination).expect("fixture source should copy");
    }
    root
}

#[allow(clippy::too_many_lines)]
fn assert_executable_web_bindings_flow(kind: WebBindingsFixture) {
    let root =
        executable_web_vite_workspace(kind, &format!("{}-bindings-flow", kind.command_target()));
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let expected_css = fs::read_to_string(
        executable_web_fixture_root(kind).join("src/jacques.presentation.generated.css"),
    )
    .expect("checked-in generated fixture should read");

    let arguments = [
        "generate",
        kind.command_target(),
        "plan",
        "--workspace",
        workspace,
        "--surface",
        "web",
        "--json",
    ];
    let first = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    let second = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args(arguments)
        .output()
        .expect("jacques binary should execute");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        first.stdout, second.stdout,
        "planning should be deterministic"
    );
    assert!(
        !target.exists(),
        "planning must not write the generated target"
    );

    let plan: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("plan should be JSON");
    assert_eq!(
        plan["schemaVersion"],
        "jacques-generated-presentation-bindings-plan/v3"
    );
    assert_eq!(
        plan["targetPath"],
        "apps/web/src/jacques.presentation.generated.css"
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["path"].as_str().expect("input path"))
            .collect::<Vec<_>>(),
        kind.input_paths(),
    );
    assert_eq!(
        plan["inputs"]
            .as_array()
            .expect("plan inputs should be an array")
            .iter()
            .map(|input| input["state"]["kind"].as_str().expect("input state"))
            .collect::<Vec<_>>(),
        kind.input_state_kinds(),
    );
    assert_eq!(plan["before"]["kind"], "absent");
    let plan_path = root.join("bindings-plan.json");
    fs::write(&plan_path, &first.stdout).expect("plan should write");

    let apply = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(
        apply.status.success(),
        "{}",
        String::from_utf8_lossy(&apply.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&apply.stdout).expect("apply JSON")["outcome"],
        "changed"
    );
    assert_eq!(
        fs::read_to_string(&target).expect("generated CSS should read"),
        expected_css
    );

    let validation = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "validate",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(
        validation.status.success(),
        "{}",
        String::from_utf8_lossy(&validation.stderr)
    );
    let validation: serde_json::Value =
        serde_json::from_slice(&validation.stdout).expect("validation JSON");
    assert_eq!(validation["schemaVersion"], kind.validation_schema());
    assert_eq!(validation["valid"], true);

    let repeated = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(
        repeated.status.success(),
        "{}",
        String::from_utf8_lossy(&repeated.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&repeated.stdout).expect("repeat JSON")["outcome"],
        "unchanged"
    );
    let _ = fs::remove_dir_all(&root);
}

fn assert_executable_web_bindings_drift(kind: WebBindingsFixture) {
    let root = executable_web_vite_workspace(kind, &format!("{}-drift", kind.command_target()));
    let workspace = root.to_str().expect("temporary path is UTF-8");
    let target = root.join("apps/web/src/jacques.presentation.generated.css");
    let plan_path = root.join("bindings-plan.json");
    let plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            workspace,
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    fs::write(&plan_path, &plan.stdout).expect("plan should write");

    let entry = root.join("apps/web").join(kind.primary_entry());
    fs::write(&entry, "export {};\n").expect("entry should drift");
    let stale_input = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_input.status.success());
    assert!(String::from_utf8_lossy(&stale_input.stderr).contains("JACQUES-WEB-109"));
    assert!(!target.exists(), "stale input must not create the target");

    fs::copy(
        executable_web_fixture_root(kind).join(kind.primary_entry()),
        &entry,
    )
    .expect("entry should restore");
    let alternate = root.join("apps/web").join(kind.alternate_entry());
    fs::write(&alternate, "export {};\n").expect("alternate entry should appear");
    let stale_alternate = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_alternate.status.success());
    assert!(String::from_utf8_lossy(&stale_alternate.stderr).contains("JACQUES-WEB-108"));
    assert!(
        !target.exists(),
        "an alternate entry must not create the target"
    );
    fs::remove_file(&alternate).expect("alternate entry should remove");
    fs::write(&target, "/* human-owned content */\n").expect("target should drift");
    let stale_target = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "apply",
            "--workspace",
            workspace,
            "--plan-file",
            plan_path.to_str().expect("temporary path is UTF-8"),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!stale_target.status.success());
    assert!(String::from_utf8_lossy(&stale_target.stderr).contains("target precondition"));
    assert_eq!(
        fs::read_to_string(&target).expect("target should read"),
        "/* human-owned content */\n"
    );
    let _ = fs::remove_dir_all(&root);
}

fn assert_executable_web_bindings_root_and_version(kind: WebBindingsFixture) {
    let root = root_executable_web_vite_workspace(kind, &format!("root-{}", kind.command_target()));
    let root_plan = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
            "--json",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(
        root_plan.status.success(),
        "{}",
        String::from_utf8_lossy(&root_plan.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&root_plan.stdout).expect("root plan JSON")["targetPath"],
        "src/jacques.presentation.generated.css"
    );

    let mismatched =
        executable_web_vite_workspace(kind, &format!("{}-version-mismatch", kind.command_target()));
    let manifest_path = mismatched.join("jacques.yaml");
    let manifest = fs::read_to_string(&manifest_path).expect("manifest should read");
    fs::write(
        &manifest_path,
        manifest.replace(
            "      version: 0.1.0\n    capabilityProfile",
            "      version: ^9.0\n    capabilityProfile",
        ),
    )
    .expect("manifest should change");
    let mismatch = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            mismatched.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("requires adapter version '^9.0'"));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&mismatched);
}

fn assert_executable_web_bindings_entry_errors(kind: WebBindingsFixture) {
    let missing =
        executable_web_vite_workspace(kind, &format!("{}-missing-entry", kind.command_target()));
    fs::remove_file(missing.join("apps/web").join(kind.primary_entry()))
        .expect("entry should remove");
    let missing_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            missing.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!missing_output.status.success());
    assert!(String::from_utf8_lossy(&missing_output.stderr).contains("JACQUES-WEB-004"));
    assert!(
        !missing
            .join("apps/web/src/jacques.presentation.generated.css")
            .exists()
    );

    let ambiguous =
        executable_web_vite_workspace(kind, &format!("{}-ambiguous-entry", kind.command_target()));
    fs::write(
        ambiguous.join("apps/web").join(kind.alternate_entry()),
        "export {};\n",
    )
    .expect("alternate entry should write");
    let ambiguous_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            ambiguous.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!ambiguous_output.status.success());
    assert!(String::from_utf8_lossy(&ambiguous_output.stderr).contains("JACQUES-WEB-108"));
    assert!(
        !ambiguous
            .join("apps/web/src/jacques.presentation.generated.css")
            .exists()
    );
    let _ = fs::remove_dir_all(&missing);
    let _ = fs::remove_dir_all(&ambiguous);
}

fn assert_executable_web_bindings_invalid_dependency_values(kind: WebBindingsFixture) {
    for (label, value) in [("object", "{}"), ("boolean", "true"), ("empty", "\"\"")] {
        let root = executable_web_vite_workspace(
            kind,
            &format!("{}-invalid-dependency-{label}", kind.command_target()),
        );
        fs::write(
            root.join("apps/web/package.json"),
            format!(
                r#"{{"dependencies":{{"{}":{value}}},"devDependencies":{{"vite":"1"}}}}"#,
                kind.framework_dependency(),
            ),
        )
        .expect("package should write");
        let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
            .args([
                "generate",
                kind.command_target(),
                "plan",
                "--workspace",
                root.to_str().expect("temporary path is UTF-8"),
                "--surface",
                "web",
            ])
            .output()
            .expect("jacques binary should execute");
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("JACQUES-WEB-002"));
        assert!(
            !root
                .join("apps/web/src/jacques.presentation.generated.css")
                .exists(),
            "invalid {label} dependency evidence must not create the generated target"
        );
        let _ = fs::remove_dir_all(&root);
    }
}

fn assert_executable_web_bindings_missing_vite_evidence(kind: WebBindingsFixture) {
    let root = executable_web_vite_workspace(
        kind,
        &format!("{}-missing-vite-evidence", kind.command_target()),
    );
    fs::remove_file(root.join("apps/web/vite.config.ts"))
        .expect("Vite configuration should remove");
    fs::write(
        root.join("apps/web/package.json"),
        format!(
            r#"{{"dependencies":{{"{}":"1.0.0"}}}}"#,
            kind.framework_dependency(),
        ),
    )
    .expect("package should write");
    let output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "generate",
            kind.command_target(),
            "plan",
            "--workspace",
            root.to_str().expect("temporary path is UTF-8"),
            "--surface",
            "web",
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("JACQUES-WEB-106"));
    assert!(
        !root
            .join("apps/web/src/jacques.presentation.generated.css")
            .exists(),
        "missing Vite evidence must not create the generated target"
    );
    let _ = fs::remove_dir_all(&root);
}
