# ADR 0006: The first lockfile resolver is deterministic and local-only

## Status

Accepted for provisional internal use. This establishes a narrow generated
artifact contract; it does not claim full cross-repository synchronization.

## Context

Section 6.2 of the authoritative specification defines `jacques.lock.json`
as a generated, normally committed resolution snapshot. It must eventually
record resolved systems and repositories, package and contract versions,
adapter versions, brand and registry hashes, consumer relationships, compatible
surface versions, and successful synchronization information.

The current foundation has a validated manifest and presentation registry, but
does not yet have package-manager, brand, consumer, remote repository, or
synchronization resolvers. Inventing values for those fields would make the
lockfile appear more complete than the implementation actually is.

## Decision

The first lockfile vertical slice has these properties:

- `jacques.lock.json` has a checked-in Draft 2020-12 schema and a typed Rust
  model. Canonical JSON is pretty-printed, deterministically ordered, and ends
  in one newline.
- Its digests are unprefixed, lowercase SHA-256 hexadecimal strings. Internal
  `sha256:` digest values are normalized at the generated-file boundary.
- The pure core resolves only the current manifest's self system, self
  repository, declared presentation registry, declared adapter requirements,
  and each declared surface's exact current system version.
- Package versions, brand snapshot, consumer relationships, external systems,
  external repositories, and last successful synchronization remain exactly
  empty or `null`. The validator rejects any claim in those fields.
- The generated v1 lockfile accepts no root extensions. Unlike source
  contracts, it is a fully machine-owned snapshot; future extension data needs
  a resolver-owned canonical input before the schema accepts it.
- `jacques lock generate --workspace <dir>` emits the canonical file to standard
  output only. It performs no write and does not synchronize anything.
- `jacques lock validate --workspace <dir>` reads only the fixed workspace-root
  `jacques.lock.json`, after valid manifest authorization. It compares every
  field to the deterministic local resolution and rejects noncanonical JSON,
  including harmless field reordering or formatting changes.
- A canonical-byte check cannot prove who produced a byte-identical file; it
  makes every detectable manual alteration fail and makes regeneration the only
  supported repair path.

## Consequences

- The repository can commit a reviewable lockfile now without falsely claiming
  remote synchronization or package resolution.
- Runtime lockfile reads are path-confined to the workspace root, including
  refusal of an escaping symlink.
- Future lockfile writes must use a separately typed generated-file plan/apply
  protocol with manifest and input-digest preconditions, a fixed target,
  descriptor-relative persistence, post-write verification, and recovery
  evidence. The existing DESIGN.md mutation route is not reused as generic
  file-write authority.
- Adding a package, brand, consumer, remote, or synchronization resolver is a
  schema-and-fixture expansion with explicit compatibility and provenance
  evidence, not an arbitrary lockfile edit.
