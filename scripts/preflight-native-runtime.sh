#!/usr/bin/env bash
set -euo pipefail

workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target="all"
output_format="text"
overall_ready=1
check_ids=()
check_statuses=()
blockers=()

usage() {
  printf '%s\n' "usage: bash scripts/preflight-native-runtime.sh [--target ios|android|all] [--format text|json]"
}

usage_error() {
  usage >&2
  exit 2
}

record_check() {
  local id="$1"
  local status="$2"
  check_ids[${#check_ids[@]}]="$id"
  check_statuses[${#check_statuses[@]}]="$status"
  if [ "$status" != "pass" ]; then
    blockers[${#blockers[@]}]="$id"
    overall_ready=0
  fi
}

has_android_command_line_tools() {
  local sdk_root="$1"
  [ -d "$sdk_root/cmdline-tools" ] &&
    find "$sdk_root/cmdline-tools" -maxdepth 3 -type f -path '*/bin/avdmanager' -print -quit 2>/dev/null |
      grep -q .
}

run_ios_checks() {
  local developer_dir=""
  local expo_fixture="$workspace_root/fixtures/react-native-expo"

  if [ "$(uname -s 2>/dev/null || true)" = "Darwin" ]; then
    record_check "JACQUES-NATIVE-READY-IOS-001" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-001" "fail"
  fi

  if command -v xcode-select >/dev/null 2>&1; then
    developer_dir="$(xcode-select -p 2>/dev/null || true)"
  fi
  if [[ "$developer_dir" == */Xcode.app/Contents/Developer ]] &&
    command -v xcodebuild >/dev/null 2>&1 &&
    xcodebuild -version >/dev/null 2>&1; then
    record_check "JACQUES-NATIVE-READY-IOS-002" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-002" "fail"
  fi

  if command -v xcrun >/dev/null 2>&1 &&
    xcrun --sdk iphonesimulator --show-sdk-path >/dev/null 2>&1; then
    record_check "JACQUES-NATIVE-READY-IOS-003" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-003" "fail"
  fi

  if command -v node >/dev/null 2>&1 &&
    node --version >/dev/null 2>&1 &&
    command -v npm >/dev/null 2>&1 &&
    npm --version >/dev/null 2>&1; then
    record_check "JACQUES-NATIVE-READY-IOS-004" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-004" "fail"
  fi

  if command -v pod >/dev/null 2>&1 && pod --version >/dev/null 2>&1; then
    record_check "JACQUES-NATIVE-READY-IOS-005" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-005" "fail"
  fi

  if command -v xcrun >/dev/null 2>&1 && command -v node >/dev/null 2>&1; then
    if xcrun simctl list devices available --json 2>/dev/null |
      node -e '
        let source = "";
        process.stdin.setEncoding("utf8");
        process.stdin.on("data", (chunk) => { source += chunk; });
        process.stdin.on("end", () => {
          try {
            const parsed = JSON.parse(source);
            const available = Object.entries(parsed.devices || {}).some(
              ([runtime, devices]) =>
                runtime.startsWith("com.apple.CoreSimulator.SimRuntime.iOS") &&
                Array.isArray(devices) &&
                devices.some(
                  (device) =>
                    device &&
                    device.isAvailable === true &&
                    typeof device.name === "string" &&
                    /^iPhone\b/.test(device.name),
                ),
            );
            process.exit(available ? 0 : 1);
          } catch {
            process.exit(1);
          }
        });
      ' >/dev/null 2>&1; then
      record_check "JACQUES-NATIVE-READY-IOS-006" "pass"
    else
      record_check "JACQUES-NATIVE-READY-IOS-006" "fail"
    fi
  else
    record_check "JACQUES-NATIVE-READY-IOS-006" "fail"
  fi

  if [ -f "$expo_fixture/package.json" ] &&
    [ -f "$expo_fixture/package-lock.json" ] &&
    [ -f "$expo_fixture/app.json" ] &&
    grep -Fq '"expo": "57.0.17"' "$expo_fixture/package.json" &&
    grep -Fq '"react-native": "0.86.3"' "$expo_fixture/package.json" &&
    grep -Fq '"prebuild:ios": "expo prebuild --platform ios --no-install"' "$expo_fixture/package.json" &&
    grep -Fq '"export:ios": "expo export --platform ios --output-dir dist-ios"' "$expo_fixture/package.json" &&
    grep -Fq '"bundleIdentifier": "com.example.uisnativefixture"' "$expo_fixture/app.json"; then
    record_check "JACQUES-NATIVE-READY-IOS-007" "pass"
  else
    record_check "JACQUES-NATIVE-READY-IOS-007" "fail"
  fi
}

run_android_checks() {
  local compose_fixture="$workspace_root/fixtures/compose"
  local sdk_root="${ANDROID_SDK_ROOT:-}"
  local java_command=""
  local image_arch=""
  local avd=""

  if [ -x "$compose_fixture/gradlew" ] &&
    [ -f "$compose_fixture/gradle/wrapper/gradle-wrapper.jar" ] &&
    [ -f "$compose_fixture/gradle/wrapper/gradle-wrapper.properties" ] &&
    grep -Eq '^distributionUrl=.*gradle-8\.9-(bin|all)\.zip' "$compose_fixture/gradle/wrapper/gradle-wrapper.properties"; then
    record_check "JACQUES-NATIVE-READY-ANDROID-001" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-001" "fail"
  fi

  if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ]; then
    java_command="$JAVA_HOME/bin/java"
  elif command -v java >/dev/null 2>&1; then
    java_command="$(command -v java)"
  fi
  if [ -n "$java_command" ] &&
    "$java_command" -version 2>&1 | grep -Eq '(version "17\.|openjdk 17)'; then
    record_check "JACQUES-NATIVE-READY-ANDROID-002" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-002" "fail"
  fi

  if [ -n "$sdk_root" ] &&
    [ -f "$sdk_root/platforms/android-35/android.jar" ] &&
    [ -d "$sdk_root/build-tools/34.0.0" ]; then
    record_check "JACQUES-NATIVE-READY-ANDROID-003" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-003" "fail"
  fi

  if [ -n "$sdk_root" ] &&
    [ -x "$sdk_root/emulator/emulator" ] &&
    [ -x "$sdk_root/platform-tools/adb" ] &&
    has_android_command_line_tools "$sdk_root"; then
    record_check "JACQUES-NATIVE-READY-ANDROID-004" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-004" "fail"
  fi

  if [ -n "$sdk_root" ] && [ -x "$sdk_root/emulator/emulator" ]; then
    avd="$("$sdk_root/emulator/emulator" -list-avds 2>/dev/null | sed -n '1p')"
  fi
  if [ -n "$avd" ]; then
    record_check "JACQUES-NATIVE-READY-ANDROID-005" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-005" "fail"
  fi

  case "$(uname -m 2>/dev/null || true)" in
    arm64 | aarch64) image_arch="arm64-v8a" ;;
    x86_64) image_arch="x86_64" ;;
    *) image_arch="" ;;
  esac
  if [ -n "$sdk_root" ] &&
    [ -n "$image_arch" ] &&
    [ -d "$sdk_root/system-images/android-35/google_apis/$image_arch" ]; then
    record_check "JACQUES-NATIVE-READY-ANDROID-006" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-006" "fail"
  fi

  if grep -Fq 'id("com.android.application") version "8.7.3" apply false' "$compose_fixture/build.gradle.kts" &&
    grep -Fq 'id("org.jetbrains.kotlin.android") version "2.1.21" apply false' "$compose_fixture/build.gradle.kts" &&
    grep -Fq 'id("org.jetbrains.kotlin.plugin.compose") version "2.1.21" apply false' "$compose_fixture/build.gradle.kts" &&
    grep -Fq 'compileSdk = 35' "$compose_fixture/app/build.gradle.kts" &&
    grep -Fq 'targetSdk = 35' "$compose_fixture/app/build.gradle.kts" &&
    grep -Fq 'compose = true' "$compose_fixture/app/build.gradle.kts"; then
    record_check "JACQUES-NATIVE-READY-ANDROID-007" "pass"
  else
    record_check "JACQUES-NATIVE-READY-ANDROID-007" "fail"
  fi
}

emit_text() {
  local index=0
  while [ "$index" -lt "${#check_ids[@]}" ]; do
    printf '%s %s %s\n' "$target" "${check_ids[$index]}" "${check_statuses[$index]}"
    index=$((index + 1))
  done
  if [ "$overall_ready" -eq 1 ]; then
    printf '%s\n' "$target ready"
  else
    for blocker in "${blockers[@]}"; do
      printf '%s blocker %s\n' "$target" "$blocker"
    done
  fi
}

emit_json() {
  local index=0
  local ready="false"
  if [ "$overall_ready" -eq 1 ]; then
    ready="true"
  fi
  printf '{"kind":"jacques-native-runtime-readiness/v1","target":"%s","ready":%s,"checks":[' "$target" "$ready"
  while [ "$index" -lt "${#check_ids[@]}" ]; do
    if [ "$index" -gt 0 ]; then
      printf ','
    fi
    printf '{"id":"%s","status":"%s"}' "${check_ids[$index]}" "${check_statuses[$index]}"
    index=$((index + 1))
  done
  printf '],"blockers":['
  index=0
  while [ "$index" -lt "${#blockers[@]}" ]; do
    if [ "$index" -gt 0 ]; then
      printf ','
    fi
    printf '{"code":"%s"}' "${blockers[$index]}"
    index=$((index + 1))
  done
  printf ']}\n'
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --target)
      [ "$#" -ge 2 ] || usage_error
      target="$2"
      shift 2
      ;;
    --target=*)
      target="${1#*=}"
      shift
      ;;
    --format)
      [ "$#" -ge 2 ] || usage_error
      output_format="$2"
      shift 2
      ;;
    --format=*)
      output_format="${1#*=}"
      shift
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      usage_error
      ;;
  esac
done

case "$target" in
  ios | android | all) ;;
  *) usage_error ;;
esac
case "$output_format" in
  text | json) ;;
  *) usage_error ;;
esac

case "$target" in
  ios) run_ios_checks ;;
  android) run_android_checks ;;
  all)
    run_ios_checks
    run_android_checks
    ;;
esac

case "$output_format" in
  text) emit_text ;;
  json) emit_json ;;
esac

if [ "$overall_ready" -eq 1 ]; then
  exit 0
fi
exit 1
