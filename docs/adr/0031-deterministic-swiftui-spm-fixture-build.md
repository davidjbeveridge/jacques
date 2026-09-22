# ADR 0031: Deterministic SwiftUI SwiftPM fixture build

## Status

Accepted for one macOS-only fixture-build checkpoint.

## Decision

`jacques-adapter-native` remains a pure, in-memory static planner. It does not
invoke SwiftPM, Xcode, a simulator, or a device, and it does not advertise a
runtime capability. A separate no-dependency Swift Package fixture,
`fixtures/swiftui`, supplies the smallest SwiftUI library-build route.

The fixture is a macOS library package. Its checked-in
`Sources/JACQUESGeneratedPresentation.swift` must byte-match the planner's
default-mode SwiftUI presentation projection. `AccountCard` consumes the
generated value, so the projection is part of the compiled package.

`scripts/validate-swiftui-spm-fixture.sh` first runs the focused Rust
projection assertion. On macOS with SwiftUI available, it copies the fixture
to a fresh temporary directory and executes `swift build` using an isolated
scratch directory. The checked-in fixture is never the build working directory
and is not mutated by the gate.

## Consequences

This proves one no-dependency SwiftPM/macOS library build of the declared
fixture and projection. It does not prove Xcode or iOS compilation, signing,
preview operation, snapshot testing, simulator/device operation, other Apple
platforms, runtime inspection or mutation, Presentation Studio transport,
accessibility, interactions, visual conformance, SPM distribution, release
packaging, or full SwiftUI adapter conformance.
