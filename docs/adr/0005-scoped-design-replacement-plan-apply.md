# ADR 0005: The first mutation route is a scoped DESIGN.md replacement

## Status

Accepted for provisional internal use. Exact source traceability is complete
for uppercase RFC terminology; broader normativity classification and public
contract freezing remain separate Phase-0 work.

## Context

JACQUES needs safe reviewable mutations before framework generation, Studio, or MCP
can be credible. The full specification requires plan/apply, declared scope,
hash preconditions, locking, atomic writes, verification, idempotence, and no
generic shell or filesystem capability. Building a broad generic write API
first would undermine those constraints.

## Decision

The first executable mutation is intentionally narrow:

- The core plans replacement of exactly one existing manifest-declared
  DESIGN.md entry point.
- A changeset carries one normalized relative path, its required current
  SHA-256 digest, exact UTF-8 replacement content, resulting digest, a digest
  of the manifest snapshot that authorized it, and a content-derived identity.
- Planning validates proposed content and never writes.
- Apply treats every serialized plan as untrusted input: it rejects malformed,
  multi-file, out-of-scope, manifest-drifted, content-invalid, symlinked, or
  document-drifted plans.
- On Unix, apply opens the workspace and every target parent through retained
  no-follow descriptors. Before mutation, the workspace root, every traversed
  target parent, runtime-state directories, and the target file must be owned
  by the effective user and must not be writable by group or other users. This
  deliberately rejects shared-write worktrees rather than claiming a secure
  conditional rename that portable Unix does not provide.
- On Unix, apply creates the worktree-local ignored lock and a random
  same-directory temporary file relative to retained descriptors, syncs it,
  renames it into place, and reopens the final name without following links for
  verification. The trusted-directory boundary prevents a different Unix user
  from replacing the temporary pathname or target after precondition checking.
- Re-applying an already satisfied plan returns Applied with unchanged evidence
  and does not write.
- If rename completes but re-read verification cannot establish the requested
  digest, apply reports `Applied` with `changed-unverified` evidence and a
  warning rather than falsely claiming no persistence occurred.

The runtime never exposes a raw command runner or generic file mutation
operation. The CLI only hosts the same typed core/runtime calls.

## Consequences

- This establishes a real, reviewable preview-versus-persistence boundary for
  later Studio and MCP surfaces.
- A plan can be persisted or transmitted as JSON, including the legacy bare
  changeset form, but applying it still verifies its protocol envelope when
  present, identity, scope, exact current manifest digest, current policy,
  declaration, and document digest. The content-derived id is an integrity
  check, not an authorization signature.
- Local lock state remains inside the workspace rather than hidden global
  state. The reference workspace ignores it; a future initializer must add the
  corresponding ignore rule for adopted repositories before REPO-001 can be
  considered complete.
- This is not yet a lockfile, review-ledger, generated-output, multi-file
  transaction, rollback, or cross-platform replacement-completeness claim.
  Those require their own typed operations and failure-injection fixtures.
  Non-Unix hosts refuse this mutation rather than falling back to a
  pathname-based replacement. General read-only workspace discovery retains
  the separate race limitation recorded in ADR 0002.
- The Unix boundary does not claim to defend against another process running as
  the same effective user. That process has the same filesystem authority as
  the user authorizing the mutation; cooperative applies use the lock and all
  other changes are handled as ordinary drift where observable.
