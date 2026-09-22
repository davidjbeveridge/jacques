use jacques_core::{
    EnrichedPresentationRegistry, SemanticResolutionContext,
    resolve_enriched_presentation_registry, validate_brand_snapshot_yaml,
    validate_enriched_presentation_registry_yaml,
};

const BRAND: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");

const VALID: &str = r##"
schemaVersion: "1.1"
kind: jacques-presentation-registry
id: semantic-fixture
version: 1.1.0
defaultMode: light
modes:
  - id: light
  - id: dark
    extends: light
capabilityProfiles:
  - id: compact
  - id: full
surfaces:
  - id: web
  - id: ios
variables:
  - id: canvas
    type: color
    kind: color
    ownership: brand-derived
    derivesFrom: brand.color.canvas
    resolution:
      base: { kind: brand-color, id: brand-blue }
      modeOverrides:
        dark: { kind: brand-color, id: neutral-ink }
  - id: text
    type: color
    kind: color
    ownership: application-owned
    resolution:
      base: { kind: literal, value: "#ffffff" }
    constraints:
      - kind: contrast
        foreground: text
        background: canvas
        minimumRatio: 4.5
      - kind: modes
        allowed: [light, dark]
      - kind: profiles
        allowed: [compact, full]
  - id: link
    type: color
    kind: color
    ownership: application-owned
    resolution:
      base: { kind: variable, id: text }
    constraints:
      - kind: references
        ids: [text]
  - id: accent
    type: color
    kind: color
    ownership: application-override
    derivesFrom: brand.color.action-primary
    resolution:
      base: { kind: brand-color, id: brand-blue }
      modeOverrides:
        dark: { kind: literal, value: "#223344" }
      profileOverrides:
        compact: { kind: literal, value: "#334455" }
  - id: size
    type: dimension
    kind: length
    ownership: application-owned
    resolution:
      base: { kind: literal, value: "12px" }
      profileOverrides:
        compact: { kind: literal, value: "8px" }
    constraints:
      - kind: minimum
        value: 10
      - kind: maximum
        value: 20
      - kind: step
        value: 2
      - kind: unit
        value: px
  - id: title-font
    type: font-family
    kind: font-family
    ownership: application-override
    derivesFrom: brand.typography.ui
    allowedScopes: [web]
    resolution:
      base: { kind: brand-font-family, id: ui }
  - id: density
    type: string
    kind: enum
    ownership: application-owned
    resolution:
      base: { kind: literal, value: comfortable }
      profileOverrides:
        compact: { kind: literal, value: compact }
    constraints:
      - kind: enum-values
        values: [comfortable, compact]
      - kind: mutually-exclusive-combinations
        forbiddenCombinations:
          - matches:
              - variableId: density
                value: compact
              - variableId: motion
                value: expressive
  - id: panel-separation
    type: enum
    kind: enum
    ownership: application-owned
    resolution:
      base: { kind: literal, value: border }
      modeOverrides:
        dark: { kind: literal, value: tonal }
      profileOverrides:
        compact: { kind: literal, value: raised }
    recipe: panel-separation
  - id: motion
    type: string
    kind: enum
    ownership: application-owned
    resolution:
      base: { kind: literal, value: restrained }
    constraints:
      - kind: enum-values
        values: [restrained, expressive]
  - id: transition-duration
    type: duration
    kind: duration
    ownership: application-owned
    resolution:
      base: { kind: literal, value: "120ms" }
    constraints:
      - kind: unit
        value: ms
approvedBrandOverrides:
  - id: application-accent
    variableId: accent
    brandDerivedValue: { kind: brand-color, id: brand-blue }
    applicationValue: { kind: literal, value: "#112233" }
    reason: Application contrast palette is independently governed.
    date: "2026-08-28"
    decisionRecordLink: decisions/application-accent.md
    brandSnapshotId: example-brand
    brandSnapshotVersion: 0.1.0
  - id: interface-typeface
    variableId: title-font
    brandDerivedValue: { kind: brand-font-family, id: ui }
    applicationValue: { kind: literal, value: "Atkinson Hyperlegible" }
    reason: Application legibility requirement.
    date: "2026-08-28"
    brandSnapshotId: example-brand
    brandSnapshotVersion: 0.1.0
