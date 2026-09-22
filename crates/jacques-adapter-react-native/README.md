# JACQUES React Native adapter

`jacques-adapter-react-native` is a pure, deterministic static adapter foundation
for React Native and Expo. It accepts a traversal-free in-memory snapshot,
requires an explicit `react-native` or `expo` dependency and a source root, and
indexes only explicit uppercase exports in `.tsx` files. It generates
content-addressed binding, preview, development-bridge, typed fixture-contract,
and test-plan artifacts. Existing generated bindings and fixture contracts are
checked for staleness and exact outputs are idempotent.

Component indexing is deliberately lexical and bounded: direct exported function
declarations and direct arrow initializers are accepted, while factories and
wrapper callbacks are refused rather than treated as parsed components.

Its descriptor advertises snapshot-only planning, not runtime inspection or
bridge installation. Reads and proposed source artifacts are bounded to the
manifest and detected `src/` or `app/` topology; JSON plans are serialized
deterministically.

The adapter itself performs no disk writes, build invocation, Metro/Expo
startup, browser or device execution, navigation/state inspection, or
accessibility conformance testing. Its artifacts are plans, not installation or
runtime evidence. `jacques.native.presentation.generated.ts` and
`jacques.native.fixtures.generated.ts` may be consumed only by the detected
source-root's `App.tsx` entry, not by individual components.

Separately, `fixtures/react-native-expo` is a locked Expo application that
imports the checked-in token and typed four-state fixture projections at that
entry. Its dedicated validation script runs the exact Rust projection
assertions, strict TypeScript check, canonical Expo-config inspection, iOS
project prebuild, and `expo export --platform ios` in a temporary copy. It
requires a Podfile, Xcode project, Info.plist, and declared iOS bundle
identifier. The typed source declares state controls, stable test IDs, and
accessibility attributes, but this proves only source typing, native-project
generation, and one Metro/Hermes iOS bundle—not native compilation, a
simulator/device run, bridge transport, runtime accessibility or interaction
coverage, or adapter conformance.
