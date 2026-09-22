# JACQUES requirements traceability

## Current status

The exact authoritative specification is preserved in
[JACQUES-SPEC.md](JACQUES-SPEC.md). The machine ledger in requirements.yaml now
tracks all 98 uppercase MUST and MUST NOT Markdown blocks found by the
deterministic scanner in that unmodified source.

The completed implicit-normativity pass additionally classifies all 30 bounded
non-uppercase candidates. Fourteen independently testable commitments are
recorded as `IMP-001` through `IMP-014` under `independentRequirements` in the
same ledger; five are linked to existing `SPEC-*` requirements, four are
release gates, and seven are explanatory. The source-bound reviewed ledger is
[normativity-classifications.yaml](normativity-classifications.yaml).

This is source coverage, not a claim that all 98 obligations are implemented.
Every ledger row is currently planned unless verified evidence says otherwise.
The release scope is additionally indexed in
[RELEASE-GATES.md](RELEASE-GATES.md), which maps the 50-item production
definition of done and section-75 categories to delivery phases.

## Why the source is not annotated

The imported file is a user-supplied authoritative Markdown artifact. Adding
adjacent markers would alter its bytes and turn a source-preservation task into
an editorial rewrite. The ledger therefore uses the source-preserving
reconciled-blocks coverage mode:

- Each source block receives a deterministic neutral ID in source order
  (SPEC-001 through SPEC-098).
- Each row records start line, end line, whitespace-normalized SHA-256, owner,
  status, and required acceptance evidence.
- Validation requires a one-to-one mapping: no missing normative block,
  duplicate claim, orphaned ledger row, moved range, or wording-hash drift is
  allowed.
- The existing adjacent-marker mode remains available for authored
  specifications where markers are part of the source contract.

Run the following to inspect the exact mapping and validate it:

    cargo run -p jacques-cli -- requirements reconcile docs/JACQUES-SPEC.md --json
    cargo run -p jacques-cli -- requirements validate docs/JACQUES-SPEC.md docs/requirements.yaml
    cargo run -p jacques-cli -- requirements candidates reconcile docs/JACQUES-SPEC.md --json
    cargo run -p jacques-cli -- requirements candidates validate \
      docs/JACQUES-SPEC.md docs/requirements.yaml docs/RELEASE-GATES.md \
      docs/normativity-classifications.yaml

## Ownership map

The neutral IDs intentionally avoid prematurely inventing semantic taxonomy.
Their accountable subsystem is assigned from the source area and execution
plan:

| Source area | Primary owner | Delivery phase |
|---|---|---:|
| Authority, goals, non-goals, source hierarchy | governance | 0 |
| Lockfile, workspace, topology, persistence | repository protocol | 1 |
| DESIGN.md and canonical contracts | design contracts | 2 |
| Kernel/runtime boundaries | kernel runtime | 1 |
| Adapters and surface conformance | adapter SDK | 4–8 |
| Tool and asset interoperability | design-source interop | 9 |
| Brand and presentation registry | brand registry | 2 |
| Presentation Studio | presentation Studio | 5 |
| MCP and CLI | jacques-mcp and jacques-cli | 3 |
| Skills, plugins, external binding | skills plugin | 3 |
| Harness integration | harness integration | 3 |
| Application policy and UI quality | application policy | 2 |
| Validation and CI | validation CI | 3, 12 |
| Security, remote operation, telemetry, versioning | runtime security | 1, 11–12 |
| Offline/distribution | distribution | 11 |

## Completed implicit-normativity boundary

The first exact-source pass deliberately tracked RFC-uppercase normative
blocks. The completed second pass does not silently declare every lowercase
use of “must,” “required,” “never,” “cannot,” acceptance predicate, or
delivery statement to be an independent requirement.

Each bounded candidate in the exact source is now classified as one of:

1. An independent requirement added to the ledger.
2. A restatement linked to an existing requirement.
3. Explanatory text with no independent test obligation.
4. A release gate tracked in RELEASE-GATES.md.

[NORMATIVITY-CANDIDATES.md](NORMATIVITY-CANDIDATES.md) defines the bounded
triage protocol; `normativity-classifications.yaml` is the machine-readable
review result. Neither supersedes the imported source.

## Evidence rules

- Planned: accepted source scope; no complete evidence yet.
- In progress: a bounded artifact or test exists but does not satisfy the full
  source obligation.
- Verified: all stated acceptance evidence passes and has been reviewed.

A requirement cannot become verified because a plan, prototype, screenshot, or
agent narrative exists. It needs the deterministic or explicitly approved human
evidence named in its ledger row.
