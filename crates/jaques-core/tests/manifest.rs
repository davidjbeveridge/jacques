use jaques_core::validate_manifest_yaml;

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jaques.yaml");

#[test]
fn parses_and_validates_the_minimal_manifest() {
    let source = format!("{MINIMAL_MANIFEST}\nx-a: {{}}\n");
    let result = validate_manifest_yaml(&source);

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let manifest = result.manifest.expect("valid source should parse");
    assert_eq!(manifest.id, "minimal-workspace");
    assert!(manifest.design.surface_contracts.is_empty());
    assert_eq!(manifest.surfaces[0].adapter.id, "jaques/react-css-modules");
    assert_eq!(
        manifest
            .extensions
            .get("x-example-vendor")
            .and_then(|value| value.get("preserved"))
            .and_then(serde_json::Value::as_bool),
        Some(true)
    );
    assert!(
        serde_json::to_string(&manifest)
            .expect("manifest should serialize")
            .contains("\"x-example-vendor\":{\"preserved\":true}")
    );
    assert!(manifest.extensions.contains_key("x-a"));
}

#[test]
fn validates_review_visible_strict_simple_policy_deviations() {
    let source = MINIMAL_MANIFEST.replace(
        "  releaseChannel: development",
        "  releaseChannel: development\n  deviations:\n    schemaVersion: jaques-policy-deviations/v1\n    policyId: strict-simple\n    items:\n      - id: allow-runtime-css-in-js\n        ruleId: strict-simple.runtime-css-in-js\n        surfaceIds: [web]\n        reason: Required temporarily while the owned editor surface is migrated.",
    );
    assert!(validate_manifest_yaml(&source).is_valid());

    let unicode_reason = "é".repeat(1000);
    let unicode_valid = source.replace(
        "reason: Required temporarily while the owned editor surface is migrated.",
        &format!("reason: \"{unicode_reason}\""),
    );
    assert!(validate_manifest_yaml(&unicode_valid).is_valid());
    let unicode_too_long = unicode_valid.replace(&unicode_reason, &"é".repeat(1001));
    assert!(!validate_manifest_yaml(&unicode_too_long).is_valid());

    for invalid in [
        source.replace("strict-simple.runtime-css-in-js", "strict-simple.unknown"),
        source.replace("surfaceIds: [web]", "surfaceIds: [web, web]"),
        source.replace("surfaceIds: [web]", "surfaceIds: [native]"),
        source.replace(
            "reason: Required temporarily while the owned editor surface is migrated.",
            "reason: ' Required temporarily while the owned editor surface is migrated.'",
        ),
        source.replace("profile: jaques", "profile: portable"),
    ] {
        assert!(!validate_manifest_yaml(&invalid).is_valid(), "{invalid}");
    }
}

#[test]
fn rejects_unknown_ordinary_keys() {
    let source = format!("{MINIMAL_MANIFEST}\nundocumented: true\n");
    let result = validate_manifest_yaml(&source);

    assert!(!result.is_valid());
    assert!(has_code(&result, "JAQUES-MANIFEST-007"));
}

#[test]
fn rejects_duplicate_yaml_mapping_keys_before_manifest_decoding() {
    let source = MINIMAL_MANIFEST.replace(
        "kind: jaques-manifest",
        "kind: jaques-manifest\nkind: jaques-manifest",
    );
    let result = validate_manifest_yaml(&source);

    assert!(result.manifest.is_none());
    assert!(has_code(&result, "JAQUES-MANIFEST-001"));
}

#[test]
fn rejects_unsafe_paths_and_secret_like_keys_even_in_extensions() {
    let unsafe_path = MINIMAL_MANIFEST.replace("path: app", "path: ../app");
    let unsafe_result = validate_manifest_yaml(&unsafe_path);
    assert!(has_code(&unsafe_result, "JAQUES-MANIFEST-008"));

    for secret_key in ["token", "accessToken", "clientSecret", "credentials"] {
        let secret_source =
            MINIMAL_MANIFEST.replace("preserved: true", &format!("{secret_key}: not-a-secret"));
        let secret_result = validate_manifest_yaml(&secret_source);
        assert!(has_code(&secret_result, "JAQUES-MANIFEST-011"));
    }
}

#[test]
fn requires_generated_roots_to_name_their_containing_surface() {
    let source = MINIMAL_MANIFEST.replace("owner: web", "owner: unrelated");
    let result = validate_manifest_yaml(&source);

    assert!(!result.is_valid());
    assert!(has_code(&result, "JAQUES-MANIFEST-009"));
}

#[test]
fn accepts_a_workspace_root_surface_with_a_nested_generated_root() {
    let source = MINIMAL_MANIFEST
        .replace("path: app/src/jaques", "path: src/jaques")
        .replace("path: app", "path: .");
    let result = validate_manifest_yaml(&source);

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
}

#[test]
fn requires_semantic_adapter_version_requirements() {
    let source = MINIMAL_MANIFEST.replace("version: ^0.1", "version: not-a-semver-requirement");
    let result = validate_manifest_yaml(&source);

    assert!(!result.is_valid());
    assert!(has_code(&result, "JAQUES-MANIFEST-010"));
}

