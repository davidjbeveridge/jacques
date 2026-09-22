# ADR 0024: Read-only Affinity sidecar intake

## Status

Accepted for a narrow Phase-9 foundation.

## Decision

JACQUES treats an Affinity native document as opaque user-owned bytes. It adds a
pure `jacques-interop-affinity` sidecar validator and a filesystem-aware runtime
inspection route:

```text
jacques design inspect affinity --workspace <dir> --sidecar <repository-relative-path> [--json]
jacques design validate affinity --workspace <dir> --sidecar <repository-relative-path> [--json]
```

The earlier nested `jacques design affinity inspect|validate` forms remain accepted
as compatibility aliases.

The sidecar's v1 identity is `schemaVersion: 1` and
`kind: jacques-affinity-sidecar`. Its native source path and portable SVG/PNG
exports resolve relative to the selected sidecar, not the working directory.
Each export has a required SHA-256 digest; the native-source digest is optional
provenance strengthening. On Unix, the runtime opens the canonical workspace
once and reads selected/declarative files descriptor-relatively with no-follow
semantics and fixed byte limits. Other hosts safely refuse this route until an
equivalent reader is implemented. Inspection JSON exposes a sanitized typed
sidecar summary rather than arbitrary `x-*` extension data. It returns
relative-path evidence only, with no persistent write, network, application
launch, native-file parsing, or hidden sidecar discovery.

The SVG reader uses a non-networking event parser and fails closed on
`DOCTYPE`, entity references, duplicate attributes, and external resource
references. It provides bounded checks for the root element, `viewBox`,
duplicate IDs, text/font use, data-URI raster embedding, literal colors in
presentation attributes/inline style, and title/description. PNG inspection
checks the signature and IHDR dimensions. These checks operate over exactly the
bytes whose digest is recorded in the result.

## Consequences

This provides an offline, free/manual Affinity workflow without treating
proprietary native-file parsing or paid MCP access as a prerequisite. It does
not certify Affinity as a full adapter and does not satisfy the Phase-9
round-trip gate.

`package`, `import`, `diff`, and `watch` remain explicitly unsupported. So do
native Affinity automation, source-to-artboard/layer mapping, asset writing,
change-packet generation, provenance signing, Penpot/Figma parity, and
cross-tool round trips. A later design-tool adapter must add a persistent
exchange contract, deliberate loss behavior, and conformance evidence before
claiming any of those capabilities.
