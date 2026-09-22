# ADR 0018: Development preview-store foundation

## Status

Accepted for a bounded foundation slice.

## Decision

`jacques-runtime` owns `PreviewStore`, an in-memory development-preview session
store. A session is created from a parsed presentation registry and an opaque
`PreviewAccess` tuple of `workspace_id`, `worktree_id`, `session_id`, and
`expected_revision`. Every inspection or mutation must supply the exact same
tuple. Revision drift is refused; a mismatched workspace, worktree, or session
cannot access the state.

The store accepts only finite variable, mode, and profile preview intents. It
uses existing presentation-registry resolution plus declared editability,
availability, enum, boolean, numeric range, and unit contracts where they are
available. Accepted operations update the preview immediately and produce a
deterministic before/after change set. Undo, redo, and reset are local and
reversible. Snapshots use ordered maps and `ValidationReport` diagnostics.

The store does not access filesystem paths, Git, a clock, environment,
network, process, daemon, repository writer, Studio UI, MCP transport, or
running application. Its identifiers are opaque strings, not authentication
claims. A future daemon is the authentication and authorization boundary: it
must derive trusted workspace/worktree/revision identities, authenticate the
caller, own session lifecycle and concurrency, and expose this same runtime
store to Studio and MCP. Studio owns view state; MCP owns protocol adaptation;
a separate reviewed persistence service owns canonical writes.

## Consequences

This adds a testable shared preview-state seam without creating a second
canonical registry or a mutation channel. It does not prove live visual
application updates, daemon sharing, caller authentication, stale-registry
observation, multi-process coordination, preview persistence, or CLI/MCP
parity. Reset restores the state supplied when the session opened, not a newly
read repository value; the daemon must discard/reopen sessions when trusted
revision observation changes.

## Amendment

[ADR 0043](0043-in-process-studio-mcp-preview.md) adds a separate
`PreviewSession` façade around this pure store. `jacques mcp` injects that
process-local façade into MCP, without adding persistence or changing the
store's responsibilities. Multiprocess coordination remains excluded.
