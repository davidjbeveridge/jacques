# JACQUES end-to-end build plan

## Status and authority

This is the execution plan for the complete product scope in
[`JACQUES-SPEC.md`](JACQUES-SPEC.md), imported from the user-supplied authoritative
Markdown source on 2026-08-26. It sequences the work; it does not de-scope,
defer indefinitely, or redefine any part of the specification.

The source record, byte count, and SHA-256 are in
[`SOURCE-RECONCILIATION.md`](SOURCE-RECONCILIATION.md). The exact source
supersedes the earlier reconstructed draft. When this plan conflicts with that
source, the source wins.

The production release index is [`RELEASE-GATES.md`](RELEASE-GATES.md); the
machine traceability ledger and its coverage boundary are described in
[`REQUIREMENTS.md`](REQUIREMENTS.md).

**Current phase:** Phase 1 — deterministic kernel and secure workspace
protocol.

**Closed delivery slices:** Phase 0 now has complete source-traceability
evidence; Phase 4A remains the frozen web/desktop adapter increment within
Phase 4. Its scope was React, Vue, Solid, Svelte, and Tauri only; all five
passed receipts are recorded in
[`PHASE-4A-ACCEPTANCE.md`](PHASE-4A-ACCEPTANCE.md). React Native, SwiftUI, and
Compose remain Phases 6–8 work and did not count toward that closeout. Phase
4A is an incremental checkpoint, not a claim that full Phase 4 or any
production release gate is complete.

The review-bundle foundation is also locally verified: an authored v1 index
records required review-material references and a declared verdict, with
safe-path and before/after relationship validation. It does not capture or
read screenshots, generate diffs, attest evidence, mutate a repository, or
provide a complete review workflow.

Phase 0 is closed: the authoritative source hash verifies, all 98 uppercase
blocks and 30 bounded implicit-normativity candidates have source-bound
coverage, 14 independently testable candidate blocks are promoted to the
requirements ledger, and the release index has stable `RG-000` through
`RG-050` identifiers with owners, phases, and evidence classes. This does not
claim that any planned product requirement or release gate is implemented.

The following Phase-1 foundation increments are verified and intentionally do
not claim Phase-1 exit: a pure manifest/registry validator, scoped Unix
DESIGN.md plan/apply, and a local-only generated lockfile resolver and
validator. The lockfile slice is constrained to the local workspace, declared
registry, and declared surface adapters; it is not cross-repository
synchronization.

The Phase-3 skill-protocol foundation is also locally verified: repository
capability bindings, optional descriptors, deterministic local discovery and
read-only resolution, plus an explicit content-addressed provider catalog for
workspace, user, bundled, and fallback providers. Each declared `SKILL.md` and
descriptor is digest-checked through a Unix no-follow catalog root before it
is considered; unsupported hosts refuse catalog input until equivalent safe
containment exists. This does not scan user homes or host installations,
execute a skill, or grant repository write authority.

## Delivery rules

- The Rust deterministic kernel is the only authority for resolution,
  validation, planning, application, diagnostics, and conformance decisions.
- Studio, CLI, MCP, skills, CI, adapters, and design-tool integrations call
  that authority; none reimplements policy.
- Canonical artifacts, generated artifacts, previews, and human-owned files
  remain distinct. A preview is never a saved repository change.
- Every public format, adapter, skill, command, and migration has a versioned
  contract, fixtures, deterministic evidence, and compatibility policy before
  it is called supported.
- All repository writes are scoped, planned, reviewable, atomic where the host
  permits, and fail closed on drift. No workflow gains arbitrary shell or
  filesystem authority.
- “Complete” means the applicable acceptance gates are proved, not merely
  implemented or demonstrated once. The full release cannot be certified until
  every gate in specification sections 75 and 76 closes.

## Program structure

```text
exact specification + source hash + requirement/release index
                              ↓
deterministic Rust kernel → canonical contracts → repository protocol
                              ↓                      ↓
CLI / validator / MCP daemon / skill protocol → web & native adapters
                              ↓                      ↓
              Presentation Studio       design-tool / AI interoperability
                              ↓                      ↓
                governance / migration / topology / distribution
                              ↓
                    hardening and release certification
```

## Complete-scope map

| Product area | Source sections | Delivery phase |
|---|---:|---:|
| Authority, artifacts, `DESIGN.md`, repository and workspace model | 5–10 | 0–2 |
| Rust kernel, binary, runtime, adapter contract | 11–16 | 1–4 |
| Design-source adapters and tool strategy | 17–20 | 9 |
| Presentation-variable system and Studio | 21–22 | 2, 5 |
| MCP, CLI, skills, plugin, harness integration | 23–29 | 3 |
| Agentic SDLC and novice/advanced workflows | 30–32 | 3, 10 |
| Application architecture and UI-quality rules | 33–53 | 2–8 |
| Validation and CI | 54–63 | 3, 12 |
| Local/cloud/remote, safety, observability, performance, versioning, distribution | 64–69 | 11–12 |
| Test architecture and toolkit CI | 70–71 | every phase; certified in 12 |
| Full delivery, OptionLab reference, consumer migration, release criteria | 72–78 | 0–12 |

## Phase 0 — exact-source traceability and execution baseline

### Purpose

Establish an auditable starting point from the complete source before public
contracts are frozen or any partial slice is described as a release milestone.

### Deliverables

- Preserve `JACQUES-SPEC.md` unmodified with Drive provenance, byte count, and
  SHA-256; update the reconciliation record whenever its source changes.
- Replace reconstruction-only requirement claims with an exact-source ledger.
  The initial ledger maps every uppercase `MUST`/`MUST NOT` block without
  editing the imported source. It records stable IDs, source ranges and hashes,
  accountable delivery owner, status, acceptance target, and evidence type.
- Classify every remaining binding commitment, including explicit acceptance
  and definition-of-done predicates, as an independent requirement, a
  restatement, explanatory text, or a release gate. No keyword scan silently
  upgrades prose to a requirement.
- Publish a release-gate index that maps all 50 definition-of-done items and
  the section-75 acceptance categories to implementation phases and evidence.
- Rebase this plan, architecture decisions, repository instructions, and
  current-status documentation. Remove claims tied only to the reconstruction.
- Establish fixture inventory: minimal, data-dense, multi-mode, multi-brand,
  legacy migration, all repository topologies, all adapters, security cases,
  and reference-implementation states.

### Exit criteria

- The source hash verifies and the reconciliation record says exactly which
  revision is authoritative.
- The ledger rejects missing, duplicate, orphaned, relocated, or wording-drift
  requirement mappings while preserving source bytes.
- Each release gate has a named evidence owner and phase; no source area is
  represented only by an informal roadmap sentence.
- Current implementation claims are explicitly labelled **verified**, **in
  progress**, or **planned**.

### Closeout evidence

Phase 0 closed with the following deterministic evidence against the unchanged
106,412-byte authoritative source:

    node scripts/validate-source-integrity.mjs
    cargo test -p jacques-core --test requirements
    cargo test -p jacques-cli --test cli
    cargo run -p jacques-cli -- requirements validate docs/JACQUES-SPEC.md docs/requirements.yaml
    cargo run -p jacques-cli -- requirements candidates validate \
      docs/JACQUES-SPEC.md docs/requirements.yaml docs/RELEASE-GATES.md \
      docs/normativity-classifications.yaml

The closeout validates traceability and classification only. It leaves all
product implementation and release-evidence statuses exactly as recorded in
the ordinary requirements and release-gate ledgers.

## Phase 1 — deterministic kernel and secure workspace protocol

### Scope

Build the pure Rust kernel and the narrow runtime boundary described in
sections 11–16, 54, 65, 67–68, and 70.

### Deliverables

- Versioned Rust types, schemas, diagnostics, migrations, canonical parsing,
  normalization, serialization, source locations, and stable JSON/SARIF
  projections.
- Deterministic resolver for token modes, aliases, inheritance, recipes,
  constraints, capabilities, deviations, and diagnostic ordering.
- Core isolation: no filesystem, process, network, environment, clock, agent,
  or UI access. Runtime owns all effects through typed requests.
- One portable `jacques` binary and a local daemon foundation with authenticated
  worktree scope, preview-store sharing, cancellation, and safe remote-tunnel
  behavior.
- Repository discovery for embedded, monorepo, external-system, per-surface,
  mixed, microfrontend, and backend topologies.
- Safe plan/apply primitives: manifest and policy revalidation, lockfiles,
  revision/hash preconditions, generated-file ownership, atomic scoped writes,
  recovery evidence, and platform-specific refusal where equivalent safety is
  not demonstrated.
- Unit, property, golden, fuzz-seed, deterministic-rebuild, and security
  fixtures for every kernel and persistence invariant.

### Verified incremental checkpoint

- `jacques.lock.json` now has a checked-in v1 schema, typed Rust model,
  deterministic canonical generator, and exact local-input validator.
- `jacques lock generate --workspace <dir>` is read-only and prints canonical JSON.
  `jacques lock validate --workspace <dir>` reads only the fixed root lockfile,
  verifies it against the current manifest and declared registry, and rejects
  noncanonical JSON.
- A bounded v1.0→v1.1 migration protocol is now implemented. `jacques migration
  plan --workspace <dir> --input <workspace-relative-JSON> [--save] [--json]`
  accepts an explicit, versioned structural input; descriptor-relative no-follow
  reads rebind the live source manifest and lockfile plus every target-declared
  registry and brand snapshot before the pure core rebuilds the fixed
  lockfile-then-manifest plan and its deterministic diffs. Its `sourceRegistry`
  binding is deliberately historical evidence for the old lockfile, not a
  claim that the current registry has not changed: the migration does not write
  a registry, so the target registry can supersede that old snapshot. By
  default planning is read-only; `--save` only stores the validated,
  content-addressed plan in private `.jacques/plans/` state.
