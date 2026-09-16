#!/usr/bin/env bash
set -euo pipefail

# This is a focused source-and-manifest boundary check. It deliberately audits
# only jaques-core production code; test fixtures may perform local file I/O.
workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

cargo test -p jaques-core --test core_isolation --quiet

echo "jaques-core isolation boundary passed"
