# ADR 0051: Launch-bound MCP reviewed registry apply

## Status

Accepted for one narrow local-development slice.

## Context

ADR 0049 established one accepted direct presentation-registry value plan and
ADR 0043 let `jacques mcp` share the daemon's transient preview. The CLI and Studio
could already apply that reviewed plan, but MCP could only mutate the temporary
preview. That left a constrained CLI/Studio/MCP parity gap while a generic MCP
writer would violate JACQUES least-authority boundaries.

## Decision

`jacques mcp` may accept exactly this all-or-nothing launch pair:

```text
--presentation-registry-plan-file <repository-relative-private-plan>
--presentation-registry-review-evidence <repository-relative-evidence>
```

It still rejects `--plan-file` and `--review-evidence` for reviewed
`DESIGN.md` replacement. Standalone `jacques-mcp`, bare `jacques mcp`, and demo mode
remain nonpersistent.

The daemon opens the one accepted reviewed registry capability once and shares
only that process-local capability and its existing `PreviewSession` with the
co-hosted MCP server. MCP dynamically advertises the capability only while the
preview is live:

- `ui://reviewed-presentation-registry`
- `ui.presentation.persist.get`
- `ui.presentation.persist`

The summary is redacted to plan ID, variable ID, mode, before digest, after
digest, and accepted review status. The apply schema accepts only an exact echo
of those five fields in `confirmation`; it has no caller path, value, plan
path, evidence path, source bytes, nonce, arbitrary patch, or batch field.

Runtime owns the final operation. Its MCP-specific entry derives the target
path from the launch-bound capability, delegates to the same confirmation and
preview-match helper used by Studio, and holds the preview mutex across the
final source-write decision. Changed and changed-unverified outcomes close the
session before the mutex unlocks. The daemon treats that closed shared session
as restart-required too, so Studio cannot keep operating against a stale
preview after MCP writes.

## Consequences

This adds one reviewed MCP persistence route with CLI/Studio-equivalent
authorization, preview proof, drift protection, lock, and atomic-write
semantics. It does not create a generic MCP write API, plan generator,
`DESIGN.md` apply route, arbitrary preview persistence, structural registry
editor, profile editor, multi-file workflow, IPC, remote service, watcher, or
production claim.

The deterministic evidence includes runtime/daemon seam tests, MCP
capability/refusal/withdrawal tests, and a child-process `jacques mcp` transcript
that verifies launch parsing, redaction, exact preview, one source change, and
post-write withdrawal.
