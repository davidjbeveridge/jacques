# Offline vendor-neutral context packet

A `jacques-context-packet` v1 is one explicit, local, digest-bound reference list
for giving a design or coding assistant approved JACQUES context. It is not a
vendor integration, export archive, prompt, or source-of-truth replacement.

## Packet shape

```yaml
schemaVersion: "1"
kind: jacques-context-packet
id: local-ui-context
consumers:
  - stitch
  - claude
  - codex
  - cursor
  - github-copilot
materials:
  - id: design-constitution
    path: DESIGN.md
    sha256: sha256:<lowercase-hex>
```

Each material is a unique, normalized repository-relative path with the digest
of the exact local bytes to be supplied by an approved higher-level workflow.
The packet itself does not read source into its output, infer nearby files, or
decide what an external product should do with a material. Consumer names are
restricted routing metadata, not proof that the named product is integrated or
compatible.

## Commands

```text
jacques design context inspect --workspace <dir> --packet <repository-relative-path> [--json]
jacques design context validate --workspace <dir> --packet <repository-relative-path> [--json]
```

The equivalent `jacques design inspect|validate context` forms are accepted as
aliases. Both require explicit `--workspace` and `--packet` selection.

The runtime reads only the selected YAML descriptor and its declared local
materials through the no-follow, read-only workspace boundary. It caps the
descriptor at 256 KiB, allows at most 32 materials, and caps each material at
8 MiB. It checks SHA-256 digests and emits only the descriptor digest, fixed
consumer names, counts, fixed limits, and diagnostics.

## Boundaries

This route never transmits content to Stitch, Claude, Codex, Cursor, GitHub
Copilot, or any other service. It does not call APIs or MCP servers, discover
files, use URLs or credentials, execute tools, render content, write a file,
or assert vendor compatibility. It does not make a review bundle, change
packet, or approval decision. Those are separate contracts and workflows.

`fixtures/context-packet/v1/` is deterministic contract evidence only. It is
not a live cross-agent exchange or a claim that an external tool has consumed
the packet.
