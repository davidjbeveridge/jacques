# ADR 0032: Rendered interface-intuition evidence gate

## Status

Accepted for a bounded audit-only rendered-evidence slice.

## Decision

`fixtures/presentation-studio-intuition-audit/` declares one safe target: the
explicit, nonpersistent Presentation Studio `#jacques-demo=1` fixture. It has no
repository, daemon, network, or host-scan authority.

`schemas/jacques-interface-intuition-evidence.schema.json` defines the persisted
evidence shape and `scripts/validate-interface-intuition-evidence.mjs` verifies
complete evidence deterministically. A passing record requires a true cold
visual-pass artifact, all five journey gates (Discover, Understand, Act,
Recover, and Confirm), and a report with the required evidence headings,
including post-journey semantic and accessibility checks. Observed gates must
reference captured evidence. Cold visual-pass artifacts and later behavioral,
semantic, or accessibility artifacts have separate collections and globally
unique IDs; later observations cannot be relabeled as cold evidence.
untested and blocked gates remain explicit rather than being inferred.

The checked-in Studio evidence contains one bounded, local cold pass and
rendered interaction observations, with non-sensitive screenshot artifacts and
a report. The verifier validates the record and its referenced artifacts. A
separate synthetic validator fixture remains `pending` and must fail clearly,
proving that an incomplete record cannot pass. The committed template is not a
completed report, and this evidence gate itself grants no Studio-remediation
authority.

## Consequences

This records a bounded audit result and deterministic evidence validation, not
a full automated browser suite, accessibility conformance claim, host
inspection, screenshot-capture tool, or remediation authority. The evidence is
limited to the declared local demo, viewports, and reversible interactions; the
report's explicit coverage limits remain authoritative. Future audit runs must
retain only non-sensitive local artifacts and run the verifier against their
completed evidence directory.
