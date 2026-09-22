use std::fs;

use jacques_adapter_api::{ResolvedPresentationInput, ResolvedPresentationValue};
use jacques_adapter_web::{
    ArtifactPurpose, Framework, WorkspaceSnapshot, descriptor, plan, plan_vite_dev_bridge,
    plan_vite_presentation_bindings, project_resolved_presentation_bindings,
};
use jacques_core::validate_presentation_registry_yaml;

fn registry() -> jacques_core::PresentationRegistry {
    validate_presentation_registry_yaml("schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: f\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n  - id: color.text\n    type: color\n    values:\n      light: '#102030'\n").registry.expect("registry")
}
fn registry_with_variables(variables: &str) -> jacques_core::PresentationRegistry {
    validate_presentation_registry_yaml(&format!(
        "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: f\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n{variables}"
    ))
    .registry
    .expect("registry")
}
fn resolved_input(profile: &str, mode: &str) -> ResolvedPresentationInput {
    ResolvedPresentationInput::new(
        "web",
        profile,
        mode,
        vec![
            ResolvedPresentationValue {
                variable_id: "color-text".to_owned(),
                value: "#102030".to_owned(),
            },
            ResolvedPresentationValue {
                variable_id: "space-md".to_owned(),
                value: "16px".to_owned(),
            },
        ],
    )
    .expect("resolved input")
}

#[test]
fn resolved_projection_is_deterministic_equivalent_and_receipt_bound() {
    let input = resolved_input("desktop", "dark");
    let vue = project_resolved_presentation_bindings(Framework::Vue, &input).expect("Vue");
    let solid = project_resolved_presentation_bindings(Framework::Solid, &input).expect("Solid");
    let svelte = project_resolved_presentation_bindings(Framework::Svelte, &input).expect("Svelte");
    assert_eq!(
        vue,
        project_resolved_presentation_bindings(Framework::Vue, &input).expect("repeat")
    );
    for artifact in [&vue, &solid, &svelte] {
        assert!(
            artifact
                .contents
                .contains("schemaVersion: jacques-presentation-resolution/v1")
        );
        assert!(artifact.contents.contains("surfaceId: web"));
        assert!(artifact.contents.contains("capabilityProfileId: desktop"));
        assert!(artifact.contents.contains("modeId: dark"));
        assert!(artifact.contents.contains(&format!(
            "resolvedInputSha256: {}",
            input.receipt().expect("receipt").sha256
        )));
        assert!(artifact.contents.contains("--jacques-color-text: #102030;"));
        assert!(artifact.contents.contains("--jacques-space-md: 16px;"));
    }

    let changed =
        project_resolved_presentation_bindings(Framework::Vue, &resolved_input("compact", "light"))
            .expect("changed");
    assert_ne!(vue.sha256, changed.sha256);
    assert!(changed.contents.contains("capabilityProfileId: compact"));
    assert!(changed.contents.contains("modeId: light"));
}

#[test]
fn resolved_projection_revalidates_public_input_at_the_boundary() {
    let mut input = resolved_input("desktop", "dark");
    input.values[0].value.clear();
    let error =
        project_resolved_presentation_bindings(Framework::Vue, &input).expect_err("invalid input");
    assert_eq!(error.code, "JACQUES-WEB-001");
}

