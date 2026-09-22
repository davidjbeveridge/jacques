# ADR 0041: Review evidence is a separate read-only material contract

## Decision

Keep `jacques-review-bundle` v1 an authored reference index. Add the distinct
`jacques-review-evidence` v1 descriptor only for a caller who explicitly selects a
workspace root and descriptor. The descriptor pins the bundle and every bundle
reference by normalized relative path and SHA-256. Resolution uses no-follow,
descriptor-relative reads, verifies the bundle and change packet with existing
core validators, and emits only sanitized metadata.

## Limits

The resolver does not crawl, mutate, fetch, render, parse arbitrary reports,
or assert visual/accessibility truth. A plain implementation plan has no
canonical semantic link to a change packet, so the v1 result reports only the
authored bundle reference plus exact bytes and states that limitation.
