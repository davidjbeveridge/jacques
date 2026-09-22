use std::collections::{BTreeMap, BTreeSet};

use jacques_core::{
    SemanticResolutionContext, resolve_enriched_presentation_registry,
    validate_brand_snapshot_yaml, validate_enriched_presentation_registry_yaml,
    validate_manifest_yaml,
};
use serde::{Deserialize, Serialize};

const MANIFEST: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/jacques.yaml");
const REGISTRY: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const BRAND: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");
const EXPECTED: &str = include_str!(
    "../../../fixtures/semantic-runtime-projection/v1/expected-resolution-matrix.json"
);

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct MatrixExpectation {
    #[serde(rename = "schemaVersion")]
    schema_version: String,
    kind: String,
    #[serde(rename = "inputIdentities")]
    input_identities: BTreeMap<String, Option<String>>,
    cells: Vec<CellExpectation>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CellExpectation {
    surface_id: String,
    mode_id: String,
    capability_profile_id: String,
    values: BTreeMap<String, String>,
}

#[test]
#[allow(clippy::too_many_lines)]
fn locked_fixture_resolves_every_surface_and_mode_against_a_closed_matrix() {
    let manifest_validation = validate_manifest_yaml(MANIFEST);
    assert!(
        manifest_validation.is_valid(),
        "{:#?}",
        manifest_validation.report.diagnostics()
    );
    let manifest = manifest_validation
        .manifest
        .expect("typed fixture manifest");

    let registry_validation = validate_enriched_presentation_registry_yaml(REGISTRY);
    assert!(
        registry_validation.is_valid(),
        "{:#?}",
        registry_validation.report.diagnostics()
    );
    let registry = registry_validation
        .registry
        .expect("typed fixture registry");

    let brand_validation = validate_brand_snapshot_yaml(BRAND);
    assert!(
        brand_validation.is_valid(),
        "{:#?}",
        brand_validation.report.diagnostics()
    );
    let brand = brand_validation.snapshot.expect("typed fixture brand");

    let expectation: MatrixExpectation = serde_json::from_str(EXPECTED).expect("matrix JSON");
    assert_eq!(expectation.schema_version, "1");
    assert_eq!(expectation.kind, "jacques-semantic-resolution-matrix");
    let mut canonical =
        serde_json::to_string_pretty(&expectation).expect("matrix JSON serialization");
    canonical.push('\n');
    assert_eq!(
        EXPECTED, canonical,
        "expectation artifact must be canonical pretty JSON with one LF"
    );

    let manifest_surfaces = manifest.surfaces.iter().collect::<Vec<_>>();
    let registry_modes = registry.modes.iter().collect::<Vec<_>>();
    let manifest_surface_ids = manifest_surfaces
        .iter()
        .map(|surface| surface.id.clone())
        .collect::<Vec<_>>();
    let registry_surface_ids = registry
        .surfaces
        .iter()
        .map(|surface| surface.id.clone())
        .collect::<Vec<_>>();
    let manifest_surface_set = manifest_surface_ids.iter().collect::<BTreeSet<_>>();
    let registry_surface_set = registry_surface_ids.iter().collect::<BTreeSet<_>>();
    assert_eq!(manifest_surface_ids.len(), manifest_surface_set.len());
    assert_eq!(registry_surface_ids.len(), registry_surface_set.len());
    assert_eq!(manifest_surface_set, registry_surface_set);
    let manifest_capability_profile_set = manifest_surfaces
        .iter()
        .map(|surface| &surface.capability_profile)
        .collect::<BTreeSet<_>>();
    let registry_capability_profile_ids = registry
        .capability_profiles
        .iter()
        .map(|profile| profile.id.clone())
        .collect::<Vec<_>>();
    let registry_capability_profile_set = registry_capability_profile_ids
        .iter()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        registry_capability_profile_ids.len(),
        registry_capability_profile_set.len()
    );
    assert_eq!(
        manifest_capability_profile_set,
        registry_capability_profile_set
    );

    let expected_cell_order = manifest_surfaces
        .iter()
        .flat_map(|surface| {
            registry_modes
                .iter()
                .map(move |mode| (surface.id.clone(), mode.id.clone()))
        })
        .collect::<Vec<_>>();
    let actual_cell_order = expectation
        .cells
        .iter()
        .map(|cell| (cell.surface_id.clone(), cell.mode_id.clone()))
        .collect::<Vec<_>>();
    assert_eq!(actual_cell_order, expected_cell_order);

    let registry_input_identities = registry
        .variables
        .iter()
        .map(|variable| (variable.id.clone(), variable.derives_from.clone()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(expectation.input_identities, registry_input_identities);

    assert_eq!(
        expectation.cells.len(),
        manifest_surfaces.len() * registry_modes.len()
    );
    let mut exercised = 0;
    for surface in manifest_surfaces {
        assert!(registry.surfaces.iter().any(|item| item.id == surface.id));
        assert!(
            registry
                .capability_profiles
                .iter()
                .any(|item| item.id == surface.capability_profile)
        );
        for mode in &registry_modes {
            let expected = &expectation.cells[exercised];
            assert_eq!(expected.surface_id, surface.id);
            assert_eq!(expected.mode_id, mode.id);
            assert_eq!(expected.capability_profile_id, surface.capability_profile);
            let context = SemanticResolutionContext {
                mode_id: &mode.id,
                capability_profile_id: Some(&surface.capability_profile),
                surface_id: Some(&surface.id),
            };
            let first = resolve_enriched_presentation_registry(&registry, &brand, context);
            let second = resolve_enriched_presentation_registry(&registry, &brand, context);
            assert!(first.report.is_valid(), "{:#?}", first.report.diagnostics());
            assert!(first.report.diagnostics().is_empty());
            assert_eq!(first, second);
            assert_eq!(first.mode_id, mode.id);
            assert_eq!(
                first.capability_profile_id.as_deref(),
                Some(surface.capability_profile.as_str())
            );
            assert_eq!(first.surface_id.as_deref(), Some(surface.id.as_str()));
            let keys = first.values.keys().map(String::as_str).collect::<Vec<_>>();
            let mut sorted = keys.clone();
            sorted.sort_unstable();
            assert_eq!(keys, sorted);
            assert_eq!(expected.values.len(), first.values.len());
            for (id, actual) in &first.values {
                let expected_value = expected
                    .values
                    .get(id)
                    .expect("missing variable expectation");
                assert_eq!(
                    &actual.value,
                    expected_value,
                    "{surface_id}/{mode_id}/{id}",
                    surface_id = surface.id,
                    mode_id = mode.id,
                    id = id
                );
                assert_eq!(
                    expectation.input_identities.get(id),
                    Some(&actual.derives_from)
                );
            }
            assert_eq!(
                first.values["color.canvas"].value,
                if mode.id == "light" {
                    "#0F4C81"
                } else {
                    "#102B3A"
                }
            );
            assert_eq!(
                first.values["color.content"].value,
                if mode.id == "light" {
                    "#ffffff"
                } else {
                    "#f7fafc"
                }
            );
            assert_eq!(first.values["typography.ui-family"].value, "Inter");
            let expected_gutter = match surface.id.as_str() {
                "react-web" => "24px",
                "vue-web" => "22px",
                "solid-web" => "20px",
                "svelte-web" => "18px",
                "react-native" => "16px",
                "swiftui-ios" => "17px",
                "compose-android" => "19px",
                _ => unreachable!(),
            };
            assert_eq!(first.values["layout.page-gutter"].value, expected_gutter);
            let expected_duration = match surface.id.as_str() {
                "react-native" => "180ms",
                "swiftui-ios" => "220ms",
                "compose-android" => "210ms",
                _ if mode.id == "dark" => "200ms",
                _ => "160ms",
            };
            assert_eq!(
                first.values["motion.feedback-duration"].value,
                expected_duration
            );
            exercised += 1;
        }
    }
    assert_eq!(exercised, 14);
    assert_eq!(
        registry_modes
            .iter()
            .map(|mode| mode.id.as_str())
            .collect::<Vec<_>>(),
        ["light", "dark"]
    );
    assert_eq!(
        registry
            .variables
            .iter()
            .map(|variable| variable.id.as_str())
            .collect::<Vec<_>>(),
        [
            "color.canvas",
            "color.content",
            "typography.ui-family",
            "layout.page-gutter",
            "motion.feedback-duration"
        ]
    );
}
