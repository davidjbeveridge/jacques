# Webflow mode

Use this implementation mode only when the user or project explicitly selects
Webflow. Keep Jacques' existing bootstrap/design/plan/implement/evolve/review
routing, ownership rules and output style. Choose only the stages the task needs;
the user's implementation request can already supply the plan and authorization.

## Work on the actual target

- Resolve the intended site and affected page, component, Collection or commerce
  resource from supplied context and available tools. If multiple sites fit,
  resolve that ambiguity before writing; do not guess from a display name.
- Read relevant Site Agent Instructions and established project conventions.
  Inspect enough affected structure and shared dependencies to make the change.
  Do not inventory every page, Collection or integration for a local repair.
- Use available official Webflow MCP tools or documented Data API operations to
  implement the change. Preserve native Designer editability. A screenshot,
  exported HTML edit, local React recreation or written proposal is not a change
  to the Webflow site.
- When a local consumer repository exists, respect its DESIGN.md and code
  ownership. Otherwise use site evidence instead of requiring a local manifest,
  registry, change packet or generated binding. Record durable conventions only
  when setup or a reusable design decision warrants it.
- Carry forward session authorization. A request to build or fix the named site
  authorizes scoped implementation. Publishing, changing operational stock,
  issuing refunds, placing orders or sending customer messages must fit that
  authorization; catalog cleanup alone does not imply those actions. Do not add
  repeated confirmation steps for already authorized work.
- If access or a capability is missing, finish useful independent work and state
  the exact blocker. Never invent tool calls, credentials, successful writes or
  a deployment. Keep credentials out of site code, files and tool output.

## Select the relevant practices

| Current work | Reference |
| --- | --- |
| Layout, selectors, reusable components, motion, assets, SEO or custom code | [Native implementation](webflow-native.md) |
| Content modeling, Collection bindings, migration, localization or item publishing | [CMS](webflow-cms.md) |
| Products, variants, cart/checkout, inventory or order integration | [Ecommerce](webflow-ecommerce.md) |
| Tool capability, payload, authentication, replacement write or retry uncertainty | [Transport](webflow-transport.md) |

Prefer existing site patterns when sound. Improve the affected implementation
without unsolicited redesigns, framework replacement, class renaming, component
extraction or site-wide cleanup. Reuse native capabilities before adding a custom
runtime; choose code when the requirement warrants it.

## Verification judgment

Use the cheapest reliable evidence that establishes the requested result. A
useful successful mutation response may be enough for a simple content change;
ambiguous responses, partial failures or visual behavior can justify a focused
read-back or rendered inspection. Reuse evidence already available.

Scale checks to the change and its actual shared dependencies. Expand only for
an observed failure, uncertain mutation, consequential dependency or explicit
requirement. Do not routinely run every breakpoint, Lighthouse, accessibility
suite, checkout, webhook or editor-role exercise. Do not create a release
manifest, operation ledger or test fixture for every small edit. Use those tools
when a migration, recurring synchronization or consequential operation needs them.

Stop when the requested result is established. Report the implemented result,
publication state when relevant, and material unresolved limitations. Do not
describe unperformed checks as passed or turn optional improvements into blockers.

## Capability boundary

This mode supplies agent instructions and references. It does not register a new
`jacques` CLI command, deterministic Webflow adapter, MCP server or credential
store. Existing local Jacques checks retain their existing coverage; they do not
validate a remote Webflow site. Use the connected Webflow MCP/API for that target.

Reference baseline: 2026-11-05, hosted MCP's latest documented release v2.2 and
stable `@webflow/webflow-cli` 2.15.0. The hosted service updates independently of
the CLI and legacy MCP packages. Discover the connected schema and consult the
linked official documentation when an operation depends on a changing feature,
limit or payload; do not repeat a full version survey for every edit.

Sources: [MCP overview](https://developers.webflow.com/mcp),
[MCP v2.2](https://developers.webflow.com/home/changelog/2026/10/15),
[CLI 2.15.0 source](https://registry.npmjs.org/@webflow/webflow-cli/-/webflow-cli-2.15.0.tgz).
