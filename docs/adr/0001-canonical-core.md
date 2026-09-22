# ADR 0001: A pure, deterministic Rust core is the JACQUES authority

## Status

Accepted.

## Context

JACQUES has multiple user and integration surfaces: CLI, MCP, Presentation Studio,
agent skills, CI, design-source bridges, and framework/native adapters. If any
surface reimplements parsing, validation, normalization, change planning, or
generation decisions, users receive inconsistent results and cannot trust
review evidence.

## Decision

The Rust core owns parsing, source locations, normalization, inheritance and
token resolution, deterministic validation, diagnostics, changeset planning,
artifact manifests, and evidence assembly.

The core is pure. It has no filesystem, process, network, clock, environment,
or agent access. Runtime code implements explicit ports for file access,
locking, atomic writes, subprocesses, and local daemon communication. CLI, MCP,
Studio, skills, and adapters are thin clients of the same operations.

Mutation follows plan/apply. A plan contains scope, preconditions, hashes,
diagnostics, files, and evidence. Apply verifies the plan against current
state, locks the target, writes atomically, and reports idempotence.

## Consequences

- Core tests are fast, deterministic, and portable.
- Studio cannot become a competing rule engine.
- MCP is constrained to typed JACQUES operations rather than generic shell access.
- Adapters project canonical IR rather than extending core semantics ad hoc.
- Runtime traits and error boundaries must be designed before persistent or
  networked features are added.
