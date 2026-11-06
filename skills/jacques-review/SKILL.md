---
name: jacques-review
description: Independently review a JACQUES interface change for architecture, usability, accessibility, visual, state, and compatibility evidence.
---

# Review UI change

For explicit Webflow work, read [Webflow mode](../jacques/references/webflow-mode.md).
Review the affected native resources and requested behavior using available
evidence. Reuse reliable mutation responses and existing observations; expand
checks only to resolve an actual uncertainty. The topic references are not a
requirement to audit the whole site, run checkout or repeat browser checks.

Use for architecture, content, accessibility, visual, responsive, state,
simplification, or compatibility review. Review the declared change scope,
resolved design contracts, target surfaces, and available evidence before
forming a verdict. Separate deterministic failures, observed behavior,
inference, and untested conditions.

Request or consume a standard review bundle when available: change packet and
plan, surface screenshots, state coverage, accessibility and overflow reports,
component and presentation diffs, and requested capabilities. Use available
`jacques` validation, registry, lockfile, and check commands; do not fabricate a
passing result when a command or surface is unavailable.

For novice-usability, interaction, recovery, or visual-first-impression work,
prefer `interface-intuition-audit` only when it is available and relevant. It
is audit-only and its cold visual pass precedes source inspection, followed by
naive interaction, recovery, state understanding, semantic/accessibility, and
source-aware review. Otherwise provide the first-party review with explicit
limits.

Return a structured or clear review: capabilities, verdict, severity, target,
evidence, recommendation, and conditions for re-review. Review does not grant
permission to edit, merge, deploy, or change live systems.
