# ADR 0028: Deterministic Expo iOS bundle export

## Status

Superseded in part by ADR 0064; retained as the Hermes-bundle portion of the
locked-fixture checkpoint.

## Decision

`jacques-adapter-react-native` remains a pure in-memory planner. It does not start
Expo, write source, or advertise runtime capability. A separate managed Expo
fixture, `fixtures/react-native-expo`, provides the smallest executable native
evidence route.

The fixture has a fixed Expo/React/React Native/TypeScript dependency set and
committed lockfile. Its checked-in
`src/jacques.native.presentation.generated.ts` token projection and
`src/jacques.native.fixtures.generated.ts` four-state fixture contract must
byte-match the current adapter projection. The fixture's only generated-source
consumer is `src/App.tsx`; `BalanceCard` receives resolved values through props.
The static adapter rejects generated token or fixture-contract imports from
every other source file.

`scripts/validate-react-native-expo-fixture.sh` first runs the exact Rust
projection assertions. It then copies the fixture into a fresh temporary
directory, runs `npm ci` and strict TypeScript, inspects the canonical Expo
configuration, runs `expo prebuild --platform ios --no-install`, verifies the
generated Podfile, Xcode project, Info.plist, and bundle identifier, then
executes `expo export --platform ios`. It requires Expo export metadata and a
generated iOS Hermes bundle. The checked-in fixture is never the build working
directory and is therefore not mutated by the gate.

## Consequences

This proves that the declared Expo fixture and native presentation projection
can produce strict-typed source, one deterministic iOS native project, and one
iOS JavaScript/Hermes bundle. It does not prove an Xcode or iOS compilation,
signing, simulator/device run, Android output, Expo Go or development-client
behavior, native bridge transport, runtime inspection or mutation,
accessibility, interactions, visual conformance, release packaging, or full
React Native adapter conformance.

The fixture's pinned external dependencies are development evidence only; the
JACQUES Rust binary does not embed, install, or distribute them. This expensive
networked export gate remains separate from the fast foundation gate.
