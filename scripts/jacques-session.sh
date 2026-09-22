#!/usr/bin/env bash
# Explicit per-session routing, including hosts that ignore project config.
set -euo pipefail
jacques_root="$(cd "$(dirname "$0")/.." && pwd)"
exec codex -C "$jacques_root" \
  --model gpt-5.6-terra \
  -c 'model_reasoning_effort="high"' \
  -c 'agents.max_concurrent_threads_per_session=1' \
  -c 'agents.default_subagent_model="gpt-5.6-luna"' \
  -c 'agents.default_subagent_reasoning_effort="medium"' "$@"
