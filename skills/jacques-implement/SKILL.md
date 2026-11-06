---
name: jacques-implement
description: Implement an approved JACQUES interface change with declared contracts, fixtures, responsive behavior, and tests.
---

# Implement UI change

For explicit Webflow work, read [Webflow mode](../jacques/references/webflow-mode.md)
and the topic references needed for the change. The authorized implementation
target may be a Webflow site rather than a repository. Execute supported MCP/API
mutations, preserving native editability, shared styles and content bindings.
Use proportional evidence; do not substitute a local mockup for a requested site
change or fabricate a Webflow adapter for deterministic local checks.

Use for approved feature implementation: content mapping, component
composition, state, fixtures, tests, presentation-variable use, and responsive
behavior.

Confirm the authorized scope, target surfaces, approved change packet or plan,
and repository contracts before editing. Use declared presentation variables
and contracts; do not expose raw application values as user-facing interface
values or directly edit generated presentation files. Keep ownership and state
boundaries explicit, including loading, empty, error, stale, and recovery
states where applicable.

Run the smallest relevant deterministic `jacques` and repository checks during the
change, then the required integration checks before handoff. Report exactly
what persisted, what only previewed, the evidence, and untested platforms or
states. Hand cross-surface or shared-contract needs to `jacques-evolve` and
independent evaluation to `jacques-review`.

Implementation authority is limited to the user-approved repository scope. Do
not deploy, publish, alter live settings, or extend the change to consumers
without explicit authorization.
