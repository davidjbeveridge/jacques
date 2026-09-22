//! Bounded generated-input coverage for semantic resolution.
//!
//! This proves deterministic resolution for valid literal-only alias chains
//! and selected closed constraints, surface scope, and recipe paths. It does
//! not substitute for generated coverage of every semantic constraint, recipe,
//! brand binding, generic policy deviation, approved override, or invalid-
//! registry diagnostic. Those are separate contract families.

use jacques_core::{
    SemanticResolutionContext, resolve_enriched_presentation_registry,
    validate_brand_snapshot_yaml, validate_enriched_presentation_registry_yaml,
};
use jacques_types::BrandSnapshotContract;
use proptest::prelude::*;

const BRAND: &str = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A dark-mode context must inherit a light-mode override through every
    /// generated alias, regardless of authored mode or variable order.
    #[test]
    fn inherited_mode_alias_chains_resolve_deterministically(
        chain_length in 1usize..8,
        value_suffix in "[a-z]{1,12}",
        reverse_modes in any::<bool>(),
        reverse_variables in any::<bool>(),
    ) {
        let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand fixture");
        let expected_source = generated_registry(
            chain_length,
            &value_suffix,
            DeclarationOrder::CANONICAL,
        );
        let source = generated_registry(
            chain_length,
            &value_suffix,
            DeclarationOrder::from_flags([reverse_modes, false, false, reverse_variables]),
        );
        let expected_decoded = validate_enriched_presentation_registry_yaml(&expected_source);
        prop_assert!(expected_decoded.is_valid(), "{:#?}", expected_decoded.report.diagnostics());
        let decoded = validate_enriched_presentation_registry_yaml(&source);
        prop_assert!(decoded.is_valid(), "{:#?}", decoded.report.diagnostics());

        let context = SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: None,
            surface_id: None,
        };
        let expected = resolve_enriched_presentation_registry(
            &expected_decoded.registry.expect("canonical typed registry"),
            &brand,
            context,
        );
        let actual = resolve_enriched_presentation_registry(
            &decoded.registry.expect("permuted typed registry"),
            &brand,
            context,
        );
        let terminal_id = format!("alias-{chain_length}");

        prop_assert!(actual.report.is_valid(), "{:#?}", actual.report.diagnostics());
        prop_assert_eq!(&actual, &expected);
        prop_assert_eq!(
            actual.values[&terminal_id].value.as_str(),
            format!("dark-{value_suffix}"),
        );
        prop_assert_eq!(
            actual.values[&terminal_id].provenance.len(),
            chain_length + 2,
        );
        prop_assert_eq!(
            actual.values[&terminal_id]
                .provenance
                .last()
                .expect("inherited mode provenance")
                .source
                .as_str(),
            "mode:light",
        );
    }

    /// A profile override must take precedence over an inherited mode override,
    /// while the final value is still checked against the finite numeric,
    /// mode, profile, and reference constraints. Declaration order must not
    /// affect either the value or the ordered diagnostic projection.
    #[test]
    fn capability_profile_constraints_and_aliases_are_deterministic(
        compact_units in 4u8..10,
        full_units in 10u8..16,
        use_compact in any::<bool>(),
        reverse_modes in any::<bool>(),
        reverse_profiles in any::<bool>(),
        reverse_variables in any::<bool>(),
    ) {
        let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand fixture");
        let expected_source = constrained_profile_registry(
            compact_units,
            full_units,
            DeclarationOrder::CANONICAL,
        );
        let source = constrained_profile_registry(
            compact_units,
            full_units,
            DeclarationOrder::from_flags([
                reverse_modes,
                reverse_profiles,
                false,
                reverse_variables,
            ]),
        );
        let expected_decoded = validate_enriched_presentation_registry_yaml(&expected_source);
        prop_assert!(expected_decoded.is_valid(), "{:#?}", expected_decoded.report.diagnostics());
        let decoded = validate_enriched_presentation_registry_yaml(&source);
        prop_assert!(decoded.is_valid(), "{:#?}", decoded.report.diagnostics());
        let profile = if use_compact { "compact" } else { "full" };
        let context = SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: Some(profile),
            surface_id: None,
        };

        let expected = resolve_enriched_presentation_registry(
            &expected_decoded.registry.expect("canonical typed registry"),
            &brand,
            context,
        );
        let actual = resolve_enriched_presentation_registry(
            &decoded.registry.expect("permuted typed registry"),
            &brand,
            context,
        );
        let expected_units = if use_compact { compact_units } else { full_units };

        prop_assert_eq!(&actual, &expected);
        prop_assert_eq!(
            actual.values["size"].value.as_str(),
            format!("{}px", u16::from(expected_units) * 2),
        );
        prop_assert_eq!(
            actual.values["size-alias"].value.as_str(),
            actual.values["size"].value.as_str()
        );
        prop_assert_eq!(
            actual.values["size"].provenance.last().expect("profile layer").source.as_str(),
            format!("profile:{profile}"),
        );
        let profile_constraint_failed = actual
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SEMANTIC-025" && item.message.contains("capability profile"));
        prop_assert_eq!(profile_constraint_failed, !use_compact, "{:#?}", actual.report.diagnostics());
    }

    /// Schema-valid closed constraints and recipes must retain their resolved
    /// values, provenance, and ordered diagnostics when the relevant authored
    /// declarations are permuted. The full profile deliberately selects only
    /// existing invalid final values; it does not invent a recipe or policy.
    #[test]
    fn closed_constraints_recipes_and_surface_scope_are_order_invariant(
        use_invalid_final_context in any::<bool>(),
        reverse_modes in any::<bool>(),
        reverse_profiles in any::<bool>(),
        reverse_surfaces in any::<bool>(),
        reverse_variables in any::<bool>(),
    ) {
        let brand = validate_brand_snapshot_yaml(BRAND).snapshot.expect("brand fixture");
        let expected = resolve_closed_constraint_registry(
            &brand,
            use_invalid_final_context,
            DeclarationOrder::CANONICAL,
        );
        let actual = resolve_closed_constraint_registry(
            &brand,
            use_invalid_final_context,
            DeclarationOrder::from_flags([
                reverse_modes,
                reverse_profiles,
                reverse_surfaces,
                reverse_variables,
            ]),
        );

        prop_assert_eq!(&actual, &expected);
        let profile = if use_invalid_final_context { "full" } else { "compact" };
        let expected_choice = if use_invalid_final_context { "boxed" } else { "raised" };
        prop_assert_eq!(actual.values["choice"].value.as_str(), expected_choice);
        prop_assert_eq!(
            actual.values["choice"]
                .provenance
                .last()
                .expect("profile provenance")
                .source
                .as_str(),
            format!("profile:{profile}"),
        );

        let codes = actual
            .report
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect::<Vec<_>>();
        if use_invalid_final_context {
            prop_assert_eq!(
                codes,
                vec![
                    "JACQUES-SEMANTIC-019",
                    "JACQUES-SEMANTIC-024",
                    "JACQUES-SEMANTIC-025",
                    "JACQUES-SEMANTIC-026",
                    "JACQUES-SEMANTIC-027",
                ],
            );
        } else {
            prop_assert!(codes.is_empty(), "{:#?}", actual.report.diagnostics());
        }
    }
}