"##;

#[test]
fn resolves_brand_mode_profile_surface_and_provenance_deterministically() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let registry = validate_enriched_presentation_registry_yaml(VALID);
    assert!(registry.is_valid(), "{:#?}", registry.report.diagnostics());
    let registry = registry.registry.expect("registry");
    let light = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "light",
            capability_profile_id: Some("full"),
            surface_id: Some("web"),
        },
    );
    assert!(light.report.is_valid(), "{:#?}", light.report.diagnostics());
    assert_eq!(light.values["accent"].value, "#112233");
    assert_eq!(light.values["canvas"].value, "#0F4C81");
    assert_eq!(light.values["title-font"].value, "Atkinson Hyperlegible");
    assert_eq!(light.values["link"].value, "#ffffff");
    assert_eq!(light.values["panel-separation"].value, "border");
    assert_eq!(
        light.values["canvas"].derives_from.as_deref(),
        Some("brand.color.canvas")
    );
    assert_eq!(
        light.values["accent"].derives_from.as_deref(),
        Some("brand.color.action-primary")
    );
    assert_eq!(light.values["text"].derives_from, None);
    assert_eq!(light.values["accent"].provenance.len(), 2);
    assert_eq!(
        light.values["accent"].provenance[1].layer,
        "approved-application-override"
    );
    let dark = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: Some("compact"),
            surface_id: Some("web"),
        },
    );
    assert!(
        !dark.report.is_valid(),
        "range must run after profile override"
    );
    assert!(
        dark.report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-022")
    );
    assert_eq!(dark.values["canvas"].value, "#102B3A");
    assert_eq!(dark.values["title-font"].value, "Atkinson Hyperlegible");
    assert_eq!(
        dark.values["accent"]
            .provenance
            .last()
            .expect("layer")
            .layer,
        "profile"
    );
    assert_eq!(dark.values["accent"].value, "#334455");
    assert_eq!(dark.values["size"].value, "8px");
    assert_eq!(dark.values["panel-separation"].value, "raised");
    let again = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: Some("compact"),
            surface_id: Some("web"),
        },
    );
    assert_eq!(dark, again);
}

#[test]
fn preserves_explicit_derivation_metadata_through_validation_and_resolution() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let validation = validate_enriched_presentation_registry_yaml(VALID);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let registry = validation.registry.expect("registry");

    let serialized = serde_json::to_value(&registry).expect("registry serializes");
    assert_eq!(
        serialized["variables"][0]["derivesFrom"],
        serde_json::json!("brand.color.canvas")
    );
    let round_tripped: EnrichedPresentationRegistry =
        serde_json::from_value(serialized).expect("registry deserializes");
    assert_eq!(round_tripped, registry);

    let resolution = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "light",
            capability_profile_id: Some("full"),
            surface_id: Some("web"),
        },
    );
    assert!(
        resolution.report.is_valid(),
        "{:#?}",
        resolution.report.diagnostics()
    );
    let canvas = &resolution.values["canvas"];
    assert_eq!(canvas.derives_from.as_deref(), Some("brand.color.canvas"));
    assert_eq!(
        serde_json::to_value(canvas).expect("resolved value serializes")["derivesFrom"],
        serde_json::json!("brand.color.canvas")
    );
    let text = &resolution.values["text"];
    assert_eq!(text.derives_from, None);
    assert!(
        serde_json::to_value(text)
            .expect("resolved value serializes")
            .get("derivesFrom")
            .is_none()
    );
}

#[test]
fn preserves_v11_legacy_variables_without_explicit_derivation_metadata() {
    let legacy = VALID
        .replacen("    derivesFrom: brand.color.canvas\n", "", 1)
        .replacen("    derivesFrom: brand.color.action-primary\n", "", 1)
        .replacen("    derivesFrom: brand.typography.ui\n", "", 1);
    let validation = validate_enriched_presentation_registry_yaml(&legacy);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let registry = validation.registry.expect("legacy registry");
    assert_eq!(registry.variables[0].derives_from, None);
    assert_eq!(registry.variables[3].derives_from, None);
    assert_eq!(registry.variables[5].derives_from, None);
}

