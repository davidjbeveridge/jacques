# ADR 0067: bounded change-aware fast-check planning

## Status

Accepted for the first executable change-aware CI slice.

## Decision

`jacques-core` owns one pure `jacques-check-plan/v1` planner. It accepts only a typed
manifest (when one parsed successfully), a requested check tier, and explicit
normalized repository-relative changed paths. It has no filesystem, VCS,
process, environment, clock, or network access.

The initial executable tier is deliberately limited to `fast`. It can select
only existing in-process validators for the manifest, declared `DESIGN.md`
entries, declared presentation registry, and fixed lockfile. The planner adds
manifest and registry preconditions where needed. A changed manifest or an
unclassified path selects the complete implemented fast tier. Invalid paths
and compatibility or release tier requests return stable diagnostics and no
partial plan; they never silently become a lower-tier request. ADR 0071 adds a
separate bounded static `ui` tier while preserving this fast-tier contract.

`jacques check plan` serializes that deterministic plan. `jacques check run` executes
only the selected in-process validators and returns a separate
`jacques-check-run/v2` result. It never discovers changes from Git/VCS, runs a
manifest-declared command, or grants subprocess authority. A malformed
manifest produces a manifest-only failing plan/run rather than a panic or an
attempt to read declared inputs. Existing bare `jacques check --ci` retains the
full implemented fast-tier behavior for compatibility.

## Consequences

This provides truthful change-aware selection and execution for the fast checks
that exist today. It does not provide baseline authorization, provider-specific CI
annotations, SARIF, type/static/CSS commands, UI runtime tests,
compatibility/release checks, VCS discovery, or the full deterministic test
matrix. The separate static UI tier remains source/generation evidence only;
future tiers must add explicit executable contracts and evidence instead of
being represented by this planner.
