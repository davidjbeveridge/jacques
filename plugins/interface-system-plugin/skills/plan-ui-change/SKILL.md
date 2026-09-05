---
name: plan-ui-change
description: Create repository-specific UIS implementation plans for an approved interface change.
---

# Plan UI change

Use for repository-specific implementation planning, component and state
mapping, surface and consumer impact, test planning, or migration planning.

Start from the approved request or change packet. Inspect the manifest,
resolved `DESIGN.md`, presentation registry, existing components, declared
surfaces and adapters, ownership boundaries, and consumer relationships. Use
available deterministic `uis` validation or inspection commands to capture the
current baseline.

Produce an executable plan that maps content, components, state ownership,
presentation variables, responsive behavior, tests, migrations, and affected
consumers. Mark uncertain contracts and decisions requiring human judgment.
Prefer existing contracts and components; route upstream/shared changes to
`evolve-ui-system`. Hand only an approved, bounded mutation plan to
`implement-ui-change`, with acceptance evidence and rollback or migration
conditions.

Planning is read-only by default. Do not modify implementation, generated
files, or consumer repositories merely because a plan identifies them.
