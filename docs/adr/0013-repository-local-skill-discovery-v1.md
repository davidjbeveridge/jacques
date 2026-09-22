# ADR 0013: Repository-local skill discovery v1

## Status

Accepted for the bounded foundation.

## Decision

`jacques.yaml` may declare `skills.bindings`, mapping a dotted capability to
ordered `prefer` and `fallback` skill names. JACQUES discovers only direct children
of the workspace-root `skills/` directory that contain `SKILL.md`. An optional
`jacques-skill.yaml` beside that Markdown file describes capabilities, artifacts,
ordering, mutation behavior, hosts, and a fallback.

Descriptors are optional. A descriptor-less `SKILL.md` remains a usable local
skill identified by its directory name and first H1.

`jacques skills discover` and `jacques skills resolve` are inspection-only. The
repository-local foundation resolves an explicit local selection, then manifest
`prefer`/`fallback` candidates, then a matching local descriptor capability.
The external-provider extension accepts only an explicitly supplied,
content-addressed catalog: both the `SKILL.md` and `jacques-skill.yaml` must match
their declared SHA-256 digests before the entry can be considered.

The complete resolver precedence is: explicit user-selected skill, repository
binding, workspace catalog provider, user catalog provider, bundled catalog
provider, then fallback catalog provider. Entries within a catalog source keep
their declared order. A user, bundled, or fallback provider is never inferred
from its source label; it must appear in the explicit catalog.

## Safety and compatibility

- No absolute path is persisted in a manifest, descriptor, or discovery result.
- No home directory, environment variable, host installation, network source,
  executable, or arbitrary directory is inspected. The catalog is not a
  permission to scan any of those locations.
- Repository-local paths are canonicalized under the workspace root. External
  catalog paths are instead read through a no-follow descriptor-relative root
  at the caller-named catalog parent; escaping links fail closed in either
  route. The external catalog route is currently Unix-only; unsupported hosts
  refuse it rather than use a weaker path mechanism.
- This slice implements the catalog-backed precedence in section 26. It does
  not implement implicit host or user-installation discovery.

## Consequences

This delivers deterministic bindings without implying that external skills are
installed, trusted, or executable. Discovery and resolution do not execute a
skill, follow its instructions, or grant write authority. Host installation
discovery, bundled distribution, host integration, skill execution, and
mutation authorization remain separate Phase-3 work.

The bundled JACQUES authoring inventory has one canonical orchestration skill:
`jacques`. A legacy or host-local document with another name does not
become a second default merely because it is present on disk. The foundation
validates the seven canonical descriptor identities and their declared Codex
host support, scans checked-in descriptors for a duplicate
`workflow.jacques` authority claim, and rejects noncanonical skill
text that presents itself as the default entry point. Repository-local provider
selection remains an inspection-only operation.
