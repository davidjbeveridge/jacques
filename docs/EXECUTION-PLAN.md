# JACQUES: delivery and quota plan

## Objective

First consumer: an example React/Next.js application in `webapp/`. Tauri remains
later desktop scope. Install JACQUES, adopt it, complete one visible UI iteration,
then prove reuse in a second project. Full JACQUES-SPEC.md scope remains committed;
this intermediate milestone is not product completion. BUILD-PLAN and release
ledgers remain traceability references, not repeated per-edit reading material.

## Current routing update — 2026-09-08

User authorized Codex-only execution with renewed quota. Gemini is deferred.
Mechanical work may fall back from Spark to Luna or Terra when Spark is
unavailable; use Luna for copy, classification and simple planned code.
The September 5 quota figures below are historical, not current capacity.
A0–A3 are complete for local use. Studio now has a redesigned, working Strategy Library; 90 regression tests, three JACQUES browser tests and four authenticated library tests passed, plus the production frontend build. A4 (second-consumer reuse) is next after user feedback. This does not complete the full product or release certification.

## Capacity and routing

Observed 2026-09-05: standard Codex weekly usage 93%; Spark weekly 100%. These
are account-wide snapshots, not project token budgets. No reset redeemed.
Local configured roles were inspected; global settings remain intact. The
repository `.codex/config.toml` records Terra High and one Luna Medium worker,
but the installed CLI doctor still resolves global Astra Medium from this
directory: project-file activation is not established. Use
`bash scripts/jacques-session.sh` for explicit CLI session overrides. In Codex
Desktop, a new JACQUES task needs the equivalent task-level model setting; files
do not change this active root. No global override was made.
The launcher was checked with `doctor --json`: config load passed and resolved
`gpt-5.6-terra`. The overall doctor has unrelated failures; this is config
verification, not a claim that every provider is healthy.

| Task | Executor/model | Reasoning | Acceptance |
|---|---|---|---|
| Search, hashes, fixture expansion, package sync, format/build/test, status | Deterministic tools | None | Fixed inputs/output and exit status |
| Scope, architecture, consumer boundary | Terra coordinator | High; Medium for settled integration | One milestone, fixed acceptance |
| Planned Rust/TS implementation | Luna worker | Medium | Exact files/exemplar/tests; one repair pass |
| Bulk analogous work or substantial inventories | Spark churn/explorer, when available | Medium | Fresh compact context, no children |
| Named consequential unresolved risk | Terra reviewer | High | Read-only specific concern, not automatic |
| Hard diagnosis after ordinary failure | Terra strategist | Ultra | Explicit hypotheses and failure evidence |
| Exceptional unresolved Terra failure | Sol frontier | Max | Concrete critical escalation only |
| Optional independent planned batch | Antigravity `gemini-3.1-pro-low` | Low default; high model only for named hard problem | Isolated packet, compile/tests, no fanout |
| Optional copy, classification, simple planned code | Antigravity `gemini-3.6-flash-low` or qualified local model | Low/nonreasoning | Structured output or compile test |

`agy models` returned the two Gemini models above plus other variants. This
establishes CLI inventory, not subscription tier, remaining quota, or a passing
inference request. Gemini CLI settings specify personal OAuth. Interactive
Antigravity startup displayed sign-in then a workspace-trust prompt; it was
exited before any project read, quota panel, or inference request. Remaining
quota and tier are unverified. No external inference task has been dispatched.
Remote Mac host/hardware/model await
identification; do not download weights or claim local readiness prematurely.

## Deterministic work replaces agents

Use `scripts/sync-skill-package.mjs` to copy canonical skills and refresh hashes;
`--check` detects drift without writing. Use existing Rust validators and test
runners. Do not build another scheduler, broker, dashboard or orchestration
framework to manage this project. Generate repetitive projections from a
canonical source when a second implementation demonstrates duplication.

All adapters share registry serialization, safe writes, operation envelopes,
and common scenarios. Native focus, interaction and accessibility still need
native implementations and tests. Reuse valid existing evidence rather than
rebuilding completed fixtures.

## Delivery packets

| Packet | Fixed scope and exit | Assignment |
|---|---|---|
| A0 | Preserve original; durable checkout, local Git baseline, adoption branch | Tools |
| A1 | Next App Router bindings plan/apply/validate; drift refusal; repeated apply unchanged; Vite regression passes | Luna Medium + tests |
| A2 | Local binary and entry-skill installation; minimal consumer config; usable outside JACQUES checkout | Tools; Luna only for missing code |
| A3 | Studio worktree: map variables, migrate one representative screen/shared controls, show behavior and run required consumer gates | Terra decisions, one Luna packet |
| A4 | Second supported consumer without JACQUES patches; narrow CI and quickstart | Tools + bounded portability fix |
| B | JACQUES Presentation Studio preview/change/save loop through shared Rust/MCP operations | Luna, Terra integration |
| C | Complete web and Tauri lifecycle gaps; retain Phase 4A proof and shared scenarios | One platform batch at a time |
| D1–D3 | React Native, SwiftUI, Compose: one complete native reference, then each platform's real build/interaction/accessibility/package proof | Luna; optional isolated Gemini batch |
| E | Affinity/Penpot, optional Figma, AI-tool exchanges: actual import/export/round-trip with shared provenance/loss reporting | One integration packet per tool |
| F | Governance, component evolution, multi-repo migration, remote/topology, distribution, full release certification | Deterministic matrices + bounded gaps |

Dependencies: A0→A1→A2→A3→A4. B follows A3; C follows A4. Native and design-tool
packets require stable shared boundaries and their toolchains, not unrelated
platform completion. F closes applicable earlier capabilities. All requirements
remain visible and unsatisfied until proved; no silent deletion or indefinite
replacement by a smaller product.

## Budget and stop rules

- Current stop: A3 local acceptance. User tests the Strategy Library before A4 or the broader roadmap. Completed packets do not authorize an exhaustive build loop.
- Future Codex runs: one packet, one worker, one repair pass before triage.
  Record before/after quota where available; concurrent projects prevent exact
  attribution. Request limits and token limits are not interchangeable.
- Gemini: scheduling target is to preserve at least 75% of observed remaining
  capacity for other/testing work. At most one bounded packet per session
  initially; inspect quota before another. If quota cannot be read, prepare
  the packet and do not auto-dispatch. No paid API or credit fallback.
- Local: one worker, bounded context/output/time. Start with a noncritical
  fixed exemplar; record exact model/quantization and performance. Choose a
  coder/instruct model that fits RAM without swap after hardware discovery.
  One repair to a failed pilot, then disable that local task class.
- No automatic provider fallback or use of reset credits. A concrete blocker
  stops the packet. No total-cost/date promise before measuring real adoption.

## Packet template

Objective; allowed files; canonical exemplar; settled decisions; exclusions;
acceptance cases/command; one repair pass; stop condition. Return changed files,
checks/results and limitations. External models use isolated checkouts and
return diffs; never edit the coordinator's live files concurrently. Ordinary
UI iterations load only relevant skills and files, never the full conversation.

## Sources

Local role files, `agy models`, and Codex usage tool were inspected.
Antigravity [model inventory](https://www.antigravity.google/docs/models/) is
plan-dependent; [/usage](https://www.antigravity.google/docs/cli/commands/usage)
reads live quota. Price alone does not prove account entitlements.
