#!/usr/bin/env bash
set -euo pipefail

# Validate checked-in Phase 4A receipts only. Runtime recertification remains
# explicit and is never launched by this ledger gate.
workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

readonly receipt_root="fixtures/phase-4a-receipts/v1"

for target in react-vite vue-vite solid-vite svelte-vite tauri-react; do
  receipt="$receipt_root/$target.json"
  cargo run -q -p jacques-cli -- adapter phase4a validate \
    --workspace . \
    --receipt "$receipt" \
    --json >/dev/null
  node scripts/run-phase-4a-receipt.mjs verify "$target" "$receipt" >/dev/null
done

echo "Phase 4A receipt ledger validation passed"
