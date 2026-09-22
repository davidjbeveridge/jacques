# ADR 0016: React static adapter foundation

## Status

Accepted for the first implementation slice.

## Decision

JACQUES provides `jacques-adapter-react` as a pure, deterministic React DOM and CSS
Modules read-model adapter. It consumes an in-memory, traversal-free workspace
snapshot and a resolved presentation registry. It detects an explicit React
dependency and source root, indexes only explicit exported uppercase React
declarations, validates directly observable CSS Modules and Ark UI ownership
boundaries, and produces content-addressed artifacts for presentation bindings,
proposed development-bridge contracts, fixture hosting, screenshot capture,
and test planning. Its descriptor advertises React snapshot planning only: it
does not claim Tauri conformance, runtime inspection, or bridge installation.
Reads are bounded to manifest, source-root, and Vite configuration evidence;
proposed source artifacts target the detected `src/` or `app/` root.

The adapter neither accesses disk nor runs a package manager, build command,
browser, screenshot tool, dev server, or external adapter process. Its bridge,
capture, fixture, and test outputs are plans. They do not attest that a runtime
bridge, visual capture, installation, or build has succeeded. ADR 0022 adds a
separate bounded CLI/runtime host for one React/Vite generated CSS artifact;
it does not change this adapter's pure contract.

## Consequences

This satisfies a testable subset of the §14.2 contract without pretending the
§14.3 conformance baseline has been completed. The bounded host still must be
joined to `jacques-adapter-api` session permissions and broader execution evidence
before it becomes a complete adapter host. Full React support also
still requires routing/runtime inspection, SSR and hydration behavior, runtime
state/accessibility evidence, user-surface build invocation, browser fixtures, and
screenshot comparison.
