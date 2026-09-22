# ADR 0066: bounded Tauri WebView-native accessibility runtime proof

## Status

Accepted for one macOS-only Tauri WebView/native-boundary interaction slice.

## Decision

`jacques-adapter-tauri` remains a pure, in-memory static configuration adapter. It
does not launch a Tauri application, issue a native command, inspect runtime
capabilities, or advertise native execution.

The separate `fixtures/tauri-react-static` fixture adds one exact frontend
control, `jacques-tauri-webview-activate`, with the accessible name `Activate
Tauri bridge`, plus a fixed `record_input_retention` fixture receipt. The
frontend invokes only those two named commands. The pinned Rust code resolves
only the fixture's `main` window, returns one known bridge acknowledgement,
and accepts only the required `on/seed` then `off/persisted` retention
sequence before setting its known success title. Its fixed `Set persisted
input` application-menu action evaluates one literal script that sets only the
fixture input to `persisted`; it has no caller-supplied JavaScript or general
command router/API.

`node scripts/validate-tauri-react-runtime-fixture.mjs` remains opt-in because
it opens a visible macOS application. In a fresh temporary fixture copy it
builds an unsigned `.app`, identifies the exact process by the executable path
inside that temporary app bundle, then uses macOS accessibility APIs to:

- confirm the native window, application menu, named WebView control, and its
  initial state;
- drive the named control with Enter and Space and confirm its native
  role/name/pressed state;
- confirm uncontrolled-input retention through the pinned native bridge and
  resulting native-title change;
- activate the named WebView bridge control, then confirm the native title
  change and returned WebView acknowledgement; and
- use the fixed `Set persisted input` menu action to mutate the exact fixture
  field inside the running WebView; and
- confirm the existing `About JACQUES Fixture` native menu action.

The validator stops only that exact temporary process before deleting its
temporary run directory.

## Consequences

This proves one fresh Tauri WebView load, an accessibility-addressable control,
the bounded common interaction contract, and one observed frontend-to-native
command/result path on macOS. macOS AX supplies native control state, but not a
Chromium DOM accessibility tree, the polite live-region node/text, or a stable
WebView input value. The fixture statically checks its authored live-region
attributes, and proves input retention through the pinned native bridge/title
result rather than an AX input-value assertion. The DOM-tree, live-region, and
native-shell differences are explicit Phase 4A receipt deviations; the input
value limitation defines the retained-value evidence route. None substitutes
for browser evidence.

It does not prove arbitrary WebView behavior, permission/capability inventory
or mutation, general accessibility conformance, screenshots,
signing/notarization, distribution, Windows/Linux behavior, or Tauri adapter
conformance.
