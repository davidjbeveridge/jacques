# ADR 0008: UI change packets begin as standalone authored declarations

## Status

Accepted for provisional internal use. This establishes a deterministic
authored-contract slice; it does not produce plans, approval evidence, review
bundles, or implementation results.

## Context

Section 6.6 defines a UI change packet as the description of a feature or flow
change. It includes outcome, audience, problem, hierarchy, content, flow,
states, interactions, responsive and accessibility behavior, data/state
requirements, components, presentation, surfaces, risks, acceptance criteria,
and approval status. Sections 25, 37–38, 45, and 47–50 give the related
workflow, semantic-API, overflow, responsive, accessibility, state-ownership,
and async rules.

JACQUES does not yet have a packet repository protocol, workspace component
resolver, presentation-variable resolver, plan generator, adapter, fixture
host, review bundle, or approval service. The initial contract must therefore
validate authored relationships without implying those systems ran.

## Decision

- `jacques-ui-change-packet` version `1.0` is a standalone YAML artifact with a
  checked-in Draft 2020-12 schema and typed Rust model.
- Its workflow stage uses the exact Section-25 sequence vocabulary. Approval
  status is authored metadata; `approved` does not authorize a write, a
  baseline change, implementation, or release. `complete` requires `approved`.
- Information hierarchy links declared semantic content requirements. Flow
  steps link declared interactions and states, must match their interaction
  transitions exactly, and form one ordered reachable path from `startState`.
- Data requirements use the Section-49 state/data kind and ownership taxonomy.
  The validator checks kind/owner coherence but does not prove runtime
  ownership.
- Fixtures declare affected surface, narrow/wide coverage, state coverage, and
  the full dynamic-text stress catalog. This is a coverage declaration, not
  evidence that a fixture host, renderer, screen reader, or overflow detector
  executed.
- Presentation changes name semantic variable IDs and a requested disposition;
  they cannot contain raw values, CSS, DOM selectors, paths, or patch
  instructions. Root extension metadata is closed and descriptive.
- `jacques change inspect <path>` and `jacques change validate <path>` read one
  explicit packet. They do not discover a workspace, write a packet, apply a
  plan, resolve a component or registry, invoke a skill, or produce review
  evidence.

## Consequences

- Agents and humans can exchange one deterministic authored packet now without
  pretending that later workflow stages completed.
- Packet storage/discovery, safe mutation, component and registry resolution,
  change impact, review bundles, approval provenance, runnable fixtures,
  visual/accessibility evidence, adapter conformance, and release gating remain
  separate deliverables.
- Future fields or extension expansion require an explicit schema/model policy
  revision rather than an untyped route around semantic and ownership rules.
