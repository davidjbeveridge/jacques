#!/usr/bin/env bash
set -euo pipefail

# Run bounded, local evidence for Phase 1 kernel increments. This is not a
# Phase 1 closeout gate: docs/PHASE-1-ACCEPTANCE.md remains authoritative for
# the full exit matrix and its unresolved evidence.
workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

readonly ledger="docs/PHASE-1-ACCEPTANCE.md"

require_ledger_text() {
  local expected="$1"
  if ! grep -Fq "$expected" "$ledger"; then
    echo "Phase 1 acceptance ledger is missing required evidence text: $expected" >&2
    exit 1
  fi
}

if [[ ! -f "$ledger" ]]; then
  echo "Phase 1 acceptance ledger is missing: $ledger" >&2
  exit 1
fi

# Keep this runner honest: its required ledger state must remain explicitly
# in-progress, and each bounded receipt it exercises must remain visible.
require_ledger_text "**Status:** In progress. No Phase 1 exit criterion is passed by this ledger."
require_ledger_text "| Pure local workspace graph |"
require_ledger_text "| Canonical workspace-graph projection |"
require_ledger_text "| Implemented canonical projection families |"
require_ledger_text "Valid authored minimal and semantic brand-snapshot YAML fixtures project"
require_ledger_text "| Byte-stable presentation-inspection and semantic-registry receipt |"
require_ledger_text "This is deterministic inspection/resolution evidence only"
require_ledger_text "| Generated graph-order property |"
require_ledger_text "| Generated semantic resolver properties |"
require_ledger_text "Canonical/permuted generated registries preserve the complete typed"
require_ledger_text "| Approved-brand override declaration-order receipt |"
require_ledger_text "This is one valid two-override/context order-invariance receipt"
require_ledger_text "| Stable graph and registry diagnostics |"
require_ledger_text "| Stable manifest-schema diagnostics |"
require_ledger_text "| Stable policy-deviation manifest diagnostics |"
require_ledger_text "not a claim of an item-level source position or broad policy enforcement."
require_ledger_text "| Stable presentation-registry-schema diagnostics |"
require_ledger_text "| Stable lockfile-schema diagnostics |"
require_ledger_text "| Stable UI-tier unsupported-adapter diagnostics |"
require_ledger_text "This is a bounded refusal receipt, not SwiftUI support, generic projection support, or runtime conformance evidence."
require_ledger_text "| Stable UI-tier static-adapter-version diagnostics |"
require_ledger_text "This is bounded static compatibility evidence, not lockfile validation, a new adapter capability, or adapter conformance."
require_ledger_text "| Stable UI-tier Tauri static-config diagnostics |"
require_ledger_text "This is static configuration validation only—not a Tauri build, runtime, native-support, or conformance receipt."
require_ledger_text "| Stable incompatible-graph and stale-adapter-lock diagnostics |"
require_ledger_text "| Stable authored-contract diagnostics |"
require_ledger_text "| Deterministic extended-JACQUES design-contract refusal |"
require_ledger_text "This is one source-free unsupported-projection refusal"
require_ledger_text "| Deterministic restricted DTCG projection receipt |"
require_ledger_text "This is the restricted DTCG 2025.10 projection only"
require_ledger_text "| Deterministic CLI DTCG alias-refusal receipt |"
require_ledger_text "This is one command-bound, source-free alias refusal"
require_ledger_text "| Review-visible strict-simple policy deviations |"
require_ledger_text "Review bundle v1.1 fixes its workspace-manifest reference"
require_ledger_text "| Strict-simple legacy-baseline enforcement foundation |"
require_ledger_text "This is one conservative detector only—not all section-34 rules"
require_ledger_text "| Strict-simple baseline review-only proposal |"
require_ledger_text 'The same 511-source boundary fixture then reaches `jacques check run` baseline classification'
require_ledger_text 'proposal plus UI enforcement share one `package.json` plus `src/` composite snapshot'
require_ledger_text "| Local topology root containment |"
require_ledger_text "| YAML scanner fuzz-seed replay |"
require_ledger_text "| YAML scanner fixed-seed arbitrary-input resilience |"
require_ledger_text "| Core isolation guard |"
require_ledger_text "| Declared surface semantic-authority guard |"
require_ledger_text "explicit root workspace-member list"
require_ledger_text 'workspace-inherited `jacques-runtime` dependencies'
require_ledger_text "| Lock-bound runtime semantic-adapter projection boundary |"
require_ledger_text "The existing locked seven-surface semantic fixture"
require_ledger_text "| Same-host offline rebuild |"
require_ledger_text "| Graph-aware local lockfiles |"
require_ledger_text "| Versioned structural migration plan, apply, and recovery |"
require_ledger_text "Passed: 13 core tests, 10 runtime tests, 7 CLI tests"
require_ledger_text "source-registry historical validation material"
require_ledger_text "exact lockfile-only prefix rolls back the lockfile byte-for-byte"
require_ledger_text "| Byte-stable migration-plan artifact receipt |"
require_ledger_text "This is one in-memory plan-artifact receipt"
require_ledger_text "| Completed-plan migration replay refusal |"
require_ledger_text "two completed-plan replays then emit the same drift refusal"
require_ledger_text "| Runtime graph-root containment |"
require_ledger_text "| Scoped plan/apply drift, atomicity, and durable recovery reconciliation |"
require_ledger_text "This is not generic rollback, a multi-file transaction, or cross-platform recovery evidence."
require_ledger_text "| Held valid advisory-lock exclusion for generated CSS |"
require_ledger_text "This is one same-process Unix cooperative advisory-lock receipt"
require_ledger_text "| Daemon cancellation primitive |"
require_ledger_text "| External serve-process lifecycle and safe-remote refusal |"
require_ledger_text "| Cross-process authenticated preview sharing |"
require_ledger_text "| Checked-in review-evidence material binding |"
require_ledger_text "Repeated resolution of the checked-in review-evidence descriptor validates its 14 declared material bindings"
require_ledger_text "| Bounded dependency-aware check executor |"
require_ledger_text "Manifest executes first. Design plus presentation registry, then lockfile plus static-surface checks, are separate bounded 1..=4 in-process read-only waves"
require_ledger_text "JSON/SARIF output is restored to plan order and remains byte-stable; blocker identity, nonblocking warnings, and per-check evidence are preserved and tested."

