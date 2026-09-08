# UIS checkpoint — 2026-09-08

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

## A2 complete — local installed Studio adoption

- Installed executable at `~/.local/bin/uis` and seven canonical skills at `~/.codex/skills` using the deterministic local installer. Repeat installation is unchanged; five installer tests pass.
- Studio isolated worktree: `/Users/davidjbeveridge/.codex/worktrees/uis-studio-adoption`, branch `codex/uis-adoption`.
- Existing Next.js frontend adopts seven registry colors with unchanged defaults; manifest, design guidance, lock, generated CSS and `just uis-*` workflow are present.
- Fixed optional absent-parent reads exposed by real Studio layout. Symlink refusal remains intact. All 14 secure-apply unit tests and the Next CLI lifecycle test pass.
- Installed tool's repeat `just uis-refresh` passes unchanged; Studio production frontend build passes.
- Browser roundtrip passes: original blue button -> registry edit -> generated teal button -> exact file restoration and original blue button. No model calls in generation or checks.
- Consumer quickstart: `docs/UIS-QUICKSTART.md` in the Studio worktree. UI-only preview is the public signed-out page; authenticated workflows and native runtime are not certified.

- Current runtime-only Clippy attempt is blocked by a pre-existing `map_unwrap_or` warning at `crates/uis-runtime/src/lib.rs:2887`; no release/lint-clean claim is made.

## Remaining roadmap

No visible redesign, Tauri migration, provider inference task, publication or deployment was performed. The full roadmap remains open.

## Next: test A2 before expanding

Use the Studio quickstart for the first real UI iteration. Select the next finite packet from EXECUTION-PLAN.md based on that feedback. Do not resume the old exhaustive goal.

Gemini quota/tier remain unverified; no model task was sent. Remote Mac hostname,
hardware, and installed/running model remain to be supplied before its pilot.
