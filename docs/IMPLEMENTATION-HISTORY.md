# Jacques

Reusable design-system skills for coding agents, backed by deterministic UI tooling.

Jacques is the project name for the toolkit developed as JACQUES (Agentic Interface
System Toolkit). Its current executable remains `jacques` and its entry skill remains
`jacques`.

Use the `jacques` skill in your own project to establish design rules,
plan a UI change, implement it, and check the result. The six specialist skills
cover adoption, design, planning, implementation, evolution, and review. They
are procedures for an agent; ordinary UI changes do not require an agent team.

The Rust `jacques` executable handles supported validation, generation, drift checks,
and safe writes without model calls. The skill and CLI names are stable so
existing installations and project manifests continue to work.

## Start here

Build and install locally from this repository:

```sh
cargo build --locked -p jacques-cli
node scripts/install-local.mjs
```

Then ask Codex in the project you want to work on:

> Use the jacques skill to set up this project's design system. Inspect
> the existing UI and conventions, add the minimum reusable design guidance and
> supported configuration, and verify it. Keep the work scoped to setup.

For a later change:

> Use jacques to implement this UI change: [describe the change]. Reuse
> the project's design rules, preserve behavior, and verify the affected screen.

The installer defaults to `~/.codex/skills` and `~/.local/bin/jacques`. It supports
explicit project-local destinations, repeat installation, and protection of
locally modified files. See [installation details](docs/LOCAL-INSTALL.md).
Project adoption is a separate step: installation alone does not create a
project's design rules or manifest. The executable must be on PATH or invoked
by its installed path.

## What is ready

The seven reusable skills and deterministic toolkit are available for local
development. Studio was the first consumer proof: installed Next.js bindings,
registry-managed styling, and a redesigned Strategy Library with verified
browser and authenticated workflows. Studio is an example consumer, not a
dependency or the purpose of this repository.

The full tool is still in development. Second-project reuse, the visual editing
application, broader platform/integration proof, and full production release
certification remain on the [delivery roadmap](docs/EXECUTION-PLAN.md).
See [current verification and limitations](docs/BUILD-STATUS.md).

## Technical background

The detailed implementation narrative below is historical development context;
the delivery roadmap and build status above determine current work.

JACQUES is the Jacques: a local-first, deterministic
system for defining, generating, validating, and evolving application interface
systems across web and native surfaces.

The repository is in active construction. The scope is intentionally broad;
delivery is sequenced through independently verifiable vertical slices rather
than reduced to a React-only or CLI-only product.

