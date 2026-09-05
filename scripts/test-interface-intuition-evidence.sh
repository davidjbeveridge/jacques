#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

node scripts/validate-interface-intuition-evidence.mjs fixtures/presentation-studio-intuition-audit/evidence.json

pending="fixtures/interface-intuition-evidence-validator/pending-evidence.json"
if pending_output="$(node scripts/validate-interface-intuition-evidence.mjs "$pending" 2>&1)"; then
  echo "expected pending interface-intuition evidence to fail" >&2
  exit 1
fi
rg -q "evidence is pending" <<<"$pending_output"
node scripts/validate-interface-intuition-evidence.mjs fixtures/interface-intuition-evidence-validator/evidence.json

echo "interface-intuition evidence verifier tests passed"
