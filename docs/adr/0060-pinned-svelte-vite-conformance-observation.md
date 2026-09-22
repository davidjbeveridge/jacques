# ADR 0060: pinned Svelte/Vite conformance observation

## Status

Accepted for one Phase-4 fixture-only observation slice.

## Decision

JACQUES adds this exact command:

```text
jacques adapter conformance run-svelte-vite --workspace <dir> --report fixtures/adapter-conformance/v1/svelte-vite-report.json [--json]
```

It accepts no alternate report scope. Before analysis it requires the existing
v1 report inspection to be valid and match the fixed report digest. It reads
only the 17 named Svelte/Vite fixture files through the Unix no-follow boundary
and requires each to match its fixed digest. It converts those bytes into an
owned in-memory web adapter snapshot and re-runs v1 inspection after the pure
work completes.

The registry is compiled into the binary, not read from the workspace. The
route observes Svelte detection, component indexing, static validation, binding
and bridge planning, full fixture planning, generated-file matching, and
deterministic in-memory replanning. It also creates an owned unsupported
Svelte/Vite-like snapshot and requires the binding planner to refuse it before
recording the safe-failure observation.

The output is the fixed, path-free `jacques-adapter-conformance-run/v1` schema.
Its Svelte profile cannot be paired with React, Vue, or Solid scope, runner, or
receipt values. It is always `nonConformant` and `releaseEligible: false`.
Browser/runtime/inspection/screenshot/build/actual installation work remains
`unsupported`.

## Consequences

This route does not run a subprocess, toolchain, browser, native host, network
request, or workspace write. It is not a generic runner, does not change the
authored v1 report's `not-implemented` runner, and does not establish adapter
or release conformance. Future real runners need separately scoped execution
sandboxing and fresh runtime, accessibility, build, installation, and visual
evidence.
