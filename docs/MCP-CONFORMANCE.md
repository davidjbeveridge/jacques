# MCP transcript-conformance foundation

## Status

Implemented as two bounded regression foundations: in-memory framing/corpus
replay and one real standalone-stdio subprocess transcript. Neither is full
MCP conformance evidence.

## Contract

[`fixtures/mcp-conformance/v1/corpus.json`](../fixtures/mcp-conformance/v1/corpus.json)
is a closed, versioned corpus with the fixed identity
`jacques-mcp-transcript-corpus/v1`. It names only a fixed `minimal-v1` workspace
identity, a fixed profile (`standalone` or synthetic `preview`), one closed
stream name, and complete expected JSON-RPC responses. It contains no selected
path, command, environment, working-directory, URL, binary, network, or
process field.

The test-only harness rejects unknown envelope fields, duplicate JSON object
keys at every level, malformed JSON, oversized corpus input, duplicate scenario
identities, excess scenarios, excess responses, and excessive serialized
expected output before replaying a scenario. Expected responses are compared
after recursive object-key canonicalization while preserving exact response
order.

## Execution boundary

`crates/jacques-mcp/src/conformance.rs` drives the production `Server` and its
actual stdio frame reader in memory. The standalone profile uses the fixed
checked-in minimal workspace. The preview profile injects a synthetic,
process-local `PreviewSession`; it does not open a daemon, listener,
subprocess, network connection, or external MCP server.

The checked-in corpus locks representative endpoint goldens and covers:

- LF, CRLF, empty input, partial EOF, non-UTF-8 input, exact-size frames, and
  oversized-frame draining;
- initialization/readiness/version behavior and request-id semantics, including
  id-less and malformed initialization, a malformed `initialized`
  notification that retains the waiting lifecycle, and duplicate-initialize
  refusal;
- notification non-response and no preview mutation from an id-less request;
- current unsupported batch and cancellation behavior;
- unknown tools/resources, invalid parameters/cursors, and hostile path,
  command, and CSS-shaped arguments without input reflection;
- standalone versus injected-preview tool/resource sets, preview-state output,
  and withdrawal after the injected session closes;
- fixed, redacted workspace-unavailable errors on Unix.

The corpus deliberately does not inject the optional launch-bound reviewed
registry capability from ADR 0051. That source-writing route is instead proved
by runtime/daemon/MCP tests and a real `jacques mcp` child-process transcript; it
must not be represented as an in-memory corpus mutation fixture.

The conformance harness separately exercises every currently advertised
standalone read-only tool and resource through the same stdio path twice. It
proves deterministic successful results and verifies that workspace-root and
manifest-path fields are absent. Workspace and graph inspection use a fixed
allowlist rather than serializing preserved manifest extensions; a hostile
extension regression covers both tool and resource output. Their representative
goldens remain intentionally smaller than that all-endpoint coverage.

Every emitted response is also checked for the JSON-RPC envelope invariants:
`jsonrpc: "2.0"`, an `id`, and exactly one of `result` or `error`. Output must
not reflect the hostile corpus markers or terminal controls.

## Real subprocess boundary

[`crates/jacques-mcp/tests/stdio.rs`](../crates/jacques-mcp/tests/stdio.rs) launches
only the compiled `jacques-mcp` test binary in the fixed checked-in
`fixtures/minimal` workspace. Its closed
[`stdio-process-corpus.json`](../fixtures/mcp-conformance/v1/stdio-process-corpus.json)
selects fixed standalone raw streams and maps them to expected responses in the
canonical in-memory corpus. The harness pipes each byte stream, closes stdin,
and checks clean EOF, exact ordered JSON-RPC-only stdout, empty stderr,
JSON-RPC envelope invariants, hostile-marker nonreflection, and an unchanged
digest-bound fixture tree.

A second real-child test executes every currently advertised standalone
read-only tool and resource twice. It requires byte-identical output from the
fresh processes and rejects runtime workspace paths and preserved manifest
extensions. The subprocess checks never open the co-hosted `jacques mcp` daemon
path, a listener, or a preview session.

`ui.validate` is a zero-argument, read-only tool. Its `structuredContent` is
the same operation envelope as `jacques validate --workspace <launch-root> --json`;
an invalid envelope remains a successful MCP tool result so diagnostics stay
machine-readable. The child-process coverage also rejects extra parameters and
checks that the fixed fixture digest is unchanged.

## Explicit limits

The real subprocess test is not a general MCP client/server interoperability
suite or a timing, streaming, or partial-write test; the in-memory corpus
remains the authority for malformed, partial, and oversized-frame coverage.
Neither foundation exercises cancellation, batches, the launch-bound reviewed
registry persistence route, IPC, watchers, remote transports, network
listeners, live daemon opening, arbitrary mutation authority, stale-write
behavior, or production exclusion evidence. The separate offline external-MCP
design-source snapshot route is local-file validation only; it is not a
transport or provider-conformance claim. The corpus records and locks current
safe-refusal behavior for unimplemented areas; it does not claim that they
conform.

Run the focused foundation with:

```bash
cargo test -p jacques-mcp conformance
cargo test -p jacques-mcp --test stdio
```
