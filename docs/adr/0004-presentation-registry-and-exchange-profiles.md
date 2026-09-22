# ADR 0004: The presentation registry is canonical; DESIGN.md and DTCG are exchange profiles

## Status

Accepted for provisional internal use. The representation remains subject to
Phase-0 normativity classification before public-contract freezing.

## Context

JACQUES needs exact, semantic presentation values with modes, capability mappings,
constraints, provenance, and editability. `DESIGN.md` is deliberately a broad
human and agent design constitution, while the Design Tokens Community Group
(DTCG) format is deliberately an exchange format for design tokens. Neither
alone represents JACQUES component behavior, accessibility, repository scope, or
review evidence.

Google Stitch's `DESIGN.md` format and DTCG are useful interoperability
targets, but both evolve independently. JACQUES must remain usable without a paid
Figma API, a Stitch service, or any proprietary agent harness.

## Decision

The local, versioned JACQUES presentation registry is the canonical exact-value
authority. It is semantic: a variable has a stable intent-oriented identifier,
type, values by mode, constraints, editability, and optional projection rules.
Platform-specific source syntax is a projection, never the only representation
of a shared decision.

JACQUES will expose three distinct, explicit exchange profiles:

1. **Strict Stitch-compatible DESIGN.md** emits only the compatible core and
   does not claim to preserve JACQUES-only semantics in that output.
2. **Extended JACQUES DESIGN.md** retains a Stitch-compatible core where possible
   and puts JACQUES data under `x-jacques`; foreign keys and untouched Markdown remain
   preserved.
3. **DTCG 2025.10** is a token-only projection using standard token fields and
   aliases. JACQUES-only information may be represented under
   `$extensions["dev.jacques"]` only when that profile explicitly allows it.

The initial portable DTCG profile does not use a JACQUES extension. Even when it
can emit every selected token value, it deliberately omits JACQUES
`schemaVersion`, `kind`, registry `id` and `version`, `defaultMode`, and the
selected mode identifier. It therefore reports **lossy** with one precise loss
record per omission; it must never call that result lossless.

Every export and import reports one of: lossless, lossy with a precise loss
report, manual, or unavailable. An adapter may not silently flatten aliases,
discard modes, coerce CSS-only syntax, or treat a token export as a substitute
for component, accessibility, interaction, or evidence contracts.

The engine does not invoke external design-tool CLIs or hosted APIs to validate
these profiles. Fixtures and pinned compatibility tests are the authority for
the supported subset.

The pure Rust core invokes the checked-in JSON Schema for structural validation
and then applies semantic resolution. Meta-schema and core/schema conformance
fixtures protect that contract in tests. CLI, Studio, MCP, and adapters all
therefore receive one deterministic diagnostic model without an external
design-tool or hosted schema engine. The schema may not impose a structural
rule that those conformance fixtures do not also exercise through the core.

## Consequences

- Registry resolution can remain pure, deterministic, and independent of a
  specific editor or framework.
- `DESIGN.md` remains an accessible entry point without becoming an overloaded
  canonical database.
- JACQUES can interoperate with Stitch and token tooling while making loss and
  unsupported semantics visible.
- A later interop implementation must add strict/extended/DTCG golden fixtures,
  foreign-content round trips, alias-cycle tests, and loss-report fixtures
  before declaring compatibility complete.

## References

- <https://github.com/google-labs-code/design.md/blob/main/docs/spec.md>
- <https://www.designtokens.org/TR/2025.10/format/>
