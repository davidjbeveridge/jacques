# Webflow execution surfaces

Use this reference to resolve the relevant capability or write contract. Baseline
checked 2026-11-05: hosted MCP latest documented v2.2; stable Webflow CLI 2.15.0
(Node >=22.13.0). Preview releases and the legacy webflow-mcp-server package are
different products/version streams. Recheck only when the operation depends on it.

Contents: [Discovery](#choose-and-discover),
[Execution](#execute-concrete-bounded-operations),
[Write semantics](#replacement-partial-and-ambiguous-results),
[CLI](#stable-cli-gotchas), [Webhooks](#webhooks-and-forms-when-implementing-an-integration).

## Choose and discover

| Surface | Use | Boundary |
| --- | --- | --- |
| Official hosted MCP | Native structure/styles/components/variables and exposed Data tools | Connected discovery/schema is authoritative for available calls |
| Data API v2 | CMS/locales, assets and dedicated commerce operations | Not every Designer capability is a REST endpoint |
| Webflow CLI | Documented CMS/assets/forms/sites and code-component workflows | Not a general native-page or Ecommerce editor |
| Designer/connected browser | A necessary supported UI action unavailable through MCP/API | Use the host's authorized browser workflow; never assume a session |

The production MCP endpoint is https://mcp.webflow.com/mcp; beta uses a separate
endpoint. Read the service's tool guide and use its get_more_tools discovery when
needed. Do not hardcode an imagined tool group or replay an old argument shape.
Keep the resolved siteId/pageId/resource IDs through related calls.

Native element/style/component/variable operations are headless in current MCP.
Do not demand an open Designer bridge for every operation. Canvas selection,
navigation, breakpoints, snapshots and asset_tool.upload_image_by_url still have
bridge-specific needs. Read the actual tool's prerequisites before switching paths.

The standard catalog has no dedicated Ecommerce group. Discover specialized tools
if relevant, then use the documented Ecommerce API when needed. CLI 2.15.0 has no
product/SKU/inventory/order/refund commands. New localized CMS creation also needs
the appropriate API unless newer connected tools explicitly support it.

## Execute concrete, bounded operations

1. Resolve the relevant resource IDs, current values and supported request schema.
   Reuse known IDs and evidence; list only what the change needs, with pagination.
2. Build the intended mutation from owned fields. Treat returned metadata as
   read-only unless the request contract says otherwise. Keep credentials in the
   host/server, resolve the correct regional API origin and required scopes.
3. Apply through the available tool/API. Use bounded batches for large work.
   Preserve results and inspect item-level errors when the operation returns them.
4. Read back or inspect rendering only when the response leaves a material
   uncertainty. Reconcile an ambiguous write before retrying it.

Do not invent a new Jacques command, a Webflow adapter identifier or an unsupported
REST route. Use current official reference pages/.md or llms.txt indexes for exact
payloads. If neither an authorized tool nor an API execution path is available,
report that concrete limitation rather than claiming the site was implemented.

## Replacement, partial and ambiguous results

- set_style replaces an element's class/style list. Preserve the full intended
  list. Custom-code and some collection-setting operations similarly replace
  lists; read and merge instead of erasing unrelated entries.
- set_settings is atomic per element, not necessarily across a multi-element
  request. Some prop-removal operations can partly succeed. Reconcile affected
  resources rather than treating a multi-call edit as a transaction.
- Current MCP interaction support is for GSAP interactions. An empty result does
  not prove the site has no Classic interactions. Missing capabilities, filtering,
  pagination or permissions can also explain an empty result; investigate only
  the ambiguity relevant to the task.
- Keep staged writes, live writes and publication distinct. Do not publish all
  site changes to repair one item unless the intended scope requires it.
- Respect actual rate-limit/Retry-After responses. Retry safe reads boundedly.
  For a timed-out create, stock delta, refund or other consequential mutation,
  establish whether it applied before retrying. No generic retry loop makes
  non-idempotent writes safe. Resolve authorization/scope errors rather than
  repeatedly submitting the same unauthorized request.

## Stable CLI gotchas

Inspect the installed version and command help before relying on a flag. At the
verified 2.15.0 baseline:

- CMS --data is field data, not a complete API envelope. Creation uses the older
  staged endpoint; create without --draft queues content rather than publishing it.
- Locale flags are on list/get, not equivalent localized writes. Field creation
  lacks reference-target/option metadata; no native CMS unpublish command exists.
- Pagination is explicit. Empty CMS/assets lists may exit zero with empty stdout,
  including JSON mode. Publish can exit zero while returning per-item errors;
  some failures exit nonzero without a JSON envelope. Parse each command's actual
  output contract; do not require every stdout to be valid JSON.
- --json, --dry-run and authentication flags are not universal. Several advertised
  development commands are prerelease-gated. Do not install/use a preview merely
  because a stable command is unavailable.
- Site publishing --domains uses domain IDs. Omitting it targets the Webflow
  subdomain; do not confuse that with a custom-domain production publication.
- Code-component SSR depends on effective library/component configuration. Set
  it deliberately for initial content rather than assuming a packaging default.

## Webhooks and forms, when implementing an integration

Verify signatures using the secret appropriate to the hook's creation path.
Per-form hooks and app-created hooks need not share setup semantics. List Webhooks
returns app-created hooks, so absence there is not proof no site integration exists.

Accept only valid events, durably queue work and return HTTP 200 promptly; process
with deduplication and reconciliation. Webflow documents up to three retries at
ten-minute intervals and possible deactivation after repeated failures. Do not
assume exactly-once delivery, ordering or infinite retries. Use periodic reads
when the integration needs to repair missed events. Do not expand a page edit
into webhook infrastructure work.

Sources:
- [MCP tools](https://developers.webflow.com/mcp/tools)
- [Data tools](https://developers.webflow.com/mcp/tools/data-tools)
- [MCP FAQs](https://developers.webflow.com/mcp/faqs)
- [Data API](https://developers.webflow.com/data/reference)
- [CLI package inspected](https://registry.npmjs.org/@webflow/webflow-cli/-/webflow-cli-2.15.0.tgz)
- [Webhooks](https://developers.webflow.com/data/docs/working-with-webhooks)
- [Webhook listing](https://developers.webflow.com/data/reference/webhooks/list)