#[test]
fn resolved_projection_rejects_normalized_css_identifier_collisions() {
    let input = ResolvedPresentationInput::new(
        "web",
        "desktop",
        "dark",
        vec![
            ResolvedPresentationValue {
                variable_id: "color.text".to_owned(),
                value: "#102030".to_owned(),
            },
            ResolvedPresentationValue {
                variable_id: "color_text".to_owned(),
                value: "#405060".to_owned(),
            },
        ],
    )
    .expect("semantic identifiers are valid");
    assert_eq!(
        project_resolved_presentation_bindings(Framework::Vue, &input)
            .expect_err("collision")
            .code,
        "JACQUES-WEB-006"
    );
}
fn snapshot(framework: Framework) -> WorkspaceSnapshot {
    let (dep, version, extension, body) = match framework {
        Framework::Vue => (
            "vue",
            "^3.5.13",
            "vue",
            "<script>import styles from './Account.module.css';</script>",
        ),
        Framework::Solid => (
            "solid-js",
            "1",
            "tsx",
            "import styles from './Account.module.css';\nexport function Account() { return <div class={styles.x}/>; }",
        ),
        Framework::Svelte => (
            "svelte",
            "1",
            "svelte",
            "<script>import styles from './Account.module.css';</script>",
        ),
    };
    WorkspaceSnapshot::new([
        (
            String::from("package.json"),
            format!(r#"{{"dependencies":{{"{dep}":"{version}","vite":"1"}}}}"#),
        ),
        (
            "src/main.ts".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
        (format!("src/components/Account.{extension}"), body.into()),
        ("src/components/Account.module.css".into(), ".x {}".into()),
    ])
    .expect("snapshot")
}
#[test]
fn deterministic_plans_and_idempotence() {
    for f in [Framework::Vue, Framework::Solid, Framework::Svelte] {
        let s = snapshot(f);
        let a = plan(&s, f, &registry()).expect("plan");
        assert_eq!(a, plan(&s, f, &registry()).expect("repeat"));
        assert_eq!(a.components.len(), 1);
        assert!(!a.is_installation_idempotent(&s));
        let mut files = s
            .paths()
            .map(|p| (p.as_str().into(), s.get(p.as_str()).expect("file").into()))
            .collect::<Vec<_>>();
        files.extend(
            a.artifacts
                .iter()
                .map(|x| (x.path.as_str().into(), x.contents.clone())),
        );
        let installed = WorkspaceSnapshot::new(files).expect("installed");
        assert!(
            plan(&installed, f, &registry())
                .expect("replan")
                .is_installation_idempotent(&installed)
        );
        jacques_adapter_api::validate_descriptor(&descriptor(f)).expect("descriptor");
    }
}
#[test]
fn refuses_unsupported_and_finds_boundaries_and_staleness() {
    let s = WorkspaceSnapshot::new([
        ("package.json".into(), "{}".into()),
        ("src/App.vue".into(), String::new()),
    ])
    .expect("safe");
    assert_eq!(
        jacques_adapter_web::detect(&s, Framework::Vue)
            .expect_err("unsupported")
            .code,
        "JACQUES-WEB-002"
    );
    assert!(WorkspaceSnapshot::new([("../escape".into(), String::new())]).is_err());
    let bad=WorkspaceSnapshot::new([("package.json".into(),r#"{"dependencies":{"vue":"^3.5.13"}}"#.into()),("src/Bad.vue".into(),"<script>import '@ark-ui/vue'; import './Bad.css'; import './jacques.presentation.generated.css';</script>".into()),("src/Bad.css".into(),String::new()),("src/jacques.presentation.generated.css".into(),"stale".into())]).expect("safe");
    let output = plan(&bad, Framework::Vue, &registry()).expect("plan");
    let codes = output
        .validation
        .diagnostics()
        .iter()
        .map(|d| d.code.as_str())
        .collect::<Vec<_>>();
    for code in [
        "JACQUES-WEB-101",
        "JACQUES-WEB-102",
        "JACQUES-WEB-103",
        "JACQUES-WEB-105",
    ] {
        assert!(codes.contains(&code), "missing {code}");
    }
}

#[test]
fn serializes_unsafe_values_and_rejects_css_identifier_collisions() {
    let s = snapshot(Framework::Vue);
    let unsafe_registry = registry_with_variables(
        "  - id: color.text\n    type: color\n    values:\n      light: 'red; body { display: none }'\n",
    );
    let output = plan(&s, Framework::Vue, &unsafe_registry).expect("plan");
    let bindings = output
        .artifacts
        .iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::PresentationBindings)
        .expect("bindings");
    assert!(
        bindings
            .contents
            .contains("red\\3b  body \\7b  display: none \\7d ")
    );
    assert!(!bindings.contents.contains("red; body {"));

    let collision = registry_with_variables(
        "  - id: color.text\n    type: color\n    values:\n      light: '#102030'\n  - id: color-text\n    type: color\n    values:\n      light: '#405060'\n",
    );
    assert_eq!(
        plan(&s, Framework::Vue, &collision)
            .expect_err("collision")
            .code,
        "JACQUES-WEB-006"
    );
}

#[test]
fn descriptor_declares_only_static_plan_work_and_real_read_roots() {
    let descriptor = descriptor(Framework::Vue);
    assert!(
        !descriptor
            .capabilities
            .contains(&jacques_adapter_api::AdapterCapability::Inspect)
    );
    assert!(
        !descriptor
            .capabilities
            .contains(&jacques_adapter_api::AdapterCapability::InstallDevBridge)
    );
    assert_eq!(
        descriptor
            .paths
            .read
            .iter()
            .map(jacques_adapter_api::WorkspacePath::as_str)
            .collect::<Vec<_>>(),
        ["package.json", "src", "vite.config.js", "vite.config.ts"]
    );
}

#[test]
fn solid_excludes_quoted_arrow_constants_but_keeps_explicit_arrow_components() {
    let source = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"solid-js":"1"}}"#.into(),
        ),
        (
            "src/Components.tsx".into(),
            "export const Quoted = '=>';\nexport const Metadata = factory('=>');\nexport const Wrapped = factory(() => <section />);\nexport const Card = (\n  props,\n) => <section {...props} />;".into(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan(&source, Framework::Solid, &registry())
            .expect("plan")
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect::<Vec<_>>(),
        ["Card"]
    );
}

#[test]
fn vite_binding_plan_supports_framework_specific_entries_and_requires_css_import() {
    for (framework, entry_path, label) in [
        (Framework::Vue, "src/main.ts", "Vue"),
        (Framework::Solid, "src/main.tsx", "Solid"),
        (Framework::Svelte, "src/main.ts", "Svelte"),
    ] {
        let base = snapshot(framework);
        let mut files = base
            .paths()
            .map(|path| {
                (
                    path.as_str().to_owned(),
                    base.get(path.as_str()).expect("file").to_owned(),
                )
            })
            .collect::<Vec<_>>();
        files.retain(|(path, _)| path != "src/main.ts");
        files.push((
            entry_path.to_owned(),
            "import './jacques.presentation.generated.css';".into(),
        ));
        let source = WorkspaceSnapshot::new(files).expect("snapshot");
        let artifact = plan_vite_presentation_bindings(&source, framework, &registry())
            .expect("framework/Vite bindings should plan");
        assert_eq!(
            artifact.path.as_str(),
            "src/jacques.presentation.generated.css"
        );
        assert_eq!(artifact.purpose, ArtifactPurpose::PresentationBindings);
        assert!(
            artifact
                .contents
                .starts_with(&format!("/* Generated by JACQUES {label} adapter."))
        );

        let missing_import = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                match framework {
                    Framework::Vue => r#"{"dependencies":{"vue":"^3.5.13","vite":"1"}}"#,
                    Framework::Solid => r#"{"dependencies":{"solid-js":"1","vite":"1"}}"#,
                    Framework::Svelte => r#"{"dependencies":{"svelte":"1","vite":"1"}}"#,
                }
                .into(),
            ),
            (entry_path.into(), "export {};".into()),
        ])
        .expect("snapshot");
        assert_eq!(
            plan_vite_presentation_bindings(&missing_import, framework, &registry())
                .expect_err("entry import must be explicit")
                .code,
            "JACQUES-WEB-109"
        );
    }
}

