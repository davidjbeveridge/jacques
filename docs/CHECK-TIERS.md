# Check tiers

`jacques check plan|run` plans only caller-supplied normalized
repository-relative changed paths. It never discovers a VCS state and it never
executes a manifest-declared command.

## Implemented tiers

- `fast` validates the manifest, declared `DESIGN.md`, declared presentation
  registry, and local lockfile.
- `ui` adds bounded static checks for each selected declared React, Vue, Solid,
  or Svelte surface. It reads a no-follow UTF-8 snapshot of the surface (at
  most 512 files, depth 16, 2 MiB total, and 256 KiB per file) and invokes only
  existing in-process adapter planners/validators. Its stable check ID is
  `ui-static-surface:<surface-id>`.
  A surface may explicitly opt in through `x-jacques.runtimeFixture` to one exact
  checked-in SSR/hydration fixture. Runtime IDs are
  `ui-runtime-fixture:<fixture-id>`; accepted mappings are React,
  Vue, Solid, and Svelte with their fixed fixture roots and runners.
For `ui`, a manifest change selects all static checks; a declared `DESIGN.md`
or registry change selects that declaration plus every declared surface; a
surface-path change selects that surface; and a generated-root change selects
its declared owner. An unclassified path conservatively selects the whole
implemented UI tier. Unsafe paths refuse without a partial plan.

Only `jacques/react`, `jacques/react-css-modules`, `jacques/vue`, `jacques/solid`, and
`jacques/svelte` are supported by the current in-process UI tier. A declared
unsupported adapter fails explicitly; JACQUES does not silently skip it.

For JACQUES-profile `jacques/react` and `jacques/react-css-modules` surfaces only, the UI
tier also has one strict-simple legacy-baseline detector. It recognizes
lexically active, direct, one-line ESM imports of `styled-components` in
production JS/TS source beneath `src/`; it ignores import-looking text inside
block comments, continued quoted strings, and template literals. It does not
inspect package metadata, `require`, dynamic imports,
aliases, re-exports, other CSS-in-JS packages, or other policy rules. A bound
baseline is read no-follow at the fixed path with a 1 MiB limit and must match
its manifest digest, workspace ID, and each declared baseline surface. An
unbaselined finding, new/changed finding, stale baseline finding, or unsafe
baseline is an error; an exact legacy match is a warning. `policy.deviations`
remain review-visible declarations, not enforcement waivers in this slice.

`jacques policy baseline propose --workspace <dir>` is separate from the check
tiers. It makes a deterministic, read-only candidate for the same narrow
detector: canonical baseline JSON by default, or a non-authorizing JSON
envelope with its digest. It neither reads nor writes an existing baseline,
modifies a manifest, binds a digest, approves a finding, or grants a waiver.
On its supported Unix route, a root (`path: .`) React surface uses the same
bounded descriptor-relative no-follow `package.json` plus `src/` composite
snapshot as UI-tier enforcement (512 files, depth 16, 2 MiB total, and 256 KiB
per file). The detector is filtered to `src/`, unrelated root entries are not
read, and this is a bounded per-file inspection rather than an atomic or VCS
snapshot. The candidate still requires manual review, placement, and binding
before `ui`-tier enforcement.

## Boundaries

Webflow mode is an agent workflow using connected Webflow MCP/Data API tools.
It does not add an in-process Webflow adapter or remote-site coverage to these
tiers. Use task-appropriate tool responses or observations for Webflow changes;
do not declare `jacques/webflow` merely to run a local check against a remote site.

Static UI checks are source/generation evidence, not runtime proof. They do
not execute `validation.commands`, shell commands, package managers, browsers,
Tauri, Xcode, Gradle, emulators, or network requests. It does not prove a
rendered interface, accessibility conformance, screenshots, native behavior,
adapter conformance, or release readiness.

Opted-in fixture runtime checks run only serially from the compiled JACQUES source
checkout on macOS or Linux. The CLI reads and privately stages a bounded
no-follow snapshot of only the fixed runner, shared helper, and declared
fixture, then starts that staged runner in one supervised process group. The
runner may use `npm ci --ignore-scripts`, fixed Vite executable arguments, and
a private local Chromium session. It never reads or executes
`validation.commands`, package scripts, or arbitrary project commands. Its
evidence is deterministic and fixture-only, not proof for arbitrary surfaces,
conformance, or release.

`compatibility` and `release` remain unavailable and fail closed. Broader
baseline adoption/authorization, VCS discovery, CI annotations, browser/native wrappers, and
the full matrix remain separate work. `jacques check run --sarif` emits only a
deterministic SARIF 2.1.0 projection of the resulting diagnostics. It is
unavailable on `jacques check` and `jacques check plan`, and is mutually exclusive with
the JACQUES-specific `--json` run envelope. The standalone `jacques change validate`,
`jacques component validate`, and `jacques component registry validate` commands also
offer diagnostics-only `--sarif` for one safe CWD-relative regular UTF-8 path;
their normal JSON validation envelopes stay behind mutually exclusive `--json`.
They fail closed where descriptor-relative no-follow reading is unavailable.
