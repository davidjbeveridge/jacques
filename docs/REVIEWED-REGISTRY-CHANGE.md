# Reviewed presentation-registry value change

`jacques registry persist` is a narrow, review-bound route for one direct canonical
presentation value. It is separate from preview state and from the reviewed
`DESIGN.md` replacement route.

```text
jacques registry persist plan --workspace <root> --packet <packet.yaml> \
  --variable <id> --mode <declared-mode> --value <literal> --json

jacques registry persist apply --workspace <root> --plan-file <private-plan.json> \
  --review-evidence <evidence.yaml> --json
```

Planning changes exactly one existing, editable direct literal at
`variables[id].values[mode]` in the manifest-declared `design.registry`. It
never creates a variable or mode, follows an inherited value, changes a
profile-specific value, rewrites unrelated YAML, or chooses a target path.
The conservative patcher preserves all other bytes, including comments and
extensions, and refuses source syntax it cannot prove it will preserve.

`--value` accepts one nonempty, single-line literal, including a dash-prefixed
literal such as `-1px`. The resulting plan is a private,
content-addressed `jacques-presentation-registry-value-change-plan`; public JSON
contains only redacted metadata, never full registry source.

Apply requires accepted review evidence that binds the exact private plan and
change packet. JACQUES pins the workspace, acquires the worktree-local lock,
revalidates the manifest, packet, review evidence, registry digest, direct
before value, and re-derived one-value patch. It reopens the target immediately
before the atomic replacement and refuses visible file identity or content
drift. A refusal writes nothing.

## Optional Presentation Studio apply surface

`jacques serve` may expose one already accepted registry plan:

```text
jacques serve --workspace <root> \
  --presentation-registry-plan-file <private-plan.json> \
  --presentation-registry-review-evidence <evidence.yaml>
```

Both options are required together. A launch exposes only plan ID, target,
variable, mode, before/after digests, and the before/after values. Studio must
return that exact confirmation through the nonce- and exact-Origin-bound
`POST /api/reviewed-presentation-registry/apply` route.

Before Studio enables that confirmation, it asks the same authenticated local
daemon for `GET /api/reviewed-presentation-registry/preview-match`. The result
is eligible only when the current nonpersistent preview has exactly one normal-
profile override, its active mode is the plan mode, and that override and its
resolved value exactly match the plan's variable and after value. The response
contains only that eligibility decision and a bounded refusal reason; it does
not disclose canonical source or the private plan.

Studio may explicitly preview the accepted value through the ordinary,
nonpersistent preview operation. That neither creates a plan nor turns an
arbitrary preview into a source change. Eligibility reflects the current
preview state, not a sticky history flag: undo, reset, a different mode, an
active profile, or an additional/different override makes it ineligible only
until the user deliberately restores the exact one-override state. Immediately
before a source write, the daemon rechecks the same condition as well as the
accepted-plan and source-drift protections. A mismatch or any other refusal
writes nothing. A successful write invalidates preview and requires a Studio
restart.

One `jacques serve` launch may bind either a reviewed `DESIGN.md` replacement or a
reviewed registry-value change, never both.

## Optional MCP apply surface

`jacques mcp` may bind the same already accepted registry plan, but not a reviewed
`DESIGN.md` plan:

```text
jacques mcp --workspace <root> \
  --presentation-registry-plan-file <private-plan.json> \
  --presentation-registry-review-evidence <evidence.yaml>
```

Both registry options are required together. The pair is launch authority, not
an MCP request parameter. When present, the co-hosted MCP server exposes one
redacted review resource and two typed operations:

- `ui.presentation.persist.get`
- `ui.presentation.persist`

The resource and get operation reveal only plan ID, variable ID, mode,
before/after digests, and accepted review status. They do not reveal a target
path, before/after values, private plan/evidence locations, or source bytes.
Apply accepts only an exact echo of those five identifiers in a
`confirmation` object. It cannot name a path or value.

The same runtime method used by Studio derives the target from the bound
capability, checks the exact confirmation, and holds the preview mutex while
it proves the normal-profile one-override state and invokes the reviewed
writer. A change closes the shared preview before the mutex unlocks. Subsequent
Studio preview routes require restart; MCP preview and reviewed-persistence
tools/resources withdraw. Any mismatch, source/review drift, unavailable
session, malformed input, or incomplete flag pair refuses without a write.

Demo mode and standalone `jacques-mcp` remain nonpersistent.

## Explicit limits

This is not arbitrary preview persistence, plan generation, a generic YAML
writer, a general MCP writer, a registry structural editor, a profile editor,
multi-value or multi-file apply, automatic `DESIGN.md` synchronization, Git
commit creation, or approval substitute. Each broader mutation needs its own
typed plan, review contract, and deterministic tests.
