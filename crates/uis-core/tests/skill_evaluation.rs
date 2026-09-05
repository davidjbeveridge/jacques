use serde_json::Value;
use uis_core::{SkillDescriptor, validate_skill_descriptor_yaml, validate_skill_evaluation_yaml};

const SCHEMA: &str = include_str!("../../../schemas/uis-skill-evaluation.schema.json");
const NAIVE_CHANGE: &str =
    include_str!("../../../fixtures/skill-evaluation/naive-ui-change-approved.yaml");
const SYSTEM_ADOPTION: &str =
    include_str!("../../../fixtures/skill-evaluation/system-adoption-approved.yaml");

const FIRST_PARTY: &[&str] = &[
    include_str!("../../../skills/interface-system/uis-skill.yaml"),
    include_str!("../../../skills/bootstrap-ui-system/uis-skill.yaml"),
    include_str!("../../../skills/design-ui-change/uis-skill.yaml"),
    include_str!("../../../skills/plan-ui-change/uis-skill.yaml"),
    include_str!("../../../skills/implement-ui-change/uis-skill.yaml"),
    include_str!("../../../skills/evolve-ui-system/uis-skill.yaml"),
    include_str!("../../../skills/review-ui-change/uis-skill.yaml"),
];
const INTUITION: &str =
    include_str!("../../../fixtures/minimal/skills/interface-intuition-audit/uis-skill.yaml");

fn supplied_descriptors() -> Vec<SkillDescriptor> {
    FIRST_PARTY
        .iter()
        .chain([INTUITION].iter())
        .map(|source| {
            validate_skill_descriptor_yaml(source)
                .descriptor
                .expect("checked-in descriptor")
        })
        .collect()
}

fn assert_code(result: &uis_core::SkillEvaluationValidation, code: &str) {
    assert!(
        result
            .report
            .diagnostics()
            .iter()
            .any(|item| item.code == code),
        "expected {code} in {:#?}",
        result.report.diagnostics()
    );
}

fn descriptor_mut<'a>(
    descriptors: &'a mut [SkillDescriptor],
    name: &str,
) -> &'a mut SkillDescriptor {
    descriptors
        .iter_mut()
        .find(|descriptor| descriptor.skill == name)
        .expect("named test descriptor")
}

#[test]
fn schema_is_valid_and_naive_change_routes_through_the_correct_specialists() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("schema meta-valid");

    let result = validate_skill_evaluation_yaml(NAIVE_CHANGE, &supplied_descriptors());
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
    let evaluation = result.evaluation.expect("typed evaluation");
    assert_eq!(evaluation.entry_skill, "interface-system");
    assert_eq!(
        evaluation
            .routes
            .iter()
            .map(|route| route.skill.as_str())
            .collect::<Vec<_>>(),
        [
            "design-ui-change",
            "plan-ui-change",
            "implement-ui-change",
            "review-ui-change"
        ]
    );
}

#[test]
fn system_adoption_covers_each_specialist_in_canonical_order() {
    let result = validate_skill_evaluation_yaml(SYSTEM_ADOPTION, &supplied_descriptors());
    assert!(result.is_valid(), "{:#?}", result.report.diagnostics());
}

#[test]
fn evaluator_preserves_mutation_authority_and_cold_pass_ordering() {
    let descriptors = supplied_descriptors();
    let mutation_without_authority =
        NAIVE_CHANGE.replace("mutationAuthority: approved", "mutationAuthority: none");
    let result = validate_skill_evaluation_yaml(&mutation_without_authority, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-009");

    let mut cold_pass_violation = descriptors.clone();
    descriptor_mut(&mut cold_pass_violation, "interface-intuition-audit")
        .ordering
        .insert("sourceInspection".to_owned(), "before-cold-pass".to_owned());
    let result = validate_skill_evaluation_yaml(NAIVE_CHANGE, &cold_pass_violation);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-011");

    let mut mutating_entry = descriptors.clone();
    descriptor_mut(&mut mutating_entry, "interface-system").mutates_repository = true;
    let result = validate_skill_evaluation_yaml(&mutation_without_authority, &mutating_entry);
    assert!(!result.is_valid());
    assert!(
        result.report.diagnostics().iter().any(|item| {
            item.code == "UIS-SKILL-EVAL-009" && item.message.contains("entrySkill")
        })
    );

    let mut mutating_external = descriptors;
    descriptor_mut(&mut mutating_external, "interface-intuition-audit").mutates_repository = true;
    let result = validate_skill_evaluation_yaml(&mutation_without_authority, &mutating_external);
    assert!(!result.is_valid());
    assert!(result.report.diagnostics().iter().any(|item| {
        item.code == "UIS-SKILL-EVAL-009" && item.message.contains("interface-intuition-audit")
    }));
}

#[test]
fn evaluator_rejects_unavailable_or_misrouted_static_claims() {
    let descriptors = supplied_descriptors();
    let misrouted = NAIVE_CHANGE.replace("skill: plan-ui-change", "skill: review-ui-change");
    let result = validate_skill_evaluation_yaml(&misrouted, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-007");

    let unavailable =
        NAIVE_CHANGE.replace("skill: interface-intuition-audit", "skill: host-only-skill");
    let result = validate_skill_evaluation_yaml(&unavailable, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-005");
}

#[test]
fn evaluator_rejects_noncanonical_or_ambiguous_supplied_descriptors() {
    let descriptors = supplied_descriptors();
    let wrong_entry = NAIVE_CHANGE.replace(
        "entrySkill: interface-system",
        "entrySkill: bootstrap-ui-system",
    );
    let result = validate_skill_evaluation_yaml(&wrong_entry, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-013");

    let mut duplicated = descriptors;
    duplicated.push(duplicated[0].clone());
    let result = validate_skill_evaluation_yaml(NAIVE_CHANGE, &duplicated);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-012");
}

#[test]
fn evaluator_requires_each_scenario_to_declare_and_route_its_full_sequence() {
    let descriptors = supplied_descriptors();
    let omitted_stage = SYSTEM_ADOPTION
        .replace("  - stage: evolve\n    skill: evolve-ui-system\n", "")
        .replace("  - evolve\n", "");
    let result = validate_skill_evaluation_yaml(&omitted_stage, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-014");

    let duplicate_binding = format!(
        "{NAIVE_CHANGE}\n  - capability: review.visual\n    skill: interface-intuition-audit\n"
    );
    let result = validate_skill_evaluation_yaml(&duplicate_binding, &descriptors);
    assert!(!result.is_valid());
    assert_code(&result, "UIS-SKILL-EVAL-015");
}
