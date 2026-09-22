# ADR 0037: Authored component-registry foundation

## Status

Accepted as a bounded Phase-10 foundation slice.

## Decision

JACQUES defines `jacques-component-registry` v1 as a canonical, versioned YAML index
of known component contracts. Each entry records its repository-relative
contract path and version, lifecycle status, ownership, layer, consumer version
requirements, and semantic impact roots. The Rust core validates structure and
deterministic semantics; the CLI exposes read-only `jacques component registry
inspect|validate` routes.

When a caller explicitly supplies contract content in memory, the validator
checks entry identity, version, ownership, layer, and deprecation consistency.
The validator never opens declared paths, crawls source, accesses external
repositories, promotes components, or mutates a registry. Promotion,
compatibility analysis, contribution, and repository discovery remain later
Phase-10/11 work.

## Consequences

The registry can become the stable input to future promotion and consumer
impact workflows without making those workflows implicit. A checked-in schema,
fixture, negative tests, and CLI route provide deterministic evidence for this
slice only; they do not satisfy the Component promotion release gate.
