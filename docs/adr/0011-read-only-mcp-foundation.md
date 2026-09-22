# ADR 0011: Read-only MCP foundation

## Status

Accepted.

## Decision

Provide JACQUES MCP over stdio as a bounded JSON-RPC 2.0 inspection adapter. It
uses `jacques-runtime` for manifest-scoped loading and `jacques-core` for validation.
Only workspace, presentation, and design inspection are exposed initially.
Each stdio connection must complete the MCP 2025-06-18 `initialize` request
and `notifications/initialized` handshake before those operations are enabled.
The server accepts a well-formed requested protocol version and responds with
its supported `2025-06-18` version.

The server deliberately does not add a network transport or mutation boundary.
It accepts no client-selected root or file path. The MCP process root is its
current working directory, so runtime path containment remains authoritative.

## Consequences

The implementation satisfies the safe inspection portion of JACQUES Spec 23--24
without duplicating CLI behavior or presenting an unfinished mutation API as
safe. Future mutation tools require typed operation envelopes, explicit write
authorization, revision checks, and separate persistence review.

## Amendment

[ADR 0043](0043-in-process-studio-mcp-preview.md) leaves the standalone
`jacques-mcp` binary read only. It adds a separate `jacques mcp` host that injects an
opaque daemon-owned session and exposes only transient preview operations; it
does not add a writer, caller-selected path, command, or standalone daemon
discovery route.
