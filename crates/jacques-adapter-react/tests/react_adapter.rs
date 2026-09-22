use std::fs;

use jacques_adapter_api::{ResolvedPresentationInput, ResolvedPresentationValue};
use jacques_adapter_react::{
    CAPTURE_PLAN_PATH, DEV_BRIDGE_PATH, GENERATED_BINDINGS_PATH, ReactBuildSystem,
    WorkspaceSnapshot, descriptor, detect, plan, plan_next_presentation_bindings,
    plan_vite_dev_bridge, plan_vite_presentation_bindings, project_resolved_presentation_bindings,
};
use jacques_core::{content_digest, validate_presentation_registry_yaml};

const CONFORMANCE_DESCRIPTOR: &str =
    include_str!("../../../fixtures/adapter-conformance/v1/react-vite-adapter-descriptor.json");
const CONFORMANCE_REPORT: &str =
    include_str!("../../../fixtures/adapter-conformance/v1/react-vite-report.json");

fn fixture_snapshot() -> WorkspaceSnapshot {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/react-css-modules"
    );
    let paths = [
        "package.json",
        "vite.config.ts",
        "src/main.tsx",
        "src/components/AccountSummary.tsx",
        "src/components/AccountSummary.module.css",
    ];
    WorkspaceSnapshot::new(paths.into_iter().map(|path| {
        (
            path.to_owned(),
            fs::read_to_string(format!("{root}/{path}")).expect("fixture source"),
        )
    }))
    .expect("safe fixture")
}

fn registry() -> jacques_core::PresentationRegistry {
    let source = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: fixture
version: 1.0.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.text
    type: color
    values:
      light: "#102030"
"##;
    validate_presentation_registry_yaml(source)
        .registry
        .expect("valid registry")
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
fn resolved_projection_is_deterministic_and_receipt_bound() {
    let input = resolved_input("desktop", "dark");
    let first = project_resolved_presentation_bindings(&input).expect("projection");
    let second = project_resolved_presentation_bindings(&input).expect("repeat projection");
    assert_eq!(first, second);
    assert_eq!(first.path.as_str(), GENERATED_BINDINGS_PATH);
    assert!(
        first
            .contents
            .contains("schemaVersion: jacques-presentation-resolution/v1")
    );
    assert!(first.contents.contains("surfaceId: web"));
    assert!(first.contents.contains("capabilityProfileId: desktop"));
    assert!(first.contents.contains("modeId: dark"));
    assert!(first.contents.contains(&format!(
        "resolvedInputSha256: {}",
        input.receipt().expect("receipt").sha256
    )));
    assert!(first.contents.contains("--jacques-color-text: #102030;"));
    assert!(first.contents.contains("--jacques-space-md: 16px;"));

    let changed = project_resolved_presentation_bindings(&resolved_input("compact", "light"))
        .expect("changed projection");
    assert_ne!(first.sha256, changed.sha256);
    assert!(changed.contents.contains("capabilityProfileId: compact"));
    assert!(changed.contents.contains("modeId: light"));
}

#[test]
fn resolved_projection_revalidates_public_input_at_the_boundary() {
    let mut input = resolved_input("desktop", "dark");
    input.schema_version = "jacques-presentation-resolution/v2".to_owned();
    let error = project_resolved_presentation_bindings(&input).expect_err("invalid input");
    assert_eq!(error.code, "JACQUES-REACT-001");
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
        project_resolved_presentation_bindings(&input)
            .expect_err("collision")
            .code,
        "JACQUES-REACT-006"
    );
}

#[test]
fn indexes_fixture_and_produces_deterministic_plans() {
    let snapshot = fixture_snapshot();
    let first = plan(&snapshot, &registry()).expect("plan");
    let second = plan(&snapshot, &registry()).expect("repeat plan");
    assert_eq!(first, second);
    assert_eq!(first.detection.build_system, ReactBuildSystem::Vite);
    assert_eq!(first.components.len(), 2); // App and AccountSummary are explicit exports.
    assert!(
        first
            .components
            .iter()
            .any(|component| component.id == "AccountSummary")
    );
    let bindings = first
        .artifacts
        .iter()
        .find(|artifact| artifact.path.as_str() == GENERATED_BINDINGS_PATH)
        .expect("bindings");
    assert!(bindings.contents.contains("--jacques-color-text: #102030;"));
    assert!(
        !first
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.severity == jacques_types::Severity::Error)
    );
    assert!(!first.is_installation_idempotent(&snapshot));
}

