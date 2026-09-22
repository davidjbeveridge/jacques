# ADR 0003: Requirement traceability supports source-preserving bindings

## Status

Accepted. This supersedes the reconstruction-era marker-only decision.

## Context

JACQUES commitments span architecture, design contracts, adapters, safety,
interoperability, Studio, skills, and release work. A summary table can silently
lose clauses when the specification changes.

The complete specification was supplied as authoritative Markdown. It contains
no adjacent requirement markers, and adding them would modify the imported
source. The earlier marker-only contract could not validate that exact file.

## Decision

Requirements tooling supports two explicit coverage strategies:

1. **Adjacent markers** (the default): an authored Markdown source contains an
   immediately adjacent jacques:req marker for each uppercase MUST or MUST NOT
   block. The validator rejects unmarked blocks, bad markers, duplicates,
   orphan ledger entries, and hash drift.
2. **Reconciled blocks**: an immutable or externally maintained source is left
   byte-for-byte unchanged. Each ledger row declares coverage:
   reconciled-blocks, sourceStartLine, sourceEndLine, sourceHash, owner,
   status, and acceptance evidence. The validator extracts all uppercase
   MUST/MUST NOT blocks and requires exactly one ledger entry for each.

The reconciliation command deterministically produces neutral source-order IDs,
line ranges, hashes, headings, and source text for review. Neutral IDs prevent
false semantic classifications during initial import; owners and acceptance
references remain explicit in the checked-in ledger.

The completed Phase-0 follow-up adds a separate
`jacques-normativity-classifications` v1 ledger for bounded non-uppercase
candidates. It records the complete source byte length and digest, every
candidate range, normalized and raw block digest, disposition, rationale, and
resolved requirement or stable release-gate reference. Independently testable
candidates enter `independentRequirements` in `requirements.yaml`; linked and
release-gate candidates remain references rather than duplicate requirement
records. The validator deliberately excludes frontmatter, fenced examples, and
blocks already owned by the uppercase ledger. It never promotes a lexical match
without an authored reviewed disposition.

The scanner ignores YAML frontmatter and fenced examples. Hashes normalize
whitespace but detect wording changes. The imported source itself remains the
authority; the ledger can only bind and report on it.

## Consequences

- The authoritative spec can be checked without editorial mutation.
- A source edit fails the ledger until its changed ranges and hashes are
  deliberately reviewed.
- Marker-based documents remain strictly supported; no existing authored
  contract becomes permissive by default.
- Line ranges are an integrity binding, not a claimed permanent semantic ID.
  Future semantic taxonomy may replace neutral IDs only through an explicit
  migration that preserves traceability.
- Uppercase coverage does not silently classify all other imperative wording.
- The separate normativity triage now has source-bound reviewed coverage;
  classification is complete traceability evidence, not product implementation
  or production-completion evidence.
