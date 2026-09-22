# JACQUES Tauri static adapter

`jacques-adapter-tauri` deterministically reads a declared Tauri v2 configuration
from an immutable workspace snapshot. It detects only `src-tauri/tauri.conf.json`
and reports product, identifier, lexically workspace-resolved local
`frontendDist`, strict local HTTP(S) development URL, and declared window facts.
`frontendDist` supports only a local relative string path resolved from
`src-tauri/` (for example, `../dist` reports as `dist`); Tauri URL and list
forms are deliberately unsupported. It requires no executable because it does
not launch Tauri.

The adapter also proposes deterministic, content-addressed capture and test
plan JSON from that same configuration snapshot. These artifacts remain
in-memory and state `plan-only`; they do not capture, test, build, write, or
establish Tauri conformance.

This is not a Tauri build, native-window integration, menu implementation,
platform-capability inspection, screenshot run, or desktop conformance result.
Those require a pinned Tauri dependency graph and an available platform toolchain.
