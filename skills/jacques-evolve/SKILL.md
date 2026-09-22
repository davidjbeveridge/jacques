---
name: jacques-evolve
description: Evolve JACQUES primitives, shared components, contracts, versions, and consumer migrations across surfaces.
---

# Evolve UI system

Use for primitive or pattern creation, shared-component changes, component
promotion, cross-surface contracts, upstream contribution, API versioning, or
consumer migration.

Inspect ownership, consumer relationships, adapter capabilities, existing
contracts, compatibility rules, and repository topology before changing a
shared abstraction. Promote only when repeated needs and stable semantics
justify it; retain application-local work when the abstraction is premature.

Define the canonical contract, compatibility and migration path, affected
surfaces, version implications, generated-artifact boundaries, and conformance
evidence. Use available deterministic `jacques` validation, registry, lock, and
check commands to prove what the current toolchain can prove. Hand local
implementation to `jacques-implement` and independent compatibility review
to `jacques-review`.

Do not mutate downstream consumers, synchronize repositories, or claim adapter
support without explicit authority and conformance evidence. A local proposal
or generated diff is not a coordinated release.
