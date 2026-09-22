# ADR 0017: Native static adapter foundation

## Status

Accepted for a bounded foundation slice.

## Decision

JACQUES provides `jacques-adapter-native`, with separately declared `jacques/swiftui` and
`jacques/compose` protocol descriptors. It accepts only immutable, normalized,
workspace-relative source snapshots. SwiftUI detection requires `Package.swift`
plus explicit SwiftUI evidence and a `Sources/` Swift file. Compose detection
requires `build.gradle.kts`, explicit Compose evidence, and a Kotlin source
under `app/src/main/`. It indexes only direct `struct Name: View` and `fun
Name(...)` declarations, respectively.

The adapter derives presentation bindings, development-bridge declarations,
fixture declarations, preview plans, and test plans from the registry and
component projection. It content-addresses each artifact, flags stale installed
bindings, and can prove an already-installed projected artifact set is
idempotent. All outputs are plans; the adapter does not write them.

The Compose fixture pins Kotlin Android and Kotlin Compose compiler plugins to
the same reviewed version and explicitly enables Android Compose build
features. The adapter checks equality between those declared versions rather
than requiring a fixture-specific version. The Compose projection is a real
source-level package foundation rather than a placeholder: generated Kotlin
exposes typed semantic values through a `CompositionLocal`, the bridge declares
stable inspection metadata, and the fixture host models default, loading,
empty, and error states with typed inspection values and stable test tags. Its
minimal exported launcher activity wires the presentation provider, fixture
host, and indexed component through an explicit state mapping, and the
component declares per-state semantic descriptions and tags. The locked
fixture's source files and plans are checked byte-for-byte against the Rust
projection; mutation tests reject missing state metadata, semantic coverage,
or an incorrect mapping. Generated files remain repository-owned outputs.

## Consequences

This is not Xcode, Gradle, emulator, simulator, device, screenshot, preview,
runtime bridge, accessibility, or interaction conformance. Native build and
runtime evidence must be supplied by a future host after reviewed application
of the planned artifacts. ADR 0031 adds one separate SwiftPM/macOS fixture
build gate; it does not change this adapter's static-only capability claim.

The Compose fixture intentionally does not yet include a Gradle wrapper or a
native build gate. A future reviewed native-build slice must pin and validate
the Gradle distribution before claiming reproducible Gradle execution.
