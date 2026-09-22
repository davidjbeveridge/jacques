use jacques_core::{
    PresentationResolutionContext, patch_presentation_registry_value_yaml, project_dtcg_2025_10,
    resolve_presentation_context, resolve_presentation_mode, validate_presentation_registry_yaml,
};

const VALID_REGISTRY: &str = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: dark
modes:
  - id: light
  - id: dark
    extends: light
variables:
  - id: color-base
    type: color
    values:
      light: "#ffffff"
  - id: color-surface
    type: color
    values:
      light: "{color-base}"
      dark: "{color-base}"
    editable: true
    projections:
      css: "--color-surface"
"##;

#[test]
fn validates_and_resolves_default_mode_through_inheritance_and_aliases() {
    let result = validate_presentation_registry_yaml(VALID_REGISTRY);

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result.resolved_default_values,
        [
            ("color-base".to_owned(), "#ffffff".to_owned()),
            ("color-surface".to_owned(), "#ffffff".to_owned()),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn losslessly_patches_one_editable_direct_value_and_preserves_comments_extensions() {
    let source = VALID_REGISTRY
        .replace(
            "      light: \"#ffffff\"",
            "      light: \"#ffffff\"  # retain this comment",
        )
        .replace(
            "variables:\n",
            "variables:\n  # keep this structure exactly\n",
        );

    let patched =
        patch_presentation_registry_value_yaml(&source, "color-surface", "dark", "#203040")
            .expect("editable direct value should patch");

    assert_eq!(
        patched,
        source.replace("      dark: \"{color-base}\"", "      dark: \"#203040\"")
    );
    let validation = validate_presentation_registry_yaml(&patched);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    assert_eq!(
        validation
            .registry
            .expect("patched registry should decode")
            .variables
            .iter()
            .find(|variable| variable.id == "color-surface")
            .and_then(|variable| variable.values.get("dark")),
        Some(&"#203040".to_owned())
    );
}

#[test]
fn refuses_locked_inherited_invalid_and_unsupported_registry_value_patches() {
    let locked =
        patch_presentation_registry_value_yaml(VALID_REGISTRY, "color-base", "light", "#112233")
            .expect_err("locked variables must not patch");
    assert!(locked.to_string().contains("not editable"));

    let inherited = patch_presentation_registry_value_yaml(
        &VALID_REGISTRY.replace("      dark: \"{color-base}\"\n", ""),
        "color-surface",
        "dark",
        "#112233",
    )
    .expect_err("inherited values must not patch");
    assert!(inherited.to_string().contains("inherited"));

    let invalid = patch_presentation_registry_value_yaml(
        &VALID_REGISTRY.replace("defaultMode: dark", "defaultMode: absent"),
        "color-surface",
        "dark",
        "#112233",
    )
    .expect_err("invalid registry must not patch");
    assert!(invalid.to_string().contains("must validate"));

    let flow_values = patch_presentation_registry_value_yaml(
        &VALID_REGISTRY.replace(
            "    values:\n      light: \"{color-base}\"\n      dark: \"{color-base}\"",
            "    values: { light: \"{color-base}\", dark: \"{color-base}\" }",
        ),
        "color-surface",
        "dark",
        "#112233",
    )
    .expect_err("flow mappings are deliberately unsupported");
    assert!(flow_values.to_string().contains("block values mapping"));

    let restricted_mode = patch_presentation_registry_value_yaml(
        r##"schemaVersion: "1.0"
kind: jacques-presentation-registry
id: restricted-ui
version: 1.0.0
defaultMode: light
modes:
  - id: light
  - id: dark
variables:
  - id: color-surface
    type: color
    domain: surface
    label: Surface
    description: Surface color.
    kind: color
    ownership: application-owned
    editableInDev: true
    allowedScopes:
      - web
    allowedModes:
      - light
    values:
      light: "#ffffff"
      dark: "#000000"
"##,
        "color-surface",
        "dark",
        "#112233",
    )
    .expect_err("mode availability must be respected");
    assert!(restricted_mode.to_string().contains("not available"));
}

#[test]
fn patcher_quotes_special_values_and_keeps_target_comment() {
    let source = VALID_REGISTRY.replace(
        "      dark: \"{color-base}\"",
        "      dark: plain-value   # comment remains",
    );
    let patched = patch_presentation_registry_value_yaml(
        &source,
        "color-surface",
        "dark",
        "a # value: still text",
    )
    .expect("special scalar should be safely quoted");

    assert!(patched.contains("      dark: \"a # value: still text\"   # comment remains"));
    assert!(validate_presentation_registry_yaml(&patched).is_valid());
}

#[test]
fn resolves_requested_modes_with_literal_and_alias_provenance() {
    let registry = validate_presentation_registry_yaml(VALID_REGISTRY)
        .registry
        .expect("valid registry should decode");
    let result = resolve_presentation_mode(&registry, "dark");

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(result.mode_id, "dark");
    let surface = result
        .values
        .get("color-surface")
        .expect("surface should resolve");
    assert_eq!(surface.variable_id, "color-surface");
    assert_eq!(surface.value, "#ffffff");
    assert_eq!(surface.source_mode, "light");
    assert_eq!(surface.alias_chain, ["color-surface", "color-base"]);
}

#[test]
fn rejects_an_undeclared_requested_mode_without_guessing_a_value() {
    let registry = validate_presentation_registry_yaml(VALID_REGISTRY)
        .registry
        .expect("valid registry should decode");
    let result = resolve_presentation_mode(&registry, "compact");

    assert!(!result.is_valid());
    assert!(result.values.is_empty());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-014")
    );
}

#[test]
fn refuses_independently_constructed_duplicate_declarations_without_resolving() {
    let mut registry = validate_presentation_registry_yaml(VALID_REGISTRY)
        .registry
        .expect("valid registry should decode");
    registry.modes.push(registry.modes[0].clone());
    registry.variables.push(registry.variables[0].clone());

    let result = resolve_presentation_mode(&registry, "dark");

    assert!(!result.is_valid());
    assert!(result.values.is_empty());
    let duplicate_pointers = result
        .report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-005")
        .filter_map(|diagnostic| diagnostic.pointer.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(duplicate_pointers, ["/modes/2/id", "/variables/2/id"]);
}

#[test]
fn supports_semantic_paths_and_preserves_namespaced_extensions() {
    let source = VALID_REGISTRY
        .replace("color-base", "color.base")
        .replace("color-surface", "color.surface")
        .replace(
            "variables:\n",
            "x-foreign:\n  preserved: true\nvariables:\n",
        )
        .replace("  - id: light\n", "  - id: light\n    x-mode: kept\n")
        .replace(
            "    type: color\n",
            "    type: color\n    x-variable: kept\n",
        );
    let result = validate_presentation_registry_yaml(&source);

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let registry = result.registry.expect("valid registry should parse");
    assert_eq!(
        registry
            .extensions
            .get("x-foreign")
            .and_then(serde_json::Value::as_object)
            .and_then(|value| value.get("preserved"))
            .and_then(serde_json::Value::as_bool),
        Some(true)
    );
    assert!(
        serde_json::to_string(&registry)
            .expect("registry should serialize")
            .contains("\"x-foreign\":{\"preserved\":true}")
    );
    assert_eq!(
        result.resolved_default_values.get("color.surface"),
        Some(&"#ffffff".to_owned())
    );
}

#[test]
fn rejects_unknown_ordinary_keys_and_malformed_aliases() {
    let source = VALID_REGISTRY
        .replace("variables:\n", "ordinaryUnknown: true\nvariables:\n")
        .replace("{color-base}", "{color-base");
    let result = validate_presentation_registry_yaml(&source);

    assert!(!result.is_valid());
    assert_codes(&result, &["JACQUES-REGISTRY-009", "JACQUES-REGISTRY-012"]);
}

#[test]
fn semantic_diagnostics_include_contextual_json_pointers() {
    let result = validate_presentation_registry_yaml(
        &VALID_REGISTRY.replace("defaultMode: dark", "defaultMode: absent"),
    );

    let diagnostic = result
        .report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-006")
        .expect("invalid default mode should be diagnosed");
    assert_eq!(diagnostic.pointer.as_deref(), Some("/defaultMode"));
    assert!(
        diagnostic
            .explanation
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    );
    assert!(
        diagnostic
            .remediation
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    );
}

#[test]
fn validates_unresolved_values_in_nondefault_modes() {
    let source = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: dark
modes:
  - id: light
  - id: dark
variables:
  - id: color-base
    type: color
    values:
      dark: "#000000"
"##;
    let result = validate_presentation_registry_yaml(source);

    assert!(!result.is_valid());
    assert!(result.report.diagnostics().iter().any(|diagnostic| {
        diagnostic.code == "JACQUES-REGISTRY-008"
            && diagnostic.message.contains("mode 'light'")
            && diagnostic.pointer.as_deref() == Some("/variables/0/values")
    }));
}

#[test]
fn semantic_diagnostics_receive_exact_and_parent_pointer_locations() {
    let unknown_mode = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: light
modes:
  - id: light
variables:
  - id: color-base
    type: color
    values:
      unknown: "#000000"
"##;
    let exact = validate_presentation_registry_yaml(unknown_mode);
    let exact_diagnostic = exact
        .report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-007")
        .expect("unknown value mode should be diagnosed");
    assert_eq!(
        exact_diagnostic
            .location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((13, 7))
    );

    let fallback = validate_presentation_registry_yaml(
        r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: dark
modes:
  - id: light
  - id: dark
variables:
  - id: color-base
    type: color
    values:
      light: "#000000"
"##,
    );
    let fallback_diagnostic = fallback
        .report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-008")
        .expect("missing default value should be diagnosed");
    assert_eq!(
        fallback_diagnostic.pointer.as_deref(),
        Some("/variables/0/values")
    );
    assert_eq!(
        fallback_diagnostic
            .location
            .as_ref()
            .map(|location| (location.line, location.column)),
        Some((13, 5))
    );
}

#[test]
fn reports_mode_and_variable_contract_failures() {
    let source = VALID_REGISTRY
        .replace("defaultMode: dark", "defaultMode: unknown")
        .replace(
            "  - id: dark\n    extends: light",
            "  - id: light\n    extends: absent",
        )
        .replace("      light: \"#ffffff\"", "      unknown: \"\"")
        .replace("      css: \"--color-surface\"", "      CSS Name: invalid");
    let result = validate_presentation_registry_yaml(&source);

    assert!(!result.is_valid());
    assert_codes(
        &result,
        &[
            "JACQUES-REGISTRY-005",
            "JACQUES-REGISTRY-006",
            "JACQUES-REGISTRY-007",
            "JACQUES-REGISTRY-010",
            "JACQUES-REGISTRY-011",
        ],
    );
}

#[test]
fn reports_alias_missing_and_cycles_and_unresolved_defaults() {
    let source = r#"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: light
modes:
  - id: light
variables:
  - id: missing-value
    type: color
    values: {}
  - id: missing-alias
    type: color
    values:
      light: "{absent-variable}"
  - id: first-cycle
    type: color
    values:
      light: "{second-cycle}"
  - id: second-cycle
    type: color
    values:
      light: "{first-cycle}"
"#;
    let result = validate_presentation_registry_yaml(source);

    assert!(!result.is_valid());
    assert_codes(&result, &["JACQUES-REGISTRY-008", "JACQUES-REGISTRY-009"]);
}

#[test]
fn reports_mode_inheritance_cycles() {
    let source = VALID_REGISTRY
        .replace("defaultMode: dark", "defaultMode: light")
        .replace(
            "  - id: light\n  - id: dark\n    extends: light",
            "  - id: light\n    extends: dark\n  - id: dark\n    extends: light",
        );
    let result = validate_presentation_registry_yaml(&source);

    assert!(!result.is_valid());
    assert_codes(&result, &["JACQUES-REGISTRY-006"]);
}

#[test]
fn rejects_invalid_typed_contracts_deterministically() {
    let source = "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: x\n";
    let first = validate_presentation_registry_yaml(source);
    let second = validate_presentation_registry_yaml(source);

    assert!(first.registry.is_none());
    assert_eq!(first.report, second.report);
    assert_codes(&first, &["JACQUES-REGISTRY-002"]);
}

#[test]
fn rejects_duplicate_yaml_mapping_keys_at_every_registry_level() {
    let duplicate_root = VALID_REGISTRY.replace(
        "kind: jacques-presentation-registry",
        "kind: jacques-presentation-registry\nkind: jacques-presentation-registry",
    );
    let duplicate_mode =
        VALID_REGISTRY.replacen("  - id: light\n", "  - id: light\n    id: dark\n", 1);
    let duplicate_variable = VALID_REGISTRY.replacen(
        "  - id: color-base\n",
        "  - id: color-base\n    id: color-other\n",
        1,
    );
    let duplicate_value = VALID_REGISTRY.replacen(
        "      light: \"#ffffff\"",
        "      light: \"#ffffff\"\n      light: \"#000000\"",
        1,
    );

    for source in [
        duplicate_root,
        duplicate_mode,
        duplicate_variable,
        duplicate_value,
    ] {
        let result = validate_presentation_registry_yaml(&source);
        assert!(
            result.registry.is_none(),
            "{:#?}",
            result.report.diagnostics()
        );
        assert_codes(&result, &["JACQUES-REGISTRY-001"]);
    }
}

#[test]
fn runtime_validation_enforces_the_checked_in_schema() {
    let source = VALID_REGISTRY.replace(
        "    projections:\n      css: \"--color-surface\"",
        "    projections: null",
    );
    let result = validate_presentation_registry_yaml(&source);

    assert!(!result.is_valid());
    let diagnostic = result
        .report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-013")
        .expect("schema-only null projection must be diagnosed");
    assert_eq!(
        diagnostic.pointer.as_deref(),
        Some("/variables/1/projections")
    );
}

const ENRICHED_REGISTRY: &str = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: product-ui
version: 1.2.3
defaultMode: light
modes:
  - id: light
  - id: dark
variables:
  - id: color.canvas
    type: color
    domain: canvas
    label: Canvas
    description: Main application canvas.
    kind: color
    ownership: brand-derived
    derivesFrom: brand.canvas
    defaultValue: "#ffffff"
    values:
      light: "#ffffff"
      dark: "#102b3a"
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light, dark]
  - id: color.text
    type: color
    domain: text
    label: Text
    description: Main text over the canvas.
    kind: color
    ownership: application-owned
    defaultValue: "#102b3a"
    values:
      light: "#102b3a"
      dark: "#ffffff"
    editableInDev: false
    allowedScopes: [web]
    allowedModes: [light, dark]
    constraints:
      - kind: contrast
        foreground: color.text
        background: color.canvas
        minimumRatio: 4.5
  - id: control.height
    type: length
    domain: control
    label: Control height
    description: Default compact control height.
    kind: length
    ownership: application-owned
    defaultValue: 40px
    values:
      light: 40px
      dark: 40px
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light, dark]
    constraints:
      - kind: minimum
        value: 32
      - kind: maximum
        value: 48
      - kind: step
        value: 4
      - kind: unit
        value: px
  - id: panel.separation
    type: enum
    domain: panel
    label: Panel separation
    description: Preimplemented panel separation treatment.
    kind: enum
    ownership: application-owned
    defaultValue: border
    values:
      light: border
      dark: tonal
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light]
    recipe: panel-separation
    constraints:
      - kind: profiles
        allowed: [desktop]
