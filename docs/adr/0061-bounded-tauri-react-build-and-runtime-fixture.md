# ADR 0061: bounded Tauri plus React build and runtime fixture

## Status

Accepted for one macOS-only fixture build and native-shell smoke slice.

## Decision

`jacques-adapter-tauri` remains a pure, in-memory static configuration adapter. It
does not invoke Tauri, Cargo, a bundler, native window APIs, or capability APIs,
and it does not advertise a native execution capability.

The separate `fixtures/tauri-react-static` fixture pins a local npm Tauri CLI,
Vite/React frontend, Cargo lockfile, Tauri Rust shell, explicit restrictive CSP,
minimal capability profile, icon, and one native menu action. Its
`bundle.active` remains false to prevent ordinary builds from silently creating
distribution artifacts.

`bash scripts/validate-tauri-react-fixture.sh` runs in the macOS foundation
gate. It copies the fixture to a fresh temporary directory, uses the locked
local CLI to run the frontend build and an unsigned no-bundle native build, and
asserts that the resulting executable is Mach-O. The checked-in fixture is not
the build working directory.

`node scripts/validate-tauri-react-runtime-fixture.mjs` is opt-in because it
opens a visible macOS application. It creates a separate temporary copy, builds
an unsigned `.app`, and uses macOS accessibility APIs to assert the native
window, application-menu action, and one named WebView control. That control
invokes one pinned native command; the test then observes both the returned
WebView acknowledgement and the native window-title change. It finds and stops
only processes whose executable path is inside that exact temporary application
bundle before deleting the temporary directory. ADR 0066 records the boundary
of this added WebView/native proof.

## Consequences

This establishes one pinned macOS frontend/native build, one deliberately
narrow native window/menu smoke check, and one WebView-to-native command path.
It does not prove general WebView behavior, runtime capability inspection or
mutation beyond that pinned command, screenshots, accessibility conformance,
signing/notarization, distributable packaging, Linux or Windows behavior, or
Tauri adapter conformance. Future native work must add those evidence types
without broadening the static adapter's declared capability surface.
