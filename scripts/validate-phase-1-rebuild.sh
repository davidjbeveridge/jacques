#!/usr/bin/env bash
set -euo pipefail

# Produce a bounded local receipt that two clean, offline CLI builds produce
# identical deterministic command output for the Phase 1 fixture inputs.
#
# This is deliberately a same-host behavioural check. It does not claim that
# the compiler output is bit-for-bit reproducible across hosts or toolchains.

workspace_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$workspace_root"
umask 022

readonly fixture_roots=(
  "fixtures/minimal"
  "fixtures/semantic-runtime-projection/v1"
  "fixtures/workspace-graph-v11"
)

for fixture_root in "${fixture_roots[@]}"; do
  if [[ ! -d "$fixture_root" ]]; then
    echo "missing required Phase 1 fixture: $fixture_root" >&2
    exit 1
  fi
done

for required_tool in cargo cmp find mktemp shasum sort; do
  if ! command -v "$required_tool" >/dev/null 2>&1; then
    echo "required tool is unavailable: $required_tool" >&2
    exit 1
  fi
done

scratch_root="$(mktemp -d "${TMPDIR:-/tmp}/jacques-phase-1-rebuild.XXXXXX")"
cleanup() {
  if [[ -n "${scratch_root:-}" && -d "$scratch_root" && "$scratch_root" == "${TMPDIR:-/tmp}"/jacques-phase-1-rebuild.* ]]; then
    rm -rf "$scratch_root"
  fi
}
trap cleanup EXIT HUP INT TERM

sha256_file() {
  shasum -a 256 "$1" | awk '{print $1}'
}

tree_digest() {
  local fixture_root="$1"
  (
    cd "$workspace_root"
    while IFS= read -r entry; do
      if [[ -d "$entry" && ! -L "$entry" ]]; then
        printf 'directory %s\n' "$entry"
      elif [[ -L "$entry" ]]; then
        printf 'symlink %s %s\n' "$entry" "$(readlink "$entry")"
      elif [[ -f "$entry" ]]; then
        printf 'file %s %s\n' "$entry" "$(sha256_file "$entry")"
      else
        printf 'other %s\n' "$entry"
      fi
    done < <(LC_ALL=C find "$fixture_root" -print | LC_ALL=C sort)
  ) | shasum -a 256 | awk '{print $1}'
}

run_case() {
  local binary="$1"
  local output_dir="$2"
  local case_name="$3"
  local expected_status="$4"
  shift 4

  local status=0
  if "$binary" "$@" >"$output_dir/$case_name.out" 2>&1; then
    status=0
  else
    status=$?
  fi
  printf '%s\n' "$status" >"$output_dir/$case_name.status"
  printf '%s\n' "$expected_status" >"$output_dir/$case_name.expected"
  if [[ "$status" != "$expected_status" ]]; then
    echo "unexpected receipt exit status for $case_name: expected $expected_status, got $status" >&2
    return 1
  fi
}

run_receipt_commands() {
  local binary="$1"
  local output_dir="$2"
  mkdir -p "$output_dir"

  # These commands are intentionally read-only: lock generation writes JSON
  # to stdout and validation only reads the fixture tree. The graph fixture is
  # included even while it remains a deliberately minimal graph projection.
  run_case "$binary" "$output_dir" "minimal-validate" 0 validate --workspace fixtures/minimal --json
  run_case "$binary" "$output_dir" "minimal-lock-generate" 0 lock generate --workspace fixtures/minimal --json
  run_case "$binary" "$output_dir" "minimal-lock-validate" 0 lock validate --workspace fixtures/minimal --json
  # This fixture intentionally lacks the full JACQUES DESIGN.md sections. Its
  # stable invalid receipt exercises deterministic diagnostics.
  run_case "$binary" "$output_dir" "semantic-validate" 1 validate --workspace fixtures/semantic-runtime-projection/v1 --json
  run_case "$binary" "$output_dir" "semantic-lock-generate" 0 lock generate --workspace fixtures/semantic-runtime-projection/v1 --json
  run_case "$binary" "$output_dir" "semantic-lock-validate" 0 lock validate --workspace fixtures/semantic-runtime-projection/v1 --json
  # This core-only graph fixture intentionally lacks declared root contents,
  # so the stable safe-root refusal is the expected behavioural receipt.
  run_case "$binary" "$output_dir" "graph-validate" 1 validate --workspace fixtures/workspace-graph-v11 --json
}

export CARGO_NET_OFFLINE=true
export CARGO_INCREMENTAL=0
export LC_ALL=C
export LANG=C
export TZ=UTC
export NO_COLOR=1
export SOURCE_DATE_EPOCH=1

before_digests=()
for fixture_root in "${fixture_roots[@]}"; do
  before_digests+=("$(tree_digest "$fixture_root")")
done

target_one="$scratch_root/target-one"
target_two="$scratch_root/target-two"
CARGO_TARGET_DIR="$target_one" cargo build --locked --offline --package jacques-cli --quiet
CARGO_TARGET_DIR="$target_two" cargo build --locked --offline --package jacques-cli --quiet

binary_one="$target_one/debug/jacques"
binary_two="$target_two/debug/jacques"
if [[ ! -x "$binary_one" || ! -x "$binary_two" ]]; then
  echo "isolated build did not produce the jacques CLI binary" >&2
  exit 1
fi

run_receipt_commands "$binary_one" "$scratch_root/run-one"
run_receipt_commands "$binary_two" "$scratch_root/run-two"

case_names=(
  minimal-validate
  minimal-lock-generate
  minimal-lock-validate
  semantic-validate
  semantic-lock-generate
  semantic-lock-validate
  graph-validate
)

for case_name in "${case_names[@]}"; do
  if ! cmp -s "$scratch_root/run-one/$case_name.status" "$scratch_root/run-two/$case_name.status" \
    || ! cmp -s "$scratch_root/run-one/$case_name.expected" "$scratch_root/run-two/$case_name.expected" \
    || ! cmp -s "$scratch_root/run-one/$case_name.out" "$scratch_root/run-two/$case_name.out"; then
    echo "non-deterministic receipt output: $case_name" >&2
    exit 1
  fi
done

after_digests=()
for fixture_root in "${fixture_roots[@]}"; do
  after_digests+=("$(tree_digest "$fixture_root")")
done

for index in "${!fixture_roots[@]}"; do
  if [[ "${before_digests[$index]}" != "${after_digests[$index]}" ]]; then
    echo "fixture input tree changed during receipt: ${fixture_roots[$index]}" >&2
    exit 1
  fi
done

printf 'phase1-rebuild-receipt v1\n'
printf 'scope=same-host offline behavioural determinism; compiler binary equality is not asserted\n'
printf 'build.one.sha256=%s\n' "$(sha256_file "$binary_one")"
printf 'build.two.sha256=%s\n' "$(sha256_file "$binary_two")"
for index in "${!fixture_roots[@]}"; do
  printf 'fixture.%s.sha256=%s\n' "${fixture_roots[$index]}" "${after_digests[$index]}"
done
for case_name in "${case_names[@]}"; do
  printf 'case.%s.expected-exit=%s\n' "$case_name" "$(<"$scratch_root/run-one/$case_name.expected")"
  printf 'case.%s.exit=%s\n' "$case_name" "$(<"$scratch_root/run-one/$case_name.status")"
  printf 'case.%s.stdout-stderr.sha256=%s\n' "$case_name" "$(sha256_file "$scratch_root/run-one/$case_name.out")"
done
