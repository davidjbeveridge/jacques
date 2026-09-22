# ADR 0046: Offline external-MCP design-source snapshot intake

## Status

Accepted for a narrow Phase-9 foundation.

## Decision

JACQUES adds a closed local descriptor, captured-snapshot, and inspection contract
for one explicitly selected external-MCP design-source snapshot:

```text
jacques design inspect mcp-source --workspace <dir> --descriptor <repository-relative-path> [--json]
jacques design validate mcp-source --workspace <dir> --descriptor <repository-relative-path> [--json]
```

The nested `jacques design mcp-source inspect|validate` forms remain compatibility
aliases. The descriptor is `jacques-mcp-design-source-intake` v1 and names exactly
one local JSON snapshot by normalized repository-relative path and SHA-256.
The snapshot is a closed `jacques-mcp-design-source-snapshot` v1 record. It may
contain no more than 16 classified artifacts, each with a SHA-256 and either
bounded base64 evidence or an explicit `manual`/`unavailable` loss state.

On Unix, the runtime opens the selected workspace once and reads the descriptor
and declared snapshot through descriptor-relative no-follow handles. It bounds
descriptor, snapshot, artifact-record, and decoded-evidence work; rejects
unsafe YAML, duplicate JSON keys, unknown fields, incompatible artifact/media
types, duplicate identifiers, bad base64, and digest mismatches. A valid
inspection emits only fixed limits, descriptor/snapshot digests, and a typed
aggregate summary of artifact type, media type, digest, and evidence status.
It never emits provider identity/version, upstream reference, capture details,
paths, artifact identifiers, inline evidence, or extension values. Invalid
results have a fixed redacted diagnostic shape.

The captured data is always labeled `external-unverified`. That label is
deliberate: a local digest proves only the bytes inspected, not provider
identity, authorization, provenance authenticity, freshness, MCP protocol
conformance, or semantic correctness.

## Consequences

This is a safe bridge for manually captured, local external design data without
requiring a paid MCP service or embedding provider credentials in JACQUES. It does
not open an MCP connection; launch a provider; use a URL, command, environment,
credential, or registry; discover configuration; read a manifest; write files;
import a design; render artifacts; compare designs; generate a change packet;
or claim live MCP, adapter, round-trip, or production-gate conformance.

A future generic MCP adapter must make transport, authentication, capability
negotiation, provider trust, freshness, import/export semantics, loss reporting,
review/change-packet behavior, and conformance evidence explicit. It must not
silently expand this read-only snapshot route into provider execution.
