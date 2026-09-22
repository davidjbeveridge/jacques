# Phase 4A acceptance ledger

## Authority and status

This is the authoritative closeout ledger for the frozen Phase 4A
web/desktop adapter increment in [`BUILD-PLAN.md`](BUILD-PLAN.md#phase-4a-execution-control).

**Status:** Closed — all five bounded receipts passed and the checked-in ledger
gate passed on macOS on 2026-08-28.

Phase 4A covers React, Vue, Solid, Svelte, and Tauri only. It does not cover
React Native, SwiftUI, or Compose. The static `jacques adapter conformance run-*`
observations are evidence-integrity checks; their intentionally nonconformant
results cannot be used as runtime or release evidence.

## Required common reference-fixture contract

Every target must provide a canonical, source-bound receipt for the same
bounded fixture contract. Its fixed target, fixture, and runner fields are
deterministic; an executed runtime run adds one execution-specific result
record.

1. Semantic token, variant, and declared state intent are resolved from the
   canonical fixture inputs.
2. A controlled toggle changes state while an uncontrolled input retains its
   value across that rerender.
3. Child/slot content renders and a child-to-parent event is observed.
4. CSS Modules styling proves the scoped two-pixel frame.
5. The same stable-named native control is driven by Enter and Space; its
   resulting DOM/native state and accessible role, name, pressed state, and
   polite live status are recorded where that platform exposes them.
6. The target-specific runtime result is recorded: production
   SSR/hydration/build for web targets, and native-shell/WebView build and
   interaction for Tauri.

This is a bounded acceptance contract. It is not a substitute for the full
Phase-4 visual, overflow, screen-reader, general keyboard, or arbitrary-host
conformance requirements.

## Closed matrix

| Target | Runtime evidence recorded | Ledger status | Deterministic receipt |
|---|---|---|---|
| React/Vite | Locked production SSR/hydration with bounded Chromium behavior and accessibility-tree probes. | passed | [`react-vite.json`](../fixtures/phase-4a-receipts/v1/react-vite.json) |
| Vue/Vite | Locked production SSR/hydration with bounded Chromium behavior and accessibility-tree probes. | passed | [`vue-vite.json`](../fixtures/phase-4a-receipts/v1/vue-vite.json) |
| Solid/Vite | Locked production SSR/hydration with bounded Chromium behavior and accessibility-tree probes. | passed | [`solid-vite.json`](../fixtures/phase-4a-receipts/v1/solid-vite.json) |
| Svelte/Vite | Locked production SSR/hydration with bounded Chromium behavior and accessibility-tree probes. | passed | [`svelte-vite.json`](../fixtures/phase-4a-receipts/v1/svelte-vite.json) |
| Tauri/React | Locked native-shell/WebView build and visible macOS native accessibility interaction. | passed, with three explicit deviations | [`tauri-react.json`](../fixtures/phase-4a-receipts/v1/tauri-react.json) |

The Tauri receipt records that macOS AX exposes native control state rather
than a Chromium DOM accessibility tree; it does not expose the polite
live-region node or text; and its native app/WebView proof replaces web
SSR/hydration. The authored `role=status`, `aria-live=polite`, and
`aria-atomic=true` contract is statically checked. The native runtime instead
proves the named control's role/name/pressed state and Enter/Space behavior.
WebView input values are not treated as a stable AX observation: uncontrolled
input retention is proven through the pinned native input-retention bridge and
its native-title result. The same visible run observes both the WebView bridge
acknowledgement/native-title change and the existing application-menu action.

## Receipt fields

Each receipt must contain, at minimum:

- target and adapter version;
- fixture identifier and input digest;
- deterministic command or test identifier and host profile;
- executed runtime result record: fixed target/outcome, bounded per-run ID,
  recorded host platform, and SHA-256 digest of the runner-emitted result
  marker;
- token/variant/state contract result;
- common behavior-probe result;
- keyboard and accessible-control result, including an explicit supported or
  unsupported statement for macOS, Linux, and Windows;
- build, SSR/hydration, or native-host result;
- explicit capability/deviation list; and
- outcome: `passed`, `blocked`, or `failed`.

## Ledger validation and recertification

`scripts/validate-phase-4a-receipt-ledger.sh` is the checked-in ledger gate. It
validates receipt structure and verifies the fixed fixture and runner closures
against the stored receipts. That is freshness-only verification: it does not
launch a browser, build a web target, or open the visible Tauri application.

Runtime recertification is explicit. Run `node scripts/run-phase-4a-receipt.mjs
<target>` once per target, serially, to execute its fixed runner and emit a
fresh receipt; then review it against the checked-in receipt and rerun the
ledger gate. The Tauri command opens a visible temporary macOS application.
For each run, the generator gives the fixed runner a bounded per-run ID and
accepts a receipt only when that runner emits the exact success marker after
its checks complete. The receipt stores the marker digest and recorded host,
then the generator rehashes the fixture and runner closure and fails if either
changed while evidence was collected. Ledger verification validates that stored
marker record, but never reruns the runtime; it is local evidence, not an
externally signed attestation or release claim.

The web receipts mark macOS and Linux as supported recertification hosts and
Windows as unsupported. The Tauri receipt marks macOS as supported and Linux
and Windows as unsupported. These are explicit evidence-host limits, not
product-compatibility or release claims.

This closes Phase 4A only. It does not close Phase 4, establish adapter
conformance or release eligibility, or waive the full Phase-4 visual, overflow,
screen-reader, general-keyboard, arbitrary-host, or cross-platform work.
