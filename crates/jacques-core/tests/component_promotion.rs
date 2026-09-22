use std::collections::BTreeMap;

use jacques_core::{
    COMPONENT_PROMOTION_PROPOSAL_SCHEMA_VERSION, content_digest, plan_component_promotion_yaml,
};
use jacques_types::ComponentPromotionOutcome;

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
        "sha256:99d8626b3b0919997831c6a897be70e56f8586a0376e6b2a6a7ebd545acf3447",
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
        "path: fixtures/minimal/component-contract-button.yaml\n    digest: sha256:99d8626b3b0919997831c6a897be70e56f8586a0376e6b2a6a7ebd545acf3447",
    );
    let plan = plan_component_promotion_yaml(&aliased_evidence, &sources());
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-COMPONENT-PROMOTION-004")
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
            .any(|diagnostic| diagnostic.code == "JACQUES-COMPONENT-PROMOTION-009")
    );
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-COMPONENT-PROMOTION-010")
    );

    let registry_without_candidate = REGISTRY.replace("  - id: button", "  - id: badge");
    let mut mismatched_sources = sources();
    mismatched_sources.insert(
        "fixtures/minimal/component-registry.yaml".to_owned(),
        registry_without_candidate.clone(),
    );
    let request = REQUEST.replace(
        "sha256:f5134df5d92346df16f80dc4cdf3fe07f73d586b92f48428ff3f5ee50df5d179",
        &content_digest(registry_without_candidate.as_bytes()),
    );
    let plan = plan_component_promotion_yaml(&request, &mismatched_sources);
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-COMPONENT-PROMOTION-010")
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
        "sha256:475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c",
        &content_digest(unrelated_packet.as_bytes()),
    );
    let plan = plan_component_promotion_yaml(&request, &packet_sources);
    assert!(!plan.report.is_valid());
    assert!(
        plan.report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-COMPONENT-PROMOTION-011")
    );
}
