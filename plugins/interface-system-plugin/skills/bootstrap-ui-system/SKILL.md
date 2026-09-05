---
name: bootstrap-ui-system
description: Adopt or audit UIS in a repository, including manifest, harness, and migration planning work.
---

# Bootstrap UI system

Use for new UIS adoption, an existing-repository audit, manifest setup,
harness integration, initial design-system setup, or migration planning.

Inspect current instructions, skills, MCP configuration, hooks, repository
commands, topology, surfaces, and the nearest design contracts before proposing
changes. Preserve existing instructions and tooling; UIS fits an existing
harness and must not require replacing it.

Use available read-only `uis` inspection, validation, registry, lockfile, and
check commands to establish the baseline. Produce a bounded adoption or
migration plan that names required decisions, affected surfaces, reversible
steps, and validation evidence. Generate a patch when adoption or implementation is authorized in the session;
add missing pointers rather than overwriting existing guidance. Hand approved
design discovery to `design-ui-change`, implementation planning to
`plan-ui-change`, and an independent check to `review-ui-change`.

Do not assert that a manifest, harness integration, or migration is complete
without deterministic validation. A generated proposal or dry-run is not a
persisted integration.
