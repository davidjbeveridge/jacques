# ADR 0042: One review-bound DESIGN.md replacement

## Decision

Add `jacques-change-plan` v1 for one manifest-declared UTF-8 `DESIGN.md`
replacement. Planning produces a canonical, content-addressed plan that binds
the selected change packet, manifest, optional presentation registry, current
target bytes, requested replacement bytes, and one typed `ChangeSet`.

Apply accepts only a plan whose exact bytes and packet are material references
in an `accepted` `jacques-review-bundle`, resolved through `jacques-review-evidence`.
Selected input reads are workspace-relative and no-follow. The apply path
rechecks mutable manifest/registry/target state inside its worktree-local lock
before its existing atomic replacement.

## Consequences

The route is intentionally not a generic write capability or evidence
attestation. Pending or changes-requested review, any digest/revision mismatch,
unsafe path, malformed plan, or apply precondition failure refuses without
writing. Output is JSON metadata and diagnostics only; it never returns the
replacement document. New mutable artifact kinds need separate typed plans,
review material bindings, locked revalidation, and conformance tests.
