#!/usr/bin/env bash
set -euo pipefail

# Run bounded deterministic evidence for Phase 2 canonical contract increments.
# This is not a Phase 2 closeout gate: docs/PHASE-2-ACCEPTANCE.md remains
# authoritative for unresolved contract and cross-artifact evidence.
workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

readonly ledger="docs/PHASE-2-ACCEPTANCE.md"

require_ledger_text() {
  local expected="$1"
  if ! grep -Fq "$expected" "$ledger"; then
    echo "Phase 2 acceptance ledger is missing required evidence text: $expected" >&2
    exit 1
  fi
}

if [[ ! -f "$ledger" ]]; then
  echo "Phase 2 acceptance ledger is missing: $ledger" >&2
  exit 1
fi

require_ledger_text "**Status:** In progress. The canonical-artifact round-trip/typed-loss,"
require_ledger_text "| Registry-source lockfile drift refusal |"
require_ledger_text "| Manifest canonical JSON projection |"
require_ledger_text "| v1.0 presentation-registry canonical JSON projection |"
require_ledger_text "| Enriched v1.1 presentation-registry canonical JSON projection |"
require_ledger_text "| Explicit v1.1 derivation mapping |"
require_ledger_text "The receipt does not establish that the mapping resolves against an external semantic namespace."
require_ledger_text "| Four-way read-only drift receipt |"
require_ledger_text "| Seven-surface, 14-cell semantic-resolution matrix |"
require_ledger_text "| Responsive preservation-intent policy |"
require_ledger_text "| UI change-packet responsive preservation-intent policy |"
require_ledger_text "| Responsive collapse-order precedence |"
require_ledger_text "This satisfies only the Phase 2 semantic mode/profile-resolution exit criterion; it does not establish lock-bound runtime reads or adapter projection."
require_ledger_text "This is contract-only policy evidence, not proof of responsive layout, overflow, accessibility runtime behavior, screenshots, or adapter conformance."
require_ledger_text "| Component-registry canonical JSON projection |"
require_ledger_text "Projection and parsing intentionally use no supplied contract sources: referenced contract content remains outside this registry artifact's closed authority."
require_ledger_text "| DESIGN.md external-content preservation |"
require_ledger_text "This satisfies only the Phase 2 unknown-external-content exit criterion at the DESIGN.md contract boundary, not a generic external-tool round trip, a layered merge receipt, or adapter interoperability evidence."
require_ledger_text "| Adapter-descriptor canonical JSON projection |"
require_ledger_text "This is a pure in-memory protocol-contract receipt: it does not discover, launch, read from, write through, or establish conformance for an adapter."
require_ledger_text "| Platform/accessibility intent coherence |"
require_ledger_text "This is contract-only coherence evidence, not proof of platform focus, dismissal, text scaling, or accessibility behavior at runtime."
require_ledger_text "| Section 6 canonical-artifact round-trip/typed-loss closure |"
require_ledger_text "This satisfies only Phase 2's canonical-artifact exit criterion, not the other Phase 2 criteria or a release gate."
require_ledger_text "| Unknown external content exit criterion | passed |"
require_ledger_text "| Semantic mode/profile resolution exit criterion | passed |"
require_ledger_text "| Contract policy validation exit criterion | pending |"
require_ledger_text "Four-way CI drift invocation and descriptor lifecycle"

cargo fmt --all -- --check
cargo test -p jacques-core --test manifest --test manifest_projection --quiet
cargo test -p jacques-core --test canonical_projection_corpus --quiet
cargo test -p jacques-core --test design_markdown --test design_contract --test layered_design --test dtcg --quiet
cargo test -p jacques-core --test brand_snapshot --test brand_snapshot_schema --test registry --test registry_schema --quiet
cargo test -p jacques-core --test semantic_resolver --quiet
cargo test -p jacques-core --test semantic_fixture_matrix --quiet
cargo test -p jacques-core --test four_way_drift --quiet
cargo test -p jacques-core --test component_contract --test component_contract_schema --quiet
cargo test -p jacques-core --test component_registry --test component_registry_schema --quiet
cargo test -p jacques-core --test ui_change_packet --test ui_change_packet_schema --quiet
cargo test -p jacques-runtime --lib four_way_drift::tests --quiet
cargo test -p jacques-runtime --test semantic_resolution --test generated_bindings --test four_way_drift --quiet
cargo test -p jacques-adapter-api --test descriptor_projection --test protocol --test schema --quiet
cargo test -p jacques-cli --test cli graph_bound_v11_lock_validation_refuses_presentation_registry_source_drift_without_writing --quiet

echo "Phase 2 focused contract evidence passed (Phase 2 remains in progress)"
