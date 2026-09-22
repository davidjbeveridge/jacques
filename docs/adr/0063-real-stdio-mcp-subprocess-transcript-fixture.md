# ADR 0063: real-stdio MCP subprocess transcript fixture

## Status

Accepted for one bounded standalone transport-regression slice.

## Decision

JACQUES adds a closed test-only transcript driven through the compiled `jacques-mcp`
binary as a real child process. The harness selects only
`env!("CARGO_BIN_EXE_jacques-mcp")`, starts it in the checked-in `fixtures/minimal`
workspace with piped stdin, stdout, and stderr, sends a fixed newline-delimited
JSON-RPC byte sequence, closes stdin, and waits for clean EOF. No shell,
caller-selected executable, URL, listener, daemon, network, environment input,
or mutable fixture path is accepted.

The checked-in process corpus covers standalone LF/CRLF lifecycle streams,
partial EOF, empty input, invalid UTF-8, exact and oversized frames, hostile
arguments, and lifecycle refusals. It maps each fixed raw stream to its matching
expected standalone transcript in the canonical in-memory corpus. The harness
compares responses in order after recursive JSON-object-key canonicalization,
requires JSON-only stdout, empty stderr, valid JSON-RPC envelopes, no hostile
marker or terminal-control reflection, and an unchanged digest-bound fixture
tree.

A second fixed transcript exercises every currently advertised standalone
inspection tool and resource twice. It requires byte-identical output from the
fresh child processes and verifies that runtime workspace paths and preserved
manifest extensions do not escape the allowlisted inspection boundary.

## Consequences

This proves that the compiled standalone binary preserves one bounded fixed-
workspace stdio process boundary. It supplements ADR 0045's in-memory
framing/lifecycle corpus; it does not replace it or prove MCP protocol
conformance, arbitrary-client compatibility, streaming or partial-write timing,
cancellation, batches, preview/daemon behavior, launch-bound persistence,
remote transport, network/listener behavior, stale writes, or production
exclusion.
