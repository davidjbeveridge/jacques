# Affinity sidecar v1

## Status

This is a narrow, read-only Phase-9 foundation. It validates one explicitly
selected Affinity sidecar and the source/export evidence it names. It is not an
Affinity automation, import, packaging, synchronization, or round-trip
implementation.

## Commands

```text
jacques design inspect affinity --workspace <dir> --sidecar <repository-relative-path> [--json]
jacques design validate affinity --workspace <dir> --sidecar <repository-relative-path> [--json]
```

These use the command order in the JACQUES specification. The earlier nested forms
`jacques design affinity inspect|validate` remain supported as compatibility
aliases.

`--sidecar` is mandatory. JACQUES has no manifest field or implicit location for an
Affinity sidecar, so it never searches for one or guesses a default. `inspect`
returns a sanitized typed sidecar summary plus observed, repository-relative
source/export evidence; arbitrary `x-*` extension values are not echoed.
`validate` returns only the standard validation operation envelope.

Both commands return zero only when the sidecar and every declared local asset
pass. A malformed command or unavailable workspace returns two; validation
failure returns one.

## Canonical sidecar

The v1 file is UTF-8 YAML with this fixed identity:

```yaml
schemaVersion: 1
kind: jacques-affinity-sidecar
source:
  file: ../../sources/brand-system.afdesign
  application: affinity
  digest: sha256:<optional-lowercase-hex>
assets:
  - id: brand.logo.primary
    sourceName: Primary Logo
    semanticRole: brand-mark
    requiredVariants: [default]
    exports:
      - variant: default
        format: svg
        path: ../../exports/svg/logo-primary.svg
        digest: sha256:<lowercase-hex>
        viewBox: "0 0 24 24"
        allowedFonts: []
        allowedRawColors: ["#102b3a"]
        allowRasterEmbedding: false
        accessibility:
          title: Brand logo
          description: Primary brand mark
```

`source.file` and export `path` values resolve from the selected sidecar's
directory. Parent segments are allowed only when they remain inside the
workspace. They are never resolved from the process directory. Source files
are opaque bytes: JACQUES checks their safe local presence and optional digest, but
does not parse their native Affinity format.

V1 supports SVG and PNG exports. An SVG may declare its `viewBox`, allowed
fonts, literal color allow-list, raster-embedding policy, and title/description
expectations. PNG may declare positive dimensions and scale. Only `x-*`
extension fields are preserved; unnamespaced unknown fields fail validation.

## Evidence and safety boundary

On Unix, the reader opens the canonical workspace once and reads each component
descriptor-relatively with no-follow semantics. It rejects absolute paths, root
escapes, symbolic links, non-regular files, and symbolic-link parents. Other
hosts fail closed until an equivalent descriptor-relative reader is available.
It bounds sidecars to 1 MiB, native sources to 64 MiB, and portable exports to
16 MiB. It hashes the exact bytes then checks the corresponding SVG or PNG
evidence from those same bytes.

Its SVG parser rejects `DOCTYPE`, entity references, duplicate attributes, and
external resource references. It bounds event, element, attribute, and
accessible-text processing; checks the SVG root, `viewBox`, duplicate IDs,
text/font use, data-URI raster embeds, literal colors in presentation
attributes and inline style, and declared title or description. This is not a
CSS renderer.

The operation does not write files, start Affinity, parse native Affinity
documents, contact a network service, upload assets, read unselected
workspaces, or expose absolute paths in its inspection result. It is a local
read-only verifier, not a privileged security boundary against a hostile
same-user filesystem mutator.

## Diagnostic families

| Codes | Meaning |
|---|---|
| `JACQUES-AFF-001`–`004` | YAML, v1 structure, semantic IDs/relationships, or digest declarations are invalid. |
| `JACQUES-AFF-101` | A selected, source, or export path is not a contained relative path. |
| `JACQUES-AFF-102` | A sidecar/source/export is missing, symbolic-linked, non-regular, or has an unsafe parent. |
| `JACQUES-AFF-103`–`104` | The declared opaque-source or export digest differs from observed bytes. |
| `JACQUES-AFF-105`–`113` | Portable SVG/PNG evidence does not meet its declared format, geometry, ID, font, raster, resource-reference, color, or accessibility policy. |
| `JACQUES-AFF-114` | A sidecar, source, or export exceeds a fixed bounded-intake limit. |

## Not implemented

The following specification work remains separate: Affinity document
automation or native-file parsing; `package`, `import`, `diff`, and `watch`;
asset writing; change-packet creation; provenance signing; review bundles;
cross-tool round trips; Penpot; Figma; and full design-tool conformance. The
CLI rejects the first four operations explicitly rather than implying support.
