# DESIGN.md / DTCG exchange: first vertical slice

## Purpose and authority

This is the bounded implementation contract for the first exchange slice.
It implements a small part of [JACQUES specification section 7](JACQUES-SPEC.md) and
follows [ADR 0004](adr/0004-presentation-registry-and-exchange-profiles.md)
and [ADR 0010](adr/0010-design-contract-exchange-v1.md). The JACQUES presentation
registry remains the canonical exact-value authority.

The slice is deliberately not a compatibility-complete DESIGN.md, Stitch, or
DTCG implementation.

## Supported input boundary

- The export profiles accept one explicit `DESIGN.md`. They do not infer
  scoped files or resolve `extends`.
- When frontmatter is present, it must be the leading document region,
  opened with `---`. Strict Stitch export requires the public format's exact
  closing `---`; extended JACQUES preserves a legacy `...` closing fence without
  treating it as strict-compatible. Frontmatter remains optional for a
  portable document.
- Strict projection recognizes only these public frontmatter fields:
  `version`, `name`, `description`, `omitted`, `colors`, `typography`,
  `rounded`, `spacing`, and `components`.
- A strict frontmatter mapping requires the public `name` string; a portable
  document without frontmatter remains valid and has no strict token fields to
  validate, but its known public Markdown sections are still checked.
- Strict projection checks the pinned public field types before exporting. A
  malformed recognized field is `unavailable`, rather than a successful
  lossless or lossy export. Extended JACQUES still treats standard and foreign
  fields as opaque so it can preserve them exactly.
- Its deliberately conservative lexical subset accepts `transparent` and 3/4/6/8
  digit hex colors; px/em/rem dimensions; finite nonnegative layout values;
  numeric font weights from 1–1000; and component references only when their
  exact `{path.to.token}` resolves in the same frontmatter mapping. Known
  public Markdown sections must be unique H2s in canonical order. Unknown
  sections remain preserved and unconstrained.
- `x-jacques` is recognized as JACQUES-owned extension data but does not activate
  modes, aliases, inheritance, or mappings in this slice.
- All other YAML keys and the entire Markdown body are opaque foreign content.

## Exchange behavior

| Profile | Result | Preservation and loss behavior |
|---|---|---|
| Extended JACQUES | Available for every supported input | Re-emits the original frontmatter and Markdown body byte-for-byte when unchanged. Foreign public/nonstandard keys, comments, ordering, and whitespace are preserved. |
| Strict Stitch | Available when frontmatter and the pinned recognized field types are valid, and each removable top-level block can be isolated safely | Emits only the recognized public frontmatter fields. `x-jacques` and each unknown nonstandard key are removed. Markdown body bytes are retained. Every removal has an exact path and loss reason. |
| DTCG | Available only for the restricted registry input below | Emits a complete token projection as `lossy`, with a precise registry-metadata loss record; otherwise reports `unavailable`. It never silently skips unsupported data. |

### Restricted DTCG registry input

DTCG export consumes the separately validated canonical presentation registry,
not the opaque `DESIGN.md` frontmatter. It is available only for a registry
with one default mode, no mode inheritance, no aliases, and direct values of:

- `color` in six- or eight-digit sRGB hex form;
- `dimension` in `px` or `rem`; and
- `fontFamily` as a non-empty comma-separated unquoted, unescaped family list.

Any second mode, alias, mapping/projection, editable flag, JACQUES extension,
unknown type, malformed value, or token-path collision makes the whole DTCG
export unavailable. It does not yield a partial token file.

Every successful DTCG result is still lossy: it omits the JACQUES registry
`schemaVersion`, `kind`, `id`, `version`, `defaultMode`, and the selected mode
identifier. The result contains one stable loss entry per omission. A later
profile may explicitly preserve permitted JACQUES metadata under a DTCG extension;
this one does not.

Raw export bytes are written to standard output. For a non-JSON successful
export, loss details and any validation warnings are written to standard error
so the result remains safely pipeable without concealing loss. `--json`
contains the source, classification, exact `losses`, and report together.

## Bounded layered flattening v1