#[test]
fn rejects_derivation_metadata_on_application_owned_variables() {
    let source = VALID.replacen(
        "  - id: text\n    type: color\n    kind: color\n    ownership: application-owned\n",
        "  - id: text\n    type: color\n    kind: color\n    ownership: application-owned\n    derivesFrom: brand.color.text\n",
        1,
    );
    let first = validate_enriched_presentation_registry_yaml(&source);
    let second = validate_enriched_presentation_registry_yaml(&source);
    assert!(first.registry.is_some());
    assert_eq!(first.report, second.report);
    let diagnostics = first
        .report
        .diagnostics()
        .iter()
        .filter(|item| item.code == "JACQUES-SEMANTIC-028")
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1, "{:#?}", first.report.diagnostics());
    assert!(
        diagnostics[0]
            .message
            .contains("Application-owned variable 'text' must not declare derivesFrom")
    );

    let malformed = VALID.replacen("brand.color.canvas", "../brand", 1);
    let malformed_validation = validate_enriched_presentation_registry_yaml(&malformed);
    assert!(malformed_validation.registry.is_none());
    assert!(
        malformed_validation
            .report
            .diagnostics()
            .iter()
            .all(|item| item.code == "JACQUES-SEMANTIC-002")
    );
    assert!(
        malformed_validation
            .report
            .diagnostics()
            .iter()
            .any(|item| item.message.contains("/variables/0/derivesFrom"))
    );
}

#[test]
fn approved_brand_override_declaration_order_preserves_complete_resolution() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let (prefix, overrides) = VALID
        .split_once("approvedBrandOverrides:\n")
        .expect("approved overrides");
    let (accent, typeface) = overrides
        .split_once("  - id: interface-typeface\n")
        .expect("two approved overrides");
    let reordered =
        format!("{prefix}approvedBrandOverrides:\n  - id: interface-typeface\n{typeface}{accent}");

    let canonical = validate_enriched_presentation_registry_yaml(VALID);
    let reordered_validation = validate_enriched_presentation_registry_yaml(&reordered);
    assert!(
        canonical.is_valid(),
        "{:#?}",
        canonical.report.diagnostics()
    );
    assert!(
        reordered_validation.is_valid(),
        "{:#?}",
        reordered_validation.report.diagnostics()
    );
    let context = SemanticResolutionContext {
        mode_id: "light",
        capability_profile_id: Some("full"),
        surface_id: Some("web"),
    };
    let expected = resolve_enriched_presentation_registry(
        &canonical.registry.expect("canonical registry"),
        &brand,
        context,
    );
    let actual = resolve_enriched_presentation_registry(
        &reordered_validation.registry.expect("reordered registry"),
        &brand,
        context,
    );

    assert!(
        expected.report.is_valid(),
        "{:#?}",
        expected.report.diagnostics()
    );
    assert_eq!(expected.values["accent"].value, "#112233");
    assert_eq!(expected.values["title-font"].value, "Atkinson Hyperlegible");
    assert_eq!(
        expected.values["accent"]
            .provenance
            .last()
            .expect("approved override provenance")
            .layer,
        "approved-application-override"
    );
    assert_eq!(actual, expected);
    assert_eq!(
        actual,
        resolve_enriched_presentation_registry(
            &validate_enriched_presentation_registry_yaml(&reordered)
                .registry
                .expect("reordered registry on repeat"),
            &brand,
            context,
        )
    );
}

