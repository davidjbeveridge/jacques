#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
preflight="$workspace_root/scripts/preflight-native-runtime.sh"

bash -n "$preflight"
bash "$preflight" --help >/dev/null

set +e
bash "$preflight" --target unsupported --format json >/dev/null 2>&1
invalid_status=$?
set -e
test "$invalid_status" -eq 2

set +e
json_output="$(bash "$preflight" --target all --format json)"
preflight_status=$?
set -e
test "$preflight_status" -eq 0 -o "$preflight_status" -eq 1

printf '%s' "$json_output" | node -e '
  let input = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => { input += chunk; });
  process.stdin.on("end", () => {
    try {
      const report = JSON.parse(input);
      const expected = ["blockers", "checks", "kind", "ready", "target"];
      if (JSON.stringify(Object.keys(report).sort()) !== JSON.stringify(expected)) process.exit(1);
      if (report.kind !== "jacques-native-runtime-readiness/v1" || report.target !== "all") process.exit(1);
      if (typeof report.ready !== "boolean" || !Array.isArray(report.checks) || !Array.isArray(report.blockers)) process.exit(1);
      const required = [
        "JACQUES-NATIVE-READY-IOS-001",
        "JACQUES-NATIVE-READY-IOS-007",
        "JACQUES-NATIVE-READY-ANDROID-001",
        "JACQUES-NATIVE-READY-ANDROID-007",
      ];
      const identifiers = new Set(report.checks.map((check) => check.id));
      if (report.checks.some((check) => Object.keys(check).sort().join(",") !== "id,status" || !["pass", "fail"].includes(check.status))) process.exit(1);
      if (report.blockers.some((blocker) => Object.keys(blocker).join(",") !== "code")) process.exit(1);
      if (required.some((id) => !identifiers.has(id))) process.exit(1);
      process.exit(0);
    } catch {
      process.exit(1);
    }
  });
'

set +e
text_output="$(bash "$preflight" --target ios --format text)"
preflight_status=$?
set -e
test "$preflight_status" -eq 0 -o "$preflight_status" -eq 1
printf '%s\n' "$text_output" | rg -q '^ios JACQUES-NATIVE-READY-IOS-001 (pass|fail)$'
if printf '%s\n' "$text_output" | rg -q '/'; then
  exit 1
fi
