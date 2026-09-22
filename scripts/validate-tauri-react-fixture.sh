#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
fixture_source="$workspace_root/fixtures/tauri-react-static"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Tauri fixture build validation requires macOS; other hosts fail closed until equivalent desktop containment exists." >&2
  exit 1
fi

command -v cargo >/dev/null
command -v npm >/dev/null
cargo test -p jacques-adapter-tauri

fixture_copy="$(mktemp -d "${TMPDIR:-/tmp}/jacques-tauri-react-build.XXXXXX")"
cleanup() {
  rm -rf "$fixture_copy"
}
trap cleanup EXIT

cp -R "$fixture_source/." "$fixture_copy"
cd "$fixture_copy"

npm ci --no-audit --no-fund
npm run tauri -- build --no-bundle

fixture_binary="src-tauri/target/release/jacques-tauri-react-fixture"
test -x "$fixture_binary"
file "$fixture_binary" | rg -q 'Mach-O'
printf 'tauri-react fixture native build passed\n'
