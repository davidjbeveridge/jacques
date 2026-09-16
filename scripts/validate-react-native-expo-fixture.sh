#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture_source="$workspace_root/fixtures/react-native-expo"
fixture_copy="$(mktemp -d "${TMPDIR:-/tmp}/jaques-react-native-expo.XXXXXX")"

cleanup() {
  rm -rf "$fixture_copy"
}
trap cleanup EXIT

cargo test -q -p jaques-adapter-react-native checked_in_expo_fixture_generated_sources_match_adapter_projection

cp -R "$fixture_source/." "$fixture_copy"
cd "$fixture_copy"

npm ci --no-audit --no-fund
npm run typecheck
node -e '
const { spawnSync } = require("node:child_process");
const result = spawnSync("./node_modules/.bin/expo", ["config", "--type", "prebuild", "--json"], {
  encoding: "utf8",
});
if (result.status !== 0) {
  process.stderr.write(result.stderr);
  throw new Error("Expo config inspection failed.");
}
const config = JSON.parse(result.stdout);
if (
  config.name !== "JAQUES Native Fixture" ||
  config.slug !== "jaques-native-fixture" ||
  config.userInterfaceStyle !== "light" ||
  config.ios?.bundleIdentifier !== "com.example.uisnativefixture" ||
  config.ios?.supportsTablet !== true
) {
  throw new Error("Expo prebuild configuration differs from the locked fixture contract.");
}
'
npm run prebuild:ios

test -f ios/Podfile
test -f ios/JAQUESNativeFixture.xcodeproj/project.pbxproj
test -f ios/JAQUESNativeFixture/Info.plist
rg -q 'com\.example\.uisnativefixture' ios
npm run export:ios

test -f dist-ios/metadata.json
find dist-ios/_expo/static/js/ios -type f -name '*.hbc' -print -quit | rg -q .
