# JACQUES Vue, Solid, and Svelte static adapters

`jacques-adapter-web` is a pure, deterministic planning foundation for Vue, Solid,
and Svelte. It consumes an in-memory safe snapshot, detects declared framework
evidence, indexes bounded component evidence, validates CSS Modules/private Ark
UI/generated-binding boundaries, and emits content-addressed binding, bridge,
fixture, capture, and test-plan artifacts.

Solid component indexing is deliberately lexical and bounded: direct exported
function declarations and direct arrow initializers are accepted, while
factories and wrapper callbacks are refused rather than treated as parsed
components.

Its descriptor claims only static planning: detection, component indexing,
binding generation, structural validation, and fixture/capture/test plans. Read
authority is limited to `package.json`, `src`, and optional Vite configuration;
proposed writes are limited to `src` and `.jacques`. Generated CSS, TypeScript,
and JSON are escaped or serialized for their target, and normalization
collisions are rejected.

The pure planner exposes two further narrow Vue 3 + Vite artifact APIs:
`plan_vite_presentation_bindings` and `plan_vite_dev_bridge`. The CLI/runtime
use the first only for a declared `jacques/vue` surface with exactly one
`src/main.ts` or `src/main.js` entry that explicitly side-effect imports
`./jacques.presentation.generated.css`. That host route can plan, atomically apply,
and validate only the generated CSS file on Unix; it does not change the
adapter's descriptor or claim runtime support.

The bridge planner additionally supports direct Solid/Vite and Svelte/Vite
shapes. Solid requires `solid-js`, exactly one `src/main.tsx` or `src/main.jsx`,
and the generated-CSS side-effect import; Svelte requires `svelte`, exactly one
`src/main.ts` or `src/main.js`, and that import. Both return a content-addressed
`src/jacques.dev-bridge.ts` artifact but do not write it. The checked-in Vue/Vite,
Solid/Vite, and Svelte/Vite fixtures import their respective bridges and call
their installers only in Vite development mode. Each creates one frozen,
read-only inspection global with planner-derived component IDs and browser-
resolved generated CSS properties; none has a transport or mutation channel.
Production Vite builds exclude the globals. The adapter never installs or
executes these artifacts; the CLI can only persist one compiled, planned source
artifact and never executes it.

The CLI can also plan, atomically apply, and validate these existing bridge
artifacts for all four direct Vite hosts through
`jacques generate <framework>-dev-bridge plan|apply|validate`. The plan binds the
same declared surface, adapter version, registry, fixed package/Vite/entry
states plus the bounded adapter-indexed component sources under `src/`,
generated root, and target precondition as generated CSS. During apply it
reconstructs and compares that bridge plan while holding the cooperative lock.
It writes
only `src/jacques.dev-bridge.ts`; it never adds an import or changes application
source.

This proves bounded development-only Vue/Vite, Solid/Vite, and Svelte/Vite
bridge projections, not browser conformance. SSR/Nuxt/SolidStart/SvelteKit
support, routing/state behavior, responsive and accessibility matrices,
screenshot conformance, executable Solid/Svelte bindings, and full adapter
conformance remain unimplemented.
