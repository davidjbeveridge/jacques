#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

echo "Compose static fixture: pinned source/projection and declared state semantics only."
echo "JVM/Gradle, emulator/device, screenshot, runtime accessibility, and conformance gates are not run."
cargo fmt --check
cargo test -p jacques-adapter-native checked_in_compose_fixture_matches_every_generated_projection
cargo test -p jacques-adapter-native compose_projection_contract_rejects_placeholder_bindings
cargo test -p jacques-adapter-native compose_static_contract_rejects_missing_typed_fixture_state_tags
cargo test -p jacques-adapter-native compose_static_contract_rejects_missing_card_state_semantics
cargo test -p jacques-adapter-native compose_static_contract_rejects_non_equivalent_state_mapping
