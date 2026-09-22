use jacques_core::{SkillProviderSource, validate_skill_provider_catalog_yaml};
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-skill-provider-catalog.schema.json");
const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const CATALOG: &str = "schemaVersion: 1\nkind: jacques-skill-provider-catalog\nproviders:\n  - source: workspace\n    skill: interface-intuition-audit\n    skillPath: skills/interface-intuition-audit/SKILL.md\n    skillSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    descriptorPath: skills/interface-intuition-audit/jacques-skill.yaml\n    descriptorSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n  - source: bundled\n    skill: jacques-review\n    skillPath: skills/jacques-review/SKILL.md\n    skillSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    descriptorPath: skills/jacques-review/jacques-skill.yaml\n    descriptorSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n";

#[test]
fn schema_is_meta_valid_and_closed() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let fixture: Value = yaml_serde::from_str(CATALOG).expect("fixture YAML");
    assert!(validator.is_valid(&fixture));
    let mut invalid = fixture;
    invalid["providers"][0]["ordinary"] = Value::Bool(true);
    assert!(!validator.is_valid(&invalid));
}

#[test]
fn validates_content_addressed_providers() {
    let result = validate_skill_provider_catalog_yaml(CATALOG);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let catalog = result.catalog.expect("valid catalog");
    assert_eq!(catalog.kind, "jacques-skill-provider-catalog");
    assert_eq!(catalog.providers.len(), 2);
    assert_eq!(catalog.providers[0].source, SkillProviderSource::Workspace);
    assert_eq!(catalog.providers[0].skill_sha256, DIGEST);
}

#[test]
fn rejects_unsafe_paths_bad_digests_and_duplicate_source_skill_identity() {
    let source = CATALOG
        .replace("skills/interface-intuition-audit/SKILL.md", "../SKILL.md")
        .replacen(DIGEST, "ABCDEF", 1)
        + "  - source: workspace\n    skill: interface-intuition-audit\n    skillPath: skills/duplicate/SKILL.md\n    skillSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    descriptorPath: skills/duplicate/jacques-skill.yaml\n    descriptorSha256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n";
    let result = validate_skill_provider_catalog_yaml(&source);
    assert!(!result.is_valid());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-SKILL-PROVIDER-CATALOG-007"));
    assert!(codes.contains(&"JACQUES-SKILL-PROVIDER-CATALOG-008"));
    assert!(codes.contains(&"JACQUES-SKILL-PROVIDER-CATALOG-009"));
}

#[test]
fn rejects_unknown_sources_and_ordinary_fields() {
    let result = validate_skill_provider_catalog_yaml(
        &CATALOG
            .replace("source: workspace", "source: remote")
            .replace(
                "    descriptorSha256:",
                "    ordinary: no\n    descriptorSha256:",
            ),
    );
    assert!(!result.is_valid());
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-SKILL-PROVIDER-CATALOG-003")
    );
}
