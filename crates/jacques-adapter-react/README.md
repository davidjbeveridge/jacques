# JACQUES React adapter

`jacques-adapter-react` is the first deterministic React/CSS Modules adapter slice.
It consumes an in-memory workspace snapshot and a validated presentation
registry, detects an evidence-backed React surface, indexes explicitly exported
components, checks CSS Modules and Ark UI ownership boundaries, and produces
content-addressed plan artifacts for bindings, a proposed dev-bridge contract,
fixture host, capture, and test planning. The descriptor advertises React only;
it does not advertise Tauri conformance or runtime inspection. Reads are
bounded to `package.json`, the detected `src/` or `app/` topology, and Vite
configuration evidence; proposed source artifacts target that detected root.

The adapter itself remains pure and performs no filesystem I/O. The CLI/runtime
use its React/Vite binding artifact to plan, apply, and validate exactly
`src/jacques.presentation.generated.css` for a declared React/Vite surface with an
explicit entry import; that host path is separately scope-checked and
atomically applied on Unix.

Component indexing is deliberately lexical and bounded: direct exported function
declarations and direct arrow initializers are accepted, while factories and
wrapper callbacks are refused rather than treated as parsed components.

The adapter itself performs no filesystem I/O, writes, build invocation,
browser control, screenshot capture, or runtime bridge execution.
`plan_vite_dev_bridge` emits a versioned TypeScript read-model bridge for the
same narrow React/Vite surface. The CLI can plan, atomically apply, and validate
only that fixed `src/jacques.dev-bridge.ts` artifact through
`jacques generate react-dev-bridge plan|apply|validate`; its plan binds the
declared surface, adapter version, registry, fixed Vite inputs, and bounded
adapter-indexed component sources, and rebuilds them under the cooperative
apply lock. The checked-in fixture explicitly imports that planned source and
installs it only in Vite development mode with its declared surface ID. It
exposes one frozen, non-enumerable global with a read-only
`inspect()` snapshot of generated component IDs and resolved CSS properties;
it has no transport, storage, preview override, or mutation API.

The repository has a separate locked React/Vite fixture build and a bounded
live-browser smoke check. Together they prove that the generated CSS and this
one fixture-installed bridge are consumable by Vite. They do not establish
Studio/daemon connectivity, runtime bridge execution by a user application,
Next.js or streaming SSR, routing or state conformance, screenshot matrices,
other React hosts, or full adapter conformance. One separate production entry
in this locked fixture does verify server markup, hydration readiness, and one
hydrated click handler locally; that is fixture evidence only.
