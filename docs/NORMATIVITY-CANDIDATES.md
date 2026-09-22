# JACQUES implicit-normativity triage

## Status

Closed Phase-0 traceability evidence. The complete authoritative source is
available locally; this document records the classification protocol, not
source recovery.

The exact uppercase MUST and MUST NOT blocks are already tracked by the
machine-readable reconciled-block ledger. Section-75 acceptance criteria and
the section-76 production definition of done are already indexed in
[RELEASE-GATES.md](RELEASE-GATES.md).

The checked-in reviewed result is
[normativity-classifications.yaml](normativity-classifications.yaml). It binds
all 30 v1 candidates to the exact source revision: 14 independent
requirements, 5 linked restatements, 4 release gates, and 7 explanatory
statements. The 14 independent records are in `independentRequirements` in
[requirements.yaml](requirements.yaml); all remain planned unless their
ordinary acceptance evidence says otherwise.

## Purpose

The specification also uses lower-case must, required, never, cannot, “the
product is not complete until,” and imperative delivery language. Some are
independent obligations; others explain or restate a tracked requirement.

This inventory prevents both bad outcomes:

- silently excluding a binding commitment; and
- inventing duplicate requirements merely because a keyword appears.

It does not supersede JACQUES-SPEC.md, requirements.yaml, or RELEASE-GATES.md.

## Required classification pass

For every candidate block, record one disposition:

| Disposition | Meaning | Destination |
|---|---|---|
| Independent | A separately testable source obligation | requirements.yaml |
| Linked restatement | Same obligation stated elsewhere | existing ledger ID(s) |
| Release gate | Completion predicate rather than a component-level contract | RELEASE-GATES.md |
| Explanatory | Rationale, example, or nonbinding guidance | recorded rationale only |

Each outcome is source-bound by exact line range, whitespace-normalized and
raw block digests, the complete-source byte length, and complete-source digest.
The validator rejects missing, duplicate, orphaned, relocated, or drifted
classifications and unresolved requirement or release-gate references.

The deterministic inventory intentionally excludes a block already owned by
the uppercase-MUST ledger, plus YAML frontmatter and fenced examples. Its v1
triggers are lower- or title-case `must`, `required`, `never`, `cannot`, `not
complete until`, and `Definition of done`. It is a bounded review queue, never
an automatic requirement generator.

Run the source-bound check with:

    cargo run -p jacques-cli -- requirements candidates validate \
      docs/JACQUES-SPEC.md docs/requirements.yaml docs/RELEASE-GATES.md \
      docs/normativity-classifications.yaml

## Triage order

1. Source-of-truth, canonical-artifact, write-safety, and production-exclusion
   language.
2. Repository topology, daemon, MCP, and agent authorization language.
3. Contract, adapter, and cross-platform parity language.
4. Application-policy, state, accessibility, content, and financial-overlay
   language.
5. Validation, CI, quality, security, observability, performance, versioning,
   and distribution language.
6. Delivery phases, acceptance criteria, production definition of done, and
   final governing principles.

## Current guardrails

- Never change JACQUES-SPEC.md solely to make a scanner easier to use.
- Do not auto-promote a token match to a requirement ID.
- Do not create duplicate IDs for an explicit restatement.
- Do not call source traceability complete if this classification ledger drifts
  or becomes incomplete.
- Do not use this inventory to weaken a release gate.
