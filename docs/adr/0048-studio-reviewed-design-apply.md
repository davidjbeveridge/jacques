# ADR 0048: Studio apply for one launch-bound reviewed design plan

## Status

Accepted for a narrow local-development slice.

## Decision

Do not treat transient Presentation Studio preview overrides as `DESIGN.md`
source. They have no canonical source transformation or review binding in this
slice.

Instead, `jacques serve` may receive both a private reviewed-plan path and a
review-evidence descriptor at launch. It opens and validates those inputs
through one pinned no-follow workspace descriptor, then exposes only a
content-free summary: plan ID, one target path, before/after digests, and an
accepted review status.

The authenticated same-origin Studio API accepts no filesystem path, evidence
path, replacement text, operation kind, or caller-selected plan. Its only
write request must return the exact displayed plan ID, target, and before/after
digests. The runtime duplicates the pinned descriptor, acquires the existing
worktree apply lock, re-resolves the plan and review evidence under that lock,
then delegates to the established one-file review-bound DESIGN.md writer.

After `changed` or `changed-unverified`, the daemon invalidates its preview
session. The user must restart Studio before making more preview changes.
For reviewed `DESIGN.md` plans, `jacques mcp` and explicit demo mode remain
nonpersistent. ADR 0051 separately defines the only MCP exception: one
launch-bound accepted direct registry-value plan.

## Consequences

Studio now has a narrow, review-bound repository application surface that uses
the same runtime route as `jacques change apply`. It does not establish generic
Studio persistence, preview-to-source transformation, Git commit creation,
MCP write authority, multi-file change support, or Phase-5 parity.

The API and UI must continue to redact private plan/evidence locations and all
replacement content. Future Studio-originated persistence requires a separate
typed transformation, review contract, and deterministic conformance tests.