- The separate Unix-only `jacques migration apply --workspace <dir> --plan
  <private-plan-path>` route accepts only that saved canonical plan, reopens the
  fixed source pair and live target registry/brand inputs through the scoped
  no-follow boundary, and requires exact source bytes before it writes. It
  records exact preimages/postimages, fixed operation order, deterministic
  temporary names, and progress in a distinct durable migration journal before
  replacing the lockfile and then the manifest. Each same-directory rename is
  atomic, but the pair is deliberately not claimed as one atomic transaction.
  A plan that has reached its exact postimage is not reapplied: repeated apply
  attempts refuse before journaling or mutating either target or private state,
  with the same refusal output each time.
  `jacques migration recover` either cleans an untouched or fully committed exact
  pair, rolls back only the exact lockfile-only prefix from its stored preimage,
  or returns `conflict-no-overwrite` while preserving ambiguous, malformed,
  unsafe, or externally changed evidence. It does not migrate extra files,
  support other migration directions, or establish cross-platform support.
  The fixed plan artifact itself also has one byte-stability receipt: fixed
  operation order, distinct historical source-registry and target-registry
  bindings, typed deserialize/serialize equality, and its cleared-ID
  content-addressed identity all repeat. This does not establish a general
  plan-parser or migration-family contract.
- The initial local resolver records only the self system/repository, declared
  registry, and declared adapter/surface compatibility. It intentionally
  records package, brand, consumer, remote-resolution, and synchronization
  fields as empty or null rather than inventing data.
- A bounded static source-authority receipt now starts from the explicit root
  workspace-member list and seals the declared adapter inventory. It fails when
  a scoped crate adds an unlisted Rust source file, an adapter acquires a
  regular, nested-table, target-specific, renamed, or workspace-inherited
  `jacques-runtime` dependency, or a covered source declares a second semantic
  authority. Unknown workspace-inherited aliases refuse conservatively. The
  receipt covers the five declared adapter crates, CLI/MCP/daemon entry
  sources, the scoped runtime sources, and every explicitly inventoried
  authored production Studio TypeScript/TSX source beneath
  `studio/presentation-studio/src/`. The Studio inventory separately pins its
  sole checked-in test and ambient declaration exclusion, so an added source
  fails closed until it is reviewed and classified.
  Semantic adapters receive validated `ResolvedPresentationInput` at their
  projection boundaries; Tauri has no semantic registry/resolver authority;
  and `jacques-runtime` retains the no-follow, lock-bound workspace
  semantic-resolution boundary. A separate direct-API receipt opens the
  existing locked seven-surface semantic fixture, verifies its complete
  declared manifest adapter/alias/version map, resolves each surface through
  `jacques-runtime`, and supplies the resulting input only to its matching React,
  Vue, Solid, Svelte, React Native, SwiftUI, or Compose projection. Each
  projection repeats byte-for-byte or structurally, carries the input receipt
  and identity fields, and represents every resolved value; malformed shared
  inputs and a stale lockfile binding refuse before a projection is accepted.
  Tauri remains descriptor-only with no presentation-generation capability.
  This is bounded source-and-projection evidence, not a general
  Rust/TypeScript parser, build-script or macro-expansion audit, framework
  build/runtime evidence, adapter conformance, or release-conformance
  evidence; it does not close the Phase-1 surface-authority requirement.
- Root and minimal fixtures are checked in and validated by the foundation
  gate. The first generated-file persistence operations are bounded React/Vite
  and Vue/Vite CSS-binding plan/apply/validate slices; broader generated
  outputs remain planned.
- The generated-CSS route now has one Unix held-lock receipt: a valid private
  `apply.lock` marker held through the real advisory lock blocks two writes
  without staging recovery state, then the unchanged plan applies after release.
  This is same-process cooperative exclusion only, not a cross-process,
  cross-platform, or generic transaction claim.
- Presentation-registry validation now has two bounded deterministic receipts.
  The minimal v1.0 registry projects validated authored YAML to exact
  checked-in, one-newline canonical JSON, parses back to typed equality,
  preserves declared list order, normalizes object and namespaced-extension
  maps, omits absent optionals rather than emitting schema-invalid `null`, and
  refuses invalid or byte-noncanonical JSON. The distinct enriched v1.1
  semantic fixture likewise projects through its own typed validator to exact
  checked-in canonical JSON, preserves declared vector order, normalizes
  `BTreeMap` override keys and closed empty collection defaults, omits absent
  optionals rather than emitting schema-invalid `null`, and refuses a v1.0
  registry, invalid JSON, or byte-noncanonical JSON. Both artifacts
  deliberately lose authored YAML comments and formatting. Neither projection
  establishes semantic resolution, adapter authority, or complete resolver
  coverage. Separately, the inspection receipt repeats the minimal registry's
  typed/default-resolution output and a byte-stable, schema-valid sanitized
  pretty JSON projection; the existing enriched semantic fixture repeats one
  valid `light`/`react-web` resolution; and an invalid default mode retains its
  exact diagnostic identity and source location. Neither receipt establishes a
  checked-in inspection golden or complete resolver coverage.
- `jacques check --ci` runs the complete implemented fast tier: manifest,
  `DESIGN.md`, presentation registry, and local lockfile. `jacques check plan|run`
  accepts explicit normalized repository-relative `--changed` paths and uses a
  pure change-aware planner to select the smallest safe subset of existing
  in-process validators; an unclassified change conservatively selects all of
  them. The bounded `ui` tier additionally selects static per-surface checks
  for React, Vue, Solid, and Svelte from a no-follow source snapshot and
  generated-output ownership contract. Unsupported declared adapters fail
  rather than being skipped; the current refusal has an indexed manifest
  pointer and stable manifest-level location, not an invented nested YAML
  span or an adapter-support claim. A known static adapter is also refused
  before registry reads or source snapshotting when its declared SemVer
  requirement cannot match the compiled adapter; this is version-bound static
  inspection, not lockfile validation or adapter conformance. Neither tier reads Git/VCS state or executes
  manifest-declared commands. Static checks do not invoke package managers,
  browsers, or native tooling. A declared closed fixture-runtime route may
  select only its fixed trusted-source runner. The CLI privately stages its
  bounded no-follow runner/helper/fixture snapshot; it may run `npm ci
  --ignore-scripts`, fixed Vite arguments, and local Chromium, but never reads
  `validation.commands`, package scripts, or arbitrary project commands.
  Compatibility and release requests still fail
  closed rather than silently falling back. Broad baseline adoption/authorization, CI
  annotations, general runtime, accessibility/screenshot,
  compatibility/release checks, and the full matrix remain planned.
- The bounded check executor now consumes that plan in dependency-aware,
  read-only waves: manifest always executes first; design plus presentation
  registry and lockfile plus static-surface checks each run in separate bounded
  1..=4 in-process waves after their dependency passes; runtime fixtures remain
  serialized after the preceding dependency passes. It restores the declared
  plan order in JSON/SARIF results and preserves blocker identity while
  allowing warnings and evidence on otherwise passing checks. This is a
  bounded executor receipt, not Phase-1 completion or general runtime
  scheduling evidence.
- A bounded review-visible policy-deviation contract is implemented for the
  first-party `strict-simple` policy. `policy.deviations` is available only
  under `policy.profile: jacques` and accepts a closed v1 declaration of one or
  more documented exceptions to the eighteen section-34 prohibitions, each
  scoped to known manifest surfaces. A policy-aware `jacques-review-bundle` v1.1
  carries the same normalized declaration and the fixed `jacques.yaml`
  reference; its review-evidence descriptor must digest-bind that manifest.
  `jacques review evidence` validates both declarations through no-follow reads,
  returns a normalized v2 result only when they match, and retains the
  byte-compatible v1 result for older bundles without inspecting ambient
  manifests. The fast tier also has a repeated JSON/SARIF receipt for one
  invalid declared rule, with its stable manifest pointer and generic
  manifest-level location. This records declared exceptions; it does not
  detect prohibited source usage, grant approval, manage expiry, alter
  semantic presentation resolution, or make `jacques check` JSON/SARIF a policy
  attestation.
- A separate strict-simple legacy-baseline enforcement foundation is now
  implemented for one deliberately narrow detector. A JACQUES-profile manifest may
  digest-bind a canonical, no-follow-read baseline at the fixed
  `.jacques/policy/strict-simple-baseline.json` path. In declared React or
  React/CSS-Modules surfaces, it recognizes only lexically active, direct
  one-line ESM imports of `styled-components` from production
  JavaScript/TypeScript files under `src/`. Import-looking text inside block
  comments, continued quoted strings, and template literals is ignored. With
  no baseline, each such finding is an error; an exact
  source-digest-bound baseline match is a visible warning; changed/new and
  stale baseline findings are errors. The bytes, digest, canonical form,
  workspace identity, and all bound surface identities must verify before any
  finding is classified. The first receipt has repeated JSON/SARIF evidence
  for clean, unbaselined, matching, source-changed, and digest-tampered cases,
  plus focused refusal coverage for canonicality, identity, no-follow baseline
  reads, and non-waivable deviations. It does not cover any other section-34
  rule, library, import grammar,
  adapter, baseline adoption/pruning write flow, VCS/history, approval, or
  expiry. `policy.deviations` remains visibility only and does not waive this
  detector. See [ADR 0074](adr/0074-strict-simple-legacy-baseline-foundation.md).
- `jacques policy baseline propose --workspace <dir>` now produces a review-only
  strict-simple baseline candidate without reading or writing a prior baseline,
  modifying the manifest, or binding a digest. Its default output is canonical
  baseline JSON; `--json` wraps the same candidate and digest in a
  non-authorizing envelope. On its supported Unix route, a root (`path: .`)
  React surface uses only `package.json` plus `src/` in the same bounded,
  descriptor-relative no-follow composite snapshot as static enforcement (512
  files, depth 16, 2 MiB total, and 256 KiB per file); the detector itself is
  filtered to `src/`, and unrelated root entries are excluded. This is a
  bounded per-file inspection, not an atomic or VCS snapshot. The candidate
  must still be manually reviewed, placed, and digest-bound. Root React
  surfaces are also exercised through `jacques check run`: a candidate-bound legacy
  finding warns, while a changed source produces the existing new/stale errors.
  This is not baseline adoption/pruning, approval, expiry, VCS history, or a
  general policy workflow.
