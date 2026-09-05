# UIS checkpoint — 2026-09-05

Working repository: `/Users/davidjbeveridge/src/TradeAssembly/UIS`.
Branch: `codex/studio-adoption`. Original ChatGPT project mirror preserved.

## Complete in this run

- A0: durable source copy and local Git baseline.
- Execution/model policy, one-worker session launcher, full-scope packet roadmap.
- Streamlined entry/bootstrap skills; deterministic package synchronization.
- A1: `generate next-bindings plan|apply|validate`, scoped to explicit Next/React
  and exactly one `app/layout.tsx|jsx` with the generated stylesheet import.
  Other layout locations/extensions refuse. Twelve fixed input states include
  absence, so adding a competing layout invalidates the plan.

## Verification

- React adapter integration suite: 23 passed.
- Next CLI lifecycle: 1 passed, including repeat application and layout/registry
  drift refusals; Vite lifecycle regression: 1 passed.
- Targeted `cargo clippy --no-deps -p uis-adapter-react --lib -p uis-cli --bin uis
  -- -D warnings`: passed. Six pre-existing redundant iterator conversions in
  the touched CLI were mechanically removed for current Clippy compatibility.
- Formatting of the four touched Rust files, diff whitespace, package sync
  check, and distribution fixture validator: passed.
- Routed Codex doctor: config loaded and Terra selected. Overall doctor still
  reports unrelated checks failing; project-config auto-loading is unproven.
- Dependency-inclusive lint attempt found an existing unnecessary comma in
  `crates/uis-core/src/component_registry.rs:426`. Not repaired by this packet.
  Full-workspace/release certification was not performed.

## Not done

UIS is not installed in the host skill catalog or integrated into Studio yet.
No Studio source changes, visible redesign, Tauri migration, provider inference
task, publication, or deployment were performed. The full roadmap remains open.

## Resume with A2 only

Read EXECUTION-PLAN.md and NEXTJS-ADOPTION.md. Install the local executable and
entry skill, then produce a minimum working adoption in a Studio worktree under
Studio's own rules. Run from outside the UIS development checkout and verify
repeat adoption without overwrites. Do not resume the old exhaustive goal or
begin A3 until A2 is closed and quota is reassessed.

Gemini quota/tier remain unverified; no model task was sent. Remote Mac hostname,
hardware, and installed/running model remain to be supplied before its pilot.