#[test]
fn vite_binding_plan_is_deterministic_and_returns_only_the_css_artifact() {
    let snapshot = fixture_snapshot();
    let first = plan_vite_presentation_bindings(&snapshot, &registry()).expect("binding plan");
    let second =
        plan_vite_presentation_bindings(&snapshot, &registry()).expect("repeat binding plan");

    assert_eq!(first, second);
    assert_eq!(first.path.as_str(), GENERATED_BINDINGS_PATH);
    assert_eq!(
        first.purpose,
        jacques_adapter_react::ArtifactPurpose::PresentationBindings
    );
    assert_eq!(
        first.sha256,
        jacques_core::content_digest(first.contents.as_bytes())
    );
    assert!(first.contents.contains("--jacques-color-text: #102030;"));
}

#[test]
fn next_binding_plan_accepts_exact_root_layout_and_targets_app() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"next":"15","react":"19"}}"#.to_owned(),
        ),
        (
            "app/layout.tsx".to_owned(),
            "import './jacques.presentation.generated.css';".to_owned(),
        ),
    ])
    .expect("safe snapshot");
    let artifact = plan_next_presentation_bindings(&snapshot, &registry()).expect("Next plan");
    assert_eq!(
        artifact.path.as_str(),
        "app/jacques.presentation.generated.css"
    );
}

#[test]
fn next_binding_plan_refuses_missing_ambiguous_or_unimported_layout() {
    let package = r#"{"dependencies":{"next":"15","react":"19"}}"#;
    for files in [
        vec![
            ("package.json".to_owned(), package.to_owned()),
            (
                "app/layout.tsx".to_owned(),
                "import './jacques.presentation.generated.css';".to_owned(),
            ),
            (
                "app/layout.js".to_owned(),
                "export default function Layout() {}".to_owned(),
            ),
        ],
        vec![("package.json".to_owned(), package.to_owned())],
        vec![
            ("package.json".to_owned(), package.to_owned()),
            (
                "app/layout.tsx".to_owned(),
                "import './jacques.presentation.generated.css';".to_owned(),
            ),
            (
                "app/layout.jsx".to_owned(),
                "import './jacques.presentation.generated.css';".to_owned(),
            ),
        ],
        vec![
            ("package.json".to_owned(), package.to_owned()),
            (
                "app/layout.tsx".to_owned(),
                "export default function RootLayout() {}".to_owned(),
            ),
        ],
    ] {
        let snapshot = WorkspaceSnapshot::new(files).expect("safe snapshot");
        assert!(plan_next_presentation_bindings(&snapshot, &registry()).is_err());
    }
}

#[test]
fn checked_in_vite_fixture_css_matches_the_adapter_projection() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/react-vite-bindings"
    );
    let snapshot = WorkspaceSnapshot::new(
        [
            "package.json",
            "src/main.jsx",
            "src/App.jsx",
            "src/App.module.css",
            "src/BehaviorFrame.jsx",
            "src/BehaviorFrame.module.css",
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

    let artifact = plan_vite_presentation_bindings(&snapshot, &registry).expect("binding plan");
    assert_eq!(
        artifact.contents,
        fs::read_to_string(format!("{root}/src/jacques.presentation.generated.css"))
            .expect("checked-in CSS fixture")
    );
}

#[test]
fn checked_in_vite_fixture_dev_bridge_matches_the_adapter_projection() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/react-vite-bindings"
    );
    let snapshot = WorkspaceSnapshot::new(
        [
            "package.json",
            "src/main.jsx",
            "src/App.jsx",
            "src/App.module.css",
            "src/BehaviorFrame.jsx",
            "src/BehaviorFrame.module.css",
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

    let artifact = plan_vite_dev_bridge(&snapshot, &registry).expect("bridge plan");
    assert_eq!(artifact.path.as_str(), DEV_BRIDGE_PATH);
    assert_eq!(
        artifact.purpose,
        jacques_adapter_react::ArtifactPurpose::DevBridge
    );
    assert_eq!(
        artifact.contents,
        fs::read_to_string(format!("{root}/src/jacques.dev-bridge.ts"))
            .expect("checked-in dev bridge fixture")
    );
    assert!(
        artifact
            .contents
            .contains("JACQUES_REACT_DEV_BRIDGE_SCHEMA_VERSION = 'jacques-react-dev-bridge/v1'")
    );
    assert!(artifact.contents.contains("Object.freeze"));
    for forbidden in [
        "fetch(",
        "WebSocket",
        "postMessage",
        "localStorage",
        "sessionStorage",
        "addEventListener",
        "setItem(",
    ] {
        assert!(
            !artifact.contents.contains(forbidden),
            "read-model bridge must not contain {forbidden}"
        );
    }
}

#[test]
fn vite_binding_plan_refuses_next_and_generic_react() {
    let next = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"19","next":"15"}}"#.to_owned(),
        ),
        (
            "src/main.tsx".to_owned(),
            "import './jacques.presentation.generated.css';".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_presentation_bindings(&next, &registry())
            .expect_err("Next is unsupported")
            .code,
        "JACQUES-REACT-106"
    );
    assert_eq!(
        plan_vite_dev_bridge(&next, &registry())
            .expect_err("Next bridge is unsupported")
            .code,
        "JACQUES-REACT-106"
    );

    let generic = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"19"}}"#.to_owned(),
        ),
        (
            "src/main.tsx".to_owned(),
            "import './jacques.presentation.generated.css';".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan_vite_presentation_bindings(&generic, &registry())
            .expect_err("generic is unsupported")
            .code,
        "JACQUES-REACT-107"
    );
    assert_eq!(
        plan_vite_dev_bridge(&generic, &registry())
            .expect_err("generic bridge is unsupported")
            .code,
        "JACQUES-REACT-107"
    );
}

