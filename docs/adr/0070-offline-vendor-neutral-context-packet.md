# ADR 0070: Offline vendor-neutral context packet

## Status

Accepted as a bounded interoperability foundation.

## Decision

JACQUES defines `jacques-context-packet` v1 as an explicitly selected,
repository-local YAML reference list. It permits only a closed set of consumer
names—Stitch, Claude, Codex, Cursor, and GitHub Copilot—and a bounded set of
unique repository-relative materials, each bound to a SHA-256 digest.

Inspection requires both an explicit workspace and packet path. It reads only
the descriptor and its declared materials through the no-follow read-only
workspace boundary, verifies the declared bytes, and emits a redacted summary
of controlled consumer names and counts. Packet and material contents, paths,
material IDs, extensions, URLs, credentials, and vendor-specific metadata do
not cross the inspection boundary.

## Consequences

This creates a common, deterministic handoff format for agent design workflows
without requiring any vendor API, plugin, browser session, hosted MCP service,
or proprietary harness. A consumer listed in a packet is not an integration or
a compatibility claim. The packet does not transmit material to external tools
or perform evaluation, review, planning, implementation, or writes.

Provider-specific exchanges, capability mapping, import/export, live tool use,
review bundles, change packets, and approved write workflows remain separate
future contracts with their own evidence.