cargo fmt --all -- --check
cargo test -p jacques-cli --bin jacques check_executor_tests --quiet
cargo test -p jacques-core --test check_plan --quiet
cargo test -p jacques-cli --test cli ui_check_run_keeps_multi_surface_json_and_sarif_byte_stable_in_plan_order -- --exact --quiet
cargo clippy -p jacques-cli --tests -- -D warnings
cargo test -p jacques-cli --test cli resolves_checked_in_review_evidence_as_single_sanitized_deterministic_json -- --exact --quiet
cargo test -p jacques-core --test workspace_graph --quiet
cargo test -p jacques-core --test workspace_graph_evidence --quiet
cargo test -p jacques-core --test canonical_projection_corpus --quiet
cargo test -p jacques-core --test presentation_inspection_schema --quiet
cargo clippy -p jacques-core --test presentation_inspection_schema -- -D warnings
cargo test -p jacques-core --test manifest --test review_bundle --quiet
cargo test -p jacques-runtime --test workspace review_evidence_v11_digest_binds_and_normalizes_policy_deviations -- --exact --quiet
cargo test -p jacques-core --test strict_simple_baseline --quiet
cargo test -p jacques-cli --test cli strict_simple_react_baselines_are_enforced_deterministically -- --exact --quiet
cargo test -p jacques-cli --test cli strict_simple_baseline_proposal_is_deterministic_read_only_and_fail_closed -- --exact --quiet
cargo test -p jacques-cli --test cli strict_simple_baseline_proposal_supports_a_workspace_root_react_surface -- --exact --quiet
cargo test -p jacques-cli --test cli strict_simple_root_react_baseline_is_enforced_by_ui_check -- --exact --quiet
cargo test -p jacques-runtime secure_apply::tests::root_tree_snapshot_uses_the_pinned_root_and_keeps_paths_relative -- --exact --quiet
cargo clippy -p jacques-core --lib --test strict_simple_baseline -- -D warnings
cargo test -p jacques-core --test workspace_graph_property --quiet
cargo test -p jacques-core --test semantic_resolver --quiet
cargo test -p jacques-core --test semantic_resolver approved_brand_override_declaration_order_preserves_complete_resolution -- --exact --quiet
cargo clippy -p jacques-core --test semantic_resolver -- -D warnings
cargo test -p jacques-core --test semantic_resolver_property --quiet
cargo test -p jacques-cli --test cli malformed_workspace_graph_has_stable_json_and_sarif_diagnostics_with_manifest_location --quiet
cargo test -p jacques-cli --test cli invalid_declared_registry_has_stable_json_and_sarif_diagnostics_with_registry_location --quiet
cargo test -p jacques-cli --test cli unsupported_manifest_schema_has_stable_json_and_sarif_diagnostics_with_manifest_location --quiet
cargo test -p jacques-cli --test cli invalid_policy_deviation_rule_has_stable_json_and_sarif_diagnostics_with_manifest_location -- --exact --quiet
cargo test -p jacques-cli --test cli unsupported_presentation_registry_schema_has_stable_json_and_sarif_diagnostics_with_registry_location --quiet
cargo test -p jacques-cli --test cli unsupported_lockfile_schema_has_stable_json_and_sarif_diagnostics_with_lockfile_location --quiet
cargo test -p jacques-cli --test cli ui_tier_refuses_unsupported_declared_adapters_without_skipping_them -- --exact --quiet
cargo test -p jacques-cli --test cli ui_tier_refuses_static_adapter_versions_before_snapshot_or_dispatch -- --exact --quiet
cargo test -p jacques-cli --test cli ui_tier_reports_stable_tauri_config_diagnostics -- --exact --quiet
cargo test -p jacques-cli --test cli incompatible_declared_graph_dependency_has_stable_fast_check_json_and_sarif_receipts --quiet
cargo test -p jacques-cli --test cli stale_lockfile_has_stable_fast_check_json_and_sarif_receipts --quiet
cargo test -p jacques-cli --test cli standalone_authored_contract_validation_has_stable_json_and_sarif_diagnostics --quiet
cargo test -p jacques-cli --test cli standalone_authored_contract_validation_rejects_duplicate_or_mixed_output_flags --quiet
cargo test -p jacques-cli --test cli standalone_sarif_refuses_unsafe_cwd_relative_inputs_without_output --quiet
cargo test -p jacques-cli --test cli standalone_sarif_refuses_symbolic_link_input_without_output --quiet
cargo test -p jacques-cli --test cli component_contract_undeclared_fixture_state_has_stable_nested_json_and_sarif_receipts --quiet
cargo test -p jacques-cli --test cli component_contract_uncovered_state_has_stable_exact_json_and_sarif_receipts --quiet
cargo test -p jacques-cli --test cli component_contract_missing_dynamic_text_stress_mode_has_stable_json_and_sarif_receipts --quiet
cargo test -p jacques-cli --test cli invalid_jacques_extension_refusal_is_deterministic_and_source_free -- --exact --quiet
cargo test -p jacques-core --test dtcg dtcg_projection_receipt_is_deterministic_and_fail_closed -- --exact --quiet
cargo clippy -p jacques-core --test dtcg -- -D warnings
cargo test -p jacques-cli --test cli exports_real_dtcg_or_returns_explicit_unavailable_issues -- --exact --quiet
cargo test -p jacques-core --test manifest_schema --quiet
bash scripts/validate-phase-1-fuzz-seeds.sh
bash scripts/validate-phase-1-yaml-arbitrary-input.sh
bash scripts/validate-core-isolation.sh
cargo test -p jacques-core --test surface_authority --quiet
cargo clippy -p jacques-core --test surface_authority -- -D warnings
cargo test -p jacques-cli --test cli each_declared_surface_is_resolved_and_projected_by_its_semantic_adapter -- --exact --quiet
cargo test -p jacques-core --test migration --quiet
cargo test -p jacques-core --test migration migration_plan_serialization_receipt_is_byte_stable_and_historical_registry_bound -- --exact --quiet
cargo clippy -p jacques-core --lib --test migration -- -D warnings
cargo test -p jacques-runtime --test migration --quiet
cargo test -p jacques-cli --test cli migration_ -- --quiet
cargo test -p jacques-core --test lockfile --quiet
cargo test -p jacques-core --test lockfile_schema --quiet
cargo test -p jacques-runtime --test workspace --quiet
cargo test -p jacques-runtime --test design_replace --test generated_bindings --quiet
cargo test -p jacques-runtime --test generated_bindings held_valid_apply_lock_refuses_generated_css_without_staging_recovery -- --exact --quiet
cargo test -p jacques-runtime secure_apply::tests::reviewed_utf8_replacement_rechecks_target_ownership_before_commit --quiet
cargo test -p jacques-runtime secure_apply::tests::recovery --quiet
cargo test -p jacques-runtime recovery_route_tests::design_apply_interruption_reopens_and_reconciles_durable_intent --quiet
cargo test -p jacques-runtime generated_bindings::recovery_route_tests::generated_css_interruption_reopens_and_reconciles_durable_intent --quiet
cargo test -p jacques-cli --test cli apply_recover --quiet
cargo clippy -p jacques-runtime --tests -- -D warnings
cargo clippy -p jacques-cli --test cli -- -D warnings
bash scripts/validate-phase-1-daemon-lifecycle.sh
bash scripts/validate-phase-1-serve-process.sh
cargo test -p jacques-cli --test mcp_host mcp_process_shares_one_authenticated_loopback_preview_with_studio -- --exact --quiet
cargo test -p jacques-cli --test cli generates_and_validates_a_canonical_local_lockfile_without_writing_it --quiet
cargo test -p jacques-cli --test cli generates_validates_and_resolves_a_brand_bound_v11_lockfile --quiet
cargo test -p jacques-cli --test cli generates_and_validates_a_graph_bound_v11_lockfile_with_no_follow_roots --quiet
cargo test -p jacques-cli --test cli graph_bound_v11_lock_validation_refuses_presentation_registry_source_drift_without_writing --quiet
bash scripts/validate-phase-1-rebuild.sh

echo "Phase 1 kernel focused evidence passed (Phase 1 remains in progress)"
