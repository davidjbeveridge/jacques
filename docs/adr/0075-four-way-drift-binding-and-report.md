# ADR 0075: four-way drift binding and report

## Status

Accepted for the bounded Phase-2 drift-detection foundation.

## Context

JACQUES specification section 7.7 requires CI to detect drift across `DESIGN.md`
frontmatter, the presentation registry, the brand contract, and generated
platform outputs. The existing lockfile binds the manifest, registry, and
brand snapshot, but has no expectation for a particular `DESIGN.md`
frontmatter region or for the complete contents of a generated root.

Deriving either expectation from live files would make a changed file redefine
its own baseline. Inferring generated files from filenames or adapter behavior
would create a second, undocumented authority.

## Decision

A schemaVersion `1.1` manifest MAY declare this content-addressed reference:

```yaml
design:
  driftBinding:
    schemaVersion: jacques-four-way-drift-binding/v1
    path: .jacques/drift/four-way.yaml
    sha256: sha256:<64-lowercase-hex>
```

The existing lockfile binds the exact manifest digest. It therefore
transitively pins this descriptor reference without changing the lockfile
schema. The descriptor has a fixed `jacques-four-way-drift-binding/v1` envelope,
the manifest workspace ID, one declared `DESIGN.md` entry-point path plus the
digest of its raw leading frontmatter block, and a sorted list of expected
generated files. Each generated-file binding includes its surface ID, exact
manifest adapter ID/version, repository-relative path, and raw-byte SHA-256.

The descriptor must cover every declared generated root. Runtime inspection
walks every such root through the bounded descriptor-relative no-follow reader
and compares the complete observed regular-file set with the descriptor. A
missing expected file, unsafe entry, unsupported tree, or limit overflow is
`unavailable`; an extra regular file is `drifted`. This prevents an undeclared
file beneath a JACQUES-owned generated root from being silently ignored. Before it
accepts a captured tree, the runtime takes a second bounded no-follow tree
read, requires the two reads to match exactly, and reopens the declared root
through the same boundary to verify its captured directory identity. A
replacement, rename, missing, unsafe entry, or instability detected during the
bounded inspection becomes `unavailable`, never a clean report. This is a
bounded double-read observation, not an atomic filesystem or VCS snapshot and
not a concurrent-writer guarantee.

Registry and brand expected paths/digests come only from a canonical parsed
lockfile. The inspector requires that lockfile's workspace ID and manifest
digest to match the current valid manifest, but it does not regenerate a
lockfile against live registry or brand inputs. This preserves the lockfile as
the expectation being tested.

The only runtime output is the ephemeral
`jacques-four-way-drift-report/v1`. Its ordered entries are DESIGN frontmatter,
registry, brand, then generated files ordered by surface/path. It contains
repository-relative paths and digests but no source bytes, host paths,
timestamps, or write capability. Aggregate `clean` is possible only when
every entry is clean; any unavailable evidence makes the whole report
unavailable. The in-memory result retains the binding-derived expected
generated-output set so a truncated or mutated report cannot remain clean.
Serialized report JSON is evidence rather than authority; a deserialized report
must be revalidated against its manifest-pinned binding before it can make a
clean claim.

## Consequences

Old manifests remain valid and simply have no four-way receipt. A manifest
without the versioned binding, or a binding/lockfile that cannot establish its
authority, receives a precise refusal rather than a clean or partial claim.

This slice is read-only and deliberately does not yet add a CLI command, CI
workflow, descriptor authoring command, adapter execution, generated-plan
provenance, or automatic descriptor update. A matching generated file proves
only that it matches the reviewed descriptor; it does not prove which adapter
produced it. Those capabilities need separate versioned protocols in later
phases.