#[test]
fn vite_binding_plan_refuses_missing_vite_and_non_unique_framework_entries() {
    for (framework, first_entry, second_entry, dependency) in [
        (
            Framework::Vue,
            "src/main.ts",
            "src/main.js",
            r#""vue":"^3.5.13""#,
        ),
        (
            Framework::Solid,
            "src/main.tsx",
            "src/main.jsx",
            r#""solid-js":"1""#,
        ),
        (
            Framework::Svelte,
            "src/main.ts",
            "src/main.js",
            r#""svelte":"1""#,
        ),
    ] {
        let css_import = "import './jacques.presentation.generated.css';";
        let missing_vite = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                format!(r#"{{"dependencies":{{{dependency}}}}}"#),
            ),
            (first_entry.into(), css_import.into()),
        ])
        .expect("snapshot");
        assert_eq!(
            plan_vite_presentation_bindings(&missing_vite, framework, &registry())
                .expect_err("Vite evidence is required")
                .code,
            "JACQUES-WEB-106"
        );

        let missing_entry = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                format!(r#"{{"dependencies":{{{dependency},"vite":"1"}}}}"#),
            ),
            ("src/App.ts".into(), "export {};".into()),
        ])
        .expect("snapshot");
        assert_eq!(
            plan_vite_presentation_bindings(&missing_entry, framework, &registry())
                .expect_err("a framework entry is required")
                .code,
            "JACQUES-WEB-108"
        );

        let ambiguous_entries = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                format!(r#"{{"dependencies":{{{dependency},"vite":"1"}}}}"#),
            ),
            (first_entry.into(), css_import.into()),
            (second_entry.into(), css_import.into()),
        ])
        .expect("snapshot");
        assert_eq!(
            plan_vite_presentation_bindings(&ambiguous_entries, framework, &registry())
                .expect_err("exactly one framework entry is required")
                .code,
            "JACQUES-WEB-108"
        );
    }
}

