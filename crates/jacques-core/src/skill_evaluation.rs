//! Static validation of repository-owned JACQUES skill-routing evidence.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::SkillDescriptor;

const SKILL_EVALUATION_SCHEMA: &str =
    include_str!("../../../schemas/jacques-skill-evaluation.schema.json");

/// A checked-in, static evaluation case for the JACQUES orchestration contract.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEvaluation {
    /// Compatibility version for this evidence format.
    pub schema_version: u32,
    /// Fixed artifact kind.
    pub kind: String,
    /// The canonical entry skill for the evaluated route.
    pub entry_skill: String,
    /// Fixed scenario whose required route stages are evaluated.
    pub scenario: String,
    /// Whether a repository mutation was explicitly authorized by the request.
    pub mutation_authority: String,
    /// Ordered first-party specialist handoffs.
    pub routes: Vec<SkillEvaluationRoute>,
    /// Exact ordered stage sequence required by this scenario.
    pub required_stages: Vec<String>,
    /// Optional, explicitly supplied external-provider expectations.
    #[serde(default)]
    pub external_bindings: Vec<SkillEvaluationExternalBinding>,
}

/// One expected specialist handoff in a static evaluation case.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEvaluationRoute {
    /// Workflow stage represented by this handoff.
    pub stage: String,
    /// Repository-owned specialist name.
    pub skill: String,
}

/// An external provider explicitly supplied to the evaluator.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEvaluationExternalBinding {
    /// Capability requested from the explicitly supplied provider.
    pub capability: String,
    /// Provider identity.
    pub skill: String,
}

/// Deterministic static skill-evaluation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillEvaluationValidation {
    /// Typed artifact when parsing and decoding succeeded.
    pub evaluation: Option<SkillEvaluation>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl SkillEvaluationValidation {
    /// Returns true only when the evidence is structurally and semantically valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.evaluation.is_some() && self.report.is_valid()
    }
}

/// Parses and validates static JACQUES routing evidence without filesystem access.
///
/// `descriptors` must be supplied by the caller. This function never discovers,
/// scans, loads, or executes a host, user, bundled, or repository skill.
///
/// # Panics
///
/// Panics only if the checked-in evaluation JSON Schema is malformed. That is a
/// repository invariant covered by the schema tests.
#[must_use]
pub fn validate_skill_evaluation_yaml(
    source: &str,
    descriptors: &[SkillDescriptor],
) -> SkillEvaluationValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(
                "JACQUES-SKILL-EVAL-001",
                format!("Evaluation YAML could not be parsed: {error}"),
            );
        }
    };
    let schema = serde_json::from_str::<Value>(SKILL_EVALUATION_SCHEMA)
        .expect("checked-in skill evaluation schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in skill evaluation schema must compile");
    let mut diagnostics = Vec::new();
    if !validator.is_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-002",
            "Evaluation does not satisfy the v1 structural contract.".to_owned(),
        ));
    }
    let evaluation = match serde_json::from_value::<SkillEvaluation>(raw) {
        Ok(value) => Some(value),
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-002",
                format!("Evaluation fields do not match the v1 contract: {error}"),
            ));
            None
        }
    };
    if let Some(evaluation) = &evaluation {
        validate_semantics(evaluation, descriptors, &mut diagnostics);
    }
    SkillEvaluationValidation {
        evaluation,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_semantics(
    evaluation: &SkillEvaluation,
    descriptors: &[SkillDescriptor],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if evaluation.schema_version != 1 || evaluation.kind != "jacques-skill-evaluation" {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-003",
            "schemaVersion must be 1 and kind must be jacques-skill-evaluation.".to_owned(),
        ));
    }
    if !matches!(evaluation.mutation_authority.as_str(), "none" | "approved") {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-004",
            "mutationAuthority must be none or approved.".to_owned(),
        ));
    }
    let descriptor_by_name = descriptor_index(descriptors, diagnostics);
    if evaluation.entry_skill != "jacques" {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-013",
            "entrySkill must be the exact canonical jacques skill.".to_owned(),
        ));
    }
    let Some(entry) = descriptor_by_name.get(evaluation.entry_skill.as_str()) else {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-005",
            "entrySkill is not an explicitly supplied descriptor.".to_owned(),
        ));
        return;
    };
    if !entry
        .provides
        .iter()
        .any(|capability| capability == "workflow.jacques")
    {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-005",
            "entrySkill must provide workflow.jacques.".to_owned(),
        ));
    }
    require_mutation_authority(
        entry,
        &evaluation.mutation_authority,
        "entrySkill",
        diagnostics,
    );

    validate_routes(evaluation, &descriptor_by_name, diagnostics);
    validate_external_bindings(evaluation, &descriptor_by_name, diagnostics);
}

fn descriptor_index<'a>(
    descriptors: &'a [SkillDescriptor],
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<&'a str, &'a SkillDescriptor> {
    let mut index = BTreeMap::new();
    for descriptor in descriptors {
        if index
            .insert(descriptor.skill.as_str(), descriptor)
            .is_some()
        {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-012",
                format!("Supplied descriptor '{}' is duplicated.", descriptor.skill),
            ));
        }
    }
    index
}

