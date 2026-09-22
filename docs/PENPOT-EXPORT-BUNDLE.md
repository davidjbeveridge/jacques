# Penpot export bundle intake

This document defines the narrow, local Penpot export bundle foundation. It is
an intake contract, not full Penpot integration.

## Bundle shape

A bundle is selected explicitly by a repository-relative YAML sidecar:

```yaml
schemaVersion: 1
kind: jacques-penpot-export-bundle
source:
  file: ../../sources/penpot-export.json
  application: penpot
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

The source export is semantically opaque at this stage: JACQUES checks only bounded
JSON syntax and optional provenance digest, not Penpot's internal project
model. Portable exports are bounded and checked locally: paths must remain
inside the selected workspace, regular files are required, and declared
digests are verified. Portable-export digests are required.
SVG, PNG, and PDF exports are supported as portable evidence; project, page,
node, and provider extension identifiers are redacted from inspection output.

## Canonical commands

The intended command forms are:

```text
jacques design inspect penpot --workspace <dir> --bundle <path> [--json]
jacques design validate penpot --workspace <dir> --bundle <path> [--json]
```

The earlier nested `jacques design penpot inspect|validate` forms remain accepted
as compatibility aliases.

These commands are read-only. They do not call Penpot APIs, access the network,
launch Penpot, discover files, or write to the repository. Import, export,
diff, watch, and controlled write workflows remain future work.

The fixture at `fixtures/penpot-export/` is deterministic test evidence only;
it does not claim live Penpot compatibility or a complete round trip.