- A bounded `DESIGN.md` / DTCG exchange implementation is in progress and
  locally tested. It is read-only: extended export byte-preserves valid source;
  strict export retains only its conservatively validated pinned public fields
  and reports each removal; DTCG projects only a simple direct one-mode
  registry, reports its unavoidable registry-identity and mode losses, and
  otherwise returns explicit unavailable issues. One bounded deterministic
  receipt repeats a direct one-mode color/dimension/font-family projection and
  pins its byte-identical output plus ordered losses; it also pins exact,
  source-free refusals for existing multi-mode, alias, and editable-metadata
  shapes. A separate CLI receipt carries the existing valid alias input through
  the command boundary twice and pins its byte-identical, source-free
  `JACQUES-DTCG-004` refusal. A separate Unix-only
  `design contract flatten` route resolves one explicit one-to-one
  `design.surfaceContracts` leaf chain through bounded descriptor-relative,
  no-follow reads, composes only raw byte-lossless blocks, and returns no
  partial result on refusal. Its token-only libyaml preflight is bounded and
  isolated from core/runtime in a reviewed narrow safety wrapper, so aliases
  and related expansion syntax never reach value deserialization. It does not
  read the registry or write anything.
  Broad layering semantics, multi-entry-point drift coverage, imports, writes,
  broad type coverage, and tool integration remain planned.
- A bounded Stitch import/reconciliation planner is implemented. It accepts one
  explicit repository-relative source and one manifest-declared target, binds
  source/target/manifest/declared-registry digests through no-follow reads, and
  returns only lossless/lossy/manual/unavailable classification plus bounded
  conflict and loss records. It cannot write, merge, flatten, or alter the
  presentation registry; broader import ownership and persistence remain planned.

### Exit criteria

- Parse → normalize → serialize → parse is semantically stable across all
  canonical fixture families; schema migrations are explicit and idempotent.
  The current bounded receipt covers only implemented derived JSON projections
  for minimal/semantic brand snapshots, the minimal component contract, the
  minimal UI change packet, the minimal review bundle, the minimal skill
  descriptor, the minimal review-evidence descriptor, and minimal/v1.1
  `jacques.yaml`, plus workspace-graph JSON and generated local lockfile
  JSON: those seven authored YAML families
  validate and typed round-trip through canonical JSON; the review-bundle
  projection does not open or attest to its referenced material; the
  skill-descriptor projection covers metadata only and does not read,
  interpret, or bind its `SKILL.md` behavior companion; the review-evidence
  projection does not resolve, read, hash, follow, or attest to its declared
  bundle/material paths;
  v1.1 graphs add declaration-order normalization; and v1.0/v1.1 lockfiles add
  byte stability for identical exact inputs and raw validation. It does not
  claim authored YAML/comment preservation or all canonical artifact families.
  The fixed v1.0→v1.1 lockfile/manifest route also has a deterministic,
  descriptor-bound review plan, optional private-plan persistence, and a
  Unix-only controlled apply/recovery route with exact lockfile-prefix rollback
  and conflict preservation; a completed plan refuses deterministic replay
  without state mutation. It is not a generic multi-file transaction;
  controlled application, rollback/recovery, and reviewable diffs for other
  migration families remain.
- Invalid graphs, unsupported projections, stale versions, missing state
  contracts, and illegal ownership produce stable codes and locations.
- A plan cannot be applied after scope, policy, manifest, or target drift; no
  mutation can escape its declared worktree.
- Canonical normalized outputs, diagnostics, and declared generated artifacts
  are reproducible across supported hosts, and no application surface has
  duplicated validation or resolution logic. Compiler-binary byte identity is
  a separate release-level comparison unless a later contract makes it a
  required artifact.

## Phase 2 — canonical design contracts and repository artifacts

### Scope

Implement sections 5–10, 20–21, 33–53, and the contract portions of 54–63.
This phase builds the shared model before framework-specific generation.

### Deliverables

- Complete schemas and Rust models for `jacques.yaml`, lockfile, layered
  `DESIGN.md`, brand snapshot, presentation registry, component contract,
  UI change packet, review bundle, review-evidence descriptor, adapter descriptor, and skill descriptor.
- `DESIGN.md` strict Stitch-compatible export, JACQUES extended export, flattened
  export, and DTCG projection with loss reports. Preserve untouched unknown
  Markdown and namespaced extensions.
- Layered design inheritance, ownership boundaries, conflict reporting, and
  four-way drift checks across design, brand, registry, and generated output.
- Brand derivation/synchronization, provenance, application mappings and
  overrides; semantic variables, recipes, constraints, modes, and generated
  platform projections.
- Component, flow, content, responsive, accessibility, state-ownership,
  async/optimistic, financial-data, and promotion contracts.
- Executable application-policy checks for native-control boundaries,
  semantic component APIs, content/presentation separation, readable output,
  copy, density, icon, form, overflow, visual, responsive, and accessibility
  rules.
- Fixture gallery protocol and baseline component/state catalog.

### Exit criteria

- Every canonical artifact round-trips or reports a deliberate, typed loss.
- Unknown external content remains untouched when JACQUES does not own it.
- A single canonical fixture resolves equivalently across declared modes and
  capability profiles without web-only assumptions.
- Contract validation catches policy violations without needing a screenshot or
  a particular adapter runtime.

### Verified incremental checkpoint

- A first standalone `jacques-component-contract` v1 schema, typed Rust model,
  semantic validator, deterministic CLI inspection/validation route, and
  Button fixture are checked in.
- The validator enforces the contract's closed semantic API vocabulary,
  ownership/layer coherence, declared state fixture coverage, all required
  dynamic-text stress modes, explicit truncation bounds, semantic presentation
  variable IDs, declarative implementation/consumer records, and deprecation
  consistency. Namespaced extensions are constrained metadata, not style or
  render escape hatches.
- This slice validates only authored declarations. Registry linkage, full
  generated bindings, runnable fixture galleries, screenshot/overflow evidence,
  accessibility runtime evidence, adapter conformance, impact analysis, and
  component promotion remain required before Phase-2 exit.
- A bounded component-promotion planner now accepts only digest-bound authored
  request inputs and returns deterministic read-only planned/blocked/invalid
  proposals. It neither crawls nor mutates repositories and leaves unspecified
  contribution targets and unknown search coverage blocked.
- A first standalone `jacques-ui-change-packet` v1 schema, typed Rust model,
  semantic validator, deterministic `jacques change inspect`/`validate` routes,
  and strategy-results fixture are checked in.
- The validator checks closed authored relationships across information
  hierarchy, content, states, ordered flow transitions, responsive and
  accessibility intent, Section-49 data ownership, semantic presentation IDs,
  affected surfaces, fixture coverage, risks, acceptance criteria, workflow,
  and approval metadata. It does not turn an authored claim into plan, review,
  runtime, or implementation evidence.
- Packet storage and discovery, registry/component resolution, safe packet
  mutation, plan/apply, external-skill results, review bundles, evidence,
  impact, and release authorization remain required before Phase-2/3 exit.
- A first standalone `jacques-brand-snapshot` v1 schema, typed Rust model,
  semantic validator, deterministic `jacques brand inspect`/`validate` routes,
  and synthetic fixture are checked in.
- It validates intrinsic brand fields, constrained provenance declarations,
  lexical asset paths, and closed metadata. It does not validate a source
  system, recompute provenance hashes, inspect assets, create a DTCG export, or
  apply mappings.
- Brand selection in the manifest, cross-artifact application-mapping
  authority, overrides, runtime offline resolution, hash evidence, contrast
  validation, synchronization, and lockfile integration remain required before
  the Section-20 brand requirement or release gate can be verified.
- The registry resolver now resolves every declared requested mode through
  mode inheritance and aliases, returning the final literal, literal source
  mode, and alias chain. `jacques registry resolve <registry> --mode <mode>`
  exposes that same pure model as deterministic text or JSON. Duplicate typed
  declarations, missing modes, alias failures, and cycles fail closed rather
  than selecting an arbitrary value. This is a resolver/provenance foundation,
  not yet the full variable model: constraints, recipes, brand mappings,
  capability-profile overrides, contrast, cross-platform generated bindings,
  and preview state remain required.
- The v1 registry now also accepts an explicitly bounded enriched semantic
  variable contract: domain, label, description, kind/type compatibility,
  ownership/derivation, development editability, scopes, modes, affects,
  numeric/enum/reference/unit/profile/contrast constraints, and five named
  categorical recipes. Legacy variables preserve their prior serialized shape
  and resolver behavior. Contextual resolution enforces declared scope, mode,
  and profile restrictions; unsupported constraint or recipe shapes fail
  schema validation rather than being interpreted as CSS or JSX. Cross-platform
  generated bindings, Studio state, capability-profile value overrides, and full
  cross-platform constraint coverage remain planned.
- The v1.1 semantic resolver now accepts optional `derivesFrom` metadata as
  the same portable semantic identifier used by the v1 registry. It preserves
  legacy v1.1 variables that omit the mapping, rejects mappings on
  `application-owned` variables, and returns declared mappings as separate
  resolved metadata without changing executable-layer precedence. It validates
  only syntax and ownership: resolving the mapping against an external brand
  semantic namespace remains a future cross-artifact authority contract.
