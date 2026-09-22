# JACQUES: fastest path to useful reuse

Audit date: 2026-09-05. Task examined: `01a0407d-f8f4-7362-9102-8a778a6787f6`, “UI Design System Tool”. This is an analysis and proposed execution change, not a change to the approved specification or active goal.

## Judgment

Keep the Rust core and existing adapters. Stop using full platform conformance as the prerequisite for personal use. Establish a bounded local-use milestone: install once, adopt in one real repository, complete one visible UI change, and repeat in a second repository without changing JACQUES itself.

The full specification remains the product destination. Web/native breadth, Studio, interoperability, governance, and release certification remain explicit commitments. They should cease competing simultaneously for the next unit of development effort. A local-use milestone must not be reported as full product completion.

The problem is both broad scope and execution overhead. A cheaper model alone will not repair it.

## What the task actually spent effort on

Mechanical counts from the local root rollout, spanning August 26–29:

| Observation | Count |
| --- | ---: |
| Agent-spawn calls | 644 |
| Spawns requesting full history | 391 |
| Requested Terra / Luna / Sol models | 386 / 174 / 74 |
| Agent waits / agent-list calls / messages / follow-ups | 1,729 / 461 / 526 / 341 |
| Context compaction records | 107 |
| Execution calls | 6,361 |
| Execution inputs mentioning BUILD-PLAN.md | 840 |
| Execution inputs mentioning the Phase 1 evidence script | 225 |
| Execution inputs mentioning cargo clippy | 420 |

These are call and text-occurrence counts, not successful unique agents, confirmed model resolution, or exact counts of completed test runs. The root log does not provide a complete child-by-child cost attribution.

The last recorded goal continuation reported 30,240,675 tokens used and no token budget. Separately, the last root token telemetry reported about 1.063 billion cumulative input-plus-output tokens, including about 1.037 billion cached input tokens. These counters have different semantics: do not add them, convert them to dollars, or treat them as a billed quota statement. They do establish that enormous repeated context was involved; they do not establish an exact savings percentage.

The user explicitly narrowed work to five Phase 4A targets with a five-row acceptance ledger and a stop condition. That increment closed. After the broader goal resumed, the task returned to numerous small contract/receipt increments while Phase 1 and Phase 2 remained open. This is evidence that a concrete stop condition was more effective than “exhaustively finish the toolkit.”

## Where the process went wrong

1. **The goal lacked a near-term user outcome and budget.** A 13-phase plan and 51 indexed release gates provided a large pool of legitimate unfinished work, but no decisive answer to “can David use this today?”
2. **Review and coordination became a production line of their own.** Hundreds of spawns and full-history forks caused repeated discovery and integration. Some reviews found real policy defects; the solution is selective review with fixed acceptance, not removing review.
3. **Small proof increments displaced workflow completion.** Recent work repeatedly improved diagnostic locations, canonical projections, source inventories, and evidence receipts. Valuable individually, but they did not necessarily make a new user action possible.
4. **Human documentation is coupled to executable gates.** The Phase 2 script checks exact ledger sentences, including an “In progress” sentence and a “pending” row. This is brittle status duplication. Use structured status and evidence identifiers when this is next touched; do not launch a separate wholesale documentation rewrite.
5. **Consumer experience was insufficiently exercised.** Distribution proves discovery in a temporary fixture host, not an installed tool. The minimal manifest and generation command disagree on the React adapter ID. React generation supports Vite and explicitly refuses Next.js.
6. **There is no committed source baseline in this checkout.** Git currently has no commits and the product files are untracked. Before further implementation, establish a reviewed checkpoint in a durable repository outside the ChatGPT project mirror. Do not modify synced `sources/`.

## What is worth keeping

| Capability | Evidence and practical limit |
| --- | --- |
| Deterministic manifests, registry, DESIGN.md, and lock checks | A copied minimal workspace passed lock generation and fast validation in this audit. This validates configuration, not application behavior. |
| Generated React/Vite CSS lifecycle | Separate scratch workspace passed plan, apply, validate, and repeated apply returning `unchanged`, using the existing binary. It used fixture-derived application files; it is not an independent customer-project proof. |
| Safe generated-file writes | Current-source `cargo test -p jacques-runtime --test generated_bindings --quiet` passed all 8 tests. |
| Web/Tauri behavior groundwork | The checked-in Phase 4A ledger records bounded React, Vue, Solid, Svelte, and Tauri runtime receipts. They were not rerun in this audit. |
| Agent skills and plugin packaging | Seven packaged skills exist. Distribution remains explicitly a fixture, not demonstrated host installation. |
| Studio/MCP | Inspection, shared preview, and tightly bounded persistence exist. Arbitrary editing/persistence and complete application integration remain unfinished. |
| Native and design-tool breadth | Useful contracts and groundwork exist; do not confuse declared/offline evidence with complete native implementations or live design-tool integration. |