fn generated_registry(chain_length: usize, value_suffix: &str, order: DeclarationOrder) -> String {
    let light_mode = "  - id: light\n";
    let dark_mode = "  - id: dark\n    extends: light\n";
    let modes = if order.reverse_modes() {
        format!("{dark_mode}{light_mode}")
    } else {
        format!("{light_mode}{dark_mode}")
    };

    let mut variables = vec![format!(
        "  - id: base\n    type: string\n    kind: enum\n    ownership: application-owned\n    resolution:\n      base: {{ kind: literal, value: \"light-{value_suffix}\" }}\n      modeOverrides:\n        light: {{ kind: literal, value: \"dark-{value_suffix}\" }}\n"
    )];
    for index in 1..=chain_length {
        let predecessor = if index == 1 {
            "base".to_owned()
        } else {
            format!("alias-{}", index - 1)
        };
        variables.push(format!(
            "  - id: alias-{index}\n    type: string\n    kind: enum\n    ownership: application-owned\n    resolution:\n      base: {{ kind: variable, id: {predecessor} }}\n"
        ));
    }
    if order.reverse_variables() {
        variables.reverse();
    }

    format!(
        "schemaVersion: \"1.1\"\nkind: jacques-presentation-registry\nid: generated-semantic-fixture\nversion: 1.1.0\ndefaultMode: light\nmodes:\n{modes}capabilityProfiles: []\nsurfaces: []\nvariables:\n{}",
        variables.concat(),
    )
}

fn constrained_profile_registry(
    compact_units: u8,
    full_units: u8,
    order: DeclarationOrder,
) -> String {
    let light_mode = "  - id: light\n";
    let dark_mode = "  - id: dark\n    extends: light\n";
    let modes = if order.reverse_modes() {
        format!("{dark_mode}{light_mode}")
    } else {
        format!("{light_mode}{dark_mode}")
    };
    let compact_profile = "  - id: compact\n";
    let full_profile = "  - id: full\n";
    let profiles = if order.reverse_profiles() {
        format!("{full_profile}{compact_profile}")
    } else {
        format!("{compact_profile}{full_profile}")
    };
    let size = format!(
        "  - id: size\n    type: dimension\n    kind: length\n    ownership: application-owned\n    resolution:\n      base: {{ kind: literal, value: \"24px\" }}\n      modeOverrides:\n        light: {{ kind: literal, value: \"20px\" }}\n      profileOverrides:\n        compact: {{ kind: literal, value: \"{}px\" }}\n        full: {{ kind: literal, value: \"{}px\" }}\n    constraints:\n      - kind: minimum\n        value: 8\n      - kind: maximum\n        value: 30\n      - kind: step\n        value: 2\n      - kind: unit\n        value: px\n      - kind: modes\n        allowed: [dark]\n      - kind: profiles\n        allowed: [compact]\n",
        u16::from(compact_units) * 2,
        u16::from(full_units) * 2,
    );
    let alias = "  - id: size-alias\n    type: dimension\n    kind: length\n    ownership: application-owned\n    resolution:\n      base: { kind: variable, id: size }\n    constraints:\n      - kind: references\n        ids: [size]\n";
    let variables = if order.reverse_variables() {
        format!("{alias}{size}")
    } else {
        format!("{size}{alias}")
    };

    format!(
        "schemaVersion: \"1.1\"\nkind: jacques-presentation-registry\nid: generated-profile-fixture\nversion: 1.1.0\ndefaultMode: light\nmodes:\n{modes}capabilityProfiles:\n{profiles}surfaces: []\nvariables:\n{variables}",
    )
}

