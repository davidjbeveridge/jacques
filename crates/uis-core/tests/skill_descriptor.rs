use std::fs;

use serde_json::Value;
use uis_core::validate_skill_descriptor_yaml;

const DESCRIPTOR: &str =
    include_str!("../../../fixtures/minimal/skills/interface-intuition-audit/uis-skill.yaml");
const SCHEMA: &str = include_str!("../../../schemas/uis-skill-descriptor.schema.json");
const FIRST_PARTY_SKILLS: &[(&str, &str, &str)] = &[
    (
        "interface-system",
        include_str!("../../../skills/interface-system/uis-skill.yaml"),
        "workflow.interface-system",
    ),
    (
        "bootstrap-ui-system",
        include_str!("../../../skills/bootstrap-ui-system/uis-skill.yaml"),
        "implementation.bootstrap",
    ),
    (
        "design-ui-change",
        include_str!("../../../skills/design-ui-change/uis-skill.yaml"),
        "design.discovery",
    ),
    (
        "plan-ui-change",
        include_str!("../../../skills/plan-ui-change/uis-skill.yaml"),
        "implementation.planning",
    ),
    (
        "implement-ui-change",
        include_str!("../../../skills/implement-ui-change/uis-skill.yaml"),
        "implementation.web",
    ),
    (
        "evolve-ui-system",
        include_str!("../../../skills/evolve-ui-system/uis-skill.yaml"),
        "abstraction.component-promotion",
    ),
    (
        "review-ui-change",
        include_str!("../../../skills/review-ui-change/uis-skill.yaml"),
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
        if skill_name != "interface-system" {
            assert!(
                !source.contains("Use this skill as the default entry point"),
                "{skill_name} must not claim default orchestration authority"
            );
        }
        let descriptor_path = skill_path.join("uis-skill.yaml");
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
            .any(|capability| capability == "workflow.interface-system")
        {
            orchestration_providers.push(descriptor.skill);
        }
    }
    assert_eq!(orchestration_providers, ["interface-system"]);
}

#[test]
fn rejects_unknown_fields_bad_capabilities_and_self_fallback() {
    let source = DESCRIPTOR.replace("review.visual", "review").replace(
        "fallback: review-ui-change",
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
    assert!(codes.contains(&"UIS-SKILL-003"));
    assert!(codes.contains(&"UIS-SKILL-006"));
    assert!(codes.contains(&"UIS-SKILL-007"));
}
