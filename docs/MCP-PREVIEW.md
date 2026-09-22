# Shared Studio/MCP preview

## Status

Implemented as a bounded, process-local development slice.

## Primary command

```text
jacques mcp [--workspace <dir>] [--port <0-65535>] \
  [--presentation-registry-plan-file <private-plan.json> \
   --presentation-registry-review-evidence <evidence.yaml>]
```

`jacques mcp` opens one loopback Studio daemon and one stdio MCP server in the
same process. Both hold the exact same opaque `PreviewSession`; a preview
operation through either surface is immediately visible to the other.

For this co-hosted route, the inspection root is pinned before either service
starts and its directory identity is checked before and after each inspection.
If that root is renamed, replaced, or becomes a symlink, MCP returns a safe
workspace refusal instead of inspecting a different repository. Standalone
`jacques-mcp` remains the separate read-only compatibility route.

The Studio launch URL is written only to standard error so MCP standard output
contains JSON-RPC responses only. The URL contains the existing local Studio
nonce in its fragment. Treat it as a local bearer capability.

The optional registry-plan pair is all-or-nothing. It is the only reviewed
repository capability accepted by `jacques mcp`; reviewed `DESIGN.md` flags remain
refused. Bare `jacques mcp`, demo mode, and standalone `jacques-mcp` stay
nonpersistent.

`jacques-mcp` remains a separate read-only inspection-and-validation compatibility binary. It does not
discover, connect to, or share a `jacques serve` process. Starting `jacques serve` and
`jacques-mcp` separately therefore creates no shared preview.

## Bounded operations

When started through `jacques mcp`, MCP exposes these additional typed operations:

- `ui.presentation.preview.get`
- `ui.presentation.preview`
- `ui.presentation.undo`
- `ui.presentation.redo`
- `ui.presentation.reset`

When and only when the launch has the accepted registry-plan pair and the
shared preview is live, MCP additionally exposes:

- `ui://reviewed-presentation-registry`
- `ui.presentation.persist.get`
- `ui.presentation.persist`

`ui.presentation.preview` accepts exactly one finite intent:

```json
{"kind":"set-variable","variableId":"color.canvas","value":"#000000"}
```

The only other accepted intents are `set-mode` with `modeId`, and `set-profile`
with a string or null `profileId`. The core bounds identifiers and values,
accepts only the declared semantic value grammar, and retains a bounded,
oldest-first-evicted undo/redo history. Unknown fields, caller-supplied paths,
roots, nonce values, session identifiers, revision identifiers, persistence
flags, arbitrary CSS, commands, and batches are refused. Id-less JSON-RPC
messages cannot invoke preview operations.

## Launch-bound reviewed registry apply

The reviewed resource and `ui.presentation.persist.get` expose only a
redacted confirmation projection: plan ID, variable ID, mode, before digest,
after digest, and accepted review status. They omit target paths, values,
private plan/evidence locations, source bytes, nonce, and preview access
identity.

`ui.presentation.persist` accepts exactly this shape:

```json
{
  "confirmation": {
    "planId": "sha256:...",
    "variableId": "color.canvas",
    "mode": "light",
    "beforeDigest": "sha256:...",
    "afterDigest": "sha256:..."
  }
}
```

It accepts no target path, value, plan path, evidence path, raw source, batch,
or persistence option. The capability derives the target internally. It then
requires the current normal-profile preview to have the plan mode and exactly
one matching variable/value override with the matching resolved value. The
shared runtime rechecks that proof under the preview mutex immediately before
the existing reviewed source writer. Source/review drift still refuses the
write. A changed or changed-unverified result closes the preview session before
the mutex is released, so both Studio and MCP require restart and the reviewed
tools/resource withdraw from later listings.

Results use `jacques-presentation-preview/v1` snapshots and
`jacques-presentation-preview-change-set/v1` change sets. The checked-in
[`jacques-presentation-preview.schema.json`](../schemas/jacques-presentation-preview.schema.json)
requires an allowlisted shape and rejects the underlying access identity.

## Safety boundary

Preview operations are transient. They never write a registry, `DESIGN.md`,
source file, lockfile, review artifact, or Git state. A successful preview
operation is not approval and is not persistence. The separate launch-bound
reviewed-registry operation is the only exception: it may apply exactly one
accepted direct registry value after the exact current-preview proof.

The shared session retains its workspace/worktree/revision scope internally.
Neither Studio routes nor MCP tools serialize its access object. Existing
runtime validation still enforces declared modes, profiles, editability, and
finite variable constraints.

## Explicit limitations

This is not multiprocess daemon discovery, a remote transport, a watcher,
cross-worktree coordinator, cancellation protocol, preview batch API, generic
persistence service, or full MCP conformance. It does not plan, accept a
caller-selected target or value, apply a reviewed `DESIGN.md` change, edit a
registry structure/profile, perform a multi-file change, create a commit, or
grant arbitrary MCP write authority. MCP input frames are bounded and an
oversized frame is drained without reflection. If the co-hosted Studio listener
stops, its session is invalidated; preview tools disappear from later
tool/resource listings and stale preview calls refuse. Do not operate it as a
long-running or multi-user service.

## Verification

The deterministic evidence is:

- `crates/jacques-runtime/tests/preview_session.rs` for redaction, schema, and
  store-semantic parity.
- `crates/jacques-cli/tests/inspection_parity.rs` for MCP-to-Studio and
  Studio-to-MCP state parity.
- `crates/jacques-cli/tests/mcp_host.rs` for the `jacques mcp` stdio transcript and
  protocol-output isolation.
- `crates/jacques-cli/tests/cli.rs` for the launch-bound reviewed-registry MCP
  child-process transcript, source change, redaction, and withdrawal proof.
