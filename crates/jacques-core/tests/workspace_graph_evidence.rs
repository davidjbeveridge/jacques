use jacques_core::{
    parse_workspace_graph_json, resolve_workspace_graph, serialize_workspace_graph_json,
    validate_manifest_yaml,
};
use jacques_types::RepositoryTopology;

const GRAPH_MANIFEST: &str = include_str!("../../../fixtures/workspace-graph-v11/jacques.yaml");
const EXPECTED_GRAPH: &str =
    include_str!("../../../fixtures/workspace-graph-v11/expected-workspace-graph.json");
const TOPOLOGY_MANIFEST: &str =
    include_str!("../../../fixtures/workspace-topologies-v11/jacques.yaml");

#[test]
fn workspace_graph_matches_the_checked_in_canonical_golden() {
    let graph = graph_from(GRAPH_MANIFEST);

    assert_eq!(
        serialize_workspace_graph_json(&graph).expect("graph serializes"),
        EXPECTED_GRAPH
    );
}

#[test]
fn canonical_workspace_graph_json_round_trips_to_typed_equality() {
    let expected = graph_from(GRAPH_MANIFEST);
    let parsed = parse_workspace_graph_json(EXPECTED_GRAPH).expect("golden graph parses");

    assert_eq!(parsed, expected);
    assert_eq!(
        serialize_workspace_graph_json(&parsed).expect("parsed graph serializes"),
        EXPECTED_GRAPH
    );
}

#[test]
fn workspace_graph_parser_refuses_unknown_or_incompatible_projections() {
    let mut unknown: serde_json::Value =
        serde_json::from_str(EXPECTED_GRAPH).expect("golden graph is JSON");
    unknown["unexpected"] = serde_json::Value::Bool(true);
    assert!(
        parse_workspace_graph_json(&serde_json::to_string(&unknown).expect("JSON serializes"))
            .is_err()
    );

    let mut incompatible: serde_json::Value =
        serde_json::from_str(EXPECTED_GRAPH).expect("golden graph is JSON");
    incompatible["schemaVersion"] = serde_json::Value::String("unsupported/v1".to_owned());
    assert!(
        parse_workspace_graph_json(&serde_json::to_string(&incompatible).expect("JSON serializes"))
            .is_err()
    );
}

#[test]
fn graph_projection_is_invariant_under_declaration_source_order() {
    let canonical = graph_from(GRAPH_MANIFEST);
    let permuted = graph_from(&permuted_graph_manifest());

    assert_eq!(permuted, canonical);
    assert_eq!(
        serialize_workspace_graph_json(&permuted).expect("permuted graph serializes"),
        EXPECTED_GRAPH
    );
}

#[test]
fn declares_and_normalizes_each_supported_repository_topology() {
    let graph = graph_from(TOPOLOGY_MANIFEST);

    assert_eq!(
        graph
            .repositories
            .iter()
            .map(|repository| (repository.id.as_str(), repository.topology))
            .collect::<Vec<_>>(),
        vec![
            ("embedded-app", RepositoryTopology::Embedded),
            ("external-system", RepositoryTopology::SeparateSystem),
            ("mixed-app", RepositoryTopology::Mixed),
            ("monorepo-app", RepositoryTopology::Monorepo),
            ("per-surface-web", RepositoryTopology::SeparateSurface),
            ("remote-host", RepositoryTopology::Microfrontend),
            ("topology-workspace", RepositoryTopology::Mixed),
        ]
    );
    assert_eq!(graph.systems.len(), 6);
    assert_eq!(graph.relationships.len(), 6);
}

#[test]
fn backend_extension_does_not_change_the_local_workspace_graph() {
    let monolith = graph_from(TOPOLOGY_MANIFEST);
    let serverless =
        graph_from(&TOPOLOGY_MANIFEST.replace("shape: monolithic", "shape: serverless"));

    assert_eq!(serverless, monolith);
}

fn graph_from(source: &str) -> jacques_core::WorkspaceGraph {
    let manifest = validate_manifest_yaml(source);
    assert!(manifest.is_valid(), "{:#?}", manifest.report.diagnostics());
    let result = resolve_workspace_graph(&manifest.manifest.expect("typed manifest"));
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    result.graph.expect("normalized graph")
}

fn permuted_graph_manifest() -> String {
    let design_repository = r"  - id: design-repo
    role: design-system
    topology: monorepo
    location:
      type: workspace
      path: packages/design
";
    let remote_repository = r"  - id: remote-repo
    role: mixed
    topology: microfrontend
    location:
      type: workspace
      path: apps/remotes
";
    let primitives_system = r"  - id: primitives
    kind: design-contract
    version: 1.2.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/contracts
";
    let ui_kit_system = r"  - id: ui-kit
    kind: design-system
    version: 1.3.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/ui
    dependencies:
      - system: primitives
        version: ^1.2
";
    let web_surface = r"  - id: web
    path: apps/web
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: ui-kit
        version: ^1.3
";
    let remote_surface = r"  - id: remote
    path: apps/remotes/catalog
    adapter:
      id: jacques/vue-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: primitives
        version: ^1.2
";

    GRAPH_MANIFEST
        .replacen(
            &format!("{design_repository}{remote_repository}"),
            &format!("{remote_repository}{design_repository}"),
            1,
        )
        .replacen(
            &format!("{primitives_system}{ui_kit_system}"),
            &format!("{ui_kit_system}{primitives_system}"),
            1,
        )
        .replacen(
            &format!("{web_surface}{remote_surface}"),
            &format!("{remote_surface}{web_surface}"),
            1,
        )
}
