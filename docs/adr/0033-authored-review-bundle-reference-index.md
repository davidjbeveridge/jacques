# ADR 0033: Review bundles begin as authored reference indexes

## Status

Accepted for the bounded v1 foundation.

## Context

JACQUES specification sections 6.8 and 27 require a review bundle containing the
change packet, plan, diffs, screenshot pairs, reports, external-skill findings,
and a final verdict. Those materials may come from different tools and review
workflows.

## Decision

`jacques-review-bundle` v1 is a standalone YAML document. It indexes required
review material by safe repository-relative reference and descriptive metadata.
The deterministic kernel validates authored structure, normalized portable
repository-relative paths (including Windows-form rejection), unique
references, exactly one before/after screenshot per comparison, and exactly
one same-comparison visual diff for every declared screenshot pair. It
provides `jacques review inspect` and `jacques review validate`.

This boundary does not open referenced files, capture screenshots, generate
diffs, evaluate report truth, apply changes, or declare a review workflow
complete. The declared final verdict is reviewer metadata, not an attestation.

## Consequences

The format gives subsequent capture, diff, evidence, and human-review systems
a stable nonmutating handoff. Those systems remain separate release work and
must add their own evidence before any review bundle is treated as complete.
