use std::fs;

use jaques_core::validate_skill_descriptor_yaml;
use serde_json::Value;

const DESCRIPTOR: &str =
    include_str!("../../../fixtures/minimal/skills/interface-intuition-audit/jaques-skill.yaml");
const SCHEMA: &str = include_str!("../../../schemas/jaques-skill-descriptor.schema.json");
const FIRST_PARTY_SKILLS: &[(&str, &str, &str)] = &[
    (
        "jaques",
        include_str!("../../../skills/jaques/jaques-skill.yaml"),
        "workflow.jaques",
    ),
    (
        "jaques-bootstrap",
        include_str!("../../../skills/jaques-bootstrap/jaques-skill.yaml"),
        "implementation.bootstrap",
    ),
    (
        "jaques-design",
        include_str!("../../../skills/jaques-design/jaques-skill.yaml"),
        "design.discovery",
    ),
    (
        "jaques-plan",
        include_str!("../../../skills/jaques-plan/jaques-skill.yaml"),
        "implementation.planning",
    ),
    (
        "jaques-implement",
        include_str!("../../../skills/jaques-implement/jaques-skill.yaml"),
        "implementation.web",
    ),
    (
        "jaques-evolve",
        include_str!("../../../skills/jaques-evolve/jaques-skill.yaml"),
        "abstraction.component-promotion",
    ),
    (
        "jaques-review",
        include_str!("../../../skills/jaques-review/jaques-skill.yaml"),
        "review.accessibility",
    ),
];

#[test]
fn descriptor_schema_is_valid_and_matches_the_fixture() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let fixture: Value = yaml_serde::from_str(DESCRIPTOR).expect("fixture YAML");
    assert!(validator.is_valid(&fixture));
    let mut invalid = fixture;
    invalid["provides"][0] = Value::String("review".to_owned());
    assert!(!validator.is_valid(&invalid));
}

#[test]
fn validates_a_descriptor_with_capabilities_and_ordering() {
    let result = validate_skill_descriptor_yaml(DESCRIPTOR);
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let descriptor = result.descriptor.expect("valid descriptor should decode");
    assert_eq!(descriptor.skill, "interface-intuition-audit");
    assert_eq!(
        descriptor.provides,
        ["review.novice-usability", "review.visual"]
    );
    assert!(!descriptor.mutates_repository);
}

#[test]
fn checked_in_first_party_skill_inventory_has_one_canonical_orchestrator() {
    for (name, source, expected_capability) in FIRST_PARTY_SKILLS {
        let result = validate_skill_descriptor_yaml(source);
        assert!(
            result.is_valid(),
            "{name} descriptor should validate: {:#?}",
            result.report.diagnostics()
        );
        let descriptor = result.descriptor.expect("valid descriptor should decode");
        assert_eq!(descriptor.skill, *name);
        assert!(
            descriptor
                .provides
                .iter()
                .any(|capability| capability == expected_capability),
            "{name} should provide {expected_capability}"
        );
        assert_eq!(descriptor.supported_hosts, ["codex"]);
    }

    let skills_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
    let entries = fs::read_dir(&skills_root).expect("checked-in skills directory");
    let mut orchestration_providers = Vec::new();
    for entry in entries {
        let entry = entry.expect("skill directory entry");
        let skill_path = entry.path();
        if !skill_path.is_dir() {
            continue;
        }
        let skill_name = entry.file_name().to_string_lossy().into_owned();
        let source = fs::read_to_string(skill_path.join("SKILL.md"))
            .expect("every checked-in skill directory has SKILL.md");
        if skill_name != "jaques" {
            assert!(
                !source.contains("Use this skill as the default entry point"),
                "{skill_name} must not claim default orchestration authority"
            );
        }
        let descriptor_path = skill_path.join("jaques-skill.yaml");
        if !descriptor_path.is_file() {
            continue;
        }
        let descriptor_source = fs::read_to_string(descriptor_path).expect("descriptor source");
        let result = validate_skill_descriptor_yaml(&descriptor_source);
        assert!(
            result.is_valid(),
            "{skill_name} descriptor should validate: {:#?}",
            result.report.diagnostics()
        );
        let descriptor = result.descriptor.expect("valid descriptor should decode");
        assert_eq!(descriptor.skill, skill_name);
        if descriptor
            .provides
            .iter()
            .any(|capability| capability == "workflow.jaques")
        {
            orchestration_providers.push(descriptor.skill);
        }
    }
    assert_eq!(orchestration_providers, ["jaques"]);
}

#[test]
fn rejects_unknown_fields_bad_capabilities_and_self_fallback() {
    let source = DESCRIPTOR.replace("review.visual", "review").replace(
        "fallback: jaques-review",
        "fallback: interface-intuition-audit",
    ) + "\nordinary: no\n";
    let result = validate_skill_descriptor_yaml(&source);
    assert!(!result.is_valid());
    let codes = result
        .report
        .diagnostics()
        .iter()
        .map(|item| item.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JAQUES-SKILL-003"));
    assert!(codes.contains(&"JAQUES-SKILL-006"));
    assert!(codes.contains(&"JAQUES-SKILL-007"));
}