fn validate_routes(
    evaluation: &SkillEvaluation,
    descriptor_by_name: &BTreeMap<&str, &SkillDescriptor>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_declared_stage_sequence(evaluation, diagnostics);
    let expected = [
        ("bootstrap", "jacques-bootstrap"),
        ("design", "jacques-design"),
        ("plan", "jacques-plan"),
        ("implement", "jacques-implement"),
        ("evolve", "jacques-evolve"),
        ("review", "jacques-review"),
    ];
    let ranks = expected
        .iter()
        .enumerate()
        .map(|(index, (stage, _))| (*stage, index))
        .collect::<BTreeMap<_, _>>();
    let expected_skills = expected.into_iter().collect::<BTreeMap<_, _>>();
    let mut seen_stages = BTreeSet::new();
    let mut prior_rank = None;
    for route in &evaluation.routes {
        let Some(expected_skill) = expected_skills.get(route.stage.as_str()) else {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-006",
                format!("Unknown route stage '{}'.", route.stage),
            ));
            continue;
        };
        if !seen_stages.insert(route.stage.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-006",
                format!("Route stage '{}' is duplicated.", route.stage),
            ));
        }
        if route.skill != *expected_skill {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-007",
                format!(
                    "Stage '{}' must route to '{}'.",
                    route.stage, expected_skill
                ),
            ));
        }
        let Some(rank) = ranks.get(route.stage.as_str()) else {
            continue;
        };
        if prior_rank.is_some_and(|previous| *rank <= previous) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-008",
                "Specialist routes must follow the canonical workflow order.".to_owned(),
            ));
        }
        prior_rank = Some(*rank);
        let Some(descriptor) = descriptor_by_name.get(route.skill.as_str()) else {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-005",
                format!(
                    "Route '{}' is not an explicitly supplied descriptor.",
                    route.skill
                ),
            ));
            continue;
        };
        require_mutation_authority(
            descriptor,
            &evaluation.mutation_authority,
            &route.skill,
            diagnostics,
        );
    }
    if evaluation.routes.is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-006",
            "At least one specialist route is required.".to_owned(),
        ));
    }
}

fn validate_declared_stage_sequence(
    evaluation: &SkillEvaluation,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let required_stages = required_stages_for(&evaluation.scenario);
    if required_stages.is_none() {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-014",
            format!("Unknown evaluation scenario '{}'.", evaluation.scenario),
        ));
    }
    let declared_stages = evaluation
        .required_stages
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    if required_stages.is_some_and(|expected| declared_stages != expected) {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-014",
            "requiredStages must exactly match the scenario's canonical route sequence.".to_owned(),
        ));
    }
    let route_stages = evaluation
        .routes
        .iter()
        .map(|route| route.stage.as_str())
        .collect::<Vec<_>>();
    if route_stages != declared_stages {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-014",
            "routes must exactly match declared requiredStages in order.".to_owned(),
        ));
    }
}

fn validate_external_bindings(
    evaluation: &SkillEvaluation,
    descriptor_by_name: &BTreeMap<&str, &SkillDescriptor>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen_skills = BTreeSet::new();
    for binding in &evaluation.external_bindings {
        if !seen_skills.insert(binding.skill.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-015",
                format!("External binding '{}' is duplicated.", binding.skill),
            ));
        }
        let Some(descriptor) = descriptor_by_name.get(binding.skill.as_str()) else {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-005",
                format!(
                    "External binding '{}' is not explicitly supplied.",
                    binding.skill
                ),
            ));
            continue;
        };
        if !descriptor
            .provides
            .iter()
            .any(|capability| capability == &binding.capability)
        {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-010",
                format!(
                    "External binding '{}' does not provide '{}'.",
                    binding.skill, binding.capability
                ),
            ));
        }
        if binding.skill == "interface-intuition-audit"
            && descriptor
                .ordering
                .get("sourceInspection")
                .map(String::as_str)
                != Some("after-cold-pass")
        {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-EVAL-011",
                "interface-intuition-audit must preserve cold-pass-before-source ordering."
                    .to_owned(),
            ));
        }
        require_mutation_authority(
            descriptor,
            &evaluation.mutation_authority,
            &binding.skill,
            diagnostics,
        );
    }
}

fn required_stages_for(scenario: &str) -> Option<Vec<&'static str>> {
    match scenario {
        "naive-ui-change" => Some(vec!["design", "plan", "implement", "review"]),
        "system-adoption" => Some(vec![
            "bootstrap",
            "design",
            "plan",
            "implement",
            "evolve",
            "review",
        ]),
        _ => None,
    }
}

fn require_mutation_authority(
    descriptor: &SkillDescriptor,
    authority: &str,
    role: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if descriptor.mutates_repository && authority != "approved" {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-EVAL-009",
            format!(
                "Mutating {role} '{}' lacks explicit mutation authority.",
                descriptor.skill
            ),
        ));
    }
}

fn invalid(code: &str, message: String) -> SkillEvaluationValidation {
    SkillEvaluationValidation {
        evaluation: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn diagnostic(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}