Current source pointers: `crates/jacques-adapter-react/src/lib.rs:366` for Vite-only restrictions; `fixtures/minimal/jacques.yaml:26` for the legacy adapter ID; `docs/PLUGIN-DISTRIBUTION.md:3` and `:33` for distribution limits; `scripts/validate-phase-2-contract-evidence.sh:24` for prose checks; `docs/PHASE-4A-ACCEPTANCE.md:40` for the closed matrix; `skills/jacques/SKILL.md:26` for workflow routing; `docs/BUILD-PLAN.md:18` for stale phase status.

## Proposed delivery sequence

### 1. Install and adopt

Select a real first consumer and inspect its actual framework/build layout before choosing implementation work. A Next.js consumer needs a bounded Next.js path; do not force it into Vite or build more unrelated adapters. Framework-neutral design/registry checks can still be used before generation support lands.

Package the existing executable and one agent entry skill for local use. Provide one tested adoption path that creates or proposes the minimum manifest, DESIGN.md, registry, generated-output ownership, and lockfile. Preserve existing conventions and source. Use one canonical starter template instead of assembling a new manifest from scattered fixtures each time.

Acceptance: invoke JACQUES from outside its checkout; successfully initialize a scratch copy of the chosen consumer; validate it; repeat adoption without duplicate instructions or overwrites. No marketplace publication, all-host installer matrix, or full Studio gate is necessary to prove this local milestone.

### 2. Complete one useful change

Use the agent entry point to change a real presentation variable and one visible interface state in that consumer. The agent handles design and application code; the existing Rust engine handles supported validation and generation. Do not invent an additional mandatory contract for every ordinary source edit.

Acceptance: intended appearance and behavior are visibly demonstrated; relevant accessibility/interaction checks pass; the consumer build passes; only intended source/generated files change; a repeated generation is unchanged; reverting the source change restores the prior behavior. Keep existing path containment, ownership, drift, and atomic-write safeguards.

### 3. Prove reuse, then stop

Adopt the same version in a second real repository, initially on the same supported stack to isolate portability from platform expansion. Add one change-aware CI check. Record commands, prerequisites, and known limits in a short quickstart.

Acceptance: no JACQUES source patch, absolute reference back to the JACQUES development checkout, or custom one-off agent workaround is needed. Record elapsed time and available usage counters for adoption and one subsequent change. Stop and assess whether the tool now saves effort.

After that, resume the full roadmap in finite increments. Prioritize the next framework, Studio interaction, or design-tool route by a real consumer need. Keep all other commitments visible and unsatisfied rather than pretending they disappeared.

## Quota discipline for building and using JACQUES

- One coordinator; normally zero or one implementation worker. Batch cohesive mechanical work. Give workers exact files, one exemplar, acceptance checks, and a compact context packet. Avoid full-history forks.
- Route ordinary reuse through one entry skill with progressive disclosure. Specialist skills are procedures to load when needed, not a requirement to spawn six agents.
- Treat session authorization as persistent; do not repeatedly stop for permission to perform the same authorized reversible task.
- Run the smallest check during edits, affected integration gates at milestone close, and broad release gates only when actually certifying release or when repository rules require them.
- One independent review at the consequential milestone boundary. Fix concrete findings; do not let each review silently introduce a new product requirement.
- Use a short handoff containing current state, changed files, next action, and test command. Do not repeatedly read the full specification, 1,477-line plan, or 10,803-line CLI test file.
- Budget the next run as one deliverable, with a checkpoint after 12 cycles without an edit or passing relevant check. At the checkpoint, identify a concrete blocker or narrow the approach. Do not start another exploratory workstream.
- Report user-visible capabilities completed, adoption friction removed, and cost to repeat a task. Test count, receipt count, or additional schemas are not the primary progress measure.

No credible completion date or quota-reduction percentage can be derived from the current evidence. Measure the first adoption run before making one. The immediate next action is choosing and inspecting the first real consumer, then executing only the install-and-adopt milestone.