- Product specification: docs/JACQUES-SPEC.md
- Delivery plan: docs/BUILD-PLAN.md
- Production-release gate index: docs/RELEASE-GATES.md
- Requirement traceability: docs/REQUIREMENTS.md
- Local lockfile contract: docs/LOCKFILE.md
- First-party workflow skills: skills/jacques/ and skills/*-jacques/
- Architecture decisions: docs/adr/

## Current slice

The initial Rust workspace establishes a versioned workspace manifest,
presentation registry, typed operation envelope, deterministic diagnostics,
DESIGN.md validation, a local-only generated lockfile, and one safe plan/apply
vertical slice. The lockfile records the current workspace, declared registry,
and surface adapter requirements in canonical JSON. It deliberately leaves
package, brand, consumer, remote-system, and synchronization state empty or
null until those resolvers exist. `jacques lock generate` prints it; no lockfile
write or synchronization route exists yet. `jacques lock validate` reads only the
fixed workspace-root `jacques.lock.json` and rejects drift or noncanonical
formatting. `jacques check --ci` runs that complete implemented fast tier. `jacques
check plan|run --changed <repository-relative-path>` also provides a pure,
change-aware selection for those four checks. The bounded `--tier ui` adds
static, in-process React/Vue/Solid/Svelte surface checks from a no-follow local
source snapshot. An explicit fixture declaration can additionally select a
fixed trusted-source SSR/hydration runner; the CLI stages its bounded no-follow
runner, helper, and fixture snapshot privately, then that closed self-test may
run `npm ci --ignore-scripts`, fixed Vite arguments, and local Chromium.
Neither route reads or executes `validation.commands`, package scripts, or
arbitrary project commands.
`jacques check run --sarif` emits only a deterministic SARIF 2.1.0 projection of
the resulting diagnostics; it cannot be combined with `--json` and is not
available on the legacy or planning forms. Unsupported adapters fail
explicitly. Compatibility and release tiers still refuse rather than silently
falling back. See [the check-tier boundaries](docs/CHECK-TIERS.md).

The first standalone component-contract slice adds a framework-neutral authored
YAML contract with a checked-in schema, closed semantic API vocabulary,
declared states, overflow policy, required stress-fixture declarations,
accessibility and responsive intent, semantic presentation variables, and
declarative implementation/consumer lifecycle data. It validates the authored
contract only: it does not claim an adapter implementation, rendered
accessibility behavior, registry linkage, generation, or component promotion.

The first component-registry slice adds a versioned authored index of known
component contracts, lifecycle status, ownership/layer, consumer version
requirements, and semantic impact roots. `jacques component registry
inspect|validate` performs deterministic, read-only validation. Optional
contract content may be supplied to the Rust API for identity/version/
ownership/layer checks; the CLI does not open referenced paths. This is
registry groundwork only: it does not crawl source, promote or mutate
components, access external repositories, or claim completion of Phase 10.

The first standalone UI-change-packet slice records a feature or flow's
authored outcome, content hierarchy, states and ordered flow, responsive and
accessibility intent, state/data ownership, component and presentation
requests, affected surfaces, risks, fixtures, acceptance criteria, and
workflow/approval metadata. It validates declared relationships only; it does
not create a plan, apply a change, prove a review, or verify an implementation.

The first standalone brand-snapshot slice records intrinsic brand values and
declared provenance in a versioned offline YAML contract. Its hash, source, and
asset paths are syntactically validated declarations only. It is not yet
selected by `jacques.yaml`, mapped into application variables, or recorded in
the lockfile.

The first `DESIGN.md` exchange slice is read-only. `extended-jacques` preserves a
valid input byte-for-byte; `strict-stitch` emits only conservatively validated
pinned public frontmatter keys and reports every removed JACQUES or foreign key.
`jacques design contract flatten --workspace <dir> --surface <declared-id>` adds a
separate Unix-only, descriptor-relative/no-follow, 1 MiB-bounded layered route:
it requires an explicit one-to-one `design.surfaceContracts` leaf binding and
declared `x-jacques.extends` chain, accepts only byte-lossless raw block
composition, and returns no partial source or digests when unavailable. It
never opens the registry, scans for documents, writes, or resolves unnormed
a dedicated token-only preflight uses the same libyaml grammar as the YAML
deserializer before it may parse values; its narrowly reviewed unsafe wrapper
does not expose pointers, parser errors, or YAML values to the rest of JACQUES.
The first DTCG route emits real 2025.10 JSON only from
a single-mode, alias-free registry with direct color, dimension, and unquoted
font-family values. A successful DTCG result is explicitly lossy because the
portable token file omits JACQUES registry identity and mode metadata; it returns
unavailable issues for anything it would otherwise flatten or discard. Broad
layer semantics, import/reconcile edits, drift detection, export writes, and
design-tool integration remain incomplete.

The first Affinity slice is also read-only and explicit:
`jacques design inspect|validate affinity --workspace <dir> --sidecar <repository-relative-path>`
(with `jacques design affinity inspect|validate` retained as a nested alias)
validates a v1 YAML sidecar, an opaque native source, and declared SVG/PNG
exports. On Unix it opens the workspace once and reads every declared file
descriptor-relatively without following links; other hosts refuse this route
until equivalent safety exists. It validates digests and bounded portable
evidence, returns a sanitized summary rather than arbitrary sidecar extensions,
and never launches or parses Affinity. Package/import/diff/watch, asset writes,
native application automation, cross-tool comparison, and design-tool
round-trip/conformance evidence remain planned.

The first Penpot slice is likewise read-only and explicit:
`jacques design inspect|validate penpot --workspace <dir> --bundle <repository-relative-path>`
(with `jacques design penpot inspect|validate` retained as a nested alias). It
validates a v1 export bundle, an opaque-but-valid JSON export, and declared
SVG/PNG/PDF evidence. On Unix it uses the same descriptor-relative,
no-symbolic-link local reads; other hosts refuse the route until equivalent
safety exists. Its result redacts upstream project/page/node/provenance and
extension values. It has no live Penpot API, component/page/token/layout/flow
mapping, controlled import, comparison, change-packet, or round-trip support.

Figma is optional and has the same offline handoff shape:
`jacques design inspect|validate figma --workspace <dir> --bundle <repository-relative-path>`
(with `jacques design figma inspect|validate` retained as a nested alias). It
validates one manually saved opaque JSON export plus declared SVG/PNG/PDF
exports with descriptor-relative, no-symbolic-link local reads on Unix. Its
result redacts upstream identifiers and extension values. It never needs a
Figma seat, Figma MCP, token, API, browser, or live connection; native `.fig`
files, import, comparison, change packets, loss reports, and round trips remain
out of scope. See [the Figma export-bundle contract](docs/FIGMA-EXPORT-BUNDLE.md).

The first cross-agent interoperability slice is a vendor-neutral,
offline `jacques-context-packet` v1. It explicitly names selected consumers
(Stitch, Claude, Codex, Cursor, and/or GitHub Copilot) and digest-binds local
materials without exposing their contents in inspection output. It is a safe
handoff reference, not a live integration, prompt delivery path, or vendor
compatibility claim. See [the context-packet contract](docs/CONTEXT-PACKET.md).

The standalone `jacques-mcp` binary remains the safe MCP 2025-06-18 inspection
foundation: four manifest-scoped, read-only inspection tools and four stable
`ui://` resources with no caller-selected paths, writes, shell/Git/code
execution, or listener. `jacques mcp --workspace <dir>` co-hosts that stdio surface
and the loopback Studio daemon so their finite get/apply/undo/redo/reset preview
operations use one in-memory session. Preview input and history are bounded,
id-less JSON-RPC cannot mutate it, and a stopped co-hosted listener invalidates
the shared session.

One explicit exception is launch-bound reviewed registry persistence:
`jacques mcp` may receive both
`--presentation-registry-plan-file` and
`--presentation-registry-review-evidence`. It then exposes only one redacted
review resource plus `ui.presentation.persist.get` and
`ui.presentation.persist`. The apply request cannot name a path or value; it
must exactly echo the exposed plan ID, variable, mode, and before/after digests,
and the shared preview must currently prove that exact accepted value. The
runtime rechecks under the preview lock immediately before the source writer;
a changed write closes the session. MCP cannot bind a reviewed `DESIGN.md`
plan, generate a plan, or become a general writer. Bare `jacques mcp` remains
nonpersistent. This is still not batching, cancellation, IPC, full MCP
conformance, or a general persistence service. A bounded in-memory v1
transcript corpus locks the existing nonpersistent framing, lifecycle,
inspection, preview, and safe-refusal behavior without claiming the missing
capabilities. A separately launched `jacques serve` and `jacques-mcp` do not share
preview state; see
[docs/MCP-PREVIEW.md](docs/MCP-PREVIEW.md) and
[docs/MCP-CONFORMANCE.md](docs/MCP-CONFORMANCE.md).

The first harness slice is repository-scoped: `jacques harness detect` and `jacques
harness inspect` identify only fixed local instruction, skill, MCP-config,
hook, and command signals. `jacques harness integrate --target codex --dry-run`
produces a stable proposal and revision for missing JACQUES pointers in root
`AGENTS.md`. `--write --expected-revision <digest>` is the sole supported
mutation: it rechecks the reviewed workspace identity, manifest, and instruction
bytes, preserves existing instructions, appends only missing canonical pointers
through a no-follow non-destructive append or exclusive create, and verifies
the visible result. User-home/host configuration, arbitrary
scans, other harness files, bootstrap, and export remain unsupported.

The skill-routing foundation validates checked-in static evaluation cases in
memory. It proves the exact canonical `jacques` entry, each scenario's
full fixed specialist sequence, descriptor-declared mutation authority at every
binding point, and supplied `interface-intuition-audit` cold-pass ordering
metadata agree. It neither executes
skills nor simulates arbitrary prompts, scans host/user skills, or grants
mutation authority.

The first Presentation Studio slice lives in
[`studio/presentation-studio/`](studio/presentation-studio/). It is a
noncanonical local visual Studio with reversible preview state and an explicit
review-only packet. `jacques-runtime` provides its in-memory, revision-bound
preview-session store, and `jacques serve --workspace <dir>` connects the packaged
Studio to one bounded loopback session: it validates the workspace and
registry, serves fixed embedded assets, and exposes nonce-authenticated
same-origin bootstrap/inspect/apply/undo/redo/reset requests. `jacques mcp`
co-hosts MCP against that same session in one process. The launch nonce is a
256-bit value in the URL fragment only; the Studio client removes it from the
URL, keeps it only in session storage, and uses server-owned snapshot state for
review readiness. By default there is no CORS, arbitrary file route,
persistence, multiprocess MCP sharing, watcher, remote tunnel, runtime bridge,
or repository mutation. An explicit `jacques serve` launch
with both `--plan-file` and `--review-evidence` binds exactly one already
accepted review-bound `DESIGN.md` replacement. Studio then shows only its
redacted metadata and can apply it only after an exact, separate confirmation;
it never converts or saves the current preview state. There is still no generic
repository-write API. Preview value grammar and history are bounded by the Rust
authority; if the co-hosted listener stops, it invalidates the shared preview
session.
Run the Studio build/package checks with
`bash scripts/validate-studio.sh`.

The registry now has one separate reviewed persistence route:
`jacques registry persist plan|apply` can change one existing editable direct
`variables[id].values[mode]` literal in the manifest-declared registry. The
plan is private and content-addressed; CLI and Studio expose only redacted
metadata. `jacques serve` can bind that accepted plan with
`--presentation-registry-plan-file` and
`--presentation-registry-review-evidence`, but never alongside a reviewed
`DESIGN.md` plan. `jacques mcp` accepts the same pair for its one launch-bound,
redacted `ui.presentation.persist` route, but never accepts a reviewed
`DESIGN.md` plan. In either surface, that registry plan can apply only after
the current nonpersistent preview has the plan mode, no active profile, and
exactly one override/resolved value matching the planned variable and after
value; the runtime checks again immediately before the write. This does not
save arbitrary preview state, create plans, or grant general MCP write
authority. See
[REVIEWED-REGISTRY-CHANGE.md](docs/REVIEWED-REGISTRY-CHANGE.md).

The first concrete cross-surface parity slice is the read-only
`jacques-presentation-inspection/v1` projection. `jacques registry inspect --json`,
MCP `ui.presentation.get`, and the daemon-backed Studio bootstrap expose the
same semantic registry identity, mode graph, sanitized variable metadata,
resolved defaults, and diagnostics. This is verified against the minimal
fixture; it does not claim full Studio/MCP planning, mutation, persistence, or
runtime-bridge parity.

The explicit local Studio demo is also the bounded target for the
interface-intuition audit evidence fixture. It has one captured, local,
reversible cold pass and rendered journey report, with separately labeled
non-sensitive cold-pass and later behavioral artifacts. The verifier checks
that evidence and a synthetic pending record still fails. This is not a full
automated browser suite or accessibility-conformance claim; see the report's
coverage limits. Exercise the verifier contract with
`bash scripts/test-interface-intuition-evidence.sh`.

React and Vue now each have one bounded generated-binding route:
`jacques generate react-bindings plan|apply|validate` and
`jacques generate vue-bindings plan|apply|validate`. Each accepts only its declared
adapter on a Vite `src/` surface whose fixed framework-specific entry explicitly
imports the generated stylesheet. It plans, safely materializes, and validates exactly
`src/jacques.presentation.generated.css`. Plans bind the manifest, registry, fixed
package/Vite/entry input candidates, adapter version requirement, and prior
target state. Every candidate is represented by a `FileState`, including
required absence; the ordered records are digested and rechecked
descriptor-relatively. Unix application performs a final name-based target
check immediately before rename and is atomic for cooperating JACQUES writers
protected by `apply.lock`. POSIX has no portable content-conditional rename,
so noncooperating same-UID writers can race any source or authority check;
only the target receives the final immediately-pre-rename recheck. That is
outside the cooperative model. The checked-in React/Vite
and Vue/Vite fixtures build from locked dependencies with
`bash scripts/validate-react-vite-fixture.sh` and
`bash scripts/validate-vue-vite-fixture.sh`. Each fixture also imports a
planned, versioned, read-only development bridge and has a bounded live-browser
smoke check for its normalized inspection snapshot. The four direct Vite hosts
also expose `jacques generate <framework>-dev-bridge plan|apply|validate`: it writes
only the existing generated bridge target, never an import, and reconstructs
its bounded component-source snapshot under the cooperative apply lock. The
snapshot allows at most 512 tree entries, 64 directories, 16 levels, 256
supported source files, 256 KiB per source, and 4 MiB total. This
does not add Studio/daemon transport, runtime mutation, or full
adapter-conformance evidence. A separate production entry in the locked
React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite fixtures proves server HTML
and client hydration locally. Each also proves one common bounded behavior
contract: a controlled toggle, an uncontrolled input retained across that
controlled rerender, slot/children content, child-to-parent event flow, and
CSS Modules-scoped two-pixel frame styling. The same named toggle is driven
through Enter and Space with local Chromium CDP, and its focused pressed state
plus visible polite live status are checked in the browser accessibility tree.
This is not Next.js/Nuxt/SolidStart/SvelteKit, streaming, general
routing/state, keyboard traversal, screen-reader-announcement, accessibility
or visual-conformance, or general-host evidence. Their descriptor- and
process-group-contained browser checks run only on macOS and Linux and fail
closed elsewhere until equivalent containment exists.
`jacques adapter conformance run-react-vite`, `run-vue-vite`, `run-solid-vite`, and
`run-svelte-vite` additionally perform closed, in-memory observations on their
byte-pinned fixture inputs and a compiled-in registry: framework planning,
static checks, deterministic replanning, and one safe refusal. They make no
writes, subprocess, network, browser, runtime, or accessibility call and
always report `nonConformant` with `releaseEligible: false`; they are not
general adapter runners or release-conformance evidence.

Solid and Svelte now have the equivalent bounded generated-binding routes:
`jacques generate solid-bindings plan|apply|validate` and
`jacques generate svelte-bindings plan|apply|validate`. Each accepts only its
manifest-declared direct Vite surface: Solid requires `solid-js` and exactly
one `src/main.tsx` or `src/main.jsx` entry; Svelte requires `svelte` and exactly
one `src/main.ts` or `src/main.js` entry. The selected entry must explicitly
side-effect import `./jacques.presentation.generated.css`. The routes plan, apply,
and validate exactly that generated CSS target, binding the input, registry,
manifest, and target state. Unix apply is cooperative-lock protected and
atomic, with descriptor-safe input checks and a final name-based target check
immediately before rename. Checked-in Solid/Vite and Svelte/Vite fixtures build
and run bounded browser smoke checks. Solid/Vite and Svelte/Vite each have one
locked, macOS/Linux-only production SSR/hydration fixture with explicit
client/server compilation, server HTML, a hydration bootstrap, a hydrated click
proof, manifest-only static asset serving, production dev-bridge exclusion, and
one shared behavior-parity probe. The probe covers a controlled toggle,
uncontrolled input preservation, slot/children content, child event flow, and
CSS Modules-scoped two-pixel frame styling across all four Vite fixtures. This
does not rewrite source imports, add Studio/daemon/MCP transport or mutation,
add SolidStart/SvelteKit/native support, or claim full adapter conformance.

React Native now also has a locked Expo fixture that consumes checked-in native
token and typed four-state fixture projections from `src/App.tsx`. Running
`bash scripts/validate-react-native-expo-fixture.sh` verifies the exact Rust
projections, type-checks the app, checks its canonical Expo configuration, and
generates an iOS project in a fresh temporary copy before exporting an iOS
Hermes bundle. The generated project must contain its `Podfile`, Xcode project,
Info.plist, and declared bundle identifier. The fixture also compiles explicit
state controls, stable test IDs, and accessibility attributes. This proves
typed fixture source, deterministic native-project generation, and one iOS
JavaScript/Hermes bundle without mutating the fixture; it does not prove iOS
compilation, a simulator or device run, accessibility or interaction behavior,
native bridge support, or adapter conformance.

Solid now has one additional bounded development-bridge projection:
`plan_vite_dev_bridge` accepts only a direct `solid-js` Vite `src/` surface
with exactly one `src/main.tsx` or `src/main.jsx` entry that side-effect imports
the generated stylesheet. It returns a content-addressed, inert-on-import
`src/jacques.dev-bridge.ts` plan; the checked-in fixture installs it only in Vite
development mode. This adds no source-import rewriting, runtime mutation,
Studio/daemon transport, SSR/SolidStart/native support, or full adapter
evidence. `bash scripts/validate-solid-vite-fixture.sh`
also runs a bounded local-browser smoke against the locked fixture: page
identity, nonblank render, fresh-console health, the exact normalized bridge
snapshot, and global immutability. It is not broader browser conformance.

Svelte also has the equivalent bounded bridge projection for a direct `svelte` Vite
`src/` surface with exactly one `src/main.ts` or `src/main.js` entry and the
generated stylesheet import. Its fixture installs the inert-on-import plan only
in development, and the locked production build excludes its global. This
bridge adds no source-import rewrite or generated-CSS persistence beyond the
separate generated-binding route, Studio/daemon transport, SvelteKit/native
support, or full adapter evidence.
`bash scripts/validate-svelte-vite-fixture.sh` runs the same bounded local
browser smoke for the Svelte fixture only. The smoke requires a local
Chromium-family executable; set `JACQUES_CHROME_BIN` when it is not discoverable
from Puppeteer's local headless-shell cache. It is not full browser conformance.
SwiftUI now also has static planning plus a deterministic, no-dependency
SwiftPM/macOS fixture package. Its checked-in projection byte-matches the
native planner; a fresh copy executes typed state/bridge verification and
builds a real Mach-O SwiftUI app host. An explicit macOS runtime check opens
that temporary app, verifies the default state and inspection output, activates
the labeled Loading control through accessibility APIs, verifies the updated
state, and stops only the exact temporary process. This is still not Xcode or
iOS compilation, previews, simulator/device operation, Studio transport,
distribution, or full adapter-conformance evidence.
Compose remains a deterministic, fixture-backed static-planning foundation. Its
locked Android fixture byte-checks generated projections, declares typed
default/loading/empty/error inspection state and stable host/card/output test
tags, maps every fixture state explicitly to its card state, and declares
semantic content descriptions. Those are static source contracts, not Gradle,
emulator/device, runtime accessibility, interaction, or conformance evidence.

Before enabling the missing iOS or Android runtime routes, run
`bash scripts/preflight-native-runtime.sh --target all --format text`. It is an
opt-in, read-only prerequisite report with redacted check IDs; it never
installs tools, changes selected toolchains, builds, boots, or launches an app.
See [native runtime readiness](docs/NATIVE-RUNTIME-READINESS.md).
The external adapter protocol is similarly a hardened descriptor/session
contract rather than a claim that arbitrary third-party processes are hosted.

A plan can replace one declared DESIGN.md entry point only. On Unix, apply
holds a worktree-local lock beneath a stable workspace descriptor, reloads and
hashes the manifest, revalidates serialized plan content, publishes durable
intent before a deterministic descriptor-relative temporary file, and verifies
the final bytes. The persistent advisory lock survives process exit while its
OS-held lock does not; `jacques apply recover --workspace <dir> --json` reconciles
only that one bounded intent without applying pending content or restoring a
pre-rename target. It
deliberately refuses a group/other-writable workspace, traversed target parent,
runtime state directory, or target file rather than attempting a secure
conditional rename there. Other hosts safely refuse this mutation until they
have an equivalent scope-safe implementation. This is a foundation, not a
claim that every canonical contract or adapter exists yet.

~~~sh
cargo test --workspace
cargo run -p jacques-cli -- validate --workspace .
cargo run -p jacques-cli -- validate --workspace fixtures/minimal
cargo run -p jacques-cli -- registry validate design/presentation/registry.yaml
cargo run -p jacques-cli -- registry inspect design/presentation/registry.yaml
cargo run -p jacques-cli -- component validate fixtures/minimal/component-contract-button.yaml
cargo run -p jacques-cli -- component inspect fixtures/minimal/component-contract-button.yaml
cargo run -p jacques-cli -- component registry validate fixtures/minimal/component-registry.yaml
cargo run -p jacques-cli -- component registry inspect fixtures/minimal/component-registry.yaml
cargo run -p jacques-cli -- change validate fixtures/minimal/ui-change-packet-strategy-results.yaml
cargo run -p jacques-cli -- change inspect fixtures/minimal/ui-change-packet-strategy-results.yaml
cargo run -p jacques-cli -- review validate fixtures/minimal/review-bundle-strategy-results.yaml
cargo run -p jacques-cli -- review evidence --workspace . --descriptor fixtures/minimal/review-evidence-strategy-results.yaml --json
cargo run -p jacques-cli -- brand validate fixtures/minimal/brand-snapshot.yaml
cargo run -p jacques-cli -- brand inspect fixtures/minimal/brand-snapshot.yaml
cargo run -p jacques-cli -- lock generate --workspace .
cargo run -p jacques-cli -- lock validate --workspace .
cargo run -p jacques-cli -- check --workspace . --ci
cargo run -p jacques-cli -- requirements validate docs/JACQUES-SPEC.md docs/requirements.yaml
cargo run -p jacques-cli -- validate fixtures/minimal/DESIGN.md --profile jacques
cargo run -p jacques-cli -- inspect fixtures/minimal/DESIGN.md
cargo run -p jacques-cli -- design contract validate fixtures/design-contract/extended-jacques/DESIGN.md
cargo run -p jacques-cli -- design contract export --profile strict-stitch fixtures/design-contract/extended-jacques/DESIGN.md
cargo run -p jacques-cli -- design contract export --profile extended-jacques fixtures/design-contract/extended-jacques/DESIGN.md
cargo run -p jacques-cli -- design contract flatten --workspace fixtures/layered-design --surface web
cargo run -p jacques-cli -- design contract export --target dtcg fixtures/dtcg/simple-presentation-registry.yaml
cargo run -p jacques-cli -- design inspect affinity --workspace fixtures/affinity-sidecar --sidecar design/affinity/brand-system.affinity.yaml --json
cargo run -p jacques-cli -- design validate affinity --workspace fixtures/affinity-sidecar --sidecar design/affinity/brand-system.affinity.yaml --json
cargo run -p jacques-cli -- design inspect penpot --workspace fixtures/penpot-export --bundle design/penpot/brand-export.penpot.yaml --json
cargo run -p jacques-cli -- design validate penpot --workspace fixtures/penpot-export --bundle design/penpot/brand-export.penpot.yaml --json
cargo run -p jacques-cli -- design plan --workspace fixtures/minimal --path DESIGN.md --contents-file /path/to/proposed-DESIGN.md --json
cargo run -p jacques-cli -- design apply --workspace fixtures/minimal --plan-file /path/to/plan.json --json
cargo run -p jacques-cli -- generate react-bindings plan --workspace /path/to/react-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate react-bindings apply --workspace /path/to/react-vite-workspace --plan-file /path/to/react-bindings-plan.json --json
cargo run -p jacques-cli -- generate react-bindings validate --workspace /path/to/react-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate vue-bindings plan --workspace /path/to/vue-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate vue-bindings apply --workspace /path/to/vue-vite-workspace --plan-file /path/to/vue-bindings-plan.json --json
cargo run -p jacques-cli -- generate vue-bindings validate --workspace /path/to/vue-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate solid-bindings plan --workspace /path/to/solid-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate solid-bindings apply --workspace /path/to/solid-vite-workspace --plan-file /path/to/solid-bindings-plan.json --json
cargo run -p jacques-cli -- generate solid-bindings validate --workspace /path/to/solid-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate svelte-bindings plan --workspace /path/to/svelte-vite-workspace --surface web --json
cargo run -p jacques-cli -- generate svelte-bindings apply --workspace /path/to/svelte-vite-workspace --plan-file /path/to/svelte-bindings-plan.json --json
cargo run -p jacques-cli -- generate svelte-bindings validate --workspace /path/to/svelte-vite-workspace --surface web --json
bash scripts/validate-react-vite-fixture.sh
bash scripts/validate-vue-vite-fixture.sh
bash scripts/validate-solid-vite-fixture.sh
bash scripts/validate-svelte-vite-fixture.sh
cargo run -p jacques-cli -- check run --workspace . --tier ui --changed scripts/validate-vite-keyboard-accessibility.mjs --json
bash scripts/validate-foundation.sh
~~~

## Repository rules

- The Rust core has no filesystem, process, network, clock, or environment
  access. Runtime adapters own those effects.
- `jacques.yaml` declares workspace scope; invalid manifests cannot authorize
  filesystem reads of declared design documents or presentation registries.
- `design/presentation/registry.yaml` is the initial semantic registry; its
  mode/alias resolution runs in the deterministic core.
- `docs/requirements.yaml` ties every uppercase RFC-style source block to an
  owner, acceptance target, source range, and reviewed hash without modifying
  the imported authoritative Markdown.
- Generated artifacts and hand-authored extension regions must be explicit.
- The first generated-file mutation routes are the bounded React/Vite and
  Vue/Vite CSS bindings above. Lockfile generation remains read-only; other
  generated-file writes,
  cross-repository synchronization, and review-bundle mutations remain pending.
- A preview never counts as a saved repository change.
- No adapter or tool is considered supported without a capability declaration
  and conformance evidence.
The first screenshot slice is also local and read-only:
`jacques design inspect|validate screenshot --workspace <dir> --descriptor
<repository-relative-path>`. It validates one declared PNG/JPEG's safe local
path, SHA-256, and container dimensions. It does not capture, OCR, decode
pixels, inspect EXIF, upload, search for images, or make visual claims.

The parallel HTML capture slice reads one declared local UTF-8 `text/html`
file through `jacques design inspect|validate html --workspace <dir> --descriptor
<repository-relative-path>`. Its value-free lexical projection does not render,
execute, fetch, sanitize, browser-test, or expose HTML, URLs, titles, form
values, or extensions.

A separate fixture-only local HTML-to-screenshot runner composes those two
source-only routes without changing either contract. It renders one fixed
checked-in HTML file in a private loopback Chromium session at a fixed viewport,
checks a small declared DOM/accessibility-tree fact set, and validates a
temporary PNG through the existing screenshot route. It accepts no caller
input, blocks all but its exact loopback document request, retains no capture,
and proves neither a general browser adapter nor visual or accessibility
conformance. See [the fixture boundaries](docs/HTML-SCREENSHOT-EVIDENCE.md).

The bounded generic asset slice reads one explicitly declared SVG or PDF through
`jacques design inspect|validate asset --workspace <dir> --descriptor
<repository-relative-path> [--json]` (the nested `jacques design asset
inspect|validate` form is also accepted). Workspace-root-relative paths are
opened through a pinned descriptor-relative, no-follow handle with 256 KiB
descriptor and 16 MiB asset caps. SVG inspection
checks a static subset only; it is not a sanitizer and does not claim browser
safety or renderability. PDF inspection checks only container markers and
reports active content as unassessed. The route never discovers files, reads a
manifest or registry, uses the network, or writes.
