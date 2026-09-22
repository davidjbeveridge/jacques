# ADR 0026: Read-only React/Vite development bridge

## Status

Accepted for one fixture-installed, local-browser evidence slice.

## Decision

`jacques-adapter-react` remains a pure, in-memory planner. For an explicit
React/Vite `src/` surface with the required generated-CSS entry import,
`plan_vite_dev_bridge` returns a content-addressed
`src/jacques.dev-bridge.ts` artifact. It is not a new CLI persistence route and
does not add an adapter capability claim for installation.

The artifact exports an installer. The checked-in React/Vite fixture explicitly
imports it, then calls it only when `import.meta.env.DEV` is true with its
declared surface ID, `web`. Production Vite output is checked to contain no
bridge global. Development installation creates one non-enumerable,
non-writable, non-configurable, frozen
`window.__JACQUES_REACT_DEV_BRIDGE__` read model. Its only operation is `inspect()`.

Each inspection returns a fresh frozen snapshot containing:

- `jacques-react-dev-bridge/v1` schema version;
- fixed `jacques/react` adapter identity and version;
- the explicitly supplied surface ID plus planner-detected React/Vite/source
  facts;
- lexically ordered, de-duplicated component IDs from the bounded planner; and
- planner-derived generated CSS custom-property names with their current
  browser-resolved values.

The source contains no network transport, daemon/Studio protocol, storage,
message channel, event subscription, application-state access, override, or
mutation command. The global itself is not a security boundary: same-origin
application code may inspect or occupy globals, and an incompatible preexisting
value fails closed.

The fixture is validated in two layers: Rust verifies the exact generated
source byte-for-byte and Vite compiles it from the locked dependency graph; a
local-browser smoke check verifies the rendered fixture, an error-free fresh
console, and the exact read-model snapshot in the page's main runtime.

## Consequences

This proves a narrow React/Vite development integration, not the React adapter
release gate. It does not install bridge source through the CLI, connect to
Studio or the daemon, synchronize preview state, provide runtime mutation,
support SSR/hydration, Next.js, Tauri, routing/state behavior, responsive or
accessibility matrices, screenshots as a conformance suite, or establish
Vue/Solid/Svelte/native bridge parity.
