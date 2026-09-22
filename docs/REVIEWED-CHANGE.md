# Reviewed DESIGN.md change

`jacques change plan` and `jacques change apply` are the first mutation-capable JACQUES
vertical. They are deliberately narrow.

The independently typed direct registry-value route is documented in
[REVIEWED-REGISTRY-CHANGE.md](REVIEWED-REGISTRY-CHANGE.md).

```text
jacques change plan --workspace <root> --packet <packet.yaml> \
  --path <declared-DESIGN.md> --contents-file <replacement.md> --json

jacques change apply --workspace <root> --plan-file <plan.json> \
  --review-evidence <evidence.yaml> --json
```

Planning reads only the named, repository-relative inputs and creates a canonical
`jacques-change-plan` v1 artifact in the runtime-owned private plan store. Its
redacted JSON result returns the artifact path, ID, and digests; use that returned
path as `--plan-file`. The private plan binds the exact packet, `jacques.yaml`,
optional presentation registry, target's prior digest, replacement digest, and
the single typed `ChangeSet`. It does not write product files.

Apply requires an accepted `jacques-review-bundle` resolved through
`jacques-review-evidence`. The bundle must bind the exact plan bytes as its
implementation plan and the exact packet bytes as its change packet. Before an
apply, JACQUES pins the workspace descriptor, acquires its worktree-local apply
lock, re-resolves the plan and evidence through that same pinned boundary, and
rejects plan, packet, manifest, registry, or target drift. A refusal writes
nothing.

`apply.lock` is a persistent, mode-0600 cooperative advisory-lock file. Its
exact marker bytes are stable and it is accepted only in descriptor-relative,
current-user, no-group/other-write state; Unix releases its advisory lock when
a process crashes, while the marker remains. A legacy or unknown lock file is
refused rather than replaced. Bounded DESIGN.md and generated CSS applies
durably publish one intent journal before their deterministic same-directory
temporary write. `jacques apply recover --workspace <root> --json` reopens and
reconciles that one journal without applying pending content or restoring
pre-rename contents. Malformed, noncanonical, orphan-staging, unsafe, or
ambiguous state is preserved as a no-overwrite conflict, and post-rename
`fsync` keeps the journal. This is not generic rollback, a multi-file
transaction, or cross-platform recovery.

The route uses descriptor-relative no-follow reads for selected inputs and the
existing atomic, descriptor-relative DESIGN.md replacement. Content-bearing
plans are stored only under `.jacques/plans/`; JSON output is metadata-only
and replacement text is never emitted.

## Optional Presentation Studio apply surface

`jacques serve` can expose this exact already-reviewed plan to the local Studio:

```text
jacques serve --workspace <root> --plan-file <private-plan.json> \
  --review-evidence <evidence.yaml>
```

Both options are required together. The browser receives only the accepted
plan ID, target path, and before/after digests. It must return those exact
values in one explicit confirmation before `POST /api/reviewed-design/apply`
can invoke the same locked runtime operation as `jacques change apply`. That POST
requires both the launch nonce and the exact loopback Origin.

This is **not** a way to save the current Studio preview. Preview overrides do
not have a canonical `DESIGN.md` transformation in this slice. A successful
write invalidates that Studio preview session and requires a restart; it does
not create a Git commit. `jacques mcp` and the explicit `#jacques-demo=1` mode do not
expose this capability.

## Explicit limits

This `DESIGN.md` route is not a generic file writer, component promotion, registry writer,
multi-file migration, external-repository workflow, source crawl, an MCP
writer, preview-to-source transformation, visual or accessibility attestation,
or approval substitute. It only
establishes that declared local review material selected and accepted the exact
plan and packet. Future mutation kinds require their own contracts, evidence,
and conformance gates.
