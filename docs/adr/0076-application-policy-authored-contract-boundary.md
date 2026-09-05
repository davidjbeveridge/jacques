# ADR 0076: application-policy authored-contract boundary

## Status

Accepted for the bounded Phase-2 application-policy v1.1 contract slice.

## Context

The Phase-2 build plan requires executable policy checks for native-control
boundaries, semantic component APIs, content and presentation separation,
readable output, copy, density, icons, forms, overflow, visual and responsive
behavior, and accessibility. The canonical component contract and UI change
packet are the right place to record those obligations, but they are not a
substitute for inspecting an implementation or observing a rendered surface.

Without an explicit boundary, a passing contract validator could be
misreported as proof that a framework uses the permitted control, that CSS or
layout is correct, or that runtime behavior is accessible and state-safe.

## Decision

Add a versioned `applicationPolicy` section to the v1.1 component-contract and
UI-change-packet artifacts. Its vocabulary is closed and its relationships are
validated deterministically. It may establish authored obligations such as:

- the declared semantic role, control boundary, public API vocabulary, and
  content/presentation ownership;
- declared copy, icon, density, overflow, responsive, form, visual, and
  accessibility requirements; and
- cross-field references, required companion obligations, and coherent
  capability-profile declarations.

A successful v1.1 validation proves only that the canonical declaration is
well-formed, internally coherent, and within the accepted authored policy. It
does not prove source-policy compliance, rendered layout or overflow, CSS
output, actual native-control or framework API usage, color contrast, runtime
accessibility or state/data behavior, adapter conformance, or Presentation
Studio integration. Those are separate evidence classes. Missing evidence is
pending; it is never waived by a passing authored contract.

Version 1.0 remains valid and does not acquire an implicit policy. Version 1.1
requires the policy section and uses separate fixtures and deterministic
receipts, so existing canonical digests are not silently reinterpreted.

## Disposition

| Requirement | Phase-2 authored contract | Required later evidence |
| --- | --- | --- |
| SPEC-064 | Partial: declared strict/simple policy obligation | Source/import inspection |
| SPEC-065 | Partial: declared native-first boundary | Implementation inspection |
| SPEC-066 | Partial: declared private-headless boundary | Dependency/source inspection |
| SPEC-067 | Partial: closed semantic API vocabulary | Adapter/source conformance |
| SPEC-068 | Partial: semantic presentation/style obligations | Source and generated-output inspection |
| SPEC-069 | Partial: content/presentation ownership and references | Runtime/data mapping evidence |
| SPEC-070 | Partial: ordinary-copy and semantic-content obligations | Registry/runtime evidence |
| SPEC-071 | Partial: authored prohibition on essential CSS text | Generated CSS/source evidence |
| SPEC-072 | Partial: readable-output obligation declaration | Actual output and review evidence |
| SPEC-073 | Partial: authored control placement and density rules | Rendered layout evidence |
| SPEC-074 | Partial: form applicability and labeling/error obligations | Implemented form behavior |
| SPEC-075 | Partial: accessibility intent and companion obligations | Runtime accessibility evidence |
| SPEC-076 | Partial: state/async obligations where declared | Runtime state-transition evidence |
| SPEC-077 | Partial: promotion prerequisites and references | Promotion/impact/review evidence |
| SPEC-078 | Later: no authored-only claim is sufficient | Financial-data contract and runtime evidence |
| SPEC-079 | Later: no authored-only claim is sufficient | Implementation and cross-surface evidence |
| IMP-002 | Partial: density/overflow declarations | Rendered and interaction evidence |
| IMP-003 | Partial: form/error obligations | Implemented form and accessibility evidence |
| IMP-005 | Partial: semantic/icon obligations | Adapter output and runtime evidence |
| IMP-006 | Partial: visual/responsive obligations | Rendered visual evidence |
| IMP-007 | Partial: declared ownership and state obligations | Runtime/data ownership evidence |
| IMP-009 | Partial: authored data-ownership intent | Runtime and integration evidence |

The word “partial” is intentional: these rows remain open until their later
evidence class is satisfied. This ADR must not be used to mark the Phase-2
exit ledger complete by itself.

## Consequences

The v1.1 policy gives agents and deterministic tooling a precise, portable
contract boundary before any particular framework or screenshot exists. It
also makes overclaiming detectable: receipts can state exactly which authored
obligations passed and which implementation evidence is still absent.

The policy model will grow only through versioned contract changes. Source
scanners, adapter harnesses, rendered checks, runtime accessibility/state/data
tests, Studio workflows, and release evidence remain separate work in the
later Phase-2/Phase-3 slices and must not be smuggled into this validator as
boolean declarations.
