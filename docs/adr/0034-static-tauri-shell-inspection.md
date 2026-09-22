# ADR 0034: Static Tauri shell inspection

## Status

Accepted for a bounded foundation.

## Context

At the initial foundation, Tauri was a required JACQUES web/desktop surface but the
repository contained no pinned Tauri crate or npm dependency and the local
environment provided no `tauri` command. Adding a dependency or installing a
global tool merely to claim a desktop build would have made the evidence
non-reproducible and exceeded the then-current workspace authority. ADR 0061
later adds separately pinned fixture build and native-shell smoke evidence; it
does not change this adapter's static boundary.

## Decision

Add `jacques-adapter-tauri`, a pure snapshot adapter that validates a declared
Tauri v2 `src-tauri/tauri.conf.json`. It reports only the product name,
identifier, a lexically workspace-resolved local relative string frontend
distribution path, an optional strict local HTTP(S) development URL, and
declared window count. `frontendDist` is resolved from `src-tauri/`, so the
standard `../dist` form reports as `dist`; URL and list forms are deliberately
unsupported. The checked-in `tauri-react-static` fixture makes that contract
deterministically testable without installing or executing Tauri.

## Consequences

This establishes a constrained desktop-shell boundary and a fixture input. The
adapter itself does not establish a Tauri runtime, Cargo/npm dependency graph,
desktop build, native windows or menus, platform capabilities, screenshots,
accessibility, or conformance. ADRs 0061 and 0066 separately establish one
pinned macOS fixture build plus bounded native window/menu and
WebView-to-native accessibility smoke checks; broader evidence still requires
applicable toolchains and separately scoped tests.
