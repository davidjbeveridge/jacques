# ADR 0029: Read-only Solid/Vite development bridge

## Status

Accepted for one fixture-installed, local-browser evidence slice.

## Decision

`jacques-adapter-web` remains a pure, in-memory planner. For an explicit
Solid/Vite `src/` surface with a direct `solid-js` dependency, exactly one
`src/main.tsx` or `src/main.jsx` entry, and the required generated-CSS
side-effect import, `plan_vite_dev_bridge` returns a content-addressed
`src/jacques.dev-bridge.ts` artifact. It is not a CLI persistence route and does
not add an adapter capability claim for installation or generated CSS.

The artifact exports an installer. The checked-in Solid/Vite fixture explicitly
imports it, then calls it only when `import.meta.env.DEV` is true with its
declared surface ID, `web`. Production Vite output is checked to contain no
bridge global. Development installation creates one non-enumerable,
non-writable, non-configurable, frozen
`window.__JACQUES_SOLID_DEV_BRIDGE__` read model. Its only operation is `inspect()`.

Each inspection returns a fresh frozen snapshot containing:

- `jacques-solid-dev-bridge/v1` schema version;
- fixed `jacques/solid` adapter identity and version;
- the explicitly supplied surface ID plus planner-declared Solid/Vite/source
  facts;
- lexically ordered, de-duplicated component IDs from the bounded planner; and
- planner-derived generated CSS custom-property names with their current
  browser-resolved values.

The source contains no network transport, daemon/Studio protocol, storage,
message channel, event subscription, application-state access, override, or
mutation command. The global is not a security boundary: same-origin
application code may inspect or occupy globals, and an incompatible
preexisting value fails closed.

The bounded checks cover deterministic Rust planning, the checked-in
Solid/Vite fixture's locked production build (including absence of the
development global from output), and a local-browser smoke. The smoke checks
page identity, nonblank render, fresh-console health, the exact normalized
read-model snapshot, and non-writable/non-configurable global behavior in the
page's main runtime.

## Consequences

This proves a narrow Solid/Vite development-bridge projection, not the Solid
adapter release gate. It does not install bridge source or generated CSS through
the CLI, connect to Studio or the daemon, synchronize preview state, provide
runtime mutation, support SSR, SolidStart, native hosts, routing/state
behavior, responsive or accessibility matrices, other Solid hosts, screenshots
as a conformance suite, or establish adapter parity.
