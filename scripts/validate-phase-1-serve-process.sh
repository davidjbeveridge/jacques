#!/usr/bin/env bash
set -euo pipefail

# Bounded external `jacques serve` process evidence. It proves launch, loopback
# serving, adversarial remote/public-option refusal before workspace or listener
# launch, and clean SIGINT/SIGTERM propagation through the CLI host into the
# daemon cancellation capability.
workspace_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$workspace_root"

command -v curl >/dev/null 2>&1 || {
  echo "curl is required for the external serve-process receipt" >&2
  exit 1
}

target_root="${CARGO_TARGET_DIR:-$workspace_root/target}"
if [[ "$target_root" != /* ]]; then
  target_root="$workspace_root/$target_root"
fi
jacques_binary="$target_root/debug/jacques"
receipt_root="$(mktemp -d "${TMPDIR:-/tmp}/jacques-serve-process.XXXXXX")"
daemon_pid=""
watchdog_pid=""

cleanup() {
  if [[ -n "$daemon_pid" ]]; then
    if kill -0 "$daemon_pid" 2>/dev/null; then
      kill -TERM "$daemon_pid" 2>/dev/null || true
      wait "$daemon_pid" 2>/dev/null || true
    fi
  fi
  if [[ -n "$watchdog_pid" ]] && kill -0 "$watchdog_pid" 2>/dev/null; then
    kill "$watchdog_pid" 2>/dev/null || true
    wait "$watchdog_pid" 2>/dev/null || true
  fi
  rm -rf "$receipt_root"
}
trap cleanup EXIT INT TERM

cargo build --quiet -p jacques-cli --bin jacques

expect_unsupported_remote_option() {
  local option="$1"
  local value="${2:-}"
  local output_prefix="$receipt_root/${option#--}"
  local workspace_marker="$receipt_root/unavailable-workspace"
  local secret="phase-1-adversarial-token-do-not-reflect"
  local attempt

  for attempt in 1 2; do
    local output="${output_prefix}-${attempt}.txt"
    local status
    set +e
    "$jacques_binary" serve --workspace "$workspace_marker" "$option" "$value" >"$output" 2>&1
    status=$?
    set -e
    if [[ "$status" -ne 2 ]]; then
      echo "serve $option must refuse before launch (got exit $status)" >&2
      return 1
    fi
    rg -F --quiet "unknown option '$option'" "$output" || {
      echo "serve $option refusal did not report the exact unsupported option" >&2
      return 1
    }
    if rg -F --quiet "$secret" "$output"; then
      echo "serve $option refusal reflected a supplied secret/token" >&2
      return 1
    fi
    if rg -F --quiet "Presentation Studio:" "$output" || rg -F --quiet "$workspace_marker" "$output"; then
      echo "serve $option reached workspace or listener launch before refusal" >&2
      return 1
    fi
  done

  cmp --silent "${output_prefix}-1.txt" "${output_prefix}-2.txt" || {
    echo "serve $option refusal was not stable across repeated attempts" >&2
    return 1
  }
}

# There is no supported remote bind, public exposure, or tunnel grammar. Each
# attempt uses an unavailable workspace so an exact parser refusal proves it
# happens before either workspace opening or listener launch. The tunnel value
# is an adversarial canary: the CLI must not echo it in the refusal receipt.
expect_unsupported_remote_option --host 0.0.0.0
expect_unsupported_remote_option --public
expect_unsupported_remote_option --tunnel "https://example.invalid/?token=phase-1-adversarial-token-do-not-reflect"

run_clean_signal_receipt() {
  local signal="$1"
  local launch_output="$receipt_root/launch-${signal}.txt"
  local launch_line=""
  local port
  local status
  local closed=""

  "$jacques_binary" serve --workspace fixtures/minimal --port 0 >"$launch_output" 2>"$receipt_root/stderr-${signal}.txt" &
  daemon_pid="$!"
  for _ in $(seq 1 50); do
    if [[ -s "$launch_output" ]]; then
      launch_line="$(sed -n '1p' "$launch_output")"
      break
    fi
    if ! kill -0 "$daemon_pid" 2>/dev/null; then
      wait "$daemon_pid" || true
      echo "jacques serve exited before publishing its launch URL" >&2
      return 1
    fi
    sleep 0.1
  done

  if [[ ! "$launch_line" =~ ^Presentation\ Studio:\ http://127\.0\.0\.1:([0-9]{1,5})/#jacques-nonce=[A-Za-z0-9_-]+$ ]]; then
    echo "jacques serve did not publish a loopback-only launch URL" >&2
    return 1
  fi
  port="${BASH_REMATCH[1]}"
  curl --silent --show-error --fail --connect-timeout 1 --max-time 2 \
    "http://127.0.0.1:${port}/" >"$receipt_root/root-response-${signal}.html"
  rg --quiet '<!doctype html>|<html' "$receipt_root/root-response-${signal}.html" || {
    echo "jacques serve root response was not Studio HTML" >&2
    return 1
  }

  kill "-$signal" "$daemon_pid"
  (
    sleep 5
    if kill -0 "$daemon_pid" 2>/dev/null; then
      kill -KILL "$daemon_pid" 2>/dev/null || true
    fi
  ) &
  watchdog_pid="$!"
  set +e
  wait "$daemon_pid"
  status=$?
  set -e
  daemon_pid=""
  kill "$watchdog_pid" 2>/dev/null || true
  wait "$watchdog_pid" 2>/dev/null || true
  watchdog_pid=""
  if [[ "$status" -ne 0 ]]; then
    echo "jacques serve did not exit cleanly after SIG${signal} (got exit $status)" >&2
    return 1
  fi

  for _ in $(seq 1 20); do
    if ! curl --silent --show-error --fail --connect-timeout 1 --max-time 1 \
      "http://127.0.0.1:${port}/" >/dev/null 2>&1; then
      closed=true
      break
    fi
    sleep 0.1
  done
  if [[ -z "$closed" ]]; then
    echo "jacques serve listener remained reachable after clean SIG${signal} exit" >&2
    return 1
  fi
}

run_clean_signal_receipt INT
run_clean_signal_receipt TERM

echo "Phase 1 external serve-process lifecycle and safe-remote refusal evidence passed"
