# ADR 0007: Component contracts begin as standalone authored declarations

## Status

Accepted for provisional internal use. This establishes a contract-validation
vertical slice; it does not claim an implementation or promotion system.

## Context

Section 6.7 of the authoritative specification defines the fields a component
contract must describe. Sections 37–38 require narrow semantic APIs and
content/presentation separation. Section 45 requires explicit overflow policy
and the complete dynamic-text stress catalog. Sections 47–53 require declared
responsive, accessibility, state, fixture, and platform intent. Section 68
requires versioning and deprecation discipline.

The foundation already has a deterministic Rust kernel and local artifact
validation, but no framework adapters, fixture runner, registry-to-component
resolver, or promotion workflow. A first component artifact must therefore
capture authored claims without treating them as runtime evidence.

## Decision

- `jacques-component-contract` version `1.0` is an authored YAML artifact with a
  checked-in Draft 2020-12 schema and typed Rust model.
- The v1 contract covers the Section 6.7 field set plus a deliberately narrow
  content API, semantic variants and sizes, explicit state/event declarations,
  accessibility and responsive intent, platform behavior, consumed semantic
  presentation variables, declarative implementation/consumer records, and
  deprecation status.
- Dynamic-text slots choose an approved overflow policy. `truncate-lines`
  requires a positive `maxLines`; every other policy forbids that field.
- The union of fixture declarations must cover all twelve Section-45 stress
  modes, and every declared state must appear in a fixture. This proves only
  that coverage was declared, not that a renderer exercised it.
- Namespaced `x-*` data is constrained descriptive metadata (`note`, optional
  references, optional identifier tags). It may annotate provenance but cannot
  create arbitrary style, render-element, behavior, or content APIs.
- `jacques component validate <path>` and `jacques component inspect <path>` operate
  on one explicit authored file. They neither discover a workspace nor write,
  generate, link to a registry, or infer adapter conformance.

## Consequences

- The contract can be validated and inspected deterministically now without
  pretending that React, Vue, Solid, Svelte, React Native, SwiftUI, Compose,
  or another surface implements it.
- Component registration, safe repository reads, presentation-variable
  resolution, fixture execution, adapter conformance, impact analysis,
  consumer resolution, version migration, and the twelve-step promotion
  workflow remain separate work with their own evidence.
- Future extension expansion requires a schema and semantic-policy revision;
  it cannot silently become a back door for raw styles or rendering APIs.
