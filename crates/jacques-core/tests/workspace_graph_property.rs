//! Bounded generated-input coverage for workspace-graph declaration ordering.
//!
//! This test intentionally exercises only declaration order. It is not a
//! substitute for broader graph-resolver property testing (invalid inputs,
//! path ownership, dependency cycles, or version compatibility).

use jacques_core::{
    resolve_workspace_graph, serialize_workspace_graph_json, validate_manifest_yaml,
};
use proptest::prelude::*;

const GRAPH_MANIFEST: &str = include_str!("../../../fixtures/workspace-graph-v11/jacques.yaml");

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// The canonical projection must not depend on the authored ordering of
    /// valid repository, system, or surface declarations from the fixture.
    #[test]
    fn graph_normalization_is_invariant_under_fixture_declaration_order(
        reverse_repositories in any::<bool>(),
        reverse_systems in any::<bool>(),
        reverse_surfaces in any::<bool>(),
    ) {
        let expected = graph_from(GRAPH_MANIFEST);
        let candidate = declaration_order_variant(
            reverse_repositories,
            reverse_systems,
            reverse_surfaces,
        );
        let actual = graph_from(&candidate);

        prop_assert_eq!(&actual, &expected);
        prop_assert_eq!(
            serialize_workspace_graph_json(&actual).expect("graph serializes"),
            serialize_workspace_graph_json(&expected).expect("graph serializes"),
        );
    }
}

fn graph_from(source: &str) -> jacques_core::WorkspaceGraph {
    let manifest = validate_manifest_yaml(source);
    assert!(manifest.is_valid(), "{:#?}", manifest.report.diagnostics());
    let result = resolve_workspace_graph(&manifest.manifest.expect("typed manifest"));
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    result.graph.expect("normalized graph")
}

fn declaration_order_variant(
    reverse_repositories: bool,
    reverse_systems: bool,
    reverse_surfaces: bool,
) -> String {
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

    let repositories = if reverse_repositories {
        format!("{remote_repository}{design_repository}")
    } else {
        format!("{design_repository}{remote_repository}")
    };
    let systems = if reverse_systems {
        format!("{ui_kit_system}{primitives_system}")
    } else {
        format!("{primitives_system}{ui_kit_system}")
    };
    let surfaces = if reverse_surfaces {
        format!("{remote_surface}{web_surface}")
    } else {
        format!("{web_surface}{remote_surface}")
    };

    GRAPH_MANIFEST
        .replacen(
            &format!("{design_repository}{remote_repository}"),
            &repositories,
            1,
        )
        .replacen(&format!("{primitives_system}{ui_kit_system}"), &systems, 1)
        .replacen(&format!("{web_surface}{remote_surface}"), &surfaces, 1)
}