#[test]
fn vite_binding_plan_refuses_malformed_solid_and_svelte_dependency_evidence() {
    for (framework, framework_dependency, entry_path) in [
        (Framework::Solid, "solid-js", "src/main.tsx"),
        (Framework::Svelte, "svelte", "src/main.ts"),
    ] {
        for malformed_value in ["null", "{}", "\"\""] {
            let malformed_framework = WorkspaceSnapshot::new([
                (
                    "package.json".into(),
                    format!(
                        r#"{{"dependencies":{{"{framework_dependency}":{malformed_value},"vite":"1"}}}}"#
                    ),
                ),
                (
                    entry_path.into(),
                    "import './jacques.presentation.generated.css';".into(),
                ),
            ])
            .expect("snapshot");
            assert_eq!(
                plan_vite_presentation_bindings(&malformed_framework, framework, &registry())
                    .expect_err("framework dependency must be a nonempty string")
                    .code,
                "JACQUES-WEB-002"
            );

            let malformed_vite = WorkspaceSnapshot::new([
                (
                    "package.json".into(),
                    format!(
                        r#"{{"dependencies":{{"{framework_dependency}":"1","vite":{malformed_value}}}}}"#
                    ),
                ),
                (
                    entry_path.into(),
                    "import './jacques.presentation.generated.css';".into(),
                ),
            ])
            .expect("snapshot");
            assert_eq!(
                plan_vite_presentation_bindings(&malformed_vite, framework, &registry())
                    .expect_err("Vite dependency must be a nonempty string without config evidence")
                    .code,
                "JACQUES-WEB-106"
            );
        }
    }
}

#[test]
fn vite_dev_bridge_is_vue_deterministic_and_read_only() {
    let source = snapshot(Framework::Vue);
    let first = plan_vite_dev_bridge(&source, Framework::Vue, &registry())
        .expect("Vue/Vite bridge should plan");
    let second = plan_vite_dev_bridge(&source, Framework::Vue, &registry())
        .expect("Vue/Vite bridge should be deterministic");
    assert_eq!(first, second);
    assert_eq!(first.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(first.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        first.sha256,
        jacques_core::content_digest(first.contents.as_bytes())
    );

    for required in [
        "jacques-vue-dev-bridge/v1",
        "'jacques/vue'",
        "'0.1.0'",
        "Object.freeze",
        "Object.defineProperty",
        "function inspect",
        "function isKnownBridge",
        "export function installJacquesVueDevBridge(surfaceId: string)",
        "surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot })",
        "\"Account\"",
        "\"jacques-color-text\"",
    ] {
        assert!(first.contents.contains(required), "missing {required}");
    }
    for prohibited in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "localStorage",
        "sessionStorage",
        "postMessage",
        "addEventListener",
        "removeEventListener",
    ] {
        assert!(
            !first.contents.contains(prohibited),
            "bridge must not expose {prohibited}"
        );
    }
    let installer = first
        .contents
        .find("export function installJacquesVueDevBridge")
        .expect("installer");
    let global_write = first
        .contents
        .find("Object.defineProperty")
        .expect("global definition");
    assert!(
        global_write > installer,
        "module import must not install the global"
    );

    let missing_import = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"vue":"^3.5.13","vite":"1"}}"#.into(),
        ),
        ("src/main.ts".into(), "export {};".into()),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&missing_import, Framework::Vue, &registry())
            .expect_err("bridge requires generated CSS import")
            .code,
        "JACQUES-WEB-109"
    );
}

