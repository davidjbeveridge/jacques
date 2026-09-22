# JACQUES production-release gate index

## Authority and status

This index operationalizes the 50-item definition of done in section 76 of
[JACQUES-SPEC.md](JACQUES-SPEC.md) and the acceptance categories in section 75. It
does not narrow the source.

All entries are **planned** unless explicitly marked **in progress**. An
in-progress status means that a bounded foundation exists; it does not mean
that the corresponding release gate is satisfied.

Evidence must be attached before a gate is **verified**. A demo, generated
file, or unreviewed agent report is not release evidence by itself.

## Stable gate identifiers

These identifiers are the durable reference surface for the 50 production
deliverables below. `RG-000` is the aggregate gate: every section-75 category
and every `RG-001` through `RG-050` row must close before the first complete
production release can be certified.

| ID | Release deliverable |
|---|---|
| RG-000 | Complete production-release aggregate |
| RG-001 | Rust engine |
| RG-002 | Native binary |
| RG-003 | Local daemon |
| RG-004 | MCP server |
| RG-005 | Presentation Studio |
| RG-006 | Workspace manifest |
| RG-007 | Lockfile |
| RG-008 | `DESIGN.md` |
| RG-009 | DTCG export |
| RG-010 | Brand contract |
| RG-011 | Presentation registry |
| RG-012 | Component contracts |
| RG-013 | UI change packets |
| RG-014 | Review bundles |
| RG-015 | Top-level skill |
| RG-016 | Six specialist skills |
| RG-017 | Codex plugin |
| RG-018 | Generic skill distribution |
| RG-019 | Harness integration |
| RG-020 | External-skill binding |
| RG-021 | `interface-intuition-audit` support |
| RG-022 | React adapter |
| RG-023 | Vue adapter |
| RG-024 | Solid adapter |
| RG-025 | Svelte adapter |
| RG-026 | React Native adapter |
| RG-027 | SwiftUI adapter |
| RG-028 | Compose adapter |
| RG-029 | Tauri support |
| RG-030 | Affinity adapter |
| RG-031 | Penpot adapter |
| RG-032 | Figma adapter |
| RG-033 | Stitch interoperability |
| RG-034 | Screenshot adapter |
| RG-035 | HTML adapter |
| RG-036 | Generic asset adapters |
| RG-037 | Component promotion |
| RG-038 | Cross-repository contribution |
| RG-039 | Change-aware CI |
| RG-040 | Full deterministic test suite |
| RG-041 | Adapter conformance |
| RG-042 | MCP conformance |
| RG-043 | Fixture repositories |
| RG-044 | Fuzzing |
| RG-045 | Mutation testing |
| RG-046 | Reproducibility |
| RG-047 | Documentation |
| RG-048 | Example projects |
| RG-049 | OptionLab reference implementation |
| RG-050 | Toolkit novice-usability validation |