`jacques design contract flatten --workspace <dir> --surface <declared-id> [--json]`
is a separate, Unix-only read-only resolution route. It opens the explicit
workspace once through descriptor-relative, no-follow reads. It first reads
only the fixed `jacques.yaml` (maximum 1 MiB), then only the exact
`design.surfaceContracts` leaf for the selected declared surface and the
declared `design.entryPoints` reached through that leaf's `x-jacques.extends`
chain. Before manifest deserialization it rejects raw YAML anchors, aliases,
tags, merge keys, and block-scalar forms, so the parser cannot expand a
bounded manifest disproportionately. The preflight consumes libyaml scanner
tokens only, with fixed token and nesting bounds, and is isolated in the
reviewed `jacques-yaml-safety` crate: it is the sole exception to the workspace
unsafe-code ban and exposes only a boolean result. Core and runtime never
handle raw parser pointers, scanner errors, or YAML values through that route.
Structural malformed syntax that tokenization cannot establish is rejected by
the later bounded parser only after the token preflight finds no hazardous
construct. It does not scan for nearby `DESIGN.md`
files, open a registry, take a lock, call the network, or write anything.

`design.surfaceContracts` is optional for existing manifests, but flattening
requires one exact leaf binding for the requested surface. Every entry point
and every binding must be one-to-one. The selected leaf must declare exactly
the requested `x-jacques.surface`; parent layers must not declare a surface and
may use only a valid `x-jacques.extends`. Extends are resolved child-relatively,
normalized before any read, and must stay within the workspace and name a
declared entry point. Absolute, URI-like, escaped, cyclic, duplicate, or
more-than-16-layer chains are unavailable.

Composition is lossless-only and raw: base-to-leaf top-level frontmatter
blocks are retained only when they are disjoint or exact byte-identical. A
parent `x-jacques` control block is resolver metadata and is omitted only when it
is a bare, control-only `extends` block: comments, blank lines, flow forms, or
other raw content inside it make the result unavailable rather than being
dropped. The leaf `x-jacques` block, including `extends`, is retained verbatim.
The returned output is not a newly authored or re-consumed layer chain; this
route never writes or binds it. Every layer must have exactly the leaf Markdown
body. The route refuses any syntax whose raw ownership cannot be proven without
reserialization, including comments or blank frontmatter layout it would drop,
YAML anchors, aliases, tags, merge keys, and block scalars. It also explicitly refuses
`modes`, `profiles`, or `mappings` anywhere because their precedence is not
yet normed.

The JSON result is `jacques-design-contract-flatten` schema version `1.0` with
only `lossless` or `unavailable` classification. A lossless result contains
the exact flattened source, its digest, the manifest digest, selected surface
identity, and base-to-leaf path/digest/role provenance. The plain successful
form writes only those flattened bytes. An unavailable result exits nonzero
and deliberately exposes no source, output digest, manifest digest, selected
surface, or layer provenance; it reports only stable diagnostics and fixed
limitations. `schemas/jacques-design-contract-flatten.schema.json` describes the
wire result.

## Acceptance criteria

- A valid leading-frontmatter fixture parses deterministically; a missing or
  malformed leading region gets a stable diagnostic and source location.
- Repeated extended export of an unchanged fixture is byte-for-byte identical
  to its input, including unknown fields and Markdown.
- Strict export contains no `x-jacques` or unknown nonstandard frontmatter key;
  its loss report has one precise entry per removed path.
- Strict export retains only the recognized public frontmatter field set and
  preserves the Markdown body bytes.
- DTCG output is deterministic for direct simple registry fixtures. Each mode,
  alias, projection, extension, unsupported-type, malformed-value, or
  path-collision fixture returns an explicit unavailable result with a stable
  reason.
- No DESIGN.md profile command in this slice writes a file, loads a registry or
  brand source, performs drift detection, or invokes a network/API
  integration. The separately bounded flatten route reads only its declared
  manifest and layer chain; the separate DTCG route reads its explicit registry
  input only to project it. Neither writes, synchronizes, or reconciles data.

## Deferred work

The following remain required before the section-7 and release gates can be
verified: broader layered `DESIGN.md` semantics (comments/layout ownership,
modes/profiles/mappings, and any intentional override rules); ownership and
reconciliation of imported frontmatter; registry/brand/generated-output drift
detection; broad DTCG types and loss reports; writes through a scoped plan/apply
protocol; external design-tool integration; and compatibility/conformance
fixtures against the evolving public format.

## Stitch import reconciliation planner

`jacques design import stitch --workspace <dir> --source <repository-relative-DESIGN.md> --target <manifest-declared-DESIGN.md> --json`
is read-only. It uses descriptor-relative no-follow reads for the explicit
source, exact declared target, manifest, and declared registry. It binds their
digests but never proposes a registry change or reads registry semantics.

The result is `lossless`, `lossy`, `manual`, or `unavailable`. Different strict
source and target documents emit a bounded `/` conflict. No content, registry,
mode, alias, or workspace file is modified.
