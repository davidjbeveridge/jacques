# ADR 0009: Brand snapshots begin as standalone offline declarations

## Status

Accepted for provisional internal use. This establishes an authored brand
artifact and its deterministic validation; it does not complete brand adoption
or synchronization.

## Context

Section 6.4 defines a brand contract containing colors, typography, assets,
visual and editorial character, cross-media semantic roles, provenance,
version, source identifier, and content hash. Section 20.1 requires a
versioned brand snapshot or contract and forbids a production network
dependency. Sections 20.2–20.4 require explicit application mappings,
overrides, and a reviewed synchronization operation.

The current local lockfile resolver intentionally supports no brand source and
requires `brandSnapshot: null`. The manifest also has no declared brand input.
Pretending a new authored file has already been adopted would be false.

## Decision

- `jacques-brand-snapshot` version `1.0` is a standalone YAML contract with a
  checked-in Draft 2020-12 schema and typed Rust model.
- It retains intrinsic brand colors, typography, assets, icon/motion/
  illustration/photography character, voice/tone, cross-media semantic roles,
  and versioned provenance. Its source kind and unprefixed SHA-256 content hash
  are validated as declarations only; the pure validator never reads an asset,
  recomputes a hash, or contacts a source system.
- Asset paths, if present, are lexical repository-relative references. Their
  existence, type, dimensions, rights, and digest are unproven in this slice.
- Root extension data is constrained descriptive metadata, not a route for
  mappings, raw implementation styles, render APIs, or application copy.
- `jacques brand inspect <path>` and `jacques brand validate <path>` read one explicit
  file and make no write, discovery, registry, lockfile, DTCG, or network call.

## Consequences

- A versioned offline brand declaration can be inspected and validated now.
- It is not yet a repository-used snapshot under Section 20.1: no manifest
  entry selects it, no application mapping consumes it, and the local lockfile
  intentionally records no brand hash.
- Future work must add an authorized manifest input, hash/provenance evidence,
  brand-to-presentation mappings and overrides, a non-network runtime path,
  DTCG projection, sync plan/review/persist flow, contrast checks, and lockfile
  resolution. Those integrations require their own safe mutation and evidence
  boundaries.