"##;

#[test]
fn validates_enriched_semantic_metadata_constraints_and_recipes() {
    let result = validate_presentation_registry_yaml(ENRICHED_REGISTRY);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let variable = &result.registry.expect("registry should decode").variables[0];
    assert!(variable.is_editable_in_dev());
}

#[test]
fn context_resolution_enforces_mode_scope_and_profile_restrictions() {
    let registry = validate_presentation_registry_yaml(ENRICHED_REGISTRY)
        .registry
        .expect("registry should decode");
    let accepted = resolve_presentation_context(
        &registry,
        PresentationResolutionContext {
            mode_id: "light",
            scope_id: Some("web"),
            profile_id: Some("desktop"),
        },
    );
    assert!(accepted.is_valid(), "{:#?}", accepted.report.diagnostics());
    let rejected = resolve_presentation_context(
        &registry,
        PresentationResolutionContext {
            mode_id: "dark",
            scope_id: Some("native"),
            profile_id: None,
        },
    );
    assert!(!rejected.is_valid());
    assert!(
        rejected
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-REGISTRY-026")
    );
}

#[test]
fn refuses_incomplete_or_unsupported_semantic_contracts() {
    let incomplete = ENRICHED_REGISTRY.replace(
        "    editableInDev: true\n    allowedScopes",
        "    allowedScopes",
    );
    let incompatible = ENRICHED_REGISTRY.replace("    kind: length\n", "    kind: color\n");
    let arbitrary_recipe =
        ENRICHED_REGISTRY.replace("recipe: panel-separation", "recipe: arbitrary-css");
    let failed_constraints = ENRICHED_REGISTRY.replace("light: 40px", "light: 50px");
    for source in [
        incomplete,
        incompatible,
        arbitrary_recipe,
        failed_constraints,
    ] {
        let result = validate_presentation_registry_yaml(&source);
        assert!(
            !result.is_valid(),
            "{source}\n{:#?}",
            result.report.diagnostics()
        );
    }
}

#[test]
fn restricted_dtcg_refuses_to_silently_drop_enriched_variable_semantics() {
    let registry = validate_presentation_registry_yaml(ENRICHED_REGISTRY)
        .registry
        .expect("registry should decode");
    let projection = project_dtcg_2025_10(&registry);
    assert!(!projection.is_available());
    assert!(
        projection
            .issues
            .iter()
            .any(|issue| issue.code == "JACQUES-DTCG-023")
    );
}

fn assert_codes(result: &jacques_core::PresentationRegistryValidation, expected: &[&str]) {
    for code in expected {
        assert!(
            result
                .report
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == *code),
            "missing {code}: {:#?}",
            result.report.diagnostics()
        );
    }
}