- A bounded four-way drift foundation now has a manifest-referenced,
  content-addressed `jacques-four-way-drift-binding/v1` descriptor and an
  ephemeral `jacques-four-way-drift-report/v1`. The lockfile's existing manifest
  digest transitively pins the descriptor reference; the descriptor binds one
  declared DESIGN.md's exact raw leading frontmatter and every expected regular
  file below each declared generated root, while registry and brand expectations
  remain lockfile-owned. A no-follow runtime inspection refuses unpinned,
  malformed, noncanonical, or mismatched authority before it reports; it emits
  ordered clean, drifted, or unavailable entries for each of the four input
  classes and fails closed for missing, unsafe, oversized, observably
  root-replaced, or extra generated files. It accepts a generated-root observation only after
  two bounded no-follow reads match byte-for-byte and its captured directory
  identity still matches. This is a fixed double-read observation, not an
  atomic filesystem or VCS snapshot. It neither writes, regenerates a
  lockfile, runs an adapter, nor claims generated-plan provenance. A CLI/CI
  invocation and broad layered-output coverage remain later work.
- One fixed semantic resolver receipt reverses exactly two valid approved-brand
  override declarations and repeats the complete `light`/`full`/`web` typed
  resolution, including values, provenance, and ordered diagnostics. It proves
  only declaration-order neutrality for that valid two-override context, not a
  general approved-override or ownership-policy contract.

## Phase 3 — CLI, validation, MCP foundation, agent workflow, and distribution

### Scope

Deliver sections 23–32 and the command/CI portions of 54–63. Full Studio stays
in Phase 5; this phase supplies its stable engine and protocol.

### Deliverables

- Complete CLI: bootstrap/adopt, inspect, validate, explain, plan, apply,
  diff, migrate, import/export, generate, conformance, check tiers,
  requirements, harness detection/integration, and evidence/review operations.
- `jacques check` fast, UI, compatibility, and release tiers with change-aware
  selection, baseline authorization independent of code changes, readable CI
  annotations, JSON/SARIF, and fail-closed release behavior.
- Typed stdio-first MCP server using the shared operation model. Resources and
  tools support inspection, validation, explanation, change planning, apply,
  evidence, and cancellation without raw shell or arbitrary filesystem tools.
- Exact top-level skill plus six specialists: bootstrap, design, plan,
  implement, evolve, and review. Add workflow state, capability discovery,
  binding, skill descriptors, third-party review bundles, and
  `interface-intuition-audit` as a bounded audit/verification provider.
- Codex-first plugin, generic skill distribution, harness detect/inspect/
  integrate/bootstrap support, and skill-evaluation fixtures.
- CI templates and a root evidence command that assemble deterministic results
  without trusting agents or adapter output as authority.
- A narrow, review-bound mutation vertical for one declared `DESIGN.md`
  replacement, with digest-bound plan, packet, manifest, registry, target, and
  accepted local review material; see [REVIEWED-CHANGE.md](REVIEWED-CHANGE.md).

### Exit criteria

- CLI, MCP, and skills produce the same plan, diff, diagnostics, and evidence
  for the same fixture.
- A naïve developer can bootstrap or adopt a fixture through the top-level
  skill without knowing specialist names; advanced users retain explicit,
  inspectable control.
- MCP and agent tools honor dry run, scope, cancellation, provenance, and
  least-authority rules.
- CI proves static, CSS/presentation, runtime, overflow, visual-review, and
  compatibility paths are invoked in the correct validation tier.

### Verified incremental checkpoint

- The standalone `jacques-mcp` binary remains a deterministic stdio-only
  inspection foundation: it exposes only manifest-scoped workspace,
  presentation, and design reads through four typed tools and four stable
  resources. The shared-preview host is `jacques mcp`: it co-hosts the loopback
  Studio daemon and stdio MCP server in one process, so both use the exact same
  opaque `PreviewSession`. It adds get, one finite preview intent, undo, redo,
  reset, and a redacted preview resource. An explicit `jacques mcp` launch may also
  bind one accepted direct registry-value capability with its private plan and
  review evidence. That route exposes only a redacted five-field confirmation;
  it accepts no caller path/value, shares the runtime's locked exact-preview
  proof and reviewed writer, and closes the session after a changed write.
  Reviewed `DESIGN.md` apply remains refused over MCP. Neither mode accepts
  caller-supplied roots or paths, shell/Git/code execution, arbitrary CSS, or
  an arbitrary network listener. Input frames, preview identifiers/values, and
  retained history are bounded; id-less JSON-RPC cannot mutate preview state.
  If the co-hosted listener stops, the shared session is invalidated rather than
  left divergent. This is not IPC: separately launched `jacques serve` and
  `jacques-mcp` processes do not share state. Cancellation, batch, generic
  persistence, watcher, full capability negotiation, and MCP conformance remain
  outstanding; see [MCP-PREVIEW.md](MCP-PREVIEW.md).
- A checked-in `jacques-mcp-transcript-corpus/v1` now replays the existing stdio
  frame reader and server in memory against one fixed fixture workspace. It
  locks LF/CRLF, partial/empty/non-UTF-8/exact/oversized frames, lifecycle,
  IDs, current typed reads, preview injection/withdrawal, and current safe
  refusal behavior without starting a daemon or listener. It deliberately
  records unsupported batch/cancellation behavior rather than claiming either
  feature or full MCP conformance; see [MCP-CONFORMANCE.md](MCP-CONFORMANCE.md).
- A second closed `jacques-mcp-stdio-process-corpus/v1` launches only the compiled
  standalone `jacques-mcp` binary against that fixed fixture through real piped
  stdio. It closes input and verifies exact ordered JSON-only stdout, empty
  stderr, clean EOF, hostile-input nonreflection, and no fixture-tree mutation.
  A separate repeated real-child pass exercises every advertised standalone
  inspection tool and resource with byte-identical, path-free output. This is
  fixed-workspace standalone transport regression evidence, not arbitrary-client
  interoperability, partial-write timing, cancellation, batch, preview/daemon,
  persistence, remote transport, or full MCP conformance; see
  [MCP-CONFORMANCE.md](MCP-CONFORMANCE.md).
- Repository-owned `$jacques` and six independent specialist skills
  now exist under `skills/`. The top-level skill performs evidence-first
  routing, preserves explicit mutation authority, and delegates bounded work;
  it is not a duplicate implementation of every specialist.
- The skills use only available deterministic JACQUES commands, treat preview and
  planning as nonpersistent, and support `interface-intuition-audit` as an
  optional audit-only provider with its cold-pass ordering preserved.
- The explicit Studio demo now has a captured bounded rendered-audit evidence
  fixture, schema, report template, and deterministic verifier. It verifies
  the declared local cold pass and reversible journey artifacts, while a
  synthetic pending fixture proves incomplete evidence fails. This is not a
  full automated browser or accessibility-conformance suite and grants neither
  host-scan nor mutation authority; the report's coverage limits remain in
  force.
- These authored skill artifacts are structurally validated and have bounded
  static routing-evaluation cases: supplied descriptors prove the canonical
  exact canonical entry, scenario-complete specialist order, explicit
  mutation-authority requirement at every binding point, and bound
  intuition-audit descriptor cold-pass ordering. They do not execute skills,
  simulate arbitrary prompts, scan host/user skills, or prove real delegation.
  Capability discovery, harness integration, and behavioral evaluation remain
  required before Phase-3 exit. A repository-local Codex-first plugin and a
  generic standalone-skill distribution fixture now package the exact canonical
  top-level skill plus six specialists, static local `jacques-mcp` routing, starter
  prompts, and evaluation mappings. The deterministic proof verifies bounded
  no-follow digests, stages only a temporary fixture-host workspace, discovers
  all seven skills, and resolves the canonical workflow and a specialist. It
  never writes user/host/marketplace configuration, installs into Codex, starts
  MCP, executes skills, or proves real-host integration.
- A bounded Section-29 harness slice now provides deterministic workspace-local
  `jacques harness detect` and `jacques harness inspect`, plus Codex `--dry-run` and
  revision-protected `--write` integration for root `AGENTS.md` only. The
  dry-run revision binds workspace identity, `jacques.yaml`, and current
  instruction bytes; writes require that exact revision, preserve existing
  instructions, append only canonical missing pointers with no-follow
  non-destructive append/exclusive-create semantics, and verify the visible
  result. It recognizes only a fixed local path set and manifest-declared
  validation commands, fails closed for unsafe targets, and reports no-harness
  explicitly. It does not inspect home or host configuration, execute hooks or
  commands, validate arbitrary configuration, mutate other harness files,
  bootstrap, export, or prove a global harness integration.

## Phase 4 — web reference, adapter SDK, and web-surface family

### Scope

Deliver the shared adapter SDK and sections 14–16 for React, Vue, Solid,
Svelte, and Tauri. This starts the shared adapter-conformance foundation; full
adapter conformance remains a later release gate.

### Phase 4A execution control

**Status:** Closed on 2026-08-28. The five-target ledger passed and its evidence
set is frozen. This removes the Phase-4A stop rule only; it does not satisfy
the Phase-4 exit criteria or authorize a release claim.

**Frozen scope:** React, Vue, Solid, Svelte, and Tauri. React Native, SwiftUI,
and Compose are explicitly deferred to Phases 6–8. Work on those surfaces may
be recorded in their own phase sections, but MUST NOT be reported as Phase-4
progress or used to delay Phase 4A.

**Evidence rule:** The `jacques adapter conformance run-*` commands are
evidence-integrity observations only. Their permanently `nonConformant`,
`releaseEligible: false` results do not measure the runtime/build/accessibility
checkpoint and cannot by themselves open or close Phase 4A. The closed ledger
contains one linked, source-bound receipt per target. Its standard gate checks
receipt syntax and fixed source/runner closure freshness only; it never reruns
the stored runtime evidence. Runtime recertification remains an explicit,
serial execution of each target's fixed receipt runner. Each receipt states
supported or unsupported recertification evidence for macOS, Linux, and
Windows: the four web fixtures support macOS/Linux and fail closed on Windows;
the Tauri fixture supports macOS and fails closed on Linux/Windows. Its runner
emits one bounded post-success runtime result marker under a per-run ID; the
receipt stores that marker digest and host, then rehashes fixture and runner
inputs after execution and fails if either changed. This is local receipt
evidence, not signed attestation or release evidence.

