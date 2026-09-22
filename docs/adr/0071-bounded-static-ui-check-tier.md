# ADR 0071: Bounded static UI check tier

## Status

Accepted as the second executable change-aware CI slice.

## Decision

JACQUES adds a `ui` tier to the existing pure `jacques-check-plan/v1` planner. It
selects typed static-surface checks from explicit changed paths and runs only
in-process React, Vue, Solid, and Svelte adapter planning/validation against a
bounded no-follow local source snapshot. The runner adds manifest and
presentation-registry preconditions, retains deterministic IDs and JSON, and
fails an unsupported declared adapter rather than omitting it.

An explicit `x-jacques.runtimeFixture` declaration may select one of four closed
checked-in Vite SSR/hydration fixtures. This route accepts only an exact
adapter/root mapping, the compiled JACQUES source checkout, and macOS or Linux.
The CLI stages only a bounded no-follow snapshot of its fixed runner, shared
helper, and declared fixture, then starts that staged runner in one supervised
process group. The runner may use `npm ci --ignore-scripts`, fixed Vite
executable arguments, and a private local Chromium session. It is serial and
emits deterministic fixture-only evidence; it never grants
`validation.commands`, package-script, or arbitrary project-command execution
authority.

Static checks do not execute `validation.commands` or any repository-controlled
command, and do not invoke package managers, browsers, Tauri, Xcode, Gradle,
devices, emulators, or network services. The exact opted-in fixture runner is
the constrained exception described above; it is not a general runtime route.

## Consequences

This gives UI-relevant source/generation changes a safe, change-aware static
check without treating the UI tier as runtime evidence. Browser, screenshot,
accessibility, native, adapter-conformance, and full compatibility/release
checks remain distinct, evidence-bound work. Compatibility and release tiers
still fail closed.
