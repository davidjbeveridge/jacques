# ADR 0020: Vue, Solid, and Svelte static adapter foundation

## Status

Accepted for a bounded first implementation slice.

## Decision

JACQUES provides `jacques-adapter-web` as a single pure adapter implementation with
separate declared descriptors for Vue, Solid, and Svelte. It accepts only an
in-memory, traversal-free snapshot, requires package dependency and `src/`
evidence, and emits no side effects. Component indexing is deliberately
conservative: uppercase Vue/Svelte file basenames and explicit uppercase Solid
exports only. It validates directly observable CSS Modules, private Ark UI, and
generated binding placement boundaries and creates content-addressed plans.

The later Solid/Vite bridge addition is a deliberately narrow exception to the
otherwise static-only execution boundary: its pure planner can propose one
inert-on-import `src/jacques.dev-bridge.ts` read model for a direct `solid-js` Vite
surface with exactly one TSX/JSX entry and the generated-CSS import. The
proposal is not a write, CLI route, generated-CSS persistence route, or adapter
capability claim; its fixture installs only in development and production-build
validation checks that the global is absent.

The later Svelte/Vite bridge addition has the same narrow boundary: its pure
planner can propose one inert-on-import `src/jacques.dev-bridge.ts` read model for
a direct `svelte` Vite surface with exactly one TS/JS entry and the
generated-CSS import. It is not a write, CLI route, generated-CSS persistence
route, or adapter capability claim; the fixture installs only in development
and production-build validation checks that the global is absent.

## Consequences

Other emitted presentation bindings, fixture host, capture plan, and test plan
are not installed or executed. The Solid and Svelte bridges do not establish
runtime, SSR, SolidStart/SvelteKit, native, accessibility, browser conformance,
screenshot, framework-toolchain, or adapter-parity evidence. A permissioned
host plus browser conformance fixture remains required before any framework
adapter can be considered supported.
