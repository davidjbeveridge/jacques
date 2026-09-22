# ADR 0021: Bounded loopback preview daemon

## Status

Accepted for a bounded local-development slice.

## Decision

`jacques-daemon` supplies the `jacques serve` foundation. It validates and
canonicalizes a declared local workspace, reads its declared presentation
registry, derives opaque workspace/worktree/revision identifiers from those
validated canonical inputs, and opens one isolated `PreviewStore` session.

It binds only `127.0.0.1`, defaults to operating-system port selection, and
creates a fresh 256-bit nonce for each launch. The CLI presents that nonce only
in the Studio URL fragment; fragments are not transmitted in HTTP requests.
The fixed embedded Studio bootstrap reads the fragment locally and may send it
only as the `X-JACQUES-Nonce` request header. `GET /api/studio/bootstrap` returns
the versioned `jacques-studio-bootstrap/v1` allowlist: the active preview state
without its internal access identity, registry ID/version/modes, declared
profiles, and finite variable metadata. It deliberately excludes raw registry
values, extensions, projections, source paths/text, and arbitrary workspace
content.
The daemon requires the exact nonce for every preview API request, compared
without early exit. A supplied `Origin` must be the exact local origin; a
nonce-authenticated same-origin browser `GET` that omits `Origin` is also
accepted because Chrome may omit that header. There is no CORS response header
or alternate network bind path.

The daemon serves only fixed embedded Studio assets (`index.html`,
`/assets/jacques-studio.js`, and `/assets/jacques-studio.css`) and a small same-origin
JSON API: bootstrap, inspect, apply a finite `PreviewChange`, undo, redo, and
reset. `scripts/package-studio-dist.sh` accepts only one Vite HTML document,
one JavaScript file, and one CSS file, then rewrites their references to those
fixed daemon routes. The daemon has no route to arbitrary files, commands,
generic repository mutation, or caller-selected identity. The later narrow
reviewed-design exception is recorded in the amendment below.

## Consequences

This establishes a local authentication and scope boundary around the existing
in-memory preview store. The packaged Studio client consumes the bootstrap and
finite preview operations in a bounded local browser session; it is covered by
deterministic client tests and a live local browser E2E. This does not add
persistence, MCP sharing, file watching, remote tunnels, a runtime/WebSocket
bridge, arbitrary static files, or production certification. It also does not
prove Studio/CLI/MCP parity, live running-application updates, multiprocess
coordination, or a trusted Git revision.

The HTTP reader has finite request-line, header-line, aggregate-header,
header-count, body, and absolute per-connection read-deadline limits. It reads
lines incrementally within their bounds, so an unterminated line cannot force
an unbounded allocation and byte-drip traffic cannot extend the deadline.
Unsupported transfer encodings and duplicate `Content-Length` headers are
refused. A client read or write failure is isolated to that connection and
cannot terminate the listener.
Responses use a fixed same-origin CSP, deny framing, and suppress referrers.

Preview undo/redo history is bounded in the `PreviewStore` foundation and
deterministically evicts the oldest retained state. Preview values and
identifiers are bounded and are semantically validated by their declared
presentation kind before the store accepts them. The daemon remains a local
development-only slice and must not be treated as a multi-user or long-running
service.

## Amendment

[ADR 0043](0043-in-process-studio-mcp-preview.md) supersedes this ADR's
no-MCP-sharing limitation only for the `jacques mcp` co-hosted process. The daemon
now provides an opaque in-process preview session to MCP there. It does not add
multiprocess discovery, IPC, lifecycle coordination, or any other capability
previously excluded by this ADR.

[ADR 0048](0048-studio-reviewed-design-apply.md) and
[ADR 0049](0049-reviewed-registry-value-apply.md) supersede this ADR's
no-repository-mutation limitation only for an explicitly configured `jacques serve`
process. That process may apply exactly one launch-bound, accepted reviewed
`DESIGN.md` plan or one direct registry-value plan after an exact nonce-and-Origin
confirmation. It does not add preview persistence, an MCP writer, a generic
writer, or any caller-selected filesystem operation.

## Amendment

[ADR 0051](0051-launch-bound-mcp-reviewed-registry-apply.md) adds one narrow
MCP exception: an opt-in `jacques mcp` launch may receive one already accepted
direct registry-value capability. Its caller still cannot select a path or
value, and it uses the same locked preview proof and reviewed writer rather
than adding a generic MCP writer.
