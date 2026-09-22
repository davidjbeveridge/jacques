# JACQUES SwiftUI and Compose static adapters

`jacques-adapter-native` is a pure, deterministic planning foundation for
SwiftUI and Jetpack Compose. It accepts an immutable workspace-local snapshot,
requires explicit native-framework evidence, indexes only direct native UI
declarations, and produces content-addressed presentation-binding,
development-bridge, fixture, preview, and test-plan artifacts.

Its descriptor claims only static planning. SwiftUI is limited to `Package.swift`
and `Sources`; Compose is limited to `build.gradle.kts`, optional Gradle
settings/module metadata, and `app/src/main`. The checked-in Compose fixture
pins Android Gradle Plugin 8.7.3, Kotlin 2.1.21 with the matching Kotlin
Compose compiler plugin, Compose Multiplatform 1.8.2, and Compose UI 1.8.2.
Its Android module enables Compose explicitly. Its generated Kotlin projection includes typed semantic
values, `LocalJACQUESPresentation`/`ProvideJACQUESPresentation`, a static Studio
inspection bridge contract, and a stateful fixture host. The Rust adapter
byte-checks all three source projections and both deterministic plan files.
Each framework has only its own generated-code write root plus `.jacques` for
plans. Generated Swift, Kotlin, and JSON use target-aware serialization, and
identifier normalization collisions are rejected.

The separate `fixtures/swiftui` package is native fixture evidence, not an
adapter capability expansion. `bash scripts/validate-swiftui-spm-fixture.sh`
uses a fresh temporary copy to compile its typed state/bridge verification
executable and Mach-O macOS SwiftUI app host. The explicit
`node scripts/validate-swiftui-runtime-fixture.mjs` check launches an unsigned
temporary app, verifies one window and an accessibility-identified state
change, then terminates only that exact temporary process.

The crate does not invoke Xcode, Gradle, emulators, simulators, or devices. It
does not inspect a runtime, write generated code, establish a runtime bridge,
capture screenshots, or prove accessibility and interaction conformance. Its
output is a reviewable plan, not installation or runtime evidence.
