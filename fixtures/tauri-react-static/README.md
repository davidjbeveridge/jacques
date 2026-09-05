# Tauri + React desktop fixture

This is one pinned Tauri v2 plus React fixture. It includes locked npm and
Cargo inputs, a Vite production build, an explicit content-security policy,
a minimal capability profile, and a native menu action. `bundle.active` remains
false so ordinary fixture builds do not implicitly create distribution assets.

`bash scripts/validate-tauri-react-fixture.sh` is part of the macOS foundation
gate. It copies this fixture to a new temporary directory, installs the locked
dependencies, runs the local Tauri CLI with the frontend build, and asserts a
Mach-O native executable. It never builds in the checked-in fixture.

`node scripts/validate-tauri-react-runtime-fixture.mjs` is an explicit,
visible macOS smoke check. It builds an unsigned temporary `.app`, confirms the
native window and application-menu action through macOS accessibility APIs,
observes one named WebView bridge control's native role/name/pressed state and
Enter/Space behavior, proves uncontrolled-input retention through the pinned
native bridge/title result, and observes the bridge acknowledgement and
resulting native title change. It then stops only the exact temporary fixture
process before deleting the temporary build directory.

macOS AX is the native accessibility surface, not a Chromium DOM accessibility
tree. It does not expose the polite live-region node/text or a stable WebView
input value in this fixture. The authored `role=status`, `aria-live=polite`,
and `aria-atomic=true` live contract is statically checked; the runtime uses
the native bridge result rather than an AX input value for input retention.

Neither check establishes general WebView behavior, runtime capability
inspection, screenshots, accessibility conformance, signing/notarization,
distributable packaging, Windows evidence, or full Tauri adapter conformance.