#[test]
fn validates_skill_bindings_without_machine_paths() {
    let result = validate_manifest_yaml(MINIMAL_MANIFEST);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result.manifest.expect("manifest").skills.bindings["review.novice-usability"].prefer,
        ["interface-intuition-audit"]
    );

    let invalid = MINIMAL_MANIFEST.replace("review.novice-usability", "review");
    assert!(has_code(
        &validate_manifest_yaml(&invalid),
        "JAQUES-MANIFEST-012"
    ));
    let duplicate = MINIMAL_MANIFEST.replace("- jaques-review", "- interface-intuition-audit");
    assert!(has_code(
        &validate_manifest_yaml(&duplicate),
        "JAQUES-MANIFEST-013"
    ));
}

#[test]
fn validates_optional_surface_contract_bindings() {
    let source = MINIMAL_MANIFEST.replace(
        "  registry: presentation-registry.yaml",
        "  surfaceContracts:\n    web: DESIGN.md\n  registry: presentation-registry.yaml",
    );
    let result = validate_manifest_yaml(&source);

    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result.manifest.expect("manifest").design.surface_contracts["web"],
        "DESIGN.md"
    );
}

#[test]
fn validates_an_optional_content_addressed_four_way_drift_binding() {
    let source = MINIMAL_MANIFEST
        .replace("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"")
        .replace(
            "  registry: presentation-registry.yaml",
            "  driftBinding:\n    schemaVersion: jaques-four-way-drift-binding/v1\n    path: .jaques/drift/four-way.yaml\n    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml",
        );
    let result = validate_manifest_yaml(&source);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    assert_eq!(
        result
            .manifest
            .expect("manifest")
            .design
            .drift_binding
            .expect("binding")
            .path,
        ".jaques/drift/four-way.yaml"
    );

    let invalid = source.replace("sha256:aaaaaaaa", "sha256:AAAAAAAA");
    assert!(has_code(
        &validate_manifest_yaml(&invalid),
        "JAQUES-MANIFEST-017"
    ));
    let legacy = invalid.replace("schemaVersion: \"1.1\"", "schemaVersion: \"1.0\"");
    assert!(has_code(
        &validate_manifest_yaml(&legacy),
        "JAQUES-MANIFEST-017"
    ));

    let unknown_binding_field = source.replace(
        "    path: .jaques/drift/four-way.yaml",
        "    path: .jaques/drift/four-way.yaml\n    extra: true",
    );
    assert!(has_code(
        &validate_manifest_yaml(&unknown_binding_field),
        "JAQUES-MANIFEST-006"
    ));
}

#[test]
fn rejects_surface_contracts_with_unknown_surfaces_or_nonunique_entry_points() {
    let unknown_surface = MINIMAL_MANIFEST.replace(
        "  registry: presentation-registry.yaml",
        "  surfaceContracts:\n    native: DESIGN.md\n  registry: presentation-registry.yaml",
    );
    assert!(has_code(
        &validate_manifest_yaml(&unknown_surface),
        "JAQUES-MANIFEST-009"
    ));

    let duplicate_entry_point = MINIMAL_MANIFEST
        .replace(
            "  entryPoints:\n    - DESIGN.md",
            "  entryPoints:\n    - DESIGN.md\n    - DESIGN.md",
        )
        .replace(
            "  registry: presentation-registry.yaml",
            "  surfaceContracts:\n    web: DESIGN.md\n  registry: presentation-registry.yaml",
        );
    assert!(has_code(
        &validate_manifest_yaml(&duplicate_entry_point),
        "JAQUES-MANIFEST-009"
    ));
}

#[test]
fn rejects_duplicate_entry_points_without_a_surface_binding_and_shared_surface_leaves() {
    let duplicate_entry_point = MINIMAL_MANIFEST.replace(
        "  entryPoints:\n    - DESIGN.md",
        "  entryPoints:\n    - DESIGN.md\n    - DESIGN.md",
    );
    assert!(has_code(
        &validate_manifest_yaml(&duplicate_entry_point),
        "JAQUES-MANIFEST-009"
    ));

    let two_surfaces = MINIMAL_MANIFEST
        .replace(
            "surfaces:\n  - id: web",
            "surfaces:\n  - id: native\n    path: native\n    adapter:\n      id: jaques/swiftui\n      version: ^0.1\n    capabilityProfile: native-default\n  - id: web",
        )
        .replace(
            "  registry: presentation-registry.yaml",
            "  surfaceContracts:\n    native: DESIGN.md\n    web: DESIGN.md\n  registry: presentation-registry.yaml",
        );
    assert!(has_code(
        &validate_manifest_yaml(&two_surfaces),
        "JAQUES-MANIFEST-009"
    ));
}

#[test]
fn reports_schema_and_surface_conflicts_deterministically() {
    let source = MINIMAL_MANIFEST
        .replace("schemaVersion: \"1.0\"", "schemaVersion: \"2.0\"")
        .replace(
            "generated:\n",
            "  - id: nested\n    path: app/child\n    adapter:\n      id: jaques/test\n      version: ^0.1\n    capabilityProfile: child\n\ngenerated:\n",
        );
    let result = validate_manifest_yaml(&source);

    assert!(!result.is_valid());
    assert_eq!(
        result
            .report
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect::<Vec<_>>(),
        vec!["JAQUES-MANIFEST-003", "JAQUES-MANIFEST-009"]
    );
}

fn has_code(result: &jaques_core::ManifestValidation, expected: &str) -> bool {
    result
        .report
        .diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.code == expected)
}
