use std::collections::BTreeMap;

use jaques_core::{
    COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION, content_digest, plan_component_promotion_yaml,
};
use jaques_types::ComponentPromotionOutcome;

const REQUEST: &str = include_str!("../../../fixtures/minimal/component-promotion-request.yaml");
const CONTRACT: &str = include_str!("../../../fixtures/minimal/component-contract-button.yaml");
const REGISTRY: &str = include_str!("../../../fixtures/minimal/component-registry.yaml");
const PACKET: &str =
    include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml");
const EVIDENCE: &str = include_str!("../../../fixtures/minimal/component-promotion-search.txt");

fn sources() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            "fixtures/minimal/component-contract-button.yaml".to_owned(),
            CONTRACT.to_owned(),
        ),
        (
            "fixtures/minimal/component-registry.yaml".to_owned(),
            REGISTRY.to_owned(),
        ),
        (
            "fixtures/minimal/ui-change-packet-strategy-results.yaml".to_owned(),
            PACKET.to_owned(),
        ),
        (
            "fixtures/minimal/component-promotion-search.txt".to_owned(),
            EVIDENCE.to_owned(),
        ),
    ])
}

#[test]
fn bounded_evidence_plans_deterministically_without_mutation() {
    let first = plan_component_promotion_yaml(REQUEST, &sources());
    let second = plan_component_promotion_yaml(REQUEST, &sources());
    assert!(first.report.is_valid());
    assert_eq!(first, second);
    assert_eq!(first.proposal.outcome, ComponentPromotionOutcome::Planned);
    assert_eq!(
        first.proposal.schema_version,
        COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION
    );
    assert_eq!(first.proposal.declared_consumer_ids, ["account-summary"]);
    assert!(
        first
            .proposal
            .limitations
            .join(" ")
            .contains("does not promote")
    );
}

#[test]
fn unknown_target_or_coverage_blocks_without_fabricating_claims() {
    let unspecified = REQUEST.replace(
        "contributionTarget: embedded",
        "contributionTarget: unspecified",
    );
    let plan = plan_component_promotion_yaml(&unspecified, &sources());
    assert!(plan.report.is_valid());
    assert_eq!(plan.proposal.outcome, ComponentPromotionOutcome::Blocked);
    assert!(plan.proposal.limitations.join(" ").contains("unspecified"));

    let unknown = REQUEST.replace("coverage: bounded", "coverage: unknown");
    let plan = plan_component_promotion_yaml(&unknown, &sources());
    assert!(plan.report.is_valid());
    assert_eq!(plan.proposal.outcome, ComponentPromotionOutcome::Blocked);
    assert!(
        plan.proposal
            .limitations
            .join(" ")
            .contains("coverage is unknown")
    );

    let failed = REQUEST.replace("status: passed", "status: failed");
    let plan = plan_component_promotion_yaml(&failed, &sources());
    assert!(plan.report.is_valid());
    assert_eq!(plan.proposal.outcome, ComponentPromotionOutcome::Blocked);
    assert!(
        plan.proposal
            .limitations
            .join(" ")
            .contains("evidence record failed")
    );
    assert!(
        plan.proposal
            .limitations
            .join(" ")
            .contains("not crawled or independently verified")
    );
}

#[test]
fn rejects_unsafe_duplicate_and_mismatched_bound_inputs() {
    let unsafe_request = REQUEST.replace(
        "fixtures/minimal/component-registry.yaml",
        "../registry.yaml",
    );
    let plan = plan_component_promotion_yaml(&unsafe_request, &sources());
    assert!(!plan.report.is_valid());
    assert_eq!(plan.proposal.outcome, ComponentPromotionOutcome::Invalid);

    let duplicate = REQUEST.replace(
        "fixtures/minimal/ui-change-packet-strategy-results.yaml",
        "fixtures/minimal/component-registry.yaml",
    );
    let plan = plan_component_promotion_yaml(&duplicate, &sources());
    assert!(!plan.report.is_valid());

    let changed = REQUEST.replace(
        "sha256:9d09afa0672ab6585d5880cadfb457b5eaec4d7c5a4765b4e2f9965ba185fbc3",
        &content_digest(b"wrong"),
    );
    let plan = plan_component_promotion_yaml(&changed, &sources());
    assert!(!plan.report.is_valid());
}

#[test]
fn evidence_must_be_nonempty_finite_and_non_aliasing() {
    let empty_evidence = REQUEST.replace(
        "declaredUses:\n  - consumerId: account-summary\n    evidenceId: account-summary-search\nsearchEvidence:\n  - id: account-summary-search\n    path: fixtures/minimal/component-promotion-search.txt\n    digest: sha256:f42d92726628196b72a4f9015bfa4940989888d5539579fd43ebccde91c3d629\n    status: passed\n    coverage: bounded\n",
        "declaredUses: []\nsearchEvidence: []\n",
    );
    let plan = plan_component_promotion_yaml(&empty_evidence, &sources());
    assert!(!plan.report.is_valid());

    let nonfinite_status = REQUEST.replace("status: passed", "status: observed");
    let plan = plan_component_promotion_yaml(&nonfinite_status, &sources());
    assert!(!plan.report.is_valid());

    let aliased_evidence = REQUEST.replace(
        "path: fixtures/minimal/component-promotion-search.txt\n    digest: sha256:f42d92726628196b72a4f9015bfa4940989888d5539579fd43ebccde91c3d629",
        "path: fixtures/minimal/component-contract-button.yaml\n    digest: sha256:9d09afa0672ab6585d5880cadfb457b5eaec4d7c5a4765b4e2f9965ba185fbc3",
    );
    let plan = plan_component_promotion_yaml(&aliased_evidence, &sources());
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JAQUES-COMPONENT-PROMOTION-004")
    );
}

#[test]
fn candidate_identity_must_bind_to_its_contract_and_registry_entry() {
    let mismatched_candidate = REQUEST.replace(
        "  id: button\n  contractPath",
        "  id: badge\n  contractPath",
    );
    let plan = plan_component_promotion_yaml(&mismatched_candidate, &sources());
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JAQUES-COMPONENT-PROMOTION-009")
    );
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JAQUES-COMPONENT-PROMOTION-010")
    );

    let registry_without_candidate = REGISTRY.replace("  - id: button", "  - id: badge");
    let mut mismatched_sources = sources();
    mismatched_sources.insert(
        "fixtures/minimal/component-registry.yaml".to_owned(),
        registry_without_candidate.clone(),
    );
    let request = REQUEST.replace(
        "sha256:4578d4b9149c8ecb49192a399d7a54cf612142171c3df2d0082cddae485a0fdb",
        &content_digest(registry_without_candidate.as_bytes()),
    );
    let plan = plan_component_promotion_yaml(&request, &mismatched_sources);
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JAQUES-COMPONENT-PROMOTION-010")
    );
}

#[test]
fn change_packet_must_reference_the_candidate_exactly_once() {
    let unrelated_packet = PACKET.replace("componentId: button", "componentId: badge");
    let mut packet_sources = sources();
    packet_sources.insert(
        "fixtures/minimal/ui-change-packet-strategy-results.yaml".to_owned(),
        unrelated_packet.clone(),
    );
    let request = REQUEST.replace(
        "sha256:0ec090c62da784f944a1c1169d3052fee45494a6b359ff8797c9b1adac3a7e56",
        &content_digest(unrelated_packet.as_bytes()),
    );
    let plan = plan_component_promotion_yaml(&request, &packet_sources);
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JAQUES-COMPONENT-PROMOTION-011")
    );
}
