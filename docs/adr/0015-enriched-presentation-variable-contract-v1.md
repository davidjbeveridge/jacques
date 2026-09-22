# ADR 0015: Enriched presentation variables are bounded metadata, not source code

## Status

Accepted for the current v1 registry slice.

## Decision

The original v1 `type`/`values` registry shape remains valid. A variable that
opts into enriched metadata must provide a complete semantic identity:
domain, label, description, canonical kind, ownership, development
editability, allowed scopes, and allowed modes. Legacy `editable` is retained
only as a compatibility spelling and cannot conflict with `editableInDev`.

The core accepts only a finite schema-backed constraint vocabulary: minimum,
maximum, step, unit, enum values, approved references, mode restrictions,
profile restrictions, and opaque-hex contrast relationships. It evaluates the
numeric, enum, reference, unit, and opaque color-contrast subset after normal
mode/alias resolution. Unsupported values or shapes are rejected; they are not
treated as arbitrary style instructions.

Recipes are closed identifiers for preimplemented behavior:
`panel-separation`, `toolbar-compact-mode`, `field-label-placement`,
`navigation-compact-mode`, and `table-narrow-strategy`. Their values are
closed too. No registry field carries CSS, JSX, a script, or an executable
template.

`resolve_presentation_mode` remains the compatible raw mode resolver.
`resolve_presentation_context` adds explicit scope/profile selection checks;
it does not invent profile-specific values.

## Consequences

- Studio and adapters have typed inspection metadata without becoming a
  permissive configuration interpreter.
- Existing serialized registries and mode resolution remain stable.
- DTCG remains a restricted exchange projection; richer JACQUES metadata still
  needs explicit loss reporting or an extended exchange profile.
- Generated bindings and Studio preview/persistence are separate slices.
