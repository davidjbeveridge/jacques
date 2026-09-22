# ADR 0019: React Native static adapter foundation

## Status

Accepted for the first implementation slice.

## Decision

JACQUES provides `jacques-adapter-react-native` as a deterministic, static-only
React Native and Expo read-model adapter. It requires explicit manifest evidence
for `react-native` or `expo`, a `src/` or `app/` root, and a traversal-free
in-memory snapshot. Only explicit uppercase `.tsx` exports are indexed. It
emits content-addressed binding, preview, development-bridge, typed fixture,
and test-plan artifacts; stale generated bindings or fixtures are errors and
exact plans are idempotent. These are plan-only contracts, not bridge
installation or runtime inspection.
Descriptor reads and proposed source artifacts are bounded to the manifest and
the detected `src/` or `app/` topology.

## Consequences

The adapter makes no disk writes and establishes no runtime proof. It does not
run Metro, Expo, a browser, simulator, or device, and does not claim navigation,
state, gesture, accessibility, or full native conformance. ADRs 0028 and 0064
separately define the external fixture native-project and bundle-export
checkpoints; they do not alter this adapter's capabilities. A future host must
apply reviewed output and produce execution evidence for the remaining claims.