#[test]
fn recipe_contract_is_closed_and_validated_after_contextual_resolution() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let invalid_recipe = VALID.replace("recipe: panel-separation", "recipe: arbitrary-css");
    let schema_failed = validate_enriched_presentation_registry_yaml(&invalid_recipe);
    assert!(schema_failed.registry.is_none());
    assert!(
        schema_failed
            .report
            .diagnostics()
            .iter()
            .all(|item| item.code == "JACQUES-SEMANTIC-002")
    );

    let invalid_value = VALID.replace(
        "compact: { kind: literal, value: raised }",
        "compact: { kind: literal, value: boxed }",
    );
    let validation = validate_enriched_presentation_registry_yaml(&invalid_value);
    assert!(validation.is_valid());
    let registry = validation.registry.expect("schema-valid registry");
    let resolution = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: Some("compact"),
            surface_id: Some("web"),
        },
    );
    assert_eq!(resolution.values["panel-separation"].value, "boxed");
    assert!(
        resolution
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-027")
    );
    assert_eq!(
        resolution,
        resolve_enriched_presentation_registry(
            &registry,
            &brand,
            SemanticResolutionContext {
                mode_id: "dark",
                capability_profile_id: Some("compact"),
                surface_id: Some("web"),
            },
        )
    );
}

#[test]
fn schema_validation_precedes_typed_deserialization() {
    let bad = VALID.replace("surfaces:\n", "unknownTopLevel: true\nsurfaces:\n");
    let decoded = validate_enriched_presentation_registry_yaml(&bad);
    assert!(decoded.registry.is_none());
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .all(|item| item.code == "JACQUES-SEMANTIC-002")
    );
}

#[test]
fn rejects_graph_identity_type_ownership_scope_and_override_ambiguity() {
    let bad = VALID
        .replace("    extends: light", "    extends: dark")
        .replace("allowedScopes: [web]", "allowedScopes: [missing]")
        .replace("base: { kind: variable, id: text }", "base: { kind: variable, id: canvas }")
        .replace("approvedBrandOverrides:\n", "approvedBrandOverrides:\n  - id: duplicate-accent\n    variableId: accent\n    brandDerivedValue: { kind: brand-color, id: brand-blue }\n    applicationValue: { kind: literal, value: \"#111111\" }\n    reason: Duplicate should fail.\n    date: \"2026-08-28\"\n    brandSnapshotId: example-brand\n    brandSnapshotVersion: 0.1.0\n");
    let decoded = validate_enriched_presentation_registry_yaml(&bad);
    assert!(decoded.registry.is_some());
    let codes = decoded
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-SEMANTIC-006"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-008"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-012"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-013"));
}

#[test]
fn checks_type_and_kind_at_every_expression_layer() {
    let bad = VALID
        .replacen(
            "base: { kind: brand-color, id: brand-blue }",
            "base: { kind: brand-font-family, id: ui }",
            1,
        )
        .replace(
            "dark: { kind: literal, value: \"#223344\" }",
            "dark: { kind: brand-font-family, id: ui }",
        )
        .replace(
            "compact: { kind: literal, value: \"#334455\" }",
            "compact: { kind: variable, id: size }",
        )
        .replacen(
            "applicationValue: { kind: literal, value: \"#112233\" }",
            "applicationValue: { kind: variable, id: size }",
            1,
        )
        .replace(
            "type: dimension\n    kind: length",
            "type: number\n    kind: length",
        );
    let decoded = validate_enriched_presentation_registry_yaml(&bad);
    assert!(decoded.registry.is_some());
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-SEMANTIC-011")
            .count()
            >= 5,
        "{:#?}",
        decoded.report.diagnostics()
    );
}

#[test]
fn rejects_missing_brand_stale_snapshot_and_unknown_context() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let bad = VALID
        .replace("id: brand-blue", "id: missing-color")
        .replace("brandSnapshotVersion: 0.1.0", "brandSnapshotVersion: 9.0.0");
    let decoded = validate_enriched_presentation_registry_yaml(&bad);
    let registry = decoded.registry.expect("schema-valid registry");
    let resolution = resolve_enriched_presentation_registry(
        &registry,
        &brand,
        SemanticResolutionContext {
            mode_id: "missing",
            capability_profile_id: Some("missing"),
            surface_id: Some("missing"),
        },
    );
    let codes = resolution
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-SEMANTIC-004"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-014"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-015"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-007"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-008"));
}

