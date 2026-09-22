//! Evidence-bound, non-mutating component-promotion planning.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{
    COMPONENT_PROMOTION_REQUEST_KIND, COMPONENT_PROMOTION_REQUEST_SCHEMA_VERSION,
    ComponentPromotionOutcome, ComponentPromotionProposal, ComponentPromotionRequest,
    ComponentPromotionTarget, Diagnostic, Severity, ValidationReport,
};
use serde_json::Value;

use crate::{
    content_digest, validate_component_contract_yaml, validate_component_registry_yaml,
    validate_ui_change_packet_yaml,
};

const SCHEMA: &str =
    include_str!("../../../schemas/jacques-component-promotion-request.schema.json");
pub const COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION: &str =
    "jacques-component-promotion-proposal/v1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentPromotionPlan {
    pub request: Option<ComponentPromotionRequest>,
    pub proposal: ComponentPromotionProposal,
    pub report: ValidationReport,
}

/// Plans only from exact caller-supplied bytes. It never reads a filesystem or mutates state.
///
/// # Panics
///
/// Panics only when the checked-in request schema is malformed, a repository invariant.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn plan_component_promotion_yaml(
    source: &str,
    sources: &BTreeMap<String, String>,
) -> ComponentPromotionPlan {
    let mut diagnostics = Vec::new();
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(format!(
                "Promotion request YAML could not be parsed: {error}"
            ));
        }
    };
    let schema: Value = serde_json::from_str(SCHEMA).expect("promotion schema is valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("promotion schema compiles");
    for error in validator.iter_errors(&raw) {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-PROMOTION-002",
            format!("Promotion request violates v1 schema: {error}"),
            error.instance_path().to_string(),
        ));
    }
    let request = match serde_json::from_value::<ComponentPromotionRequest>(raw) {
        Ok(request) => request,
        Err(error) => {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-002",
                format!("Promotion request fields do not match v1: {error}"),
                "/",
            ));
            return finish(None, diagnostics);
        }
    };
    if request.schema_version != COMPONENT_PROMOTION_REQUEST_SCHEMA_VERSION
        || request.kind != COMPONENT_PROMOTION_REQUEST_KIND
    {
        diagnostics.push(diag(
            "JACQUES-COMPONENT-PROMOTION-003",
            "schemaVersion and kind must be canonical promotion-request v1.",
            "/",
        ));
    }
    let mut paths = BTreeSet::new();
    for (pointer, path, digest) in [
        (
            "/candidate/contractPath",
            &request.candidate.contract_path,
            &request.candidate.contract_digest,
        ),
        (
            "/inputs/registry/path",
            &request.inputs.registry.path,
            &request.inputs.registry.digest,
        ),
        (
            "/inputs/changePacket/path",
            &request.inputs.change_packet.path,
            &request.inputs.change_packet.digest,
        ),
    ] {
        if !safe_path(path) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-004",
                "Input paths must be normalized repository-relative paths.",
                pointer,
            ));
        }
        if !paths.insert(path.clone()) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-004",
                "Promotion request input paths must be distinct.",
                pointer,
            ));
        }
        bind(path, digest, sources, pointer, &mut diagnostics);
    }
    let mut evidence_ids = BTreeSet::new();
    for (index, evidence) in request.search_evidence.iter().enumerate() {
        let pointer = format!("/searchEvidence/{index}");
        if !evidence_ids.insert(evidence.id.clone()) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-005",
                "Search-evidence ids must be unique.",
                format!("{pointer}/id"),
            ));
        }
        if !safe_path(&evidence.path) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-004",
                "Evidence paths must be normalized repository-relative paths.",
                format!("{pointer}/path"),
            ));
        }
        if !paths.insert(evidence.path.clone()) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-004",
                "Promotion request evidence paths must not alias another declared input.",
                format!("{pointer}/path"),
            ));
        }
        bind(
            &evidence.path,
            &evidence.digest,
            sources,
            &pointer,
            &mut diagnostics,
        );
    }
    for (index, use_) in request.declared_uses.iter().enumerate() {
        if !evidence_ids.contains(&use_.evidence_id) {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-006",
                "Each declared use must cite supplied search evidence.",
                format!("/declaredUses/{index}/evidenceId"),
            ));
        }
    }
    let candidate_contract = sources
        .get(&request.candidate.contract_path)
        .map(|source| validate_component_contract_yaml(source));
    if let Some(contract) = &candidate_contract {
        if !contract.is_valid() {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-007",
                "Candidate component contract is not valid.",
                "/candidate/contractPath",
            ));
        }
        if let Some(contract) = &contract.contract {
            if contract.id != request.candidate.id {
                diagnostics.push(diag(
                    "JACQUES-COMPONENT-PROMOTION-009",
                    "Candidate id must exactly match the bound component contract id.",
                    "/candidate/id",
                ));
            }
        }
    }
    if let Some(registry) = sources.get(&request.inputs.registry.path) {
        let contract_sources = sources
            .get(&request.candidate.contract_path)
            .map(|source| {
                BTreeMap::from([(request.candidate.contract_path.clone(), source.clone())])
            })
            .unwrap_or_default();
        let registry_validation = validate_component_registry_yaml(registry, &contract_sources);
        if !registry_validation.is_valid() {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-007",
                "Bound component registry is not valid against the supplied candidate contract.",
                "/inputs/registry/path",
            ));
        }
        let matching_entries = registry_validation.registry.as_ref().map_or(0, |registry| {
            registry
                .components
                .iter()
                .filter(|entry| {
                    entry.id == request.candidate.id
                        && entry.contract_path == request.candidate.contract_path
                })
                .count()
        });
        if matching_entries != 1 {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-010",
                "The bound registry must contain exactly one entry matching candidate id and contractPath.",
                "/inputs/registry/path",
            ));
        }
    }
    if let Some(packet) = sources.get(&request.inputs.change_packet.path) {
        let packet_validation = validate_ui_change_packet_yaml(packet);
        if !packet_validation.is_valid() {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-007",
                "Bound UI change packet is not valid.",
                "/inputs/changePacket/path",
            ));
        }
        let packet_references = packet_validation.packet.as_ref().map_or(0, |packet| {
            packet
                .existing_components
                .iter()
                .filter(|component| component.component_id == request.candidate.id)
                .count()
                + packet
                    .new_component_candidates
                    .iter()
                    .filter(|component| component.id == request.candidate.id)
                    .count()
        });
        if packet_references != 1 {
            diagnostics.push(diag(
                "JACQUES-COMPONENT-PROMOTION-011",
                "The bound UI change packet must reference the candidate exactly once as an existing component or new-component candidate.",
                "/inputs/changePacket/path",
            ));
        }
    }
    finish(Some(request), diagnostics)
}

