# ADR 0044: Read-only generic SVG/PDF asset intake

## Status

Accepted for a narrow Phase-9 foundation.

## Decision

JACQUES adds a closed `jacques-asset-intake` v1 YAML descriptor and explicit,
repository-relative read-only inspection routes for SVG and PDF assets. Paths
resolve from the workspace root through a pinned descriptor-relative no-follow
workspace handle; the runtime uses bounded no-follow reads and verifies the
declared SHA-256 before producing typed evidence. Descriptor digest metadata is
computed from the exact descriptor bytes only on success; it is not placed in
the descriptor and is not a trust anchor.

SVG evidence is limited to a bounded static subset. PDF evidence is limited to
the header and bounded EOF marker, with active content explicitly unassessed.
Invalid results omit all digests and metadata and expose only fixed diagnostic
messages.

## Consequences

This provides deterministic local asset intake without discovery, manifest or
registry access, network access, or writes. It does not sanitize or render SVG,
does not establish browser safety, does not evaluate PDF active content,
licenses, or provenance authenticity, and does not complete the generic asset,
MCP, design-tool, or production-release gates.
