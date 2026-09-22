# ADR 0072: authoritative JACQUES source integrity

## Status

Accepted.

## Decision

`docs/JACQUES-SPEC.md` is an immutable user-supplied authority. The foundation
gate reads it as raw bytes and compares its byte length and lowercase SHA-256
against exactly one checked-in record in `docs/SOURCE-RECONCILIATION.md`.
The validator parses the two metadata lines strictly: each must occur once,
with no alternate spelling, digest prefix, case, or line-ending
normalization.

The gate runs both `node scripts/validate-source-integrity.mjs` and its
mutation corpus, `node scripts/test-source-integrity.mjs`. Both routes are
read-only and return bounded validation results; neither prints or modifies
source text.

## Consequences

The imported specification cannot be accidentally edited, silently normalized,
or replaced while implementation work proceeds. A future intentional authority
change requires an explicit source replacement decision and a matching update
to the reconciliation record, tests, and release traceability—not an ordinary
implementation edit.