| # | Release deliverable | Delivery phase | Accountable subsystem | Required evidence class | Status |
|---:|---|---:|---|---|---|
| 1 | Rust engine | 1 | jacques-core + jacques-types | schema, unit, property, golden, reproducibility | In progress |
| 2 | Native binary | 1, 11 | jacques-cli + release | macOS, Windows, Linux clean-install matrix | In progress |
| 3 | Local daemon | 1, 3 | jacques-runtime + jacques-daemon | scoped/authenticated daemon integration suite | In progress — bounded loopback daemon with a nonce-authenticated, allowlisted Studio bootstrap view, fixed embed routes, and an opaque in-process preview-session capability. `jacques serve` can additionally bind exactly one accepted reviewed `DESIGN.md` plan or direct registry-value plan (never both) to a content-free, nonce/origin-confirmed local apply route. A registry write also requires the current normal-profile preview to have the exact planned mode and one matching variable/value override and resolved value; the shared runtime rechecks that predicate immediately before the write. When `jacques mcp` receives the same accepted registry capability at launch, it uses that same locked route and a changed write invalidates both Studio and MCP preview state. This is not arbitrary preview persistence, plan generation, a generic writer, watcher, multiprocess discovery/IPC, runtime bridge, tunnel, or production evidence. |
| 4 | MCP server | 3 | jacques-mcp | transcript and MCP conformance suite | In progress — `ui.presentation.get` emits the shared read-only inspection projection, `ui.validate` returns the same launch-pinned validation envelope as the CLI without caller-selected paths, `jacques mcp` co-hosts five typed nonpersistent preview operations against the same daemon session as Studio, and a bounded in-memory v1 representative transcript corpus locks current stdio framing, lifecycle, preview, and safe-refusal behavior. A separate fixed-workspace real `jacques-mcp` child-process corpus asserts clean EOF, exact JSON-only ordered stdout, empty stderr, hostile-input nonreflection, fixture immutability, and repeat-deterministic standalone read-only inspection/validation output. An explicit `jacques mcp` launch may additionally bind one accepted direct registry-value plan: MCP exposes only a redacted summary and exact five-field confirmation, accepts no caller path/value, uses the shared locked preview proof and reviewed writer, and withdraws its capability after a changed write. Standalone `jacques-mcp` remains read-only inspection and validation only; no cancellation, generic persistence, batch, IPC, arbitrary-client compatibility, full protocol/conformance, or shared-service lifecycle evidence exists. |
| 5 | Presentation Studio | 5 | Studio + jacques-runtime | browser E2E and CLI/MCP parity suite | In progress — bounded daemon-backed Solid Studio bridge, one canonical `jacques-presentation-inspection/v1` projection, bidirectional Studio/MCP preview parity in a co-hosted process, and an explicit `jacques serve` UI for applying one launch-bound accepted plan through the shared runtime route are verified. The same direct registry-value capability may be launched through `jacques mcp`, but it remains a separate typed path rather than general parity. For a direct registry-value plan, Studio or MCP can proceed only after the runtime confirms the current normal-profile preview has the exact plan mode and one matching override/resolved value; it rechecks before the source write. Arbitrary preview persistence, full planning/validation/review/application parity, runtime bridge, watcher, multiprocess sharing, and production evidence remain incomplete. |
| 6 | Workspace manifest | 1, 2 | contracts + runtime | schema and topology fixtures | In progress |
| 7 | Lockfile | 1, 2 | runtime | regeneration, drift, and idempotence suite | In progress |
| 8 | DESIGN.md | 2 | contracts | lossless parse/export and policy fixtures | In progress — root export profiles plus a Unix-only read-only, explicit-binding, lossless-only layered flatten route are locally tested. Modes/profiles/mappings, general raw-layout ownership, override semantics, writes, drift, and broad interoperability remain incomplete. |
| 9 | DTCG export | 2 | contracts + interop | projection/loss-report goldens | In progress |
| 10 | Brand contract | 2 | brand model | provenance and mapping fixtures | In progress |
| 11 | Presentation registry | 1, 2 | registry | resolution, mode, cycle, and policy suite | In progress |
| 12 | Component contracts | 2 | contracts | schema, state, and accessibility fixtures | In progress |
| 13 | UI change packets | 2, 3 | runtime | plan/review/apply fixtures | In progress |
| 14 | Review bundles | 2, 3 | evidence | deterministic/reviewed/inferred evidence suite | In progress — authored v1 reference-index schema, typed validation, safe-path and relationship checks, CLI routes, and fixture exist; separate read-only evidence resolution can bind explicit local materials by SHA-256 through no-follow descriptors and emits sanitized deterministic JSON. A narrow reviewed-change vertical can plan and apply one manifest-declared `DESIGN.md` replacement or one direct registry-value replacement only when an accepted bundle pins the exact plan and packet. For the registry route, an explicit `jacques serve` UI or launch-bound `jacques mcp` capability also requires the exact current-preview match before a separately rechecked apply. It is not capture, generated-diff, visual/a11y attestation, arbitrary-report semantics, a generic mutation API, or full review-workflow evidence. |
| 15 | Top-level skill | 3 | skills | novice workflow evaluation | In progress — static, descriptor-supplied routing cases verify the exact canonical entry and full naïve UI-change specialist sequence. The explicit catalog slice verifies digest-bound `SKILL.md` and descriptor declarations only; it does not execute skills, simulate arbitrary prompts, scan home/host locations, or prove delegation. |
| 16 | Six specialist skills | 3 | skills | individual skill contract/evaluation suite | In progress — static cases cover the full canonical six-stage adoption sequence and reject a mutating entry, route, or external binding without explicit authority. Catalog discovery/resolution is inspection-only and grants no write authority; behavioral execution and host integration remain unproven. |
| 17 | Codex plugin | 3 | plugin | install/discovery/integration fixture | In progress — a repository-local Codex-first manifest, static local MCP route, starter prompts, evaluation mapping, and exact seven-skill package are digest-validated. An isolated temporary fixture-host copy proves discovery and two capability resolutions. It never writes a user marketplace/configuration, installs/submits to Codex, starts MCP, executes skills, or proves real-host integration. |
| 18 | Generic skill distribution | 3, 11 | distribution | non-Codex host installation fixture | In progress — a generic standalone-skill manifest uses the same canonical seven-skill package. The bounded temporary fixture-host proof validates the declared source and static route only; it is not a generic-host installation, host scan, behavioral execution, or distribution release. |
| 19 | Harness integration | 3 | harness adapter | detect/inspect/integrate/bootstrap matrix | In progress — deterministic repository-local detect/inspect and revision-protected Codex root-`AGENTS.md` missing-pointer append exist, with stale-revision and unsafe-target refusal tests. Other harness files, bootstrap/export, and the full integration matrix remain. |
| 20 | External-skill binding | 3 | skill protocol | capability and side-effect binding fixtures | In progress — an explicit Unix-only provider catalog can verify both `SKILL.md` and `jacques-skill.yaml` against declared SHA-256 digests, preserve declared provider order, and support the fixed precedence: explicit selection, repository binding, workspace, user, bundled, fallback. It refuses unsupported hosts rather than weakening containment. It does not scan a home directory or host installation, discover providers implicitly, execute skills, grant write authority, or provide side-effect integration. |
| 21 | interface-intuition-audit support | 3 | skills + Studio | rendered-audit evidence fixture | In progress — explicit Studio-demo metadata, captured local cold-pass and rendered journey evidence, report, schema, and deterministic validation exist; a synthetic pending fixture proves incomplete evidence fails. This is not a full automated browser/a11y suite, host scan, or remediation authority; report coverage limits apply |
| 22 | React adapter | 4 | adapter-react | static React/CSS Modules fixture and browser conformance | In progress — bounded React/Vite generated CSS binding plan/apply/validate, locked-fixture build, fixture-installed versioned read-only bridge browser smoke, and one macOS/Linux-only production SSR/hydration fixture with common controlled/uncontrolled, child/slot, event-flow, CSS Modules frame, and a native named button driven with local CDP Enter/Space plus DOM/accessibility-tree pressed/live-status evidence verified; unsupported hosts fail closed until equivalent containment exists. No CLI bridge installation, Studio/daemon transport, Next.js/streaming SSR, general state/routing matrix, keyboard traversal, screen-reader announcement, accessibility or visual conformance, other React hosts, or full adapter conformance |
| 23 | Vue adapter | 4 | adapter-web | browser conformance and reference fixture | In progress — bounded Vue/Vite generated CSS binding plan/apply/validate, locked-fixture build, fixture-installed versioned read-only bridge browser smoke, one macOS/Linux-only production SSR/hydration fixture with common controlled/uncontrolled, child/slot, event-flow, CSS Modules frame, and a native named button driven with local CDP Enter/Space plus DOM/accessibility-tree pressed/live-status evidence, plus a pinned 17-source pure in-memory conformance observation verified. The observer is always `nonConformant` and `releaseEligible: false`; unsupported hosts fail closed until equivalent containment exists. No CLI bridge installation, Studio/daemon transport, Nuxt/streaming SSR, general state/routing matrix, keyboard traversal, screen-reader announcement, accessibility or visual conformance, other Vue hosts, or full adapter conformance |
| 24 | Solid adapter | 4 | adapter-web | browser conformance and reference fixture | In progress — bounded direct Solid/Vite generated CSS binding `plan|apply|validate`, fixture-installed versioned read-only bridge, one macOS/Linux-only production SSR/hydration fixture with common controlled/uncontrolled, child/slot, event-flow, CSS Modules frame, and a native named button driven with local CDP Enter/Space plus DOM/accessibility-tree pressed/live-status evidence, plus a pinned 17-source pure in-memory conformance observation verified. The observer is always `nonConformant` and `releaseEligible: false`. The exact `solid-js` package and one `src/main.tsx` or `src/main.jsx` entry/import are manifest/input-bound; Unix apply is cooperative-lock protected and atomic; unsupported hosts fail closed until equivalent containment exists. No source import rewrite, CLI bridge install, Studio/daemon/MCP transport or mutation, SolidStart/streaming/native support, general state/routing matrix, keyboard traversal, screen-reader announcement, accessibility or visual conformance, other hosts, or full adapter conformance |
| 25 | Svelte adapter | 4 | adapter-web | browser conformance and reference fixture | In progress — bounded direct Svelte/Vite generated CSS binding `plan|apply|validate`, fixture-installed versioned read-only bridge, one macOS/Linux-only production SSR/hydration fixture with common controlled/uncontrolled, child/slot, event-flow, CSS Modules frame, and a native named button driven with local CDP Enter/Space plus DOM/accessibility-tree pressed/live-status evidence, plus a pinned 17-source pure in-memory conformance observation verified. The observer is always `nonConformant` and `releaseEligible: false`. The exact `svelte` package and one `src/main.ts` or `src/main.js` entry/import are manifest/input-bound; Unix apply is cooperative-lock protected and atomic; unsupported hosts fail closed until equivalent containment exists. No source import rewrite, CLI bridge install, Studio/daemon/MCP transport or mutation, SvelteKit/streaming/native support, general state/routing matrix, keyboard traversal, screen-reader announcement, accessibility or visual conformance, other hosts, or full adapter conformance |
| 26 | React Native adapter | 6 | adapter-react-native | native build and conformance suite | In progress — static planning plus a locked Expo fixture's byte-checked native-token/four-state contract, strict TypeScript check, canonical Expo config inspection, fresh iOS prebuild (Podfile, Xcode project, Info.plist, bundle identifier), and deterministic iOS JavaScript/Hermes bundle export verified. State controls, stable test IDs, and accessibility attributes compile as source contracts only; no iOS/Android compilation, emulator/device, runtime bridge, runtime accessibility/interaction, or full adapter-conformance evidence |
| 27 | SwiftUI adapter | 7 | adapter-swiftui | Xcode/SPM build and conformance suite | In progress — static planning plus a byte-checked public SwiftPM fixture projection, fresh-copy compiled state/bridge verification, and real Mach-O macOS SwiftUI app build cover typed `Sendable` environment values, inspection metadata, and a four-state fixture host. An explicit temporary-app smoke check verifies one native window, accessible Loading action, changed state, and inspection output. Xcode/iOS build, previews, simulator/device, Studio transport, distribution, cross-platform evidence, and full adapter conformance remain. |
| 28 | Compose adapter | 8 | adapter-compose | Gradle/Maven build and conformance suite | In progress — Android/Compose source fixture pins matching Kotlin Android/compiler-plugin versions and explicit Compose build features; it has a typed `CompositionLocal` projection, static Studio bridge, byte-checked generated plans, typed four-state inspection/test-tag data, explicit fixture-to-card state mapping, and declared card/inspection semantic descriptions and stable tags. Mutation tests reject missing typed state tags, card semantics, or an incorrect mapping. No Gradle wrapper or JVM/Gradle/Maven build, emulator/device, screenshot, runtime accessibility/interaction, or conformance evidence |
| 29 | Tauri support | 4 | adapter-tauri | desktop build, capability, and conformance suite | In progress — static Tauri v2 configuration inspection and pure, configuration-digest-bound in-memory capture/test-plan generation are deterministically tested; `jacques check plan|run --tier ui --json` now emits a target-bound static receipt for a declared `jacques/tauri` surface through its no-follow snapshot, without writing or executing the plans. A pinned React fixture's fresh-copy macOS frontend/native Mach-O build is also tested. An explicit unsigned temporary `.app` smoke check proves one native window/application-menu action and one accessibility-addressable WebView control invoking a pinned native command, with both the returned WebView state and native title observed through macOS accessibility. No general WebView behavior or capability inspection, screenshot capture or visual comparison, accessibility conformance, signed/distributable-package, Windows, or full adapter-conformance evidence exists |
| 30 | Affinity adapter | 9 | interop-affinity | import/export/provenance round-trip fixtures | In progress — bounded Unix-only, read-only explicit-sidecar validation for opaque sources and SVG/PNG exports; no native automation, package/import/diff/watch, round trip, or production-gate evidence |
| 31 | Penpot adapter | 9 | interop-penpot | integration and loss-report fixtures | In progress — bounded Unix-only, read-only explicit export-bundle validation for opaque JSON sources and SVG/PNG/PDF exports; no live API, import/comparison/change packet, round trip, loss report, or production-gate evidence |
| 32 | Figma adapter | 9 | interop-figma | configured integration and loss-report fixtures | In progress — optional Unix-only, read-only explicit export-bundle validation accepts one manually saved opaque JSON export plus declared SVG/PNG/PDF exports. It requires no Figma API, MCP server, paid seat, token, browser, or application launch; no native `.fig`, live API, import/comparison/change packet, round trip, loss report, or production-gate evidence exists |
| 33 | Stitch interoperability | 2, 9 | contracts + interop | strict export/import compatibility fixtures | In progress — strict Stitch export and a bounded, read-only reconciliation planner exist. The planner accepts an explicit repository-relative source and manifest-declared target, binds source/target/manifest/registry digests through no-follow reads, and reports only lossless/lossy/manual/unavailable outcomes with bounded loss/conflict detail. A separate vendor-neutral context packet can name Stitch alongside other agents while exposing only digest-bound local references; it is not an exchange or compatibility claim. No route can write, merge, or alter canonical registry data; broader compatibility, ownership, and reviewed persistence remain. |
| 34 | Screenshot adapter | 9 | design-source intake | local screenshot/provenance/validation fixture | In progress — explicit Unix-only, read-only inspection validates one repository-relative PNG/JPEG descriptor, digest, and container dimensions. A separate fixed local HTML fixture can create one temporary fixed-viewport PNG and validate it through that inspection route. This is not general capture, OCR, EXIF, pixel analysis, visual comparison, upload, browser automation, retained capture, or production-gate evidence |
| 35 | HTML adapter | 9 | design-source intake | HTML intake/comparison/change-packet fixture | In progress — explicit Unix-only, read-only inspection validates one repository-relative UTF-8 `text/html` descriptor and digest, returning only bounded value-free lexical structure/warnings. A separate fixed local fixture safely observes one declared rendered HTML source with temporary loopback-only Chromium, declared DOM/three accessibility-tree facts, and a temporary screenshot. It is not arbitrary rendering/execution/fetch, sanitization, browser/a11y conformance, comparison, change-packet, upload, or production-gate evidence |
| 36 | Generic asset adapters | 9 | asset pipeline | SVG/PDF/generic MCP provenance and security fixtures | In progress — bounded, explicit, Unix-only read-only SVG/PDF descriptor intake validates paths and digests; SVG static-subset evidence and PDF header/EOF evidence are covered with fixed invalid-result redaction. A separate offline external-MCP snapshot route validates one explicit digest-bound local capture with bounded artifact evidence and a redacted aggregate summary. It does not contact or launch MCP providers, authenticate provenance/freshness/protocol compatibility, discover configuration, import/write, render, produce change packets, or prove the production gate. |
| 37 | Component promotion | 10 | governance | promotion/rejection/contribution evidence | In progress — authored registry plus a digest-bound, workspace-contained `component promote --dry-run` proposal planner exist. It returns planned/blocked/invalid without promotion, source crawl, external repository access, mutation, owner/API/migration inference, or Phase-10 completion evidence. |
| 38 | Cross-repository contribution | 10, 11 | governance + runtime | external-repository change/migration fixture | Planned |
| 39 | Change-aware CI | 3, 12 | CI + testkit | fast/UI/compatibility/release tier matrix | In progress — a pure, explicit-path planner and in-process `jacques check plan|run` executor select the fast manifest/DESIGN.md/registry/lockfile checks plus bounded static React/Vue/Solid/Svelte surface checks. UI snapshots are no-follow and fixed-size; unsupported declared adapters fail rather than skip. The React slice also enforces one digest-bound strict-simple legacy-baseline detector for lexically active direct `styled-components` ESM imports, with exact legacy warning/new-or-stale error behavior; it is not broad policy coverage or a deviation waiver. An explicit closed fixture declaration privately stages only its fixed no-follow runner/helper/fixture snapshot and may use `npm ci --ignore-scripts`, fixed Vite arguments, and local Chromium; it never reads `validation.commands`, package scripts, or arbitrary project commands. `jacques check run --sarif` emits only the deterministic SARIF 2.1.0 projection of the resulting diagnostics. No general runtime/a11y/screenshot, baseline adoption/authorization, CI annotations, compatibility/release, or full-matrix evidence exists. |
| 40 | Full deterministic test suite | 12 | testkit | clean-checkout full matrix | Planned |
| 41 | Adapter conformance | 4–8, 12 | adapter SDK | shared semantics/state/a11y matrix | In progress — a Unix-only, closed evidence/gap evaluator validates a scoped fifteen-item report, matching adapter descriptor, host-profiled lexical fixture facts, and two matching bounded descriptor-captured fixture trees. Separate React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite in-memory observers byte-pin their exact reports and 15 or 17 fixture files, prove selected pure adapter operations, deterministic capture- and test-plan rechecking with content-digest receipts, and one safe refusal. They always return `nonConformant` with `releaseEligible: false`. Each report remains 10 observed/static passes and 5 unsupported; no general runner, host scan, build, browser/native execution, screenshot capture or visual comparison, accessibility/state matrix, atomic-filesystem guarantee, or release-conformance evidence exists. |
| 42 | MCP conformance | 3, 12 | MCP | protocol, capability, and stale-write suite | In progress — a fixed standalone `jacques-mcp` child-process corpus exercises nine raw stdio/lifecycle/refusal scenarios against the compiled binary, and a repeated real-child pass covers every advertised standalone read-only tool/resource with clean EOF, output isolation, fixture immutability, and path-free output. This is not general client interoperability, partial-write timing, cancellation/batch support, preview/daemon, persistence, stale-write, remote transport, or full protocol conformance. |
| 43 | Fixture repositories | 0, 12 | testkit | topology/adapter/security fixture inventory | Planned |
| 44 | Fuzzing | 12 | core + runtime | scheduled fuzz corpus and regression handling | Planned |
| 45 | Mutation testing | 12 | core + testkit | mutation score and reviewed survivals | Planned |
| 46 | Reproducibility | 1, 12 | release | independent deterministic build comparison | Planned |
| 47 | Documentation | every phase, 12 | docs | tutorial/reference/release review | In progress |
| 48 | Example projects | 4–11 | samples | clean-start sample verification matrix | Planned |
| 49 | OptionLab reference implementation | 10 | reference implementation | preserved-shell migration and review evidence | Planned |
| 50 | Toolkit novice-usability validation | 5, 12 | Studio + skills | task charter, observation, and remediation evidence | Planned |

## Section-75 acceptance cross-check

The section-75 categories are an additional gate grouping, not alternatives to
the 50 items above:

| Category | Evidence owner | Primary phases |
|---|---|---:|
| Core | kernel + runtime + release | 1, 12 |
| Contracts | contracts + registry | 2, 12 |
| Agent experience | skills + MCP + plugin | 3, 12 |
| Surfaces | adapter SDK + all adapters | 4–8, 12 |
| Design tools | design-source + interop | 9, 12 |
| Presentation Studio | Studio + daemon | 5, 12 |
| MCP | MCP + runtime | 3, 12 |
| Design systems | governance + topology | 10–11, 12 |
| Quality | validator + testkit | 2–8, 12 |
| Security | runtime + MCP + Studio + release | 1–3, 5, 9, 11–12 |

## Certification rule

The final release report must link each row to immutable or reproducible
evidence and record the source revision hash it was evaluated against.
Unresolved rows block a first complete production release; they cannot be
waived by calling a subset a “complete system.”
