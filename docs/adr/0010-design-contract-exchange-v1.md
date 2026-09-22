# ADR 0010: The first DESIGN.md exchange contract is read-only and loss-explicit

## Status

Accepted for the bounded exchange slices. It is not a declaration of full
DESIGN.md, Stitch, or DTCG compatibility.

## Context

Sections 7.1–7.7 require a root `DESIGN.md`, compatibility with the public
Google DESIGN.md format without redefining its standard fields, namespaced
`x-jacques` extensions, scoped files, flattening, strict and extended exports,
DTCG export, and four-way drift detection. ADR 0004 establishes that the
presentation registry remains canonical and that DESIGN.md and DTCG are
explicit exchange profiles.

The current public Google format is still alpha. Its recognized frontmatter
fields are `version`, `name`, `description`, `omitted`, `colors`,
`typography`, `rounded`, `spacing`, and `components`. Its consumers preserve
unknown content. JACQUES must not turn an early parser into a new authority for
foreign fields or silently discard them.

## Decision

The first exchange implementation is deterministic and read-only. Its export
profiles remain one-document operations; a separate conservative flatten route
resolves a tightly bounded layered subset.

- It parses an optional leading YAML frontmatter region. A document without
  frontmatter remains a valid portable DESIGN.md input; it simply has no
  exchangeable token mapping in this slice.
- The extended-JACQUES profile retains the original frontmatter and Markdown body
  bytes for every unchanged input. It parses the recognized public fields and
  `x-jacques` only for inspection; it preserves all foreign standard and
  nonstandard keys, comments, ordering, whitespace, and Markdown exactly.
- The strict-Stitch profile emits only the recognized public frontmatter
  fields: `version`, `name`, `description`, `omitted`, `colors`, `typography`,
  `rounded`, `spacing`, and `components`. It removes `x-jacques` and every unknown
  nonstandard key. It retains the Markdown body unchanged. Its loss report
  names every removed YAML path and reason; an unreported loss is an error.
- The initial DTCG projection consumes a separately validated JACQUES presentation
  registry. It is available only for a single default mode with no inheritance,
  aliases, projections, editability metadata, or JACQUES extensions, and direct
  `color`, `dimension`, or unquoted `fontFamily` values. It reports **lossy**
  on every successful result because the portable DTCG file does not retain the
  JACQUES registry schema/kind/id/version/default-mode or the selected mode id;
  each omission has a precise loss entry. Every additional mode, mapping,
  extension, CSS-quoted/escaped font family, or unsupported value type makes
  the DTCG result **unavailable**, rather than producing a partial export.
- `jacques design contract flatten --workspace <dir> --surface <declared-id>` is a
  Unix-only, descriptor-relative/no-follow, 1 MiB-bounded read-only route. It
  requires a one-to-one `design.surfaceContracts` binding for the requested
  surface and follows only declared `design.entryPoints` through a normalized,
  child-relative `x-jacques.extends` chain of at most 16 layers. It never scans for
  documents or reads the registry.
- Flattening composes raw frontmatter blocks only when they are disjoint or
  byte-identical and every layer has exactly the leaf Markdown body. Parent
  `x-jacques` blocks are resolution metadata; the leaf block remains verbatim.
  Comments/blank layout that cannot be retained, YAML aliases/anchors/tags/
  merge keys/block scalars, collisions, and modes/profiles/mappings are unavailable rather
  than normalized or merged. An unavailable result emits no partial source,
  digest, surface, or provenance.
- Before either manifest or layer value deserialization, flatten uses a
  bounded libyaml token preflight to reject anchors, aliases, tags, merge keys,
  and literal/folded scalars. `jacques-yaml-safety` is the sole narrowly reviewed
  exception to the workspace unsafe-code ban: it pins parser storage, owns
  tokens through RAII, exposes only a safe boolean result, and keeps parser
  pointers, errors, and values out of core and runtime. Scanner-incomplete
  structural malformed syntax remains a later bounded-parser refusal only
  after the preflight has found no hazardous token.
- The slice does not call external tools or APIs, import or reconcile foreign
  data, persist a file, check registry/brand/generated-output drift, or claim
  tool integration.

## Consequences

- The parser provides a safe basis for later strict/extended/DTCG work without
  modifying an authored document or treating opaque foreign content as JACQUES
  data.
- Exact foreign-content preservation is testable before JACQUES owns any portion
  of the document. Strict loss is inspectable instead of implicit.
- Broad layering semantics (including overrides, modes, and raw-layout
  ownership), ownership synchronization, imported-edit reconciliation, broader
  DTCG projection, drift detection, writes, and Stitch/tool compatibility
  remain separate deliverables with their own fixtures and acceptance gates.

## References

- [JACQUES specification, sections 7.1–7.7](../JACQUES-SPEC.md)
- [ADR 0004](0004-presentation-registry-and-exchange-profiles.md)
- <https://github.com/google-labs-code/design.md/blob/main/docs/spec.md>
