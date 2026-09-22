# ADR 0049: One review-bound presentation-registry value replacement

## Status

Accepted for a narrow local-development slice.

## Decision

Add a separate `jacques-presentation-registry-value-change-plan` v1 for exactly
one existing, editable `variables[id].values[mode]` literal in the
manifest-declared registry. Its planner is pure and uses a conservative,
lossless patcher: it refuses an inherited, locked, ambiguous, unsupported, or
structural YAML target rather than rewriting canonical source.

The private plan binds the selected change packet, manifest, registry before
digest, variable, mode, before/after values, and exact after bytes. An accepted
review bundle must bind those exact plan bytes and packet bytes. Under the
worktree lock, the runtime reloads and validates every authorization input,
requires the live before bytes and direct value, re-derives the patch, and
requires byte-for-byte equality with the private after source before it may
write.

CLI apply is the primary persistence route. A `jacques serve` launch may expose
one accepted plan through an exact nonce- and Origin-bound Studio confirmation.
The browser receives a summary, never raw source or private plan/evidence
paths. A launch binds at most one reviewed repository capability; `jacques mcp`
remains read-only.

The Studio route for a direct registry plan has an additional current-preview
proof. It may apply only when the nonpersistent preview has the plan mode, no
active profile, exactly one override, and both that override and its resolved
value exactly match the plan's variable and after value. Studio can explicitly
preview that accepted value with the ordinary preview operation, but cannot
generate a plan or convert arbitrary preview state into a source change. The
daemon evaluates the same exact-match predicate immediately before the locked
write. Undo, reset, a mode/profile change, or an extra/different override makes
the current state ineligible, but deliberate restoration to the exact state may
be eligible again; the rule is not a sticky history invalidation.

The final replacement reopens the visible target without following links and
requires its original identity and exact expected bytes immediately before the
same-directory atomic rename. This refuses detectable concurrent replacement;
POSIX still provides no portable content-conditional rename.

## Consequences

The canonical registry has one deliberately small persisted-change route
without conflating arbitrary Studio preview overrides with source. It does not
establish generic YAML mutation, plan generation, profile or structural
editing, registry-to-`DESIGN.md` synchronization, MCP write authority,
multiple source changes, or Phase-5 completion. Those require independent
semantics, review evidence, and tests.

## Amendment

[ADR 0051](0051-launch-bound-mcp-reviewed-registry-apply.md) adds one narrow
exception to the original no-MCP-write boundary: a `jacques mcp` launch may receive
this exact already accepted registry capability and apply it only after an
opaque exact confirmation and the same locked current-preview proof. It does
not establish general MCP write authority.
