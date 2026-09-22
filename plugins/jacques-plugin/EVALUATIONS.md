# JACQUES fixture evaluations

The source evaluations are `fixtures/skill-evaluation/naive-ui-change-approved.yaml`
and `fixtures/skill-evaluation/system-adoption-approved.yaml`.

The repository-local distribution proof validates the packaged skill digests,
installs a copy only into a temporary fixture workspace, discovers all seven
skills, resolves the canonical workflow and a specialist capability, and checks
the static MCP route. It does not install into Codex, scan host configuration,
execute skills, or establish host integration.
