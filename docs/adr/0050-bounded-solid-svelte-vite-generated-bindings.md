# ADR 0050: Bounded Solid/Svelte Vite generated bindings

## Status

Accepted for a narrow generated-file persistence slice.

## Decision

`jacques-adapter-web` remains a pure, in-memory planner. The CLI and runtime add
two distinct host routes:

```text
jacques generate solid-bindings plan|apply|validate
jacques generate svelte-bindings plan|apply|validate
```

Each route accepts only its manifest-declared direct Vite surface. Solid
requires direct `solid-js` evidence and exactly one `src/main.tsx` or
`src/main.jsx` entry. Svelte requires direct `svelte` evidence and exactly one
`src/main.ts` or `src/main.js` entry. The selected entry must explicitly
side-effect import `./jacques.presentation.generated.css`.

Plan, apply, and validate operate on exactly
`src/jacques.presentation.generated.css`. Each plan binds the fixed package/Vite/
entry input candidates, including required absence, the manifest-declared
input,
registry, manifest, adapter version requirement, and prior target state. The
ordered input records are digested and rechecked descriptor-relatively.

On Unix, application is cooperative-lock protected and atomic. It performs
descriptor-safe input checks and a final name-based target check immediately
before rename. The target is the only generated file written. This provides
the Unix cooperative atomic-apply guarantee; POSIX does not provide a portable
content-conditional rename against noncooperating same-UID writers. Other
hosts refuse this persistence route until equivalent safety is demonstrated.

The checked-in Solid/Vite and Svelte/Vite fixtures provide locked builds and
bounded browser smoke evidence for the generated binding and fixture surface.

## Consequences

This is not a source transformation or general code-generation API. It does
not rewrite source imports, install a CLI bridge, or provide Studio/daemon/MCP
transport or mutation. SSR/hydration, SolidStart, SvelteKit, native support,
other Vite hosts, and full adapter conformance remain excluded. The separate
fixture-installed development bridges remain read-only.
