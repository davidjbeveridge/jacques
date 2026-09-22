# ADR 0035: Read-only local screenshot intake

## Status

Accepted for a narrow Phase-9 foundation.

## Decision

JACQUES adds a versioned repository-relative screenshot descriptor and the
read-only routes `jacques design inspect|validate screenshot --workspace <dir>
--descriptor <repository-relative-path>`. The descriptor names one local PNG
or JPEG, its expected SHA-256 digest and dimensions, and authored local
provenance. On Unix, both files are read through no-follow descriptors with
fixed bounds. Inspection extracts only container format and dimensions.

## Consequences

This establishes deterministic, local byte/provenance intake. It does not
establish a screenshot as a canonical design source or make a visual claim.
There is no screenshot discovery, capture, OCR, EXIF inspection, pixel decode,
comparison/diff, browser automation, upload, review packet, mutation, or
cross-tool round trip. Those capabilities need separate policy and conformance
work.