#[test]
fn vite_binding_plan_requires_the_explicit_generated_css_entry_import() {
    let fixture = fixture_snapshot();
    let files = fixture
        .paths()
        .map(|path| {
            let contents = if path.as_str() == "src/main.tsx" {
                "import './other.css';\nexport const App = () => null;".to_owned()
            } else {
                fixture.get(path.as_str()).expect("source").to_owned()
            };
            (path.as_str().to_owned(), contents)
        })
        .collect::<Vec<_>>();
    let wrong_import = WorkspaceSnapshot::new(files).expect("snapshot");

    assert_eq!(
        plan_vite_presentation_bindings(&wrong_import, &registry())
            .expect_err("wrong import")
            .code,
        "JACQUES-REACT-109"
    );
}

#[test]
fn installed_artifacts_make_same_plan_idempotent() {
    let snapshot = fixture_snapshot();
    let first = plan(&snapshot, &registry()).expect("plan");
    let mut files = snapshot
        .paths()
        .map(|path| {
            (
                path.as_str().to_owned(),
                snapshot.get(path.as_str()).expect("source").to_owned(),
            )
        })
        .collect::<Vec<_>>();
    files.extend(
        first
            .artifacts
            .iter()
            .map(|artifact| (artifact.path.as_str().to_owned(), artifact.contents.clone())),
    );
    let installed = WorkspaceSnapshot::new(files).expect("installed snapshot");
    assert!(
        plan(&installed, &registry())
            .expect("repeat")
            .is_installation_idempotent(&installed)
    );
}

#[test]
fn rejects_unsupported_and_unsafe_inputs_without_guessing() {
    let missing_react = WorkspaceSnapshot::new([
        ("package.json".to_owned(), "{}".to_owned()),
        (
            "src/App.tsx".to_owned(),
            "export function App() { return null; }".to_owned(),
        ),
    ])
    .expect("safe snapshot");
    assert_eq!(
        detect(&missing_react).expect_err("unsupported").code,
        "JACQUES-REACT-002"
    );
    assert!(WorkspaceSnapshot::new([("../escape.tsx".to_owned(), String::new())]).is_err());
}

#[test]
fn reports_css_and_private_ark_violations() {
    let snapshot = WorkspaceSnapshot::new([
        ("package.json".to_owned(), r#"{"dependencies":{"react":"19.0.0"}}"#.to_owned()),
        ("src/Bad.tsx".to_owned(), "import './Bad.css';\nimport { Dialog } from '@ark-ui/react';\nexport function Bad() { return <Dialog/>; }".to_owned()),
        ("src/Bad.css".to_owned(), String::new()),
    ]).expect("safe snapshot");
    let output = plan(&snapshot, &registry()).expect("plan");
    let codes = output
        .validation
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-REACT-101"));
    assert!(codes.contains(&"JACQUES-REACT-102"));
}

#[test]
fn reports_stale_generated_bindings() {
    let fixture = fixture_snapshot();
    let mut files = fixture
        .paths()
        .map(|path| {
            (
                path.as_str().to_owned(),
                fixture.get(path.as_str()).expect("source").to_owned(),
            )
        })
        .collect::<Vec<_>>();
    files.push((
        GENERATED_BINDINGS_PATH.to_owned(),
        ":root { --jacques-color-text: red; }\n".to_owned(),
    ));
    let output = plan(
        &WorkspaceSnapshot::new(files).expect("snapshot"),
        &registry(),
    )
    .expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REACT-105")
    );
}

