# ADR 0002: Workspace manifests and operation envelopes are versioned contracts

## Status

Accepted for provisional internal use. The exact source is reconciled;
public-contract freezing remains blocked by Phase-0 normativity and
release-evidence classification.

## Context

JACQUES must work across multiple repository topologies and user surfaces without
discovering hidden mutable state or letting each host invent its own response
shape. A command-line result, Studio view, MCP response, CI annotation, and
skill report need one explicit workspace boundary and one exchange contract.

## Decision

`jacques.yaml` is the workspace discovery document. It declares identity,
repository role/topology, DESIGN.md entry points, policy, surfaces, generated
roots, and declarative validation metadata. The checked-in Draft 2020-12 JSON
Schema is a structural exchange contract; the typed Rust model and pure core are
the validation authority. Core checks path safety, root conflicts, generated
root ownership, semantic-version requirements, extension handling, and
secret-like fields. Consumers that need a conformance verdict use `jacques validate`,
not the JSON Schema alone.

Only documented keys and `x-<vendor>` extensions are accepted. Vendor
extensions survive typed parsing and serialization. Ordinary unknown keys are
errors. Validation commands are structured `argv` metadata and are not executed
by the core. Every generated root names the declared surface that contains it as
its `owner`.

Every host result uses `OperationEnvelope`: schema version, operation, outcome,
diagnostics, optional changeset, artifacts, and evidence. The envelope has
stable ordering and explicit outcome/changeset invariants. The first CLI JSON
output is a projection of this contract, rather than a separate ad-hoc format.

The runtime discovers only the nearest ancestor manifest. It does not read
manifest-declared files until the manifest is fully valid, and canonicalizes
each declared entry point before refusing anything outside the canonical
workspace root. This initial local foundation checks the resolved path before
reading; descriptor-based, race-resistant path authorization is a later
hardening requirement and is not yet claimed as an adversarial filesystem
boundary.

## Consequences

- CLI, future MCP, Studio, CI, and skills have a common deterministic exchange
  shape.
- Invalid manifests cannot expand filesystem read scope through malformed
  design-entry paths.
- The schema is structurally testable offline; semantic rules stay in the pure
  Rust core until a canonical schema can express them safely.
- Later migration, lockfile, plan/apply, registry, and adapter work builds on
  explicit versions rather than implicit configuration.
- This does not yet establish a frozen public schema or a full normalization,
  migration, apply, SARIF, or adapter contract.
