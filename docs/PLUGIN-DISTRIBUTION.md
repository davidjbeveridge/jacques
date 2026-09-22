# Plugin and generic skill distribution fixture

The checked-in `plugins/jacques-plugin` is the Codex-first JACQUES
distribution fixture. It packages exactly one canonical top-level skill
(`jacques`) and six specialists:

- `jacques-bootstrap`
- `jacques-design`
- `jacques-plan`
- `jacques-implement`
- `jacques-evolve`
- `jacques-review`

The plugin declares a static local `jacques-mcp` command route, starter prompts,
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
uses the compiled JACQUES CLI to discover the skills and resolve the top-level and
one specialist capability, and removes that workspace.

This is fixture-host evidence only. It does not install or submit a plugin,
write `~` or any host/marketplace configuration, scan host state, start MCP,
execute a skill, or prove behavior in Codex or another host.
