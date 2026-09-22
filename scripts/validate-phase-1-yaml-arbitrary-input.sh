#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$workspace_root"

# Fixed-seed, bounded arbitrary-input resilience receipt. This is neither a
# coverage-guided nor a libFuzzer run; fuzz/yaml_safety_scan remains optional.
cargo test -p jacques-yaml-safety --test arbitrary_input_resilience --quiet
