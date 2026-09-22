#!/usr/bin/env bash
set -euo pipefail

# Replays the cancellation lifecycle enough times to exercise the historical
# accepted-socket race. This is bounded local evidence, not a substitute for
# the separate `jacques serve` process lifecycle receipt required for Phase 1 exit.
workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$workspace_root"

for _ in $(seq 1 20); do
  cargo test -p jacques-daemon --lib \
    tests::serve_until_cancelled_exits_and_prevents_any_future_accept_loop \
    -- --exact --test-threads=1 --quiet
done

for _ in 1 2 3; do
  cargo test -p jacques-daemon -- --test-threads=1 --quiet
done

echo "Phase 1 daemon lifecycle repeat evidence passed"
