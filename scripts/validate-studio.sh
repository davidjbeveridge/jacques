#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
studio_root="$workspace_root/studio/presentation-studio"

test -f "$studio_root/package-lock.json"
cd "$studio_root"

npm ci
npm run test
npm run check
npm run build
"$workspace_root/scripts/package-studio-dist.sh" "$studio_root/dist"

echo "Presentation Studio validation passed"
