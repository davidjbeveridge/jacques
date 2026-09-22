# ADR 0074: strict-simple legacy baseline foundation

## Status

Accepted for the bounded Phase-1 enforcement foundation.

## Context

JACQUES specification section 34 permits existing legacy code while a project
migrates, but requires new legacy usage to be blocked. A static source scan of
the current tree alone cannot distinguish the two without reading VCS state,
which the bounded check tier deliberately does not do.

ADR 0073 already establishes review-visible `policy.deviations`. It does not
make those declarations approval records or source-policy waivers. Preserving
that boundary avoids turning a surface-wide written rationale into an
unlimited source-level bypass.

## Decision

A JACQUES-profile manifest MAY declare one digest-bound strict-simple legacy
baseline at the fixed repository-relative path
`.jacques/policy/strict-simple-baseline.json`:

```yaml
policy:
  baseline:
    schemaVersion: jacques-policy-baseline-binding/v1
    policyId: strict-simple
    path: .jacques/policy/strict-simple-baseline.json
    sha256: sha256:<64-lowercase-hex>
```

The existing lockfile's manifest digest transitively binds this declaration;
the baseline binding therefore does not alter the lockfile schema.

The baseline is canonical pretty JSON with a trailing newline. It identifies
the workspace, the fixed initial detector version, declared React surface
identity, and sorted existing findings. A finding is scoped to its surface,
adapter identity, surface-relative source path, detector, normalized subject,
count, and the SHA-256 of the complete source file. Its recomputed key includes
that source digest. Line, column, and source snippets are not baseline data.

For the initial receipt, detection is intentionally limited to lexically
active, direct, one-line ESM imports of `styled-components` in production
JavaScript or TypeScript files beneath `src/` of declared `jacques/react` or
`jacques/react-css-modules` surfaces. Import-looking text inside block comments,
continued quoted strings, and template literals is ignored. The lexical guard
is not a JavaScript parser. It does not cover package presence,
`require`, dynamic import, aliases, re-exports, other libraries, other rules,
or non-React surfaces.

Missing binding means an empty legacy set: any supported finding is a blocking
new-use diagnostic. With a valid binding, an exact current finding is a
nonblocking legacy warning. A current finding not matched by the baseline is
blocking, and a baseline finding no longer present is also blocking until the
baseline is contracted in the same reviewed change. Including the source-file
digest makes edits to a legacy-containing file conservative: they require an
explicit reviewed re-baseline rather than silently transferring legacy status.

Baseline bytes are read through the existing bounded no-follow workspace
reader, raw-digest checked before parsing, and required to be canonical. A
digest proves that the artifact matches the reviewed manifest declaration; it
does not itself prove approval. Updating the baseline and its manifest binding
remains an authored, review-visible change. This Phase-1 foundation supplies
no automatic adoption, write, approval, expiry, VCS discovery, or policy
history protocol.

`jacques policy baseline propose --workspace <dir>` is a separate review-only
candidate generator. It uses the same narrow detector but does not read a
prior baseline, write a candidate, alter the manifest, bind a digest, approve
findings, grant a deviation, or establish authorization. The default output is
canonical baseline JSON; `--json` adds a deterministic non-authorizing
envelope and digest. On its supported Unix route, a root (`path: .`) React
surface uses the same bounded descriptor-relative no-follow `package.json` plus
`src/` composite snapshot as UI-tier enforcement (512 files, depth 16, 2 MiB
total, and 256 KiB per file). The detector itself sees only `src/`; unrelated
root entries are excluded. This is a bounded per-file inspection, not an atomic
or VCS snapshot. The resulting candidate must still be manually reviewed,
placed at the fixed path, and digest-bound through the manifest before normal
UI-tier enforcement can classify it.

`policy.deviations` remains review visibility only in this slice. It does not
change baseline matching, new-use errors, stale-baseline errors, or the
detector's scope.

## Consequences

The first receipt proves a deterministic migration boundary for one narrow
detector without claiming full section-34 coverage. It deliberately favors a
conservative false positive on a changed legacy-containing source file over a
silent reintroduction of tracked debt.

Later work needs a versioned adoption/pruning workflow, detector-catalog
expansion, rules for other adapters, and governance that can review and
authorize baseline changes independently of implementation changes.