#[test]
fn detects_contextual_variable_cycles_and_duplicate_context_identities() {
    let cyclic = VALID.replace(
        "      base: { kind: literal, value: \"#ffffff\" }\n    constraints:",
        "      base: { kind: literal, value: \"#ffffff\" }\n      profileOverrides:\n        compact: { kind: variable, id: link }\n    constraints:",
    );
    let decoded = validate_enriched_presentation_registry_yaml(&cyclic);
    assert!(decoded.registry.is_some());
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-010")
    );

    let masked_base_cycle = VALID.replace(
        "      base: { kind: literal, value: \"#ffffff\" }\n    constraints:",
        "      base: { kind: variable, id: link }\n      modeOverrides:\n        light: { kind: literal, value: \"#ffffff\" }\n        dark: { kind: literal, value: \"#ffffff\" }\n    constraints:",
    );
    let decoded = validate_enriched_presentation_registry_yaml(&masked_base_cycle);
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-010"),
        "masked lower-precedence cycles must still fail closed"
    );

    let duplicates = VALID
        .replace("  - id: full\n", "  - id: full\n  - id: full\n")
        .replace("  - id: ios\n", "  - id: ios\n  - id: ios\n");
    let decoded = validate_enriched_presentation_registry_yaml(&duplicates);
    assert!(decoded.registry.is_some());
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .filter(|item| item.code == "JACQUES-SEMANTIC-005")
            .count()
            >= 2
    );
}

#[test]
fn enforces_every_constraint_against_the_final_context_value() {
    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let cases = [
        (
            VALID.replace(
                "compact: { kind: literal, value: \"8px\" }",
                "compact: { kind: literal, value: \"8rem\" }",
            ),
            "JACQUES-SEMANTIC-025",
        ),
        (
            VALID.replace(
                "compact: { kind: literal, value: compact }",
                "compact: { kind: literal, value: dense }",
            ),
            "JACQUES-SEMANTIC-025",
        ),
        (
            VALID.replace(
                "base: { kind: variable, id: text }",
                "base: { kind: literal, value: \"#ffffff\" }",
            ),
            "JACQUES-SEMANTIC-023",
        ),
        (
            VALID.replace("allowed: [light, dark]", "allowed: [light]"),
            "JACQUES-SEMANTIC-025",
        ),
        (
            VALID.replace("allowed: [compact, full]", "allowed: [full]"),
            "JACQUES-SEMANTIC-025",
        ),
        (
            VALID.replace(
                "base: { kind: literal, value: \"#ffffff\" }",
                "base: { kind: literal, value: \"#102B3A\" }",
            ),
            "JACQUES-SEMANTIC-024",
        ),
    ];
    for (source, expected) in cases {
        let decoded = validate_enriched_presentation_registry_yaml(&source);
        assert!(
            decoded.registry.is_some(),
            "{:#?}",
            decoded.report.diagnostics()
        );
        let resolution = resolve_enriched_presentation_registry(
            &decoded.registry.expect("registry"),
            &brand,
            SemanticResolutionContext {
                mode_id: "dark",
                capability_profile_id: Some("compact"),
                surface_id: Some("web"),
            },
        );
        assert!(
            resolution
                .report
                .diagnostics()
                .iter()
                .any(|item| item.code == expected),
            "expected {expected}: {:#?}",
            resolution.report.diagnostics()
        );
    }
}