#[test]
fn descriptor_is_a_valid_protocol_descriptor() {
    jacques_adapter_api::validate_descriptor(&descriptor()).expect("descriptor");
    assert_eq!(
        descriptor().surfaces,
        vec![jacques_adapter_api::SurfaceFamily::React]
    );
    assert!(
        !descriptor()
            .capabilities
            .contains(&jacques_adapter_api::AdapterCapability::Inspect)
    );
}

#[test]
fn checked_in_conformance_descriptor_is_exactly_the_current_react_adapter_descriptor() {
    let fixture: serde_json::Value =
        serde_json::from_str(CONFORMANCE_DESCRIPTOR).expect("conformance descriptor JSON");
    assert_eq!(
        fixture,
        serde_json::to_value(descriptor()).expect("adapter descriptor serializes")
    );
    let report: serde_json::Value =
        serde_json::from_str(CONFORMANCE_REPORT).expect("conformance report JSON");
    assert_eq!(
        report["adapter"]["descriptorSha256"],
        content_digest(CONFORMANCE_DESCRIPTOR.as_bytes())
    );
}

#[test]
fn serializes_plan_targets_and_uses_detected_app_root() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"19"}}"#.to_owned(),
        ),
        (
            "app/Quote.tsx".to_owned(),
            "export function Quote() { return null; }".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry()).expect("plan");
    assert!(
        output
            .artifacts
            .iter()
            .any(|artifact| artifact.path.as_str() == "app/jacques.presentation.generated.css")
    );
    let capture = output
        .artifacts
        .iter()
        .find(|artifact| artifact.path.as_str() == CAPTURE_PLAN_PATH)
        .expect("capture plan");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&capture.contents).expect("valid JSON")["execution"],
        "plan-only"
    );
}

#[test]
fn excludes_non_component_constants() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"19"}}"#.to_owned(),
        ),
        (
            "src/Constants.tsx".to_owned(),
            "export const Palette = '#fff';".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert!(
        plan(&snapshot, &registry())
            .expect("plan")
            .components
            .is_empty()
    );
}

#[test]
fn excludes_quoted_arrow_constants_but_keeps_explicit_arrow_components() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"19"}}"#.to_owned(),
        ),
        (
            "src/Components.tsx".to_owned(),
            "export const Quoted = '=>';\nexport const Metadata = factory('=>');\nexport const Wrapped = factory(() => <section />);\nexport const Card = (\n  props,\n) => <section {...props} />;".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan(&snapshot, &registry())
            .expect("plan")
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect::<Vec<_>>(),
        ["Card"]
    );
}

#[test]
fn rejects_css_identifier_collisions_after_normalization() {
    let colliding = validate_presentation_registry_yaml(
        "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: fixture\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n  - id: color.text\n    type: color\n    values:\n      light: '#102030'\n  - id: color-text\n    type: color\n    values:\n      light: '#203040'\n",
    )
    .registry
    .expect("valid registry");
    let error = plan(&fixture_snapshot(), &colliding).expect_err("collision");
    assert_eq!(error.code, "JACQUES-REACT-006");
}

#[test]
fn serializes_css_structure_delimiters() {
    let unsafe_registry = validate_presentation_registry_yaml(
        "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: fixture\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n  - id: color.text\n    type: color\n    values:\n      light: 'red; body { display: none }'\n",
    )
    .registry
    .expect("valid registry");
    let bindings = plan(&fixture_snapshot(), &unsafe_registry)
        .expect("serialized plan")
        .artifacts
        .into_iter()
        .find(|artifact| artifact.path.as_str() == GENERATED_BINDINGS_PATH)
        .expect("bindings");
    assert!(
        bindings
            .contents
            .contains("red\\3b  body \\7b  display: none \\7d ")
    );
    assert!(!bindings.contents.contains("red; body {"));
}

#[test]
fn serializes_comment_delimiters_and_backslashes_in_css_values() {
    let source = validate_presentation_registry_yaml(
        "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: fixture\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n  - id: color.text\n    type: color\n    values:\n      light: 'slash\\star/*;{}'\n",
    )
    .registry
    .expect("registry");
    let bindings = plan(&fixture_snapshot(), &source)
        .expect("plan")
        .artifacts
        .into_iter()
        .find(|artifact| artifact.path.as_str() == GENERATED_BINDINGS_PATH)
        .expect("bindings");
    assert!(
        bindings
            .contents
            .contains("slash\\5c star\\2f \\2a \\3b \\7b \\7d ")
    );
    assert!(!bindings.contents.contains("star/*"));
}
