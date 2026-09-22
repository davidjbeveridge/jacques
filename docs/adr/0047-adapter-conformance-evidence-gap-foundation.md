# ADR 0047: Adapter-conformance evidence and gap foundation

## Status

Accepted for a narrow Phase-4/6/7/8 foundation.

## Decision

JACQUES adds a closed `jacques-adapter-conformance-report` v1 and a sanitized,
read-only inspection projection. The v1 route accepts only one explicit
report selected under a pinned workspace root:

```text
jacques adapter conformance inspect --workspace <dir> --report <repository-relative-json> [--json]
jacques adapter conformance validate --workspace <dir> --report <repository-relative-json> [--json]
```

The report must account for all fifteen requirements in the section-14.3
adapter-conformance baseline. It records a scoped fixture, adapter and host
facts, the outcome for each requirement, and digest-bound local evidence for
each reported pass. `unsupported` and `notRun` are preserved rather than
promoted to successful evidence. A report can be structurally valid while its
baseline verdict is `nonConformant` or `incomplete`.

V1 rejects `conformant` outright because its only runner is
`not-implemented`. It permits only unsanitized local filesystem snapshots, so
it cannot relabel static inputs as operation, build, or negative-case receipts.

The contract can describe web, desktop, and native envelopes for every
first-party surface (React, Vue, Solid, Svelte, Tauri, React Native, SwiftUI,
and Compose). That representational coverage does not claim an implementation
or execution result for any individual adapter.

V1 is a static evidence/gap evaluator. Its runner is explicitly
`not-implemented`; it does not execute an adapter, perform a build, install a
bridge, run a browser or emulator, scan a host, or mutate a workspace. The
runtime cross-checks the bound adapter descriptor's ID, version, and surface,
then verifies a typed fixture manifest that matches the report scope and
surface-specific canonical fixture profile, including host profile and
digest-bound lexical source facts. It verifies those source facts against the
captured bytes and rejects incompatible surface markers. It
descriptor-relatively walks the entire declared root, reads every file through
the descriptor opened during the walk, and requires exact equality with the
ordered digest-bound source set. Links, non-regular entries, empty unlisted
subtrees, and undeclared files visible in either capture fail closed within
fixed 32-file, eight-depth, and 4 MiB bounds. Before success, it repeats the
descriptor-relative capture and requires identical root identity and full
path/digest set, then reopens the root and requires the captured device/inode
identity. This rejects renamed replacement trees and same-root mutations
observed between captures. It is a bounded observed snapshot rather than an
atomic filesystem transaction: the read-only route cannot control external
writers after its final check. All reads use the no-follow boundary. Valid
output returns a redacted aggregate verdict and status counts. Invalid output
returns no report digest, scope, identity, path, or evidence detail. The route
is Unix-only until an equivalent safe reader exists on other platforms.

## Consequences

The current React/Vite report is expected to be valid but `nonConformant`:
the static evidence demonstrates limited capabilities, while design-system
ownership detection, runtime preview override application, component
inspection, framework build invocation, and actual installation remain
unsupported. This does not change the release-gate status to verified.

A future conformance runner must generate or validate fresh operation,
artifact, build, and negative-case receipts. It must bind adapter identity and
version, host profile, fixture state, environment/toolchain availability,
execution outcomes, output digests, and native/browser evidence. It must not
reinterpret this authored v1 report as proof of complete adapter conformance.
