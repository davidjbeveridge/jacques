---
name: jacques-plan
description: Create repository-specific JACQUES implementation plans for an approved interface change.
---

# Plan UI change

For explicit Webflow work, read [Webflow mode](../jacques/references/webflow-mode.md).
Map the bounded change to actual site resource IDs and available MCP/API operations.
Include shared dependencies, content ownership and publication scope only where
they affect the change. A small repair does not require a new planning artifact.

Use for repository-specific implementation planning, component and state
mapping, surface and consumer impact, test planning, or migration planning.

Start from the approved request or change packet. Inspect the manifest,
resolved `DESIGN.md`, presentation registry, existing components, declared
surfaces and adapters, ownership boundaries, and consumer relationships. Use
available deterministic `jacques` validation or inspection commands to capture the
current baseline.

Produce an executable plan that maps content, components, state ownership,
presentation variables, responsive behavior, tests, migrations, and affected
consumers. Mark uncertain contracts and decisions requiring human judgment.
Prefer existing contracts and components; route upstream/shared changes to
`jacques-evolve`. Hand only an approved, bounded mutation plan to
`jacques-implement`, with acceptance evidence and rollback or migration
conditions.

Planning is read-only by default. Do not modify implementation, generated
files, or consumer repositories merely because a plan identifies them.
