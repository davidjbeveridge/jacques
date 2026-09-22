#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$workspace_root"

# This deterministically replays the checked-in corpus under the scanner's
# normal bounded token limit. It is not a substitute for a cargo-fuzz run.
cargo test -p jacques-yaml-safety --test fuzz_seed_replay --quiet
