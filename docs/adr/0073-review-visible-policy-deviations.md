# ADR 0073: review-visible strict-simple policy deviations

## Status

Accepted for the bounded Phase-1 contract.

## Context

JACQUES specification section 34 makes `strict-simple` the first-party default
architecture policy. It permits a project to declare a documented deviation,
but requires that deviation to be visible in both the workspace manifest and
review output. The specification intentionally does not prescribe a field
name, waiver workflow, expiry system, or review-output protocol.

The existing review bundle v1 is an authored reference index; the separate
review-evidence descriptor resolves exactly the material named by that index.
It must not start reading an undeclared ambient manifest merely to infer policy
state.

## Decision

`policy.deviations` is an optional, independently versioned
`jacques-policy-deviations/v1` child of a JACQUES-profile workspace manifest. It names
the `strict-simple` policy and contains one or more items with a stable ID, one
of the eighteen section-34 rule IDs, nonempty unique declared surface IDs, and
a trimmed reason of at most 1,000 Unicode characters.

A policy-aware review bundle uses `schemaVersion: "1.1"`. It must include the
fixed `workspaceManifest` reference `{ id: workspace-manifest, path:
jacques.yaml }` and an identical policy-deviation collection. That fixed
reference is a normal authored review material, so a review-evidence descriptor
must content-bind it with SHA-256. The runtime opens all named material through
the existing no-follow workspace boundary, validates the manifest, compares
the collections after lexical normalization of item IDs and surface IDs, and
returns a sanitized `jacques-review-evidence-resolution/v2` projection only when
they match exactly.

Review bundle and evidence v1 remain byte-compatible and resolve only their
declared materials. They do not inspect an ambient `jacques.yaml` and cannot
produce policy-deviation review output.

## Consequences

The contract creates an explicit, digest-bound visibility path without
inventing policy approval, ownership, expiry, status, path-level waiver,
dependency scanning, source enforcement, or presentation-resolution behavior.
Those capabilities require their own versioned contracts and evidence. A v1.1
review bundle is required whenever a review must make a declared policy
deviation visible.