#[test]
fn solid_vite_dev_bridge_is_deterministic_read_only_and_inert_on_import() {
    let source = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"solid-js":"1","vite":"1"}}"#.into(),
        ),
        (
            "src/main.tsx".into(),
            "import './jacques.presentation.generated.css';\nexport {};".into(),
        ),
        (
            "src/components/Account.tsx".into(),
            "export function Account() { return <div />; }".into(),
        ),
    ])
    .expect("snapshot");
    let first = plan_vite_dev_bridge(&source, Framework::Solid, &registry())
        .expect("Solid/Vite bridge should plan");
    assert_eq!(
        first,
        plan_vite_dev_bridge(&source, Framework::Solid, &registry())
            .expect("Solid/Vite bridge should be deterministic")
    );
    assert_eq!(first.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(first.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        first.sha256,
        jacques_core::content_digest(first.contents.as_bytes())
    );
    for required in [
        "jacques-solid-dev-bridge/v1",
        "Object.freeze({ id: 'jacques/solid', version: '0.1.0' } as const)",
        "export function installJacquesSolidDevBridge(surfaceId: string)",
        "__JACQUES_SOLID_DEV_BRIDGE__",
        "surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot })",
        "\"Account\"",
        "\"jacques-color-text\"",
    ] {
        assert!(first.contents.contains(required), "missing {required}");
    }
    for prohibited in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "localStorage",
        "sessionStorage",
        "postMessage",
        "addEventListener",
        "removeEventListener",
    ] {
        assert!(
            !first.contents.contains(prohibited),
            "bridge must not expose {prohibited}"
        );
    }
    let installer = first
        .contents
        .find("export function installJacquesSolidDevBridge")
        .expect("installer");
    let global_write = first
        .contents
        .find("Object.defineProperty")
        .expect("global definition");
    assert!(
        global_write > installer,
        "module import must not install the global"
    );
}

#[test]
fn svelte_vite_dev_bridge_is_deterministic_read_only_and_inert_on_import() {
    let source = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"svelte":"5","vite":"8"}}"#.into(),
        ),
        (
            "src/main.ts".into(),
            "import './jacques.presentation.generated.css';\nexport {};".into(),
        ),
        (
            "src/lib/Account.svelte".into(),
            "<script>export let balance = 0;</script>\n<section>{balance}</section>".into(),
        ),
    ])
    .expect("snapshot");
    let first = plan_vite_dev_bridge(&source, Framework::Svelte, &registry())
        .expect("Svelte/Vite bridge should plan");
    assert_eq!(
        first,
        plan_vite_dev_bridge(&source, Framework::Svelte, &registry())
            .expect("Svelte/Vite bridge should be deterministic")
    );
    assert_eq!(first.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(first.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        first.sha256,
        jacques_core::content_digest(first.contents.as_bytes())
    );
    for required in [
        "jacques-svelte-dev-bridge/v1",
        "Object.freeze({ id: 'jacques/svelte', version: '0.1.0' } as const)",
        "export function installJacquesSvelteDevBridge(surfaceId: string)",
        "__JACQUES_SVELTE_DEV_BRIDGE__",
        "surface: Object.freeze({ id: surfaceId, family: surfaceFamily, host: surfaceHost, root: surfaceRoot })",
        "\"Account\"",
        "\"jacques-color-text\"",
    ] {
        assert!(first.contents.contains(required), "missing {required}");
    }
    for prohibited in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "localStorage",
        "sessionStorage",
        "postMessage",
        "addEventListener",
        "removeEventListener",
    ] {
        assert!(
            !first.contents.contains(prohibited),
            "bridge must not expose {prohibited}"
        );
    }
    let installer = first
        .contents
        .find("export function installJacquesSvelteDevBridge")
        .expect("installer");
    let global_write = first
        .contents
        .find("Object.defineProperty")
        .expect("global definition");
    assert!(
        global_write > installer,
        "module import must not install the global"
    );
}

#[test]
fn solid_vite_dev_bridge_refuses_unsupported_entries_and_surfaces() {
    let missing_css_import = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"solid-js":"1","vite":"1"}}"#.into(),
        ),
        ("src/main.tsx".into(), "export {};".into()),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&missing_css_import, Framework::Solid, &registry())
            .expect_err("bridge requires exact generated CSS import")
            .code,
        "JACQUES-WEB-109"
    );
    let two_entries = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"solid-js":"1","vite":"1"}}"#.into(),
        ),
        (
            "src/main.tsx".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
        (
            "src/main.jsx".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&two_entries, Framework::Solid, &registry())
            .expect_err("exactly one Solid entry is supported")
            .code,
        "JACQUES-WEB-108"
    );
    let non_vite = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"solid-js":"1"}}"#.into(),
        ),
        (
            "src/main.tsx".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&non_vite, Framework::Solid, &registry())
            .expect_err("Vite evidence is required")
            .code,
        "JACQUES-WEB-106"
    );
}

