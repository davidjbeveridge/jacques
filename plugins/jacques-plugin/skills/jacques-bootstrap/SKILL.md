---
name: jacques-bootstrap
description: Adopt or audit JACQUES in a repository, including manifest, harness, and migration planning work.
---

# Bootstrap UI system

For explicit Webflow work, read [Webflow mode](../jacques/references/webflow-mode.md).
Use the site's instructions, existing design system and affected native resources
as the baseline. Record reusable site conventions when setup is requested; do not
invent a local manifest or adapter just to satisfy repository-oriented steps.

Use for new JACQUES adoption, an existing-repository audit, manifest setup,
harness integration, initial design-system setup, or migration planning.

Inspect current instructions, skills, MCP configuration, hooks, repository
commands, topology, surfaces, and the nearest design contracts before proposing
changes. Preserve existing instructions and tooling; JACQUES fits an existing
harness and must not require replacing it.

Use available read-only `jacques` inspection, validation, registry, lockfile, and
check commands to establish the baseline. Produce a bounded adoption or
migration plan that names required decisions, affected surfaces, reversible
steps, and validation evidence. Generate a patch when adoption or implementation is authorized in the session;
add missing pointers rather than overwriting existing guidance. Hand approved
design discovery to `jacques-design`, implementation planning to
`jacques-plan`, and an independent check to `jacques-review`.

Do not assert that a manifest, harness integration, or migration is complete
without deterministic validation. A generated proposal or dry-run is not a
persisted integration.
