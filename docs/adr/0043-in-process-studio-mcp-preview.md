# ADR 0043: In-process Studio/MCP preview sharing

## Status

Accepted for a bounded local-development slice.

## Decision

Create `jacques_runtime::PreviewSession` as the sole owner of one private
`PreviewStore` access identity. It provides sanitized snapshots and before/
after change sets only; workspace, worktree, session, and revision identifiers
remain private to the session.

`jacques-daemon` owns this session and serves the existing authenticated Studio
routes from it. `jacques-mcp::Server` can receive the opaque session handle only
from an in-process host. `jacques mcp` is that host: it opens one loopback daemon,
starts its listener in a local thread, and serves MCP over the calling process's
standard input and output. The Studio launch URL is sent to standard error so
the MCP stream remains valid JSON-RPC. If the listener stops, the host closes
the shared session so MCP cannot retain or advertise a divergent preview.

MCP receives only five transient preview operations: get, apply one typed
intent, undo, redo, and reset. It receives no path, root, URL, nonce, scope,
revision, session identifier, batch, persistence flag, arbitrary CSS, command,
or writer operation. `jacques-mcp` without an injected session remains inspection
only. Its stdio framing, identifiers, values, and preview history are bounded;
id-less JSON-RPC messages cannot perform a preview operation.

## Consequences

Studio and MCP share the actual same in-memory preview state when launched via
`jacques mcp`; direct integration tests prove both MCP-to-Studio and
Studio-to-MCP visibility. The new preview schema locks the output to a
redacted, allowlisted contract.

The co-hosted MCP inspection root is pinned before launch and checked before
and after each normal workspace load. A renamed, replaced, or symlinked root
therefore becomes a safe workspace refusal instead of a second repository view
that could diverge from the daemon-owned preview session. This pinning does not
alter standalone `jacques-mcp` inspection behavior.

The existing HTTP preview apply response no longer serializes the raw
`PreviewSnapshot` access object. It uses the same sanitized session DTO as
MCP and Studio bootstrap.

## Limitations

This is deliberately not IPC. A separately launched `jacques serve` and
`jacques-mcp` cannot share state. `jacques mcp` remains nonpersistent even though a
separate `jacques serve`-only reviewed-plan apply slice exists; it receives none of
that capability. No daemon discovery, watcher, cancellation, multi-client
lifecycle, cross-worktree coordination, remote transport, runtime bridge,
preview-to-source persistence, or production certification is added by this
ADR.

## Amendment

[ADR 0051](0051-launch-bound-mcp-reviewed-registry-apply.md) narrows the
nonpersistence statement for one opt-in launch: `jacques mcp` may receive exactly
one already accepted direct registry-value capability. It shares the same
session and uses the same locked preview proof; it does not add IPC or a
general MCP writer.
