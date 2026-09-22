# ADR 0062: bounded SwiftUI macOS build and runtime fixture

## Status

Accepted for one macOS-only SwiftPM build and native interaction smoke slice.

## Decision

`jacques-adapter-native` remains a pure, in-memory static planner for SwiftUI. It
does not invoke SwiftPM, Xcode, native-window APIs, accessibility APIs, or a
Studio transport, and it does not advertise native execution.

The separate `fixtures/swiftui` package exposes a public SwiftUI library, a
compiled verification executable, and a SwiftUI `App` product. The library
contains the generated public presentation environment, inspection metadata,
and four-state fixture host. The application consumes those sources through a
real `WindowGroup` and exposes named state controls and inspection output.

`bash scripts/validate-swiftui-spm-fixture.sh` runs in the macOS foundation
gate. It copies the package to a fresh temporary directory, runs the compiled
state/bridge verification executable, builds the app product, and asserts the
result is Mach-O. The checked-in fixture is never the build working directory.

`node scripts/validate-swiftui-runtime-fixture.mjs` is opt-in because it opens
a visible macOS application. It stages the built product as an unsigned
temporary `.app`, finds the exact temporary process by executable path, checks
the native window and default state through macOS accessibility APIs, activates
the accessibility-identified Loading control, confirms updated state and
inspection output, then stops only that process before deleting the temporary
directory.

## Consequences

This proves one pinned macOS SwiftUI package build and one narrow native window
and interaction path. It does not prove Xcode or iOS builds, previews,
simulator/device behavior, Studio runtime transport, snapshot coverage,
distribution/signing, other platforms, or SwiftUI adapter conformance. Future
native work must add those evidence types without broadening the static
adapter's declared capability surface.
