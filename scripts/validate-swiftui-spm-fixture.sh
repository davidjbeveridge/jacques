#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "SwiftUI fixture validation requires macOS." >&2
  exit 1
fi

command -v swift >/dev/null
swift -e 'import SwiftUI'
cargo test -p jacques-adapter-native checked_in_swiftui_fixture_matches_adapter_projection

fixture_copy="$(mktemp -d "${TMPDIR:-/tmp}/jacques-swiftui-fixture.XXXXXX")"
trap 'rm -rf "$fixture_copy"' EXIT
cp -R fixtures/swiftui/. "$fixture_copy"
swift run \
  --package-path "$fixture_copy" \
  --scratch-path "$fixture_copy/.build" \
  JACQUESSwiftUIFixtureVerification
swift build \
  --package-path "$fixture_copy" \
  --scratch-path "$fixture_copy/.build" \
  --product JACQUESSwiftUIFixtureApp

fixture_binary="$(swift build \
  --package-path "$fixture_copy" \
  --scratch-path "$fixture_copy/.build" \
  --show-bin-path)/JACQUESSwiftUIFixtureApp"
test -x "$fixture_binary"
file "$fixture_binary" | rg -q 'Mach-O'
printf 'swiftui fixture verification and macOS app build passed\n'
