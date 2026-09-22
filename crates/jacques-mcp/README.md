# JACQUES MCP foundation

`jacques-mcp` is a small JSON-RPC 2.0 server for **stdio only**. Used standalone,
it supplies a read-only inspection and validation bridge over the same JACQUES
runtime loaders and core validators used elsewhere in the workspace.

The required connection sequence is an `initialize` request with a requested
protocol version, `capabilities`, and `clientInfo`, followed by the
`notifications/initialized` notification. Only then are normal requests
accepted. `ping` is available before readiness. Supported methods are `initialize`, `ping`, `tools/list`, `resources/list`,
`resources/read`, and `tools/call`. The latter exposes only:

- `ui.inspect_workspace`
- `ui.validate`
- `ui.presentation.list`
- `ui.presentation.get`
- `ui.design.inspect`

`ui.presentation.list` returns a path-free summary using the same sanitized
mode and variable metadata as the canonical inspection. It does not expose
raw per-mode values, adapter projections, or vendor extensions.

`ui.inspect_workspace`, `ui://workspace`, and `ui://system-graph` return fixed
allowlisted manifest metadata. They do not serialize runtime workspace roots,
manifest paths, preserved manifest extensions, or declared validation commands.

`ui.validate` takes no arguments. It validates only the launch-pinned workspace
root, checks that identity before and after the complete validation read, and
returns the same JSON operation envelope as `jacques validate --workspace <root>
--json`. Invalid diagnostics remain a successful tool result; an unavailable or
replaced launch root is refused. It never accepts a path or runs declared
commands.

Resources use stable URIs: `ui://workspace`, `ui://system-graph`,
`ui://design-contract`, and `ui://presentation`.

Run from a JACQUES workspace directory:

```sh
cargo run -p jacques-mcp
```

For the bounded shared Studio/MCP preview host, use the primary binary instead:

```sh
jacques mcp --workspace .
```

That command co-hosts the loopback Studio daemon and this server with one
opaque process-local session. It additionally exposes preview get, one typed
preview intent, undo, redo, and reset. The Studio URL is written to standard
error to keep standard output JSON-RPC-only. See
[`docs/MCP-PREVIEW.md`](../../docs/MCP-PREVIEW.md) for its exact contract and
limitations.

This is not a claim of full MCP conformance. The server negotiates its supported
`2025-06-18` protocol version after basic initialize validation. Standalone, it
has no network listener or mutation tools. Neither mode accepts caller-
controlled paths, shell commands, filesystem writes, Git actions, arbitrary
CSS, code execution, or test-baseline changes. The co-hosted preview is
transient and never persists. Its stdio frames, preview identifiers, values,
and history are bounded; id-less JSON-RPC messages cannot mutate it. If its
co-hosted Studio listener stops, the session is invalidated and the preview is
no longer advertised. JSON-RPC errors use standard protocol codes where
applicable; JACQUES loader failures use `-32000` with structured `JACQUES-MCP-WORKSPACE`
data.

The bounded regression evidence includes both an in-memory framing/lifecycle
corpus and a closed real-child stdio corpus that launches only the compiled
standalone binary against `fixtures/minimal`. The process test verifies EOF,
ordered JSON-only stdout, empty stderr, hostile-input nonreflection, fixture
immutability, and repeat-deterministic read-only inspection/validation output. It does not
claim general MCP interoperability, preview/daemon behavior, persistence, or
full protocol conformance.