#[derive(Clone, Copy)]
struct DeclarationOrder([bool; 4]);

impl DeclarationOrder {
    const CANONICAL: Self = Self([false, false, false, false]);

    const fn from_flags(flags: [bool; 4]) -> Self {
        Self(flags)
    }

    const fn reverse_modes(self) -> bool {
        self.0[0]
    }

    const fn reverse_profiles(self) -> bool {
        self.0[1]
    }

    const fn reverse_surfaces(self) -> bool {
        self.0[2]
    }

    const fn reverse_variables(self) -> bool {
        self.0[3]
    }
}

fn resolve_closed_constraint_registry(
    brand: &BrandSnapshotContract,
    use_invalid_final_context: bool,
    order: DeclarationOrder,
) -> jacques_core::SemanticResolution {
    let source = closed_constraint_registry(order);
    let decoded = validate_enriched_presentation_registry_yaml(&source);
    assert!(decoded.is_valid(), "{:#?}", decoded.report.diagnostics());
    resolve_enriched_presentation_registry(
        &decoded.registry.expect("typed schema-valid registry"),
        brand,
        SemanticResolutionContext {
            mode_id: "dark",
            capability_profile_id: Some(if use_invalid_final_context {
                "full"
            } else {
                "compact"
            }),
            surface_id: Some(if use_invalid_final_context {
                "ios"
            } else {
                "web"
            }),
        },
    )
}

fn closed_constraint_registry(order: DeclarationOrder) -> String {
    let light_mode = "  - id: light\n";
    let dark_mode = "  - id: dark\n    extends: light\n";
    let modes = if order.reverse_modes() {
        format!("{dark_mode}{light_mode}")
    } else {
        format!("{light_mode}{dark_mode}")
    };
    let compact_profile = "  - id: compact\n";
    let full_profile = "  - id: full\n";
    let profiles = if order.reverse_profiles() {
        format!("{full_profile}{compact_profile}")
    } else {
        format!("{compact_profile}{full_profile}")
    };
    let web_surface = "  - id: web\n";
    let ios_surface = "  - id: ios\n";
    let surfaces = if order.reverse_surfaces() {
        format!("{ios_surface}{web_surface}")
    } else {
        format!("{web_surface}{ios_surface}")
    };
    let background = "  - id: background\n    type: color\n    kind: color\n    ownership: application-owned\n    resolution:\n      base: { kind: literal, value: \"#000000\" }\n";
    let foreground = "  - id: foreground\n    type: color\n    kind: color\n    ownership: application-owned\n    resolution:\n      base: { kind: literal, value: \"#ffffff\" }\n      profileOverrides:\n        full: { kind: literal, value: \"#555555\" }\n";
    let motion = "  - id: motion\n    type: string\n    kind: enum\n    ownership: application-owned\n    resolution:\n      base: { kind: literal, value: restrained }\n      profileOverrides:\n        full: { kind: literal, value: expressive }\n    constraints:\n      - kind: enum-values\n        values: [restrained, expressive]\n";
    let choice = "  - id: choice\n    type: enum\n    kind: enum\n    ownership: application-owned\n    allowedScopes: [web]\n    resolution:\n      base: { kind: literal, value: border }\n      modeOverrides:\n        dark: { kind: literal, value: tonal }\n      profileOverrides:\n        compact: { kind: literal, value: raised }\n        full: { kind: literal, value: boxed }\n    constraints:\n      - kind: enum-values\n        values: [border, tonal, raised]\n      - kind: contrast\n        foreground: foreground\n        background: background\n        minimumRatio: 4.5\n      - kind: mutually-exclusive-combinations\n        forbiddenCombinations:\n          - matches:\n              - variableId: choice\n                value: boxed\n              - variableId: motion\n                value: expressive\n    recipe: panel-separation\n";
    let mut variables = [background, foreground, motion, choice];
    if order.reverse_variables() {
        variables.reverse();
    }

    format!(
        "schemaVersion: \"1.1\"\nkind: jacques-presentation-registry\nid: generated-closed-constraint-fixture\nversion: 1.1.0\ndefaultMode: light\nmodes:\n{modes}capabilityProfiles:\n{profiles}surfaces:\n{surfaces}variables:\n{}",
        variables.concat(),
    )
}