**Change-control rule:** A proposed addition outside the frozen scope requires
an explicit roadmap amendment that names the deferred phase, the reason, and
the impact on the next Phase-4 increment. Otherwise it is deferred.

### Deliverables

Current implementation checkpoint: `jacques-adapter-react` supplies a pure,
deterministic React/CSS Modules planning layer, and
`jacques generate react-bindings plan|apply|validate` materializes one generated
CSS file for a declared React/Vite surface. `jacques-adapter-web` now supplies the
equivalent bounded route for declared Vue 3/Vite surfaces through
`jacques generate vue-bindings plan|apply|validate`. Each requires an explicit
framework-specific entry import and binds fixed package/Vite/entry inputs, adapter version,
registry and manifest digests, and target-state preconditions before scoped
atomic Unix application. Every fixed candidate input, including required
absence, is bound as a `FileState`; the ordered records are digested and
descriptor-safely rechecked under the apply lock. A final name-based target
check runs immediately before rename. `apply.lock` protects cooperating JACQUES
writers; POSIX has no portable content-conditional rename, so a noncooperating
same-UID writer can race any source or authority check; only the target gets
the final immediately-pre-rename recheck. This remains outside the cooperative
model. `apply.lock` is a persistent, exact-marker, mode-0600 cooperative
advisory lock, accepted only in current-user, no-group/other-write state; it
is not a stale-lock removal protocol. Bounded Unix applies instead durably
journal intent before creating a deterministic same-directory temporary file.
`jacques apply recover --workspace <root> --json` descriptor-relatively reopens
that one journal and reconciles clean before/after evidence. Malformed,
noncanonical, orphan-staging, unsafe, or ambiguous state is preserved as a
no-overwrite conflict. Post-rename `fsync` retains the journal; recovery never
applies pending bytes or restores prior bytes. This is not generic rollback, a
multi-file transaction, or cross-platform recovery. Checked-in React/Vite and
Vue/Vite fixtures build from their lockfiles.

The same persistence boundary now covers direct Solid/Vite and Svelte/Vite
surfaces through `jacques generate solid-bindings plan|apply|validate` and
`jacques generate svelte-bindings plan|apply|validate`. Solid accepts only direct
`solid-js` evidence with exactly one `src/main.tsx` or `src/main.jsx` entry;
Svelte accepts only direct `svelte` evidence with exactly one `src/main.ts` or
`src/main.js` entry. In both cases the selected entry must explicitly import
`./jacques.presentation.generated.css`. Plan, apply, and validate bind the input,
registry, manifest, and target state and write only the generated CSS target.
Unix application is cooperative-lock protected and atomic, with the final
name-based target check immediately before rename. The checked-in Solid/Vite
and Svelte/Vite fixtures provide locked builds and bounded browser smoke
evidence. Solid/Vite and Svelte/Vite each have one separate production
SSR/hydration fixture: explicit client/server compilation, a framework
hydration bootstrap, pre-hydration server HTML, manifest-only static asset
serving, production dev-bridge exclusion, and bounded fresh-copy process/CDP
cleanup. The matching React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite
fixtures additionally prove one common bounded behavior contract after
hydration: a controlled toggle, an uncontrolled field retained across that
controlled rerender, slot/children rendering, child-to-parent event flow, and
a CSS Modules-scoped two-pixel frame. That toggle is one native, stable-named
button with a visible polite live-status result: the private local Chromium CDP
loop focuses it, dispatches Enter and Space, and checks both resulting DOM
state and its browser accessibility-tree role/name/pressed/live semantics.
They run only on macOS and Linux and fail closed elsewhere until equivalent
containment exists. This is bounded fixture evidence, not keyboard traversal,
screen-reader announcement, visual, or accessibility-conformance proof. This
slice does not rewrite source imports or install a CLI bridge; Studio/daemon/MCP
transport or mutation, SolidStart/SvelteKit, native support, and full adapter
conformance remain excluded.

The existing read-only Vite bridge artifacts now have the same bounded,
descriptor-bound `plan|apply|validate` route across React, Vue, Solid, and
Svelte through `jacques generate <framework>-dev-bridge`. It writes only the
planner's fixed `src/jacques.dev-bridge.ts` after rechecking the manifest,
registry, adapter version, fixed Vite inputs, and adapter-indexed component
sources under the declared surface's `src/`, generated root, and target
precondition. Apply reconstructs and compares the bridge plan under the
cooperative lock. It never rewrites an entry import or grants arbitrary
TypeScript writes.

Each React/Vite and Vue/Vite fixture explicitly imports a planned TypeScript
development bridge and installs it only in Vite development mode with its
declared surface ID. Each bridge is versioned and read-only: it exposes one
frozen global whose `inspect()` returns planner-derived component IDs and
browser-resolved generated CSS custom properties. A bounded local-browser smoke
check verifies page identity, nonblank render, console health, the exact
normalized snapshot, and global immutability. The pure adapters do not install
or execute these artifacts; the CLI can only persist their exact planned source
through the descriptor-bound route above. Each global is a dev-only integration
point, not a security boundary.
There is no Studio/daemon connection, runtime mutation/preview override,
routing/state coverage, screenshot matrix, Next support, or full
adapter-conformance execution evidence; Phase 4 remains in progress. One
locked React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite fixture separately
verify server HTML before browser launch, client hydration readiness, one
hydrated click handler, and a common bounded behavior contract: controlled
toggle, uncontrolled input preservation across the controlled rerender,
slot/children content, child-to-parent event flow, and CSS Modules-scoped
two-pixel frame styling. The named native toggle receives local CDP Enter and
Space input, and its visible polite live status plus browser
accessibility-tree role/name/pressed/live semantics are checked. They are not
Next.js/Nuxt/SolidStart/SvelteKit, streaming, general state/routing, keyboard
traversal, screen-reader announcement, accessibility conformance,
arbitrary-host, or full cross-framework conformance evidence. These descriptor- and
process-group-contained browser fixtures intentionally run only on macOS and
Linux; Windows and other hosts fail closed until equivalent containment exists.

The shared adapter-conformance foundation now accepts explicit, digest-bound
reports through `jacques adapter conformance inspect|validate`. It
requires the canonical fifteen baseline checks, preserves `failed`,
`unsupported`, and `notRun` states, supports web, desktop, and native
first-party adapter envelopes, and emits only a redacted verdict/count summary.
It cross-checks a valid adapter descriptor and reads every digest-bound source
enumerated by the matching typed fixture manifest. It validates evidence
integrity rather than declaring an adapter conformant: the checked-in
React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite reports are valid but
`nonConformant` (10 passed and 5 unsupported each). Each report's own runner remains deliberately
`not-implemented`; it does not
discover a host, run an adapter or toolchain, install a bridge, launch a
browser or device, mutate a workspace, or substitute static evidence for
runtime or release proof. This Unix-only route rejects `conformant` in v1;
other platforms fail closed until they have an equivalent no-follow reader.

A separate `jacques adapter projection` foundation resolves one declared surface
from the locked `fixtures/semantic-runtime-projection/v1` authority fixture and
projects the validated semantic input to React, Vue, Solid, Svelte, React
Native, SwiftUI, or Compose bindings. The seven-surface fixture proves only
deterministic, profile- and mode-bound static text/receipt projection through
the read-only no-follow workspace boundary, including the lock-bound adapter ID
and SemVer requirement matched to the compiled adapter. It does not write
generated files, build or run an application, invoke a toolchain, browser,
simulator, or device, or make a release or adapter-conformance claim; every
response is explicitly non-release-eligible. This does not extend the existing
v1 adapter-conformance reports or their baseline evidence.

Four separate `jacques adapter conformance run-react-vite`, `run-vue-vite`,
`run-solid-vite`, and `run-svelte-vite` routes now execute closed,
nonpersistent pure observations
against their exact pinned fixtures. The React route byte-pins its report and
15 sources; the Vue, Solid, and Svelte routes each byte-pin their reports and
17 sources.
Each uses a binary-embedded registry, rechecks v1 evidence after analysis, and
performs only in-memory detection, indexing, static validation,
binding/bridge/fixture planning, generated-file matching, deterministic capture- and
test-plan replanning with content-digest receipts, and an owned unsupported-planner refusal.
It does not capture or compare a screenshot. The closed result schema ties the exact
React, Vue, Solid, or Svelte scope to its runner and receipt operations. All results
are always `nonConformant` and `releaseEligible: false`; browser capture or
visual comparison, runtime, accessibility, build, and actual-installation evidence remain
`unsupported`. This is not a generic runner or adapter-conformance release
evidence; Phase 4 remains in progress.

`jacques-adapter-web` otherwise supplies a pure static-planning foundation for
Solid and Svelte, with realistic CSS Modules fixtures. Solid additionally has
one planned, versioned, read-only Vite bridge artifact for a direct `solid-js`
surface with exactly one TSX/JSX entry and the generated-CSS side-effect import.
The fixture installs it only in development; a locked production build checks
that the global is absent. The artifact has no runtime connection; its
descriptor-bound source persistence is the separate route described above.
Svelte has the same bounded projection for a
direct `svelte` Vite surface with exactly one TS/JS entry and that import, with
production-build global exclusion. Each locked fixture now has a bounded local
browser smoke covering page identity, nonblank render, fresh-console health,
the exact normalized bridge snapshot, and global immutability. This is
fixture-only evidence, not browser/toolchain conformance.

#### Out-of-phase evidence (not Phase 4 work)

The following SwiftUI and Compose checkpoints are retained as evidence of
work already performed. They are governed by Phases 7 and 8, respectively;
they are not Phase-4 deliverables, do not count toward Phase 4A, and MUST NOT
delay its closeable checkpoint.

