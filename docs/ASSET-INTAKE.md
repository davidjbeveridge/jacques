# Read-only generic asset intake

JACQUES has a bounded first-party intake slice for explicitly selected SVG and
PDF assets. It is local and read-only:

```text
jacques design inspect asset --workspace <dir> --descriptor <repo-relative> [--json]
jacques design validate asset --workspace <dir> --descriptor <repo-relative> [--json]
```

The nested `jacques design asset inspect|validate` spelling is also accepted. Both
`--workspace` and `--descriptor` are required; the current directory is never
used as an implicit workspace.

## Descriptor

The descriptor is a closed, versioned YAML document (`schemaVersion: "1"`,
`kind: jacques-asset-intake`) with an ASCII-safe `id`, root
`provenance: author-declared`, and one declared asset:

```yaml
schemaVersion: "1"
kind: jacques-asset-intake
id: primary-logo
provenance: author-declared
asset:
  path: assets/primary-logo.svg
  format: svg
  sha256: sha256:<64 lowercase hexadecimal characters>
```

Paths are strict repository-relative ASCII paths. They are resolved from the
workspace root through a pinned descriptor-relative, no-follow workspace
handle; descriptor and asset reads are bounded (256 KiB and 16 MiB
respectively) and do not follow symbolic links. The digest of the exact descriptor bytes is emitted
only in a successful inspection result; it is result metadata, not a trust
anchor or a self-referential field in the descriptor.

## Inspection limits

SVG inspection accepts only a bounded static subset with exact SVG namespace,
safe local IDs, and no executable, external, navigation, text, style, or
animation features. `static-subset-validated` means only that this subset was
checked. It is not a sanitizer and does not claim that an SVG is
browser-safe or renderable.

PDF inspection checks only the exact PDF header and a bounded EOF marker. PDF
active content is not assessed; successful PDF results use
`contentSecurity: unassessed`.

Invalid results contain fixed diagnostics and omit descriptor, asset, digest,
metadata, and provenance evidence. The command never discovers files, reads a
manifest or registry, contacts a network service, or writes a repository.
This slice is not a generic MCP adapter, design-tool importer, sanitizer,
renderer, license evaluator, or production-release gate.
