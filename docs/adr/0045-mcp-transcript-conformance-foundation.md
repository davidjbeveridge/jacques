# ADR 0045: MCP transcript-conformance foundation

## Status

Accepted for a narrow Phase-3 regression foundation.

## Decision

JACQUES adds a checked-in, versioned, closed MCP transcript corpus exercised only
through the existing in-memory `jacques-mcp` stdio server and optional injected
`PreviewSession`. The harness compares complete expected JSON-RPC responses in
order after recursive object-key canonicalization. It validates its own corpus
as bounded, duplicate-free closed JSON before it drives any server behavior.

Workspace failures now return only the fixed `JACQUES-MCP-WORKSPACE` category. They
must not serialize runtime filesystem or operating-system error text through
MCP.

Workspace and graph inspection serialize a fixed allowlisted manifest
projection, never the preservation-oriented typed manifest directly. Runtime
root/manifest paths, vendor or JACQUES extension values, and declared validation
commands are therefore not part of MCP output.

## Consequences

The corpus makes current stdio framing, lifecycle, inspection, preview, and
safe-refusal behavior reviewable without a listener, daemon opening, external
MCP client, process control, or mutation path. It does not establish full MCP
conformance, cancellation, batch support, remote transport, persistence,
stale-write handling, or production exclusion evidence. Gate 4 remains in
progress and Gate 42 remains planned.