SwiftUI additionally has one deterministic, no-dependency SwiftPM/macOS
fixture package. Its checked-in projection byte-matches the native planner and
includes public, `Sendable` typed presentation values with `EnvironmentValues`
integration, a public static inspection-metadata bridge, and a four-state
fixture host. `bash scripts/validate-swiftui-spm-fixture.sh` copies that package
to a fresh temporary directory, executes the compiled state/bridge verification
executable, and builds a real Mach-O SwiftUI application host. The explicit,
visible macOS check `node scripts/validate-swiftui-runtime-fixture.mjs` stages
and launches an unsigned temporary `.app`, verifies the exact native window,
uses the accessible Loading action, verifies the changed native state and
inspection output, then stops only the exact temporary process before removing
the temporary directory. This is narrow macOS accessibility/interaction
evidence, not Xcode or iOS compilation, previews, simulator/device evidence,
Studio runtime transport, distribution, or adapter conformance.
Compose remains static-planning only because no JVM/Gradle toolchain is
available in this environment.

The Compose checkpoint now includes a pinned Android-oriented fixture package
(Android Gradle Plugin 8.7.3, Kotlin 2.1.21 with an equal Kotlin Compose
compiler-plugin version, Compose Multiplatform/UI 1.8.2, and explicit Android
Compose build features),
generated typed Kotlin presentation values with `CompositionLocal` provider,
the static Studio bridge contract, a four-state fixture host, and an exported
launcher activity that wires those projections to the indexed component. Each
fixture state has typed inspection data and a stable host tag; the launcher
maps every fixture state explicitly to the corresponding card state and emits
stable inspection output. The card declares per-state semantic descriptions
and test tags. It also has deterministic Rust projection tests for every
generated source and plan artifact plus mutation tests that reject missing
state-tag metadata, card semantics, or an incorrect state mapping. Run
`bash scripts/validate-compose-static-fixture.sh` for this source/projection
gate. This remains source-level evidence only; JVM/Gradle, emulator/device,
screenshot, runtime accessibility, interaction, and native conformance gates
remain unverified. The source fixture has no Gradle wrapper yet, so
reproducible Gradle execution remains a future native-build gate rather than a
claim here.

An opt-in native-runtime readiness preflight,
`bash scripts/preflight-native-runtime.sh --target ios|android|all --format text|json`,
checks only declared fixture inputs and host prerequisites. It reports a
closed, redacted readiness record and fails closed for missing requirements. It
does not install toolchains, change selected developer directories, invoke
build tools, create an AVD, boot a simulator/emulator, connect to a device, or
claim runtime evidence. The standard foundation gate tests its output contract
only; it never makes runtime availability a baseline requirement.

Tauri now has a separate pure static-shell adapter and a pinned Tauri v2 plus
React fixture. The adapter remains pure static inspection and planning: it
validates only the declared config's product, identifier, frontend path,
development URL, and window count, then derives content-addressed, in-memory
capture and test-plan JSON from those exact configuration bytes. It neither
writes nor executes those plans. Separately, the fixture pins its local npm Tauri CLI and Rust
shell dependencies. `bash scripts/validate-tauri-react-fixture.sh` is part of
the macOS foundation gate; it uses a fresh temporary copy to build the Vite
frontend and a real Mach-O Tauri executable without signing or distribution
packaging. `node scripts/validate-tauri-react-runtime-fixture.mjs` is an
explicit, visible macOS smoke check: it builds an unsigned temporary `.app`,
uses macOS accessibility APIs to assert the native window, two fixed
application-menu actions, and one named WebView bridge control. It activates that control, proves
the pinned native command changed the native window title and returned an
acknowledgement to the WebView, then stops only the exact temporary process and
removes the temporary directory. macOS AX supplies native control
role/name/pressed state, not a Chromium DOM accessibility tree or the polite
live-region node/text; those authored live attributes are statically checked.
AX WebView input value is likewise not relied on: the fixed `Set persisted
input` menu action mutates only the named fixture field in the running WebView,
and the pinned input-retention bridge proves retention through its native-title
result.

This is intentionally one controlled WebView/native-boundary and accessibility
interaction path, not general WebView behavior or platform-capability
inspection, a screenshot or accessibility-conformance run, a
signed/distributable-package result, a Windows baseline, or desktop
conformance. The static adapter does not advertise native execution or Tauri
conformance merely because it produces plans or the separate fixture executes.

`jacques check plan|run --tier ui --json` now recognizes a manifest-declared
`jacques/tauri` surface through the same no-follow bounded source snapshot as the
web static checks. A successful run emits a deterministic, target-bound
in-memory plan receipt with the exact configuration digest and proposed
capture/test-plan artifact digests. It does not write those artifacts, execute
Tauri or a frontend build, start a browser/native process, or make a runtime,
conformance, or release claim.

- Adapter SDK, descriptor format, generation/runtime bridge contracts,
  capability/deviation reporting, extension regions, fixture host, and
  conformance harness.
- React/CSS Modules reference implementation with native HTML first and
  `strict-simple` policy; documented headless exceptions only.
- Equivalent Vue, Solid, and Svelte integrations, including SSR/hydration,
  controlled/uncontrolled behavior, slots/children, event flow, and styling
  containment. The current four-fixture checkpoint proves one shared example
  of each, not full behavioral or visual conformance.
- Tauri desktop surface with desktop-specific capability profile, native-shell
  boundary, and browser-equivalent conformance where applicable.
- Reference component set, all required state families, data-heavy/financial
  representations, responsive profiles, browser and desktop fixture hosts.

### Exit criteria

- The same canonical fixture yields equivalent semantic tokens, variants,
  state contracts, accessibility intent, responsive intent, and evidence on
  all five web/desktop targets.
- A platform difference is explicit in the capability/deviation report; it is
  never hidden by a pixel simulation or undocumented generated code.
- Shared semantic, behavioral, keyboard, overflow, and state-completeness
  tests pass in addition to snapshots and visual comparison.

### Phase 4A acceptance criteria

Phase 4A is complete only when every target row in
[`PHASE-4A-ACCEPTANCE.md`](PHASE-4A-ACCEPTANCE.md) is `passed`:

- React, Vue, Solid, Svelte, and Tauri each have a linked, source-bound
  receipt for the same named reference-fixture contract, including an executed
  runner result marker and recorded host.
- The receipt records equivalent token/variant/state intent, the common
  behavior probe, the named native-control keyboard and accessibility result,
  the target-specific build or native-host result, and explicit per-platform
  supported/unsupported recertification capability.
- Any target difference is recorded as an explicit capability/deviation; no
  unsupported, skipped, or unrecorded condition may be represented as a pass.
- The ledger's evidence is reviewed as one five-target matrix before further
  Phase-4 feature work begins.

Passing Phase 4A closes this increment and freezes its evidence set. It does
not weaken the full Phase-4 exit criteria above; remaining broad reference-set,
visual, overflow, and full-conformance work is scheduled deliberately rather
than accumulated opportunistically.

## Phase 5 — Presentation Studio

### Scope

Full sections 12.2 and 22 remain gated on persistence, resolver, daemon, MCP,
and at least one browser runtime bridge being proven stable. The bounded local
Studio-to-daemon preview slice below is deliberately earlier and is not a
Phase-5 completion claim.

### Verified incremental checkpoint

- `studio/presentation-studio` is a deliberately noncanonical SolidJS/Vite
  interaction prototype, not a Phase-5 completion claim. It has no independent
  canonical store, and its in-browser preview state is reversible and
  explicitly marked as preview-only. Separately, an explicit `jacques serve`
  launch can bind one already-accepted reviewed `DESIGN.md` plan or one
  reviewed direct registry-value plan to a narrow confirmation-only repository
  apply surface. A registry plan additionally requires an exact current-preview
  match before Studio enables apply: the plan mode, no active profile, and one
  override/resolved value matching the planned variable and after value. This
  does not persist arbitrary preview overrides or create a Git commit.
- It implements the visual inspection surface for one bounded variable: domain
  navigation, provenance, resolved/brand values, constrained editing, live
  preview, mode/profile and viewport controls, undo/redo/reset, constraint
  feedback, affected-component visibility, preview versus repository diff, and
  a review-only packet dialog.
- The prototype is type-checked, production-built, packaged into the fixed
  Rust embed, and covered by deterministic UI tests plus a live local browser
  E2E. Its bounded client consumes only the versioned daemon bootstrap,
  transfers the fragment nonce to session storage, sends finite preview
  intents over same-origin routes, and uses the daemon snapshot (including
  review readiness) as authority. It now also renders a separate accepted-plan
  repository apply dialog only when the daemon supplies a launch-bound
  capability. The registry-only dialog can explicitly preview the accepted
  value, then apply only after the daemon reports an exact current-preview
  match. It still lacks arbitrary preview-to-source persistence, live
  running-application inspection, full variable-editor generation,
  docked/floating host modes, full profile matrix, and parity evidence with
  CLI/MCP. Those remain Phase-5 work.
- `jacques-runtime` now supplies the bounded Rust preview-store foundation and a
  process-local `PreviewSession` façade. The session keeps its caller-declared
  workspace, worktree, session, and expected-revision identity private while
  returning redacted, schema-locked snapshots and deterministic before/after
  state. The daemon authenticates one local Studio client, and `jacques mcp`
  injects that exact session into MCP so accepted Studio and MCP operations are
  mutually visible. The preview session itself performs no filesystem, network,
  process, daemon, Git, or repository-write action. The reviewed registry
  capability separately uses that session's mutex for its final preview proof;
  it is not preview persistence. Separate processes still require a future
  IPC/lifecycle design; there is no general persistence path or live-running-
  application evidence.
