# ADR 0064: deterministic Expo iOS project fixture

## Status

Accepted for one locked-fixture native-project generation and typed state-host
checkpoint.

## Decision

`jacques-adapter-react-native` remains a pure in-memory planner. It does not
invoke Expo, write files, start Metro, open a simulator, run a device, or
advertise runtime capability.

The separate `fixtures/react-native-expo` application has a pinned Expo,
React, React Native, TypeScript, and React type-declaration dependency set.
Its `src/jacques.native.presentation.generated.ts` token projection and
`src/jacques.native.fixtures.generated.ts` four-state fixture contract must
byte-match the adapter plan. Only the detected source-root's `App.tsx` entry
may consume either generated source.

The fixture uses the contract for its default, loading, empty, and error state
host. It declares named state controls, stable test IDs, and React Native
accessibility attributes. Its app configuration declares a fixed name, slug,
light interface style, iOS bundle identifier, and tablet policy.

`scripts/validate-react-native-expo-fixture.sh` first runs the exact Rust
projection assertion. It then copies the fixture to a fresh temporary
directory, runs `npm ci`, performs a strict TypeScript check, inspects the
resolved Expo prebuild configuration, executes
`expo prebuild --platform ios --no-install`, checks the Podfile, Xcode project,
Info.plist, and bundle identifier, then exports a Hermes iOS bundle. The
checked-in fixture is never the working directory for these commands.

## Consequences

This proves typed source, locked Expo configuration, deterministic iOS native
project generation, and one JavaScript/Hermes bundle. It does not prove an
Xcode/iOS compile, code signing, simulator/device behavior, Android output,
native bridge transport, runtime state changes, accessibility or interaction
behavior, visual conformance, distribution, or React Native adapter
conformance. Those require separately available native toolchains and runtime
evidence.
