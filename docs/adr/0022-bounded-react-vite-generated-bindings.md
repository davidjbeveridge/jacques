# ADR 0022: Bounded React/Vite generated bindings

## Status

Accepted for a narrow generated-file persistence slice.

## Decision

`jacques-adapter-react` remains a pure, in-memory planner. The CLI and runtime add
one distinct host route:

```text
jacques generate react-bindings plan|apply|validate
```

The route accepts only a manifest-declared `jacques/react` surface whose declared
semantic-version requirement includes the compiled React adapter version. It
requires React plus Vite evidence, a `src/` root, and an explicit side-effect
import of `./jacques.presentation.generated.css` from `src/main.tsx` or
`src/main.jsx`. The host reads only `package.json`, optional Vite config files,
and those fixed entry files; symbolic links and inputs outside the declared
surface are refused.

The adapter emits only `src/jacques.presentation.generated.css`. Planning binds its
exact CSS to the validated manifest and registry source digests, the fixed
input candidate states (including required absent files) and their ordered-record digest, the declared surface and adapter identity/version requirement,
one manifest-owned generated root, and the target's prior state. A root surface
may be declared as `.`; generated roots remain normalized non-root relative
paths beneath that surface.

On Unix, application is descriptor-relative, worktree-lock protected, and
atomic. It descriptor-safely rereads and verifies every declared adapter input
under that lock before a write, then performs a final name-based target check
immediately before rename. `apply.lock` protects cooperating JACQUES writers.
POSIX has no portable content-conditional rename, so a noncooperating same-UID
writer can race any source or authority check; only the target gets the final
immediately-pre-rename recheck. That race is outside this cooperative model
and is not claimed to be eliminated. It may create or replace only that single direct child of the declared
generated root, refuses symlinks and unsafe ownership or permissions, verifies
the final content digest, and reports idempotence. The validation route accepts
only the planned target state or the exact generated result. Other hosts refuse
this persistence route until equivalent safety is demonstrated. The CSS route
also writes a canonical durable intent journal before its deterministic
same-directory temporary file. Its persistent exact-marker advisory lock is
accepted only in descriptor-relative current-user, no-group/other-write state.
After interruption, `jacques apply recover` only reopens and reconciles
before/after evidence; malformed, noncanonical, orphan-staging, unsafe, or
ambiguous state becomes a no-overwrite conflict. Rename is the commit point,
post-rename `fsync` keeps the journal, and recovery never restores previous CSS
or applies pending bytes. This is not generic rollback, a multi-file
transaction, or cross-platform recovery.

The raw runtime persistence primitive is a trusted-host primitive, not an
authorization boundary for arbitrary CSS. The CLI re-derives CSS from the
compiled adapter before applying it; no MCP route exposes raw CSS mutation.

The checked-in `fixtures/react-vite-bindings` application has a locked
production Vite build and a byte-for-byte adapter projection test. It proves
that the one CSS output is consumable by Vite; it is not a browser-conformance
or runtime-bridge proof.

## Consequences

This is deliberately not a general code-generation API. It does not rewrite
application source, create imports, support Next.js, Tauri, arbitrary React
topologies, browser control, dev-server control, runtime state inspection,
screenshots, MCP mutation, external adapters, or adapter conformance. Vue,
Solid, Svelte, React Native, SwiftUI, and Compose remain separate planned
execution slices.