- `jacques-daemon` now owns the narrow local boundary required to host that store:
  `jacques serve` validates canonical workspace inputs, binds only loopback on a
  random default port, derives server-owned scope identifiers, and issues a
  fresh 256-bit nonce in the URL fragment. Its fixed Studio embed accepts that
  nonce only in a request header and can fetch one exact-origin,
  nonce-authenticated `GET /api/studio/bootstrap` view: a versioned,
  allowlisted projection of the active preview, registry identifiers/modes,
  declared profiles, and finite variable metadata. It excludes registry raw
  values, extensions, projections, source paths/text, and preview access
  identity. The embed has exactly `index.html`, `/assets/jacques-studio.js`, and
  `/assets/jacques-studio.css`; `scripts/package-studio-dist.sh` refuses any Vite
  output other than that fixed set before copying it into the Rust embed.
  Preview inspect/apply/undo/redo/reset remain the only bounded mutating
  preview operations. `jacques serve` may additionally receive one private
  reviewed-plan path and matching review-evidence descriptor at launch, either
  for `DESIGN.md` or for one direct registry value; the daemon exposes only
  redacted metadata and accepts one exact nonce/origin-bound confirmation at
  `/api/reviewed-design/apply` or
  `/api/reviewed-presentation-registry/apply`. For the registry route,
  `GET /api/reviewed-presentation-registry/preview-match` reports only whether
  the current normal-profile preview has the plan mode and exactly one override
  whose variable, after value, and resolved value match the accepted plan. The
  daemon rechecks that predicate immediately before the write; undo, reset,
  mode/profile changes, and extra/different overrides are current-state
  refusals, not sticky history invalidation. The runtime pins the workspace,
  locks it, re-resolves the accepted plan and evidence through the same
  descriptor boundary, and re-derives the registry patch before its one-file
  apply route. A write invalidates preview and requires a Studio restart. An
  explicit `jacques mcp` launch may bind that same accepted direct registry plan,
  but not a `DESIGN.md` plan: it advertises only a redacted five-field
  confirmation and performs the same runtime-locked current-preview proof
  before applying. A changed MCP write closes the shared session, so Studio
  also requires restart. Demo mode and standalone `jacques-mcp` do not expose this
  capability. The packaged Solid client is the one bounded UI adopter:
  it uses the bootstrap and these operations for nonpersistent preview,
  undo/redo/reset, and review-only state. The `jacques mcp` co-host path now shares
  that exact in-memory session with typed MCP preview operations; its inspection
  root is pinned and checked before and after a read, so a replacement root
  refuses rather than diverging from the session. This is not multiprocess
  sharing. This does not turn arbitrary preview changes into persistence and
  remains not a generic writer, watcher, remote tunnel, runtime/WebSocket
  bridge, arbitrary files or commands, CORS, or a production claim. The read-only semantic
  `jacques-presentation-inspection/v1` projection is now emitted identically by
  CLI `registry inspect --json`, MCP `ui.presentation.get`, and the Studio
  bootstrap; a deterministic fixture test proves this one inspection slice.
  Full Studio parity remains outstanding.

### Deliverables

- Local Studio with system health, contract-aware `DESIGN.md` editing,
  variables/recipes/constraints, component and state editing, capability and
  deviation editing, preview, responsive profiles, inspect/live modes,
  conflict resolution, evidence, review, guided adoption/migration, and
  repository publishing.
- Studio-daemon bridge, shared preview store, comparison with running apps,
  explicit preview vs persistence state, and no independent canonical store.
- Accessibility feedback that blocks or escalates defined violations and
  exposes source, state, scope, diagnostic, and review evidence.
- Browser E2E, parity tests with CLI/MCP, screenshot and interaction evidence,
  and novice task charters that remain supplemental to deterministic checks.

### Exit criteria

- Studio, CLI, and MCP produce canonical parity for inspection, planning,
  validation, review, and application.
- A user can make one approved change from source to preview to reviewed
  persistence with no silent write or undisclosed scope expansion.
- Studio itself is excluded from production application bundles and does not
  create a new design-system source of truth.

## Phase 6 — React Native

### Verified incremental checkpoint

`fixtures/react-native-expo` is now a pinned managed Expo fixture with
checked-in native token and typed four-state fixture projections. Both are
byte-checked against the Rust adapter and imported only by its explicit
`src/App.tsx` entry; individual components receive resolved values rather than
importing generated tokens or fixture contracts. The fixture source declares
four state controls, stable test IDs, and accessibility attributes.

`bash scripts/validate-react-native-expo-fixture.sh` copies the fixture into a
fresh temporary directory, installs the lockfile, runs strict TypeScript,
checks the canonical Expo prebuild configuration, executes
`expo prebuild --platform ios --no-install`, and then executes
`expo export --platform ios`. It verifies the generated Podfile, Xcode project,
Info.plist, declared iOS bundle identifier, export metadata, and Hermes bundle
without mutating the checked-in fixture.

This is deterministic source/type/config/native-project/JavaScript-bundle
proof, not an iOS compilation, simulator/device, bridge, runtime
accessibility, interaction, or conformance claim. The pure adapter still has
no runtime capability and does not start Expo or write source files.

### Deliverables

- React Native bindings, runtime bridge, native capability/deviation model,
  fixture host, sample application, accessibility and interaction tests.
- Native controls and platform semantics rather than web styling emulation;
  design-token and component-contract equivalence where the platform permits.

### Exit criteria

- The adapter passes its conformance matrix, required state suite, native
  build/test gates, and cross-platform source-to-evidence traceability.

## Phase 7 — SwiftUI

### Deliverables

- Swift package, SwiftUI mappings, preview/sample host, bridge, native state
  and accessibility tests, integration docs, and SPM distribution proof.

### Exit criteria

- The SwiftUI implementation is idiomatic, builds reproducibly, declares all
  deviations, and passes shared and native-specific conformance gates.

## Phase 8 — Compose and Compose Multiplatform

### Deliverables

- Compose/Compose Multiplatform package, mappings, sample host, bridge,
  semantic/accessibility/state tests, Gradle/Maven distribution proof, and
  multi-platform capability evidence.

### Exit criteria

- The Compose surface passes its declared conformance matrix and native build
  gates without relying on web output or undocumented platform compromises.

## Phase 9 — design-source, asset, and AI-tool interoperability

### Scope

Deliver sections 17–20 and vendor capability model in section 19.

### Deliverables

- First-party intake adapters for running application capture, screenshots,
  HTML, SVG/PDF, generic MCP sources, and comparison/change-packet creation.
- Secure asset import, provenance, validation, redaction, license/metadata
  handling, and generated-asset safety checks.
- Affinity Studio and Penpot as first-class non-paid-source workflows; Figma as
  optional and never required for a successful JACQUES workflow.
- Stitch import/export and `DESIGN.md` compatibility; context-packet and
  review-bundle workflows for Claude, Codex Sites/Design, Cursor Design Mode,
  and GitHub Copilot Plan/Agent Mode.
- Capability matrix declaring each integration as lossless, lossy with report,
  manual, unavailable, or intentionally unsupported.

### Exit criteria

- Each supported source type has intake fixtures, a provenance record, loss
  report where required, asset security tests, and a reviewable change packet.
- No paid design-tool MCP usage or proprietary agent harness is a prerequisite
  for the core workflow.

### Verified incremental checkpoint

- `jacques-interop-affinity` now validates a pure, versioned YAML sidecar contract
  for one opaque Affinity source and declared SVG/PNG exports. The runtime and
  CLI expose `jacques design inspect|validate affinity --workspace <dir> --sidecar
  <repository-relative-path> [--json]`; the earlier nested
  `jacques design affinity inspect|validate` form remains an alias. A sidecar is
  always explicit, never discovered or assumed from the manifest.
- On Unix, the read-only route opens the canonical workspace once and follows
  no symbolic links through descriptor-relative reads. It bounds sidecar,
  source, export, and SVG parser work; hashes exactly the bytes inspected; and
  validates source/export digests, PNG IHDR dimensions, and bounded SVG
  geometry/ID/font/raster/external-resource/color/accessibility evidence. Its
  inspection JSON emits a sanitized typed sidecar summary rather than arbitrary
  extension fields. Hosts without an equivalent reader safely refuse the route.
- Checked-in and temporary security fixtures cover deterministic output,
  opaque-source hashing, SVG/PNG failures, root escape, direct/intermediate
  symlinks, descriptor stability after a workspace-name replacement, oversized
  input, extension redaction, duplicate attributes, `DOCTYPE`, and external
  resource references.
- This remains an intake/provenance validation foundation only. It does not
  parse or automate Affinity, write assets, create change packets, package,
  import, diff, watch, round-trip, or satisfy the Affinity production gate.
- `jacques-interop-penpot` now validates a versioned, explicitly selected YAML
  export-bundle contract for an opaque-but-valid JSON Penpot export and declared
  SVG/PNG/PDF assets. The runtime and CLI expose `jacques design inspect|validate
  penpot --workspace <dir> --bundle <repository-relative-path> [--json]`; the
  nested `jacques design penpot inspect|validate` form remains an alias. Project,
  page, node, provenance, and arbitrary extension values never cross the
  inspection JSON boundary.
- On Unix, Penpot bundle/source/asset reads are descriptor-relative and
  no-follow with fixed byte limits. It validates source/export digests, format
  suffixes, JSON syntax, PNG IHDR dimensions, a bounded non-networking SVG
  parse, and a PDF header. Fixtures cover deterministic output, redaction,
  digest/type/header failures, root escape, direct symlinks, and oversized
  source files. Hosts without an equivalent reader safely refuse the route.
- This is not the Penpot adapter release gate: live/self-hosted API access,
  component/page/token/layout/flow mapping, controlled import, comparison,
  change packets, round trips, loss reports, and production conformance remain
  planned.

- `jacques-interop-figma` now validates a versioned, explicitly selected YAML
  export-bundle contract for one manually saved opaque JSON Figma export and
  declared SVG/PNG/PDF assets. The runtime and CLI expose `jacques design
  inspect|validate figma --workspace <dir> --bundle <repository-relative-path>
  [--json]`; the nested `jacques design figma inspect|validate` form remains an
  alias. Project, page, node, provenance, and arbitrary extension values never
  cross the inspection JSON boundary.
