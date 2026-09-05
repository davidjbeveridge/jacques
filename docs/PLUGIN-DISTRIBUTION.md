# Plugin and generic skill distribution fixture

The checked-in `plugins/interface-system-plugin` is the Codex-first UIS
distribution fixture. It packages exactly one canonical top-level skill
(`interface-system`) and six specialists:

- `bootstrap-ui-system`
- `design-ui-change`
- `plan-ui-change`
- `implement-ui-change`
- `evolve-ui-system`
- `review-ui-change`

The plugin declares a static local `uis-mcp` command route, starter prompts,
evaluation mapping, and integration limits. The repository skills and Rust
engine remain authoritative.

`distribution/generic-skill-bundle` is the equivalent standalone-skill fixture
for a non-Codex host. It intentionally uses the same exact packaged skill tree.

Run:

```bash
node scripts/validate-plugin-distribution-fixture.mjs
```

The validator accepts only fixed repository-relative inputs, rejects symlinks,
enforces bounded reads and SHA-256 manifest values, and checks the canonical
seven-skill inventory. It then writes a fresh temporary fixture-host workspace,
uses the compiled UIS CLI to discover the skills and resolve the top-level and
one specialist capability, and removes that workspace.

This is fixture-host evidence only. It does not install or submit a plugin,
write `~` or any host/marketplace configuration, scan host state, start MCP,
execute a skill, or prove behavior in Codex or another host.