#[test]
fn checked_in_vue_vite_fixture_dev_bridge_matches_the_adapter_projection() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/vue-css-modules"
    );
    let snapshot = WorkspaceSnapshot::new(
        [
            "package.json",
            "vite.config.ts",
            "src/main.ts",
            "src/App.vue",
            "src/components/AccountSummary.vue",
            "src/components/AccountSummary.module.css",
            "src/components/BehaviorFrame.vue",
            "src/components/BehaviorFrame.module.css",
            "src/jacques.presentation.generated.css",
            "src/jacques.dev-bridge.ts",
        ]
        .into_iter()
        .map(|path| {
            (
                path.to_owned(),
                fs::read_to_string(format!("{root}/{path}")).expect("fixture source"),
            )
        }),
    )
    .expect("safe fixture");
    let registry = validate_presentation_registry_yaml(
        &fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../design/presentation/registry.yaml"
        ))
        .expect("registry source"),
    )
    .registry
    .expect("valid registry");

    let artifact =
        plan_vite_dev_bridge(&snapshot, Framework::Vue, &registry).expect("Vue/Vite bridge plan");
    assert_eq!(artifact.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(artifact.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        artifact.contents,
        fs::read_to_string(format!("{root}/src/jacques.dev-bridge.ts"))
            .expect("checked-in Vue dev bridge fixture")
    );
}

#[test]
fn checked_in_solid_vite_fixture_artifacts_match_the_adapter_projection() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/solid-css-modules"
    );
    let snapshot = WorkspaceSnapshot::new(
        [
            "package.json",
            "vite.config.ts",
            "src/main.tsx",
            "src/App.tsx",
            "src/components/AccountSummary.tsx",
            "src/components/AccountSummary.module.css",
            "src/components/BehaviorBoundary.tsx",
            "src/jacques.presentation.generated.css",
            "src/jacques.dev-bridge.ts",
        ]
        .into_iter()
        .map(|path| {
            (
                path.to_owned(),
                fs::read_to_string(format!("{root}/{path}")).expect("fixture source"),
            )
        }),
    )
    .expect("safe fixture");
    let registry = validate_presentation_registry_yaml(
        &fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../design/presentation/registry.yaml"
        ))
        .expect("registry source"),
    )
    .registry
    .expect("valid registry");

    let bindings = plan(&snapshot, Framework::Solid, &registry)
        .expect("Solid plan")
        .artifacts
        .into_iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::PresentationBindings)
        .expect("presentation bindings");
    assert_eq!(
        bindings.contents,
        fs::read_to_string(format!("{root}/src/jacques.presentation.generated.css"))
            .expect("checked-in Solid CSS fixture")
    );

    let bridge = plan_vite_dev_bridge(&snapshot, Framework::Solid, &registry)
        .expect("Solid/Vite bridge plan");
    assert_eq!(bridge.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(bridge.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        bridge.contents,
        fs::read_to_string(format!("{root}/src/jacques.dev-bridge.ts"))
            .expect("checked-in Solid dev bridge fixture")
    );
}

