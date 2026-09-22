# Adapter-conformance evidence

## Purpose

`jacques adapter conformance` is a read-only, evidence-integrity foundation for
the fifteen-item adapter baseline in [JACQUES-SPEC.md](JACQUES-SPEC.md#143-adapter-conformance-baseline).
It validates one explicit, repository-relative report, its exact adapter
descriptor, its typed fixture manifest, and every digest-bound fixture source
in the manifest's exact fixture tree through the no-follow workspace boundary.

```text
jacques adapter conformance inspect --workspace <dir> --report <repository-relative-json> [--json]
jacques adapter conformance validate --workspace <dir> --report <repository-relative-json> [--json]
jacques adapter conformance run-react-vite --workspace <dir> --report fixtures/adapter-conformance/v1/react-vite-report.json [--json]
jacques adapter conformance run-vue-vite --workspace <dir> --report fixtures/adapter-conformance/v1/vue-vite-report.json [--json]
jacques adapter conformance run-solid-vite --workspace <dir> --report fixtures/adapter-conformance/v1/solid-vite-report.json [--json]
jacques adapter conformance run-svelte-vite --workspace <dir> --report fixtures/adapter-conformance/v1/svelte-vite-report.json [--json]
```

`validate` means that the report and its named local evidence are structurally
valid and digest-bound. It does **not** mean that the adapter is conformant.
The inspection result separately exposes the report's `baselineVerdict`.

## Semantic adapter projection

```text
jacques adapter projection --workspace fixtures/semantic-runtime-projection/v1 --surface <declared-id> [--mode <declared-mode>] --json
```

This is a separate, read-only static projection route, not an
`adapter conformance` route or a v1 conformance-report runner. It accepts only
a lock-bound semantic resolution, validates the adapter-neutral resolved input
at the adapter boundary, verifies the lock-bound adapter ID and SemVer
requirement against the compiled adapter, and returns deterministic generated
binding text plus the input/projection receipts and adapter-version binding.
The checked-in v1 authority fixture covers
React, Vue, Solid, Svelte, React Native, SwiftUI, and Compose; its seven
surfaces exercise one shared vocabulary, profile-specific values, and light or
dark mode selection.

The route never writes generated artifacts, builds an application, invokes a
toolchain, starts a runtime, opens a browser, simulator, or device, or observes
installation behavior. Its response is explicitly static and
`releaseEligible: false`; it does not establish adapter conformance, modify the
existing v1 conformance baseline, or replace the bounded reports above.

This route is currently **Unix-only**. It fails closed on other platforms until
an equivalent no-follow reader is implemented there.

`run-react-vite`, `run-vue-vite`, `run-solid-vite`, and `run-svelte-vite` are
separate, fixed
in-memory observation routes for exactly their checked-in v1 reports. The
React route byte-pins its report and 15 fixture sources; Vue and Solid each
byte-pin their reports and 17 fixture sources; Svelte does the same for its
17 sources. Each uses the no-follow boundary, analyzes only owned in-memory
copies, and reinspects v1 evidence after analysis.
Its registry input is compiled into the binary rather than read from the
workspace. Each observes framework detection, indexing, static validation,
generated binding and bridge planning, generated-file matching, fixture-plan
generation, deterministic in-memory replanning, byte-for-byte capture- and
test-plan rechecks with content-digest receipts, and an owned negative planner case. It
does not capture or compare a screenshot. None has a write, process, network,
browser, runtime, or accessibility operation.

The result has the closed
[`jacques-adapter-conformance-run/v1`](../schemas/jacques-adapter-conformance-run.schema.json)
shape. Its closed v1 profiles pair the exact React/Vite, Vue/Vite, Solid/Vite,
or Svelte/Vite scope, runner ID, and receipt operation names; mixed profiles
are invalid. It is always `nonConformant` and `releaseEligible: false`; browser,
runtime, inspection, screenshot capture or visual comparison, build, and
actual-installation work remain explicitly `unsupported`. It is not a general runner and does not alter the v1
report's `not-implemented` runner declaration.

## v1 boundary

The v1 report has exactly these baseline requirements, in canonical order:

1. Framework detection
2. Surface-root detection
3. Component indexing
4. Design-system ownership detection
5. Import-boundary validation
6. Presentation binding generation
7. Development preview override application
8. Component inspection
9. Fixture planning
10. Screenshot planning
11. Static validation
12. Native or framework build invocation
13. Generated-file validation
14. Idempotent installation
15. Safe failure when unsupported

Each requirement is explicitly `passed`, `failed`, `unsupported`, or `notRun`.
Unsupported and unrun work are first-class state and can never be counted as a
pass. The broader model reserves `conformant` for a future fully executed
runner; v1 rejects that verdict outright. Its only possible valid verdicts are
`nonConformant` (any failed or unsupported requirement) and `incomplete`
(unrun work without a failure or unsupported gap).

Reports use a fixed `static-fixture-evaluation` mode in v1. The runner is
explicitly `not-implemented`; it does not start an adapter, execute a build,
scan a host, write a workspace, launch a browser, invoke a native toolchain,
or make an adapter-conformance release claim. It is deliberately a foundation
for a future runner, not a way to relabel authored evidence as execution.
V1 accepts only `filesystemSnapshot` evidence with `notRequired`
sanitization, so it cannot fabricate operation, build, or negative-case
receipts.

The runtime binds the report's adapter ID/version/surface to a valid adapter
descriptor and binds the report scope to a typed fixture manifest. The manifest
must satisfy its surface-specific fixture profile: canonical root, framework,
host profile, required source artifacts, and digest-bound lexical source facts.
The runtime verifies those facts against the captured source bytes and rejects
markers incompatible with the declared surface. It descriptor-relatively walks
the complete tree, reads every file from the descriptor opened during that
walk, rejects links, non-regular entries, empty unlisted subtrees, and any
undeclared file visible in a capture, then requires exact equality with the
manifest's ordered SHA-256 source set. Before success it captures the tree a
second time and requires the root identity and complete path/digest set to
match; it then reopens the root and requires the same device/inode identity.
This rejects a swapped tree and mutations observed between captures, including
same-root added or replaced files. Because the route is read-only and does not
control outside writers, a valid result is a bounded observed snapshot rather
than an atomic filesystem transaction. The fixed tree bounds are 32 files,
eight descendant-directory levels, and 4 MiB aggregate source bytes. These
lexical checks identify a static fixture shape; they are not a build, runtime,
or conformance result. The route does not load a JACQUES manifest, discover
adapters, use URLs or credentials, invoke a command, or expose report paths,
evidence contents, free-form diagnostics, or source metadata in an invalid
result.

## Checked-in reports

`fixtures/adapter-conformance/v1/react-vite-report.json` and
`fixtures/adapter-conformance/v1/vue-vite-report.json` and
`fixtures/adapter-conformance/v1/solid-vite-report.json` and
`fixtures/adapter-conformance/v1/svelte-vite-report.json` each record one
scoped static-fixture state: nine baseline requirements have digest-bound
static evidence and six are explicitly unsupported. Each verdict is
`nonConformant`.

They do not establish framework-wide conformance, browser/runtime behavior,
development-preview override application, component inspection, framework
build invocation, or installation idempotence. Later reports must be separately
scoped by adapter, surface family, host profile, and fixture; a result for one
fixture cannot stand in for another host, framework, or platform.
