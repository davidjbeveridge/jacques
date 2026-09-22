use jacques_core::{
    PresentationInspection, SemanticResolutionContext, resolve_enriched_presentation_registry,
    validate_brand_snapshot_yaml, validate_enriched_presentation_registry_yaml,
    validate_presentation_registry_yaml,
};
use serde_json::{Value, json};

const SCHEMA: &str = include_str!("../../../schemas/jacques-presentation-inspection.schema.json");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
const SEMANTIC_REGISTRY: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const SEMANTIC_BRAND: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");

#[test]
fn checked_in_v1_registry_has_a_byte_stable_inspection_receipt() {
    let first = validate_presentation_registry_yaml(REGISTRY);
    let second = validate_presentation_registry_yaml(REGISTRY);

    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first.registry, second.registry);
    assert_eq!(
        first.resolved_default_values,
        second.resolved_default_values
    );
    assert_eq!(first.report, second.report);
    assert!(first.report.diagnostics().is_empty());

    let registry = first.registry.as_ref().expect("typed registry");
    assert_eq!(registry.id, "minimal-presentation");
    assert_eq!(registry.version.to_string(), "0.1.0");
    assert_eq!(registry.default_mode, "light");
    assert_eq!(
        registry
            .variables
            .iter()
            .map(|variable| variable.id.as_str())
            .collect::<Vec<_>>(),
        ["color.canvas", "color.text.primary"]
    );
    assert_eq!(
        first.resolved_default_values,
        [
            ("color.canvas".to_owned(), "#ffffff".to_owned()),
            ("color.text.primary".to_owned(), "#102b3a".to_owned()),
        ]
        .into_iter()
        .collect()
    );

    let first_json = canonical_inspection_json(&first);
    let second_json = canonical_inspection_json(&second);
    assert_eq!(first_json, second_json);
    assert!(first_json.ends_with('\n'));

    let projection: Value = serde_json::from_str(&first_json).expect("canonical inspection JSON");
    assert_inspection_schema_accepts(&projection);
    assert_eq!(
        projection["resolvedDefaultValues"]
            .as_object()
            .expect("resolved values object")
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["color.canvas", "color.text.primary"]
    );
    assert_eq!(
        projection["variables"]
            .as_array()
            .expect("variables array")
            .iter()
            .map(|variable| variable["id"].as_str().expect("variable id"))
            .collect::<Vec<_>>(),
        ["color.canvas", "color.text.primary"]
    );
}

#[test]
fn checked_in_semantic_registry_resolves_its_default_context_deterministically() {
    let first = validate_enriched_presentation_registry_yaml(SEMANTIC_REGISTRY);
    let second = validate_enriched_presentation_registry_yaml(SEMANTIC_REGISTRY);

    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first.registry, second.registry);
    assert_eq!(first.report, second.report);
    assert!(first.report.diagnostics().is_empty());

    let registry = first.registry.as_ref().expect("typed semantic registry");
    assert_eq!(registry.id, "semantic-runtime-projection");
    assert_eq!(registry.version.to_string(), "0.1.0");
    assert_eq!(registry.default_mode, "light");
    assert_eq!(registry.modes.len(), 2);
    assert_eq!(registry.variables.len(), 5);

    let brand_validation = validate_brand_snapshot_yaml(SEMANTIC_BRAND);
    assert!(
        brand_validation.is_valid(),
        "{:#?}",
        brand_validation.report.diagnostics()
    );
    assert!(brand_validation.report.diagnostics().is_empty());
    let brand = brand_validation
        .snapshot
        .expect("typed semantic fixture brand");
    let context = SemanticResolutionContext {
        mode_id: "light",
        capability_profile_id: Some("react-web"),
        surface_id: Some("react-web"),
    };
    let first_resolution = resolve_enriched_presentation_registry(registry, &brand, context);
    let second_resolution = resolve_enriched_presentation_registry(registry, &brand, context);

    assert!(
        first_resolution.report.is_valid(),
        "{:#?}",
        first_resolution.report.diagnostics()
    );
    assert_eq!(first_resolution, second_resolution);
    assert!(first_resolution.report.diagnostics().is_empty());
    assert_eq!(first_resolution.values["color.canvas"].value, "#0F4C81");
    assert_eq!(first_resolution.values["color.content"].value, "#ffffff");
    assert_eq!(
        first_resolution.values["typography.ui-family"].value,
        "Inter"
    );
    assert_eq!(first_resolution.values["layout.page-gutter"].value, "24px");
    assert_eq!(
        first_resolution.values["motion.feedback-duration"].value,
        "160ms"
    );
}

