#!/usr/bin/env bash
set -euo pipefail

# This is a focused source-and-manifest boundary check. It deliberately audits
# only jacques-core production code; test fixtures may perform local file I/O.
workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

cargo test -p jacques-core --test core_isolation --quiet

echo "jacques-core isolation boundary passed"