fn bind(
    path: &str,
    expected: &str,
    sources: &BTreeMap<String, String>,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match sources.get(path) {
        Some(value) if content_digest(value.as_bytes()) == expected => {}
        Some(_) => diagnostics.push(diag(
            "JACQUES-COMPONENT-PROMOTION-008",
            "Bound input digest does not match supplied bytes.",
            pointer,
        )),
        None => diagnostics.push(diag(
            "JACQUES-COMPONENT-PROMOTION-008",
            "A declared bound input was not supplied by the caller.",
            pointer,
        )),
    }
}

fn finish(
    request: Option<ComponentPromotionRequest>,
    diagnostics: Vec<Diagnostic>,
) -> ComponentPromotionPlan {
    let invalid = diagnostics.iter().any(|d| d.severity == Severity::Error);
    let (outcome, candidate_id, target, consumers, coverage, recommendations, limitations) =
        match &request {
            Some(request) if !invalid => {
                let coverage = if request
                    .search_evidence
                    .iter()
                    .all(|e| e.coverage == "bounded")
                {
                    "bounded"
                } else {
                    "unknown"
                };
                let mut limitations = vec![
                    "This is a read-only proposal; it does not promote, migrate, assign owners, or create APIs.".to_owned(),
                    "Evidence is declared and digest-bound; it was not crawled or independently verified.".to_owned(),
                ];
                let failed_evidence = request
                    .search_evidence
                    .iter()
                    .any(|evidence| evidence.status == "failed");
                let outcome = if request.contribution_target
                    == ComponentPromotionTarget::Unspecified
                {
                    limitations.push("Contribution target is unspecified; no embedded or external target was inferred.".to_owned());
                    ComponentPromotionOutcome::Blocked
                } else if coverage == "unknown" {
                    limitations.push("Search coverage is unknown; the proposal cannot claim complete consumer coverage.".to_owned());
                    ComponentPromotionOutcome::Blocked
                } else if failed_evidence {
                    limitations.push("At least one declared evidence record failed; promotion planning is blocked.".to_owned());
                    ComponentPromotionOutcome::Blocked
                } else {
                    ComponentPromotionOutcome::Planned
                };
                (outcome, request.candidate.id.clone(), request.contribution_target.clone(), request.declared_uses.iter().map(|u| u.consumer_id.clone()).collect(), coverage.to_owned(), vec!["Review the declared evidence and make an explicit human promotion decision.".to_owned()], limitations)
            }
            Some(request) => (
                ComponentPromotionOutcome::Invalid,
                request.candidate.id.clone(),
                request.contribution_target.clone(),
                Vec::new(),
                "unknown".to_owned(),
                Vec::new(),
                vec!["Fix validation errors before considering promotion.".to_owned()],
            ),
            None => (
                ComponentPromotionOutcome::Invalid,
                String::new(),
                ComponentPromotionTarget::Unspecified,
                Vec::new(),
                "unknown".to_owned(),
                Vec::new(),
                vec!["Fix the request before considering promotion.".to_owned()],
            ),
        };
    ComponentPromotionPlan {
        request,
        proposal: ComponentPromotionProposal {
            schema_version: COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION.to_owned(),
            outcome,
            candidate_id,
            contribution_target: target,
            declared_consumer_ids: consumers,
            evidence_coverage: coverage,
            recommendations,
            limitations,
        },
        report: ValidationReport::new(diagnostics),
    }
}
fn invalid(message: String) -> ComponentPromotionPlan {
    finish(
        None,
        vec![diag("JACQUES-COMPONENT-PROMOTION-001", message, "/")],
    )
}
fn diag(code: &str, message: impl Into<String>, pointer: impl Into<String>) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "Promotion planning accepts only exact declared evidence-bound inputs.",
        "Correct the authored request or bound source.",
    )
}
fn safe_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with(['/', '\\'])
        && !value.contains('\\')
        && !value.contains(':')
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}