#[test]
fn checked_in_svelte_vite_fixture_artifacts_match_the_adapter_projection() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/svelte-css-modules"
    );
    let snapshot = WorkspaceSnapshot::new(
        [
            "package.json",
            "vite.config.ts",
            "src/main.ts",
            "src/App.svelte",
            "src/lib/AccountSummary.svelte",
            "src/lib/AccountSummary.module.css",
            "src/lib/BehaviorBoundary.svelte",
            "src/jacques.presentation.generated.css",
            "src/jacques.dev-bridge.ts",
        ]
        .into_iter()
        .map(|path| {
            (
                path.to_owned(),
                fs::read_to_string(format!("{root}/{path}")).expect("fixture source"),
            )
        }),
    )
    .expect("safe fixture");
    let registry = validate_presentation_registry_yaml(
        &fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../design/presentation/registry.yaml"
        ))
        .expect("registry source"),
    )
    .registry
    .expect("valid registry");

    let bindings = plan(&snapshot, Framework::Svelte, &registry)
        .expect("Svelte plan")
        .artifacts
        .into_iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::PresentationBindings)
        .expect("presentation bindings");
    assert_eq!(
        bindings.contents,
        fs::read_to_string(format!("{root}/src/jacques.presentation.generated.css"))
            .expect("checked-in Svelte CSS fixture")
    );

    let bridge = plan_vite_dev_bridge(&snapshot, Framework::Svelte, &registry)
        .expect("Svelte/Vite bridge plan");
    assert_eq!(bridge.path.as_str(), "src/jacques.dev-bridge.ts");
    assert_eq!(bridge.purpose, ArtifactPurpose::DevBridge);
    assert_eq!(
        bridge.contents,
        fs::read_to_string(format!("{root}/src/jacques.dev-bridge.ts"))
            .expect("checked-in Svelte dev bridge fixture")
    );
}

#[test]
fn svelte_vite_dev_bridge_requires_direct_vite_a_unique_entry_and_generated_css() {
    let missing_vite = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"svelte":"5"}}"#.into(),
        ),
        (
            "src/main.ts".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&missing_vite, Framework::Svelte, &registry())
            .expect_err("Vite evidence is required")
            .code,
        "JACQUES-WEB-106"
    );

    let two_entries = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"svelte":"5","vite":"8"}}"#.into(),
        ),
        (
            "src/main.ts".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
        (
            "src/main.js".into(),
            "import './jacques.presentation.generated.css';".into(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&two_entries, Framework::Svelte, &registry())
            .expect_err("exactly one Svelte entry is supported")
            .code,
        "JACQUES-WEB-108"
    );

    let missing_css = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            r#"{"dependencies":{"svelte":"5","vite":"8"}}"#.into(),
        ),
        ("src/main.ts".into(), "export {};".into()),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_dev_bridge(&missing_css, Framework::Svelte, &registry())
            .expect_err("generated CSS import is required")
            .code,
        "JACQUES-WEB-109"
    );
}

#[test]
fn vite_binding_plan_refuses_non_vue_3_requirements() {
    for requirement in ["^2.7.16", ">=3.0.0", "workspace:*"] {
        let source = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                format!(r#"{{"dependencies":{{"vue":"{requirement}","vite":"1"}}}}"#),
            ),
            (
                "src/main.ts".into(),
                "import './jacques.presentation.generated.css';".into(),
            ),
        ])
        .expect("snapshot");
        assert_eq!(
            plan_vite_presentation_bindings(&source, Framework::Vue, &registry())
                .expect_err("only direct Vue 3 requirements are supported")
                .code,
            "JACQUES-WEB-002"
        );
    }

    for requirement in ["^3.5.13", ">=3.0.0, <4.0.0"] {
        let source = WorkspaceSnapshot::new([
            (
                "package.json".into(),
                format!(r#"{{"dependencies":{{"vue":"{requirement}","vite":"1"}}}}"#),
            ),
            (
                "src/main.ts".into(),
                "import './jacques.presentation.generated.css';".into(),
            ),
        ])
        .expect("snapshot");
        plan_vite_presentation_bindings(&source, Framework::Vue, &registry())
            .expect("direct Vue 3 requirement should be supported");
    }
}

#[test]
fn checked_in_vue_vite_fixture_css_matches_the_adapter_projection() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "package.json".into(),
            include_str!("../../../fixtures/vue-css-modules/package.json").into(),
        ),
        (
            "vite.config.ts".into(),
            include_str!("../../../fixtures/vue-css-modules/vite.config.ts").into(),
        ),
        (
            "src/main.ts".into(),
            include_str!("../../../fixtures/vue-css-modules/src/main.ts").into(),
        ),
    ])
    .expect("fixture snapshot");
    let registry = jacques_core::validate_presentation_registry_yaml(include_str!(
        "../../../design/presentation/registry.yaml"
    ))
    .registry
    .expect("registry");
    let artifact = plan_vite_presentation_bindings(&snapshot, Framework::Vue, &registry)
        .expect("fixture bindings should plan");
    assert_eq!(
        artifact.contents,
        include_str!("../../../fixtures/vue-css-modules/src/jacques.presentation.generated.css")
    );
}
