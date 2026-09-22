# ADR 0069: Optional offline Figma export-bundle intake

## Status

Accepted as a bounded foundation.

## Decision

JACQUES accepts an explicitly selected, repository-relative Figma export-bundle
sidecar and inspects it locally. The Figma JSON export is semantically opaque;
the route checks bounded JSON syntax, sidecar shape, safe bounded paths,
optional source digest, required portable-export digests, and portable
SVG/PNG/PDF evidence. Inspection redacts upstream project, page, node,
provenance, and provider-extension identifiers.

The canonical interface is:

```text
jacques design inspect figma --workspace <dir> --bundle <path> [--json]
jacques design validate figma --workspace <dir> --bundle <path> [--json]
```

The nested `jacques design figma inspect|validate` forms remain compatibility
aliases. The foundation is strictly read-only and offline: it performs no
network access, Figma API or MCP call, credential handling, application launch,
browser automation, file discovery, or write.

## Consequences

This gives teams that choose Figma a deterministic local handoff without
making Figma or paid MCP usage a JACQUES prerequisite. It does not provide live API
integration, native `.fig` parsing, semantic document mapping, controlled
import, comparison, change packets, loss reports, or round-trip editing. Each
requires a later contract and separate evidence.