- On Unix, Figma bundle/source/asset reads are descriptor-relative and no-follow
  with fixed byte limits. The route validates source/export digests, format
  suffixes, JSON syntax, PNG IHDR dimensions, a bounded non-networking SVG
  parse, and a PDF header. Fixtures cover deterministic output, redaction,
  digest/type/header failures, root escape, direct symlinks, oversized source
  files, duplicate SVG attributes, `DOCTYPE`, external resources, and
  `foreignObject`. Hosts without an equivalent reader safely refuse the route.
- This is not the Figma adapter release gate: no Figma API, MCP server, paid
  seat, token, browser, application launch, native `.fig` parsing, document
  mapping, controlled import, comparison, change packet, round trip, loss
  report, or production conformance is implied.

- `jacques-context-packet` v1 now gives the named cross-agent workflows one
  vendor-neutral, offline context reference. Its explicit packet contains only
  a fixed consumer allowlist (Stitch, Claude, Codex, Cursor, and GitHub Copilot)
  plus digest-bound repository-relative materials. The runtime requires an
  explicit workspace and packet, reads only the declared files through the
  no-follow boundary, caps descriptor/material sizes, and returns only a
  descriptor digest and controlled consumer/count summary.
- This is not live Claude/Codex/Cursor/Copilot/Stitch integration or a
  compatibility claim. It does not expose material contents, contact a vendor,
  call MCP, use credentials/URLs, discover files, execute tools, generate a
  prompt, create a review bundle/change packet, make a plan, or write. Direct
  provider adapters and capability/reconciliation workflows remain planned.

- Screenshot intake now has an explicit `jacques-screenshot-intake` v1 descriptor
  and `jacques design inspect|validate screenshot --workspace <dir> --descriptor
  <repository-relative-path> [--json]`. On Unix it reads only the selected
  descriptor and one declared repository-relative PNG/JPEG through no-follow
  descriptors, verifies digest and container dimensions, and returns declared
  local provenance as unverified metadata. It has no discovery, capture, OCR,
  EXIF parsing, pixel decoding, visual comparison, network, or write behavior.

- HTML capture intake now has an explicit `jacques-html-intake` v1 descriptor and
  `jacques design inspect|validate html --workspace <dir> --descriptor
  <repository-relative-path> [--json]`. On Unix it reads only the selected
  descriptor and one declared UTF-8 `text/html` file through no-follow
  descriptors, verifies the digest, and returns bounded value-free lexical
  structure and warning codes. It does not render, execute, fetch, sanitize,
  expose source/URLs/form values/extensions, make accessibility claims, or
  create a comparison/change packet.

- A separate fixture-only `scripts/validate-html-screenshot-evidence.mjs`
  composes those existing source-only HTML and screenshot routes for one exact
  checked-in local HTML source. It serves the verified bytes only from a
  temporary loopback server, fixes Chromium at 960×640 scale 1, permits only
  the exact document request, checks declared DOM and three local
  accessibility-tree facts, and requires two byte-identical temporary PNG
  captures that the existing screenshot route validates. It accepts no caller
  input and retains no output. It does not alter the core intake contracts or
  provide arbitrary rendering, remote fetch, sanitization, visual comparison,
  visual-quality, accessibility-conformance, provenance, change-packet, or
  production-gate evidence.

- Generic asset intake now has an explicit `jacques-asset-intake` v1 descriptor
  and `jacques design inspect|validate asset --workspace <dir> --descriptor
  <repository-relative-path> [--json]` (with the nested form retained as an
  alias). On Unix it resolves workspace-root-relative paths through pinned
  descriptor-relative no-follow handles with fixed 256 KiB descriptor/16 MiB
  asset limits. SVG is a
  bounded static-subset check, not a sanitizer or browser-safe/renderable
  claim; PDF checks only bounded container markers and leaves active content
  unassessed. Descriptor digest metadata is success-only result data, not a
  trust anchor. No manifest, registry, network, discovery, or writes occur.
  A live generic MCP adapter, import, license/provenance verification,
  rendering, and the production asset gate remain planned.

- Offline external-MCP design-source snapshot intake now has a closed
  `jacques-mcp-design-source-intake` v1 YAML descriptor and a closed captured JSON
  snapshot contract. The runtime and CLI expose `jacques design inspect|validate
  mcp-source --workspace <dir> --descriptor <repository-relative-path>
  [--json]`; the nested `jacques design mcp-source inspect|validate` form remains
  an alias. This route validates one explicitly selected, digest-bound local
  snapshot through a pinned no-follow workspace reader. It accepts at most 16
  artifacts with bounded inline evidence and reports only redacted aggregate
  type/media/digest/evidence-status facts; provider identity, capture metadata,
  upstream references, paths, artifact identities, payloads, and extensions do
  not cross the inspection boundary.
- The v1 snapshot is deliberately `external-unverified`: it does not
  authenticate a provider or upstream reference, establish freshness, prove
  MCP protocol compatibility, or accept a URL, credential, command,
  environment, transport, or discovery configuration. It neither contacts nor
  launches an MCP server, writes a file, imports a design, produces a change
  packet, renders content, or makes an interoperability/round-trip claim.

- MCP transcript-conformance now has a checked-in, closed v1 representative
  corpus for actual in-memory stdio framing, lifecycle, preview, and refusal
  behavior, plus a separate deterministic harness replay of every advertised
  standalone read-only tool and resource. Workspace-root and manifest-path
  fields and preserved manifest extension data are omitted from inspection
  output by a fixed allowlist. This corpus is not full MCP conformance, a live
  external-MCP intake, network transport, or persistence/mutation evidence;
  the separate launch-bound reviewed-registry MCP route is verified by its
  runtime, MCP, and child-process tests rather than this in-memory corpus.
  A separate real-stdio child-process fixture confirms the compiled standalone
  binary's bounded fixed-workspace transport, clean EOF, output isolation, and
  immutable fixture boundary; it does not widen this to external-MCP, general
  protocol, daemon, or persistence evidence.

## Phase 10 — design-system evolution, governance, and consumer migration

### Deliverables

- Phase-10 foundation: a versioned authored component-registry index with
  deterministic validation of lifecycle, ownership/layer, consumer version
  requirements, semantic impact roots, safe paths, duplicates, and optionally
  supplied contract identity. This foundation is read-only and does not crawl
  source, access external repositories, mutate, or promote components.
- Component registry, contribution and promotion workflow, extension policy,
  API/variant/deprecation/migration impact analysis, exception/debt ledger,
  and cross-repository governance.
- Agentic SDLC workflow from bootstrap through release synchronization,
  including review evidence and human approval boundaries.
- OptionLab reference implementation: preserve its application shell, migrate
  a representative data-heavy/financial slice through all required states, and
  demonstrate JACQUES without a greenfield-only shortcut.
- Consumer-repository migration program: audit, foundation, initial
  components, Studio/enforcement, representative slice, review, page-by-page
  migration, and zero-usage legacy-removal evidence.

### Exit criteria

- A component can evolve across repositories with explicit compatibility,
  versioning, migration, and ownership evidence.
- OptionLab and consumer migration fixtures demonstrate preserved behavior,
  state coverage, reviewed exceptions, and eliminated legacy paths.

## Phase 11 — topology, remote operation, distribution, and operations

### Deliverables

- Complete support for every repository topology and microfrontend boundary,
  cloud/remote development, authenticated daemon tunnels, offline operation,
  local caches, and production-build exclusion checks.
- Signed multi-OS core binaries; npm, SPM, and Maven runtime packages;
  install/update/uninstall instructions; release compatibility and rollback
  procedures.
- Privacy-first observability, redacted diagnostics and artifacts, performance
  budgets/benchmarks, versioning/migrations, cross-repository releases, and
  support lifecycle documentation.

### Exit criteria

- Distribution and offline/remote workflows have clean-environment rehearsals
  on the stated OS/browser/native matrix.
- Production applications demonstrably exclude Studio, writer, MCP, daemon,
  developer metadata, secrets, and unapproved telemetry.

## Phase 12 — hardening and production-release certification

### Deliverables

- Full test matrix: unit, property, golden, topology, integration, MCP,
  adapter, native build, browser/OS, security/privacy, visual, performance,
  and skill-evaluation suites.
- Scheduled fuzzing, mutation testing, reproducibility builds, regression
  triage, compatibility runs, and release rehearsal.
- Release evidence bundle mapping all section-75 acceptance criteria and all
  section-76 definition-of-done items to passing deterministic evidence or
  explicit, approved human evidence where the source permits it.
- Documentation, examples, tutorials, support policy, migration guides,
  capability catalog, and novice validation of the default workflow.

### Exit criteria

- No release gate is merely asserted: every item has evidence, an approved
  exception, or blocks certification.
- Full production release satisfies the source definition of done across Rust,
  Studio, MCP, skills, all named surfaces, interop, OptionLab, security,
  distribution, and reproducibility.

## Dependencies and non-de-scoping rules

- MCP/daemon foundations begin before Studio; Studio completion waits for a
  stable resolver, persistence protocol, and runtime bridge.
- Web conformance establishes the adapter contract before native parity is
  declared. React Native, SwiftUI, and Compose are separate required releases,
  not substitute implementations.
- Tauri is part of the named web/desktop surface family and cannot be omitted
  from an otherwise complete web milestone.
- Design-tool interop starts only after canonical import/export and change
  packets can retain provenance and loss information.
- OptionLab migration starts with a verified reference capability but cannot be
  used to narrow generic repository-topology or adapter obligations.
- Fuzzing, mutation testing, reproducibility, distribution, offline operation,
  and novice validation are release work, not optional polish.

## Progress reporting

Each update must identify:

1. **Completed:** changed artifacts and passing evidence.
2. **In progress:** the active bounded slice and its next deterministic check.
3. **Blocked:** only a real dependency on user authority or external state.
4. **Not yet started:** required scope not represented by the current slice.

No status report may describe a partial phase as a complete product or imply
deployment, publication, external authorization, or adapter support without
the evidence defined above.
