# ADR 0038: Canonical presentation inspection projection

## Status

Accepted — bounded Phase 5 foundation

## Decision

The Rust core owns `jacques-presentation-inspection/v1`, a read-only semantic
projection of a validated presentation registry. It contains registry identity
and mode inheritance, sanitized variable metadata, resolved default-mode
values, and deterministic diagnostics. It deliberately excludes raw source,
filesystem paths, per-mode value declarations, adapter projections, vendor
extensions, and preview-session identity.

The published inspection schema and Studio decoder preserve the Rust core's
finite domain and constraint unions. Unknown domains, constraint kinds, or
constraint fields are rejected rather than silently treated as v1 data.

`jacques registry inspect --json`, MCP `ui.presentation.get`, and the daemon-backed
Studio bootstrap expose the same serialized projection. A deterministic
integration test compares all three surfaces against the checked-in minimal
fixture. The companion MCP `ui.presentation.list` route is a path-free
sanitized summary of the same mode and variable metadata; it does not expose
raw values, adapter projections, or vendor extensions.

## Consequences

This establishes one concrete inspection-parity slice without implying full
Studio, MCP, runtime-bridge, planning, mutation, or persistence parity. MCP
and Studio still retain their own transport envelopes and Studio adds
preview-only state around this projection. Future parity slices must add a
typed core projection and a cross-surface comparison before being described as
canonical.
