use jaques_core::{resolve_workspace_graph, validate_manifest_yaml};

const GRAPH_SCHEMA: &str = include_str!("../../../schemas/jaques-workspace-graph.schema.json");

const GRAPH_MANIFEST: &str = r#"schemaVersion: "1.1"
kind: jaques-manifest
id: graph-workspace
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
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
  brandSnapshot: brand-snapshot.yaml
policy:
  profile: jaques
  releaseChannel: development
surfaces:
  - id: web
    path: apps/web
    adapter:
      id: jaques/react-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: ui-kit
        version: ^1.3
  - id: remote
    path: apps/remotes/catalog
    adapter:
      id: jaques/vue-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: primitives
        version: ^1.2
generated: []
validation:
  commands: []
"#;

#[test]
fn resolves_a_deterministic_local_repository_and_system_graph() {
    let manifest = validate_manifest_yaml(GRAPH_MANIFEST);
    assert!(manifest.is_valid(), "{:#?}", manifest.report.diagnostics());
    let manifest = manifest.manifest.expect("typed manifest");

    let first = resolve_workspace_graph(&manifest);
    let second = resolve_workspace_graph(&manifest);
    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first, second);

    let graph = first.graph.expect("graph");
    assert_eq!(graph.schema_version, "jaques-workspace-graph/v1");
    assert_eq!(graph.repositories.len(), 3);
    assert_eq!(graph.systems.len(), 3);
    assert_eq!(
        graph
            .relationships
            .iter()
            .map(|edge| {
                (
                    edge.consumer_kind,
                    edge.consumer_id.as_str(),
                    edge.system_id.as_str(),
                    edge.version_requirement.as_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                jaques_core::WorkspaceGraphConsumerKind::System,
                "ui-kit",
                "primitives",
                "^1.2",
            ),
            (
                jaques_core::WorkspaceGraphConsumerKind::Surface,
                "remote",
                "primitives",
                "^1.2",
            ),
            (
                jaques_core::WorkspaceGraphConsumerKind::Surface,
                "web",
                "ui-kit",
                "^1.3",
            ),
        ]
    );

    let schema: serde_json::Value = serde_json::from_str(GRAPH_SCHEMA).expect("graph schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("graph schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("graph schema compiles");
    let instance = serde_json::to_value(&graph).expect("graph serializes");
    assert!(validator.is_valid(&instance));
}

#[test]
fn rejects_unknown_incompatible_or_overlapping_local_graph_declarations() {
    let unknown = GRAPH_MANIFEST.replace("system: ui-kit", "system: unknown-system");
    assert_has_code(&validate_manifest_yaml(&unknown), "JAQUES-GRAPH-010");

    let incompatible = GRAPH_MANIFEST.replace("version: ^1.3", "version: ^9");
    assert_has_code(&validate_manifest_yaml(&incompatible), "JAQUES-GRAPH-013");

    let overlapping = GRAPH_MANIFEST.replace("path: apps/remotes", "path: packages/design");
    assert_has_code(&validate_manifest_yaml(&overlapping), "JAQUES-GRAPH-004");
}

#[test]
fn rejects_cycles_and_v10_graph_declarations_without_fallback() {
    let cycle = GRAPH_MANIFEST.replace(
        "    location:\n      type: workspace\n      path: packages/design/contracts\n  - id: ui-kit",
        "    location:\n      type: workspace\n      path: packages/design/contracts\n    dependencies:\n      - system: ui-kit\n        version: ^1.3\n  - id: ui-kit",
    );
    assert_has_code(&validate_manifest_yaml(&cycle), "JAQUES-GRAPH-009");

    let v10 = GRAPH_MANIFEST.replace("schemaVersion: \"1.1\"", "schemaVersion: \"1.0\"");
    assert_has_code(&validate_manifest_yaml(&v10), "JAQUES-GRAPH-001");
}

#[test]
fn rejects_system_roots_outside_their_declared_repository() {
    let escaped_owner = GRAPH_MANIFEST.replace(
        "path: packages/design/contracts",
        "path: apps/web/contracts",
    );
    assert_has_code(&validate_manifest_yaml(&escaped_owner), "JAQUES-GRAPH-007");
}

#[test]
fn rejects_declared_system_that_aliases_the_implicit_root_system() {
    let root_alias = GRAPH_MANIFEST.replace("path: packages/design/contracts", "path: .");
    assert_has_code(&validate_manifest_yaml(&root_alias), "JAQUES-GRAPH-008");
}

fn assert_has_code(result: &jaques_core::ManifestValidation, expected: &str) {
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == expected),
        "expected {expected}; got {:#?}",
        result.report.diagnostics()
    );
}
