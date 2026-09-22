# ADR 0012: External adapter protocol v1

## Status

Accepted for the first protocol-foundation slice.

## Decision

`jacques-adapter-api` defines the serializable v1 boundary for third-party surface adapters. It contains a closed descriptor, protocol hello negotiation, a closed operation enum corresponding to the conceptual `SurfaceAdapter` methods, and closed result/error envelopes. It is intentionally pure: it does not spawn processes, read a workspace, apply a patch, or run a command.

All paths are normalized repository-relative strings. Absolute paths, traversal, backslashes, drive-like paths, empty path segments, and control characters are rejected before any host can consider an operation. `AdapterSession` is created only through successful negotiation; the pure `validate_session_request` and `validate_session_response` boundary requires the selected protocol revision, exact request/response correlation, operation/result agreement, and every input/output/diagnostic path under both its declared read or write root and the corresponding requested operation root. Detection evidence has `evidenceRoot`; inspection, component indexing, and validation use `surface.root`; and every operation that emits write artifacts has an explicit `outputRoot`. There is no fallback to sibling descriptor roots, command, argument, environment, shell, or arbitrary JSON payload field in the protocol.

Descriptor `discoveryStatus` is intentionally limited to `declared` or `unverifiedDiscovery`. It cannot claim §14.3 conformance. A future conformance suite must create and retain evidence for that separate assertion.

Section 6.9 of the authoritative specification describes the eventual complete
adapter descriptor, including commands and conformance status. This restricted
v1 foundation is not that complete descriptor: it deliberately omits command
execution and replaces an unearned conformance assertion with discovery state.
Future work must add a separately reviewed, command-free launch contract and
evidence-backed conformance record without weakening the path/session boundary
defined here. This ADR records an incremental safety boundary; it does not
reinterpret or de-scope the specification.

## Consequences

External adapters can begin interoperating through deterministic stdin/stdout messages once `jacques-adapter-host` is added. This decision does not declare any adapter conformant, does not execute an adapter, and does not grant write authority. First-party React, Vue, Solid, Svelte, React Native, SwiftUI, Compose, Tauri, or design-source implementations remain separate product work.
