# ADR 0039: Read-only local HTML capture intake

## Status

Accepted for a narrow Phase-9 foundation.

## Decision

JACQUES adds a versioned repository-relative HTML descriptor and the read-only
routes `jacques design inspect|validate html --workspace <dir> --descriptor
<repository-relative-path>`. It names one local UTF-8 `text/html` file and its
expected SHA-256 digest. On Unix, descriptor and capture are opened through
no-follow handles with fixed byte limits. Inspection returns a value-free,
bounded lexical structural projection and warning codes.

## Consequences

This establishes deterministic local capture metadata, not browser or DOM
conformance. JACQUES neither executes, renders, fetches, sanitizes, searches,
uploads, nor exposes raw HTML, URLs, form values, titles, or extensions. It
does not establish accessibility, visual, interaction, security, or design
source conformance.