#[test]
fn malformed_constraints_and_override_audit_records_fail_closed() {
    let malformed = [
        VALID.replace("value: 2", "value: 0"),
        VALID.replace("background: canvas", "background: missing"),
        VALID.replace("ids: [text]", "ids: [missing]"),
        VALID.replace("allowed: [light, dark]", "allowed: [light, missing]"),
        VALID.replace("date: \"2026-08-28\"", "date: \"2026-99-99\""),
    ];
    for source in malformed {
        let decoded = validate_enriched_presentation_registry_yaml(&source);
        assert!(!decoded.is_valid());
    }

    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let mismatch = VALID
        .replacen(
            "brandDerivedValue: { kind: brand-color, id: brand-blue }",
            "brandDerivedValue: { kind: brand-color, id: neutral-ink }",
            1,
        )
        .replacen(
            "brandSnapshotId: example-brand",
            "brandSnapshotId: other-brand",
            1,
        );
    let decoded = validate_enriched_presentation_registry_yaml(&mismatch);
    assert!(decoded.is_valid(), "{:#?}", decoded.report.diagnostics());
    let resolution = resolve_enriched_presentation_registry(
        &decoded.registry.expect("registry"),
        &brand,
        SemanticResolutionContext {
            mode_id: "light",
            capability_profile_id: Some("full"),
            surface_id: Some("web"),
        },
    );
    let codes = resolution
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-SEMANTIC-013"));
    assert!(codes.contains(&"JACQUES-SEMANTIC-014"));
}

#[test]
fn canonical_unit_families_reject_cross_dimension_bypasses() {
    let cases = [
        VALID
            .replace(
                "base: { kind: literal, value: \"12px\" }",
                "base: { kind: literal, value: \"12ms\" }",
            )
            .replacen("value: px", "value: ms", 1),
        VALID
            .replace(
                "base: { kind: literal, value: \"120ms\" }",
                "base: { kind: literal, value: \"120px\" }",
            )
            .replace("value: ms", "value: px"),
        VALID
            .replace(
                "type: dimension\n    kind: length",
                "type: number\n    kind: number",
            )
            .replace(
                "base: { kind: literal, value: \"12px\" }",
                "base: { kind: literal, value: \"12\" }",
            )
            .replace(
                "compact: { kind: literal, value: \"8px\" }",
                "compact: { kind: literal, value: \"8\" }",
            ),
    ];
    for source in cases {
        let decoded = validate_enriched_presentation_registry_yaml(&source);
        assert!(decoded.registry.is_some());
        assert!(
            decoded.report.diagnostics().iter().any(|item| matches!(
                item.code.as_str(),
                "JACQUES-SEMANTIC-011" | "JACQUES-SEMANTIC-022"
            )),
            "{:#?}",
            decoded.report.diagnostics()
        );
    }
}

#[test]
fn duplicate_scalar_and_mutually_exclusive_constraints_fail_deterministically() {
    let duplicate = VALID.replace(
        "      - kind: minimum\n        value: 10",
        "      - kind: minimum\n        value: 10\n      - kind: minimum\n        value: 100",
    );
    let first = validate_enriched_presentation_registry_yaml(&duplicate);
    let second = validate_enriched_presentation_registry_yaml(&duplicate);
    assert_eq!(first, second);
    assert!(
        first
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-022" && item.message.contains("duplicate"))
    );

    let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand");
    let forbidden = VALID.replace(
        "base: { kind: literal, value: restrained }",
        "base: { kind: literal, value: expressive }",
    );
    let decoded = validate_enriched_presentation_registry_yaml(&forbidden);
    assert!(decoded.is_valid(), "{:#?}", decoded.report.diagnostics());
    let resolution = resolve_enriched_presentation_registry(
        &decoded.registry.expect("registry"),
        &brand,
        SemanticResolutionContext {
            mode_id: "light",
            capability_profile_id: Some("compact"),
            surface_id: Some("web"),
        },
    );
    assert!(
        resolution
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-026")
    );

    let malformed = VALID.replace(
        "              - variableId: motion\n                value: expressive",
        "              - variableId: density\n                value: expressive",
    );
    let decoded = validate_enriched_presentation_registry_yaml(&malformed);
    assert!(decoded.registry.is_some());
    assert!(
        decoded
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-026")
    );

    let executable = VALID.replace(
        "              - variableId: motion\n                value: expressive",
        "              - variableId: motion\n                value: expressive\n                expression: arbitrary-code",
    );
    let decoded = validate_enriched_presentation_registry_yaml(&executable);
    assert!(
        decoded.registry.is_none(),
        "the constraint shape must remain closed"
    );
}
