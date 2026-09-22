# ADR 0025: Read-only Penpot export bundle intake

## Status

Accepted as a bounded foundation.

## Decision

JACQUES will accept an explicitly selected, repository-relative Penpot export
bundle sidecar and inspect it locally. The Penpot JSON export remains
semantically opaque; the intake checks bounded JSON syntax, the sidecar shape,
safe bounded paths, optional SHA-256
digests, and portable SVG/PNG/PDF evidence. Inspection redacts project, page,
node, and provider extension identifiers.

The canonical interface is:

```text
jacques design inspect penpot --workspace <dir> --bundle <path> [--json]
jacques design validate penpot --workspace <dir> --bundle <path> [--json]
```

The nested `jacques design penpot inspect|validate` forms remain compatibility
aliases.

The foundation is strictly read-only and offline. It performs no network
access, API calls, application launch, file discovery, or writes.

## Consequences

This gives free/self-hosted Penpot workflows a deterministic local handoff
without making Penpot credentials or a hosted service a prerequisite. It does
not yet provide live API integration, component/page/token semantic mapping,
controlled import, or round-trip editing; those require later contracts and
separate evidence.
