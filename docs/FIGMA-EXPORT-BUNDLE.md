# Figma export-bundle intake

This document defines the narrow, local Figma export-bundle foundation. It is
an optional intake contract, not full Figma integration. A working JACQUES workflow
never requires a Figma seat, token, API, MCP server, or hosted service.

## Bundle shape

A bundle is selected explicitly by a repository-relative YAML sidecar:

```yaml
schemaVersion: 1
kind: jacques-figma-export-bundle
source:
  file: ../../sources/figma-export.json
  application: figma
  projectId: project.redacted
assets:
  - id: brand.logo.primary
    sourceName: Primary Logo
    semanticRole: brand-mark
    exports:
      - format: svg
        path: ../../exports/svg/logo-primary.svg
        digest: sha256:<lowercase-hex>
        viewBox: "0 0 24 24"
        accessibility:
          title: Brand logo
        provenance:
          pageId: page.redacted
          nodeId: node.redacted
```

The saved JSON export is semantically opaque in v1: JACQUES checks bounded JSON
syntax and an optional provenance digest, not Figma's internal document model.
Native `.fig` files, URLs, Figma API responses, and live connections are not
accepted inputs. Declared SVG, PNG, and PDF exports are checked locally: paths
must remain inside the selected workspace, regular files are required, and
declared digests are verified. Export digests are required. Upstream project,
page, node, provenance, and extension values are redacted from inspection
output.

## Canonical commands

```text
jacques design inspect figma --workspace <dir> --bundle <path> [--json]
jacques design validate figma --workspace <dir> --bundle <path> [--json]
```

The nested `jacques design figma inspect|validate` forms remain compatibility
aliases.

These commands are read-only. They do not contact Figma, access the network,
launch Figma, open a browser, discover files, or write to the repository.
Package, import, diff, watch, controlled-write, loss-report, and round-trip
workflows remain future work.

`fixtures/figma-export/` is deterministic test evidence only. It does not
claim live Figma compatibility, an MCP integration, or a complete round trip.
