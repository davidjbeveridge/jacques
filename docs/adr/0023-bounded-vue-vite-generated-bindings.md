# ADR 0023: Bounded Vue/Vite generated bindings

## Status

Accepted for a narrow generated-file persistence slice.

## Decision

`jacques-adapter-web` remains a pure, in-memory planner. The CLI and runtime add a
separate host route:

```text
jacques generate vue-bindings plan|apply|validate
```

The route accepts only a manifest-declared `jacques/vue` surface whose declared
semantic-version requirement includes the compiled web-adapter version. It
requires Vue 3 plus Vite evidence, a `src/` root, and exactly one entry point:
`src/main.ts` or `src/main.js`. That entry must explicitly side-effect import
`./jacques.presentation.generated.css`. The host reads only `package.json`,
optional Vite configuration files, and those two possible entry files;
symbolic links and inputs outside the declared surface are refused.

The adapter emits only `src/jacques.presentation.generated.css`. Planning binds its
exact CSS to the validated manifest and registry source digests, the fixed
input candidate states (including required absent files) and their ordered-record digest, the declared surface and adapter identity/version requirement,
one manifest-owned generated root, and the target's prior state. A root surface
may be declared as `.`; generated roots remain normalized non-root relative
paths beneath that surface.

On Unix, the shared runtime applies this file descriptor-relatively,
worktree-lock protected, and atomically. It may create or replace only that
single direct child of the declared generated root, descriptor-safely rereads
and verifies every declared adapter input, including absence states, under that
lock, then performs a final name-based target check immediately before rename.
`apply.lock` protects cooperating JACQUES writers. POSIX has no portable
content-conditional rename, so a noncooperating same-UID writer can still
race any source or authority check; only the target gets the final
immediately-pre-rename recheck. That race is outside this cooperative model
and is not claimed to be eliminated. It refuses symlinks and unsafe ownership
or permissions, verifies the final content digest, and reports idempotence.
Other hosts refuse this persistence route until equivalent safety is
demonstrated.

The raw runtime persistence primitive is a trusted-host primitive, not an
authorization boundary for arbitrary CSS. The CLI re-derives CSS from the
compiled adapter before applying it; no MCP route exposes raw CSS mutation.

The checked-in `fixtures/vue-css-modules` application has a locked production
Vite build and a byte-for-byte generated CSS acceptance assertion. It proves
that the one CSS output is consumable by Vue/Vite. A separate, read-only
development bridge is now specified by ADR 0027; it is not an extension of
this CSS persistence route.

## Consequences

This is not a general code-generation API. It does not rewrite application
source, create imports, support Nuxt, Tauri, arbitrary Vue topologies,
browser or dev-server control, screenshots, MCP mutation, external adapters,
or adapter conformance. The separate bridge remains read-only and
fixture-installed; Solid, Svelte, React Native, SwiftUI, and Compose remain
separate planned execution slices.