#[test]
fn invalid_checked_in_registry_path_has_a_repeatable_exact_diagnostic() {
    let invalid = REGISTRY.replace("defaultMode: light", "defaultMode: absent");
    let first = validate_presentation_registry_yaml(&invalid);
    let second = validate_presentation_registry_yaml(&invalid);

    assert!(!first.is_valid());
    assert_eq!(first.registry, second.registry);
    assert_eq!(
        first.resolved_default_values,
        second.resolved_default_values
    );
    assert_eq!(first.report, second.report);
    let diagnostics = first.report.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, "JACQUES-REGISTRY-006");
    assert_eq!(diagnostic.severity.as_str(), "error");
    assert_eq!(
        diagnostic.message,
        "defaultMode 'absent' is not a declared mode."
    );
    assert_eq!(diagnostic.pointer.as_deref(), Some("/defaultMode"));
    let location = diagnostic.location.as_ref().expect("default mode location");
    assert_eq!(location.path, None);
    assert_eq!(location.line, 5);
    assert_eq!(location.column, 1);
    assert_eq!(
        diagnostic.explanation.as_deref(),
        Some(
            "Presentation registry declarations must be unambiguous and resolvable across declared modes."
        )
    );
    assert_eq!(
        diagnostic.remediation.as_deref(),
        Some("Correct the value at this JSON pointer and validate the registry again.")
    );
}

fn canonical_inspection_json(validation: &jacques_core::PresentationRegistryValidation) -> String {
    let mut json =
        serde_json::to_string_pretty(&PresentationInspection::from_validation(validation))
            .expect("inspection projection should serialize");
    json.push('\n');
    json
}

fn assert_inspection_schema_accepts(projection: &Value) {
    let schema: Value = serde_json::from_str(SCHEMA).expect("inspection schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema must compile");
    assert!(validator.is_valid(projection), "{projection}");
}

#[test]
fn schema_is_valid_and_accepts_the_core_projection() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("inspection schema JSON");
    jsonschema::draft202012::meta::validate(&schema)
        .expect("inspection schema must satisfy its declared meta-schema");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema must compile");
    let validation = validate_presentation_registry_yaml(REGISTRY);
    let projection = serde_json::to_value(PresentationInspection::from_validation(&validation))
        .expect("inspection projection should serialize");
    assert!(validator.is_valid(&projection), "{projection}");
}

#[test]
fn projection_redacts_mode_extensions_and_schema_rejects_them() {
    let source = REGISTRY.replace(
        "  - id: light\n",
        "  - id: light\n    x-mode-secret: do-not-export\n",
    );
    let validation = validate_presentation_registry_yaml(&source);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let projection = serde_json::to_value(PresentationInspection::from_validation(&validation))
        .expect("inspection projection should serialize");
    assert!(!projection.to_string().contains("x-mode-secret"));

    let mut with_extension = projection.clone();
    with_extension["registry"]["modes"][0]["x-mode-secret"] = Value::String("leak".to_owned());
    let schema: Value = serde_json::from_str(SCHEMA).expect("inspection schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema must compile");
    assert!(!validator.is_valid(&with_extension));
}

#[test]
fn schema_enforces_the_finite_domain_and_constraint_union() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("inspection schema JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("inspection schema must compile");
    let validation = validate_presentation_registry_yaml(REGISTRY);
    let projection = serde_json::to_value(PresentationInspection::from_validation(&validation))
        .expect("inspection projection should serialize");

    for constraint in [
        json!({"kind": "minimum", "value": 0}),
        json!({"kind": "maximum", "value": 100}),
        json!({"kind": "step", "value": 0}),
        json!({"kind": "unit", "value": "rem"}),
        json!({"kind": "enum-values", "values": ["compact"]}),
        json!({"kind": "references", "ids": ["color.canvas"]}),
        json!({"kind": "modes", "allowed": ["light"]}),
        json!({"kind": "profiles", "allowed": ["compact"]}),
        json!({"kind": "contrast", "foreground": "color.text.primary", "background": "color.canvas", "minimumRatio": 4.5}),
    ] {
        let mut accepted = projection.clone();
        accepted["variables"][0]["domain"] = json!("canvas");
        accepted["variables"][0]["constraints"] = json!([constraint]);
        assert!(validator.is_valid(&accepted), "{accepted}");
    }

    let mut unknown_domain = projection.clone();
    unknown_domain["variables"][0]["domain"] = json!("unrecognized-domain");
    assert!(!validator.is_valid(&unknown_domain));

    let mut unknown_constraint = projection.clone();
    unknown_constraint["variables"][0]["constraints"] =
        json!([{"kind": "arbitrary", "value": "leak"}]);
    assert!(!validator.is_valid(&unknown_constraint));

    let mut extended_constraint = projection;
    extended_constraint["variables"][0]["constraints"] =
        json!([{"kind": "minimum", "value": 0, "x-extra": true}]);
    assert!(!validator.is_valid(&extended_constraint));
}
