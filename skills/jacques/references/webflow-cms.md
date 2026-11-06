# Webflow CMS

Load the sections relevant to the requested content or schema work. Baseline
checked 2026-11-05; confirm current plan/endpoint constraints only when needed.

Contents: [Model](#model-entities-and-queries),
[Schema](#identity-and-schema-evolution),
[Locales and media](#creation-locales-and-media),
[Publishing/imports](#publishing-and-imports),
[Delivery/search](#delivery-and-search-when-relevant).

## Model entities and queries

| Need | Preferred model |
| --- | --- |
| Small stable enum with no independent content | Option field |
| One reusable related entity | Reference |
| Several related entities | Multi-reference |
| Relationship with its own rank, role, date or contextual content | Junction Collection, after proving the query |
| Editorial body | Rich Text |
| Values used for filtering, sorting, SEO/schema or integrations | Dedicated typed fields |

Give relationships an authoritative owner. For example, maintain Article.author
and derive an author's article list instead of manually syncing both directions.
Model reusable entities with their own identity/lifecycle, not a Collection for
every label. Expose a small set of approved presentation choices rather than
arbitrary layout coordinates. Define optional-field rendering deliberately.

Prove the hard query before committing a schema. Designer filtering, direct
Multi-reference lists and Data API filters have different capabilities. Direct
Multi-reference lists preserve stored order and cannot add their own filters or
sort. The current API combines filters with AND, has no nested OR, and supports
only existence checks for MultiReference fields. Do not assume relational joins.

Current rendering limits: 40 Collection Lists/page, 10 nested lists, three total
levels and up to 100 items/list. Nested lists cannot be in components. These are
display limits, not storage quotas; read the actual site's plan when capacity is
relevant. Page through API lists instead of treating the first response as all data.

## Identity and schema evolution

- Preserve Collection, field, item and component-binding identities. Titles/slugs
  can change; for recurring sync, keep external-ID-to-Webflow-ID mappings and
  decide which system owns each synchronized field. Detect duplicates instead
  of assuming an external-ID field is unique.
- Use typed item values: Option values are generated option IDs, References are
  item IDs, MultiReferences are item-ID arrays, switches are booleans and numbers
  are JSON numbers. Read the schema rather than sending display labels.
- Field PATCH accepts displayName, helpText and isRequired. Response properties
  such as type, slug and validations are not arbitrary writable inputs. Configure
  validation settings through a supported interface; do not invent payload fields.
- Prefer additive migrations: add an optional replacement, backfill, rebind
  consumers, then retire the old field when safe. Consider template filters, SEO,
  Open Graph, custom code and integrations that consume it. Populate existing
  records before making a field required. Schema changes need full-site publishing.
- Page branches share the main site's CMS. They do not isolate a data migration.
  Changing a Collection/item URL requires intentional redirect handling.

## Creation, locales and media

For new integrations, prefer the documented
`POST /v2/collections/{collection_id}/items/insert` endpoint. Older creation
endpoints remain supported but have different locale-linking semantics.

- Insert selectors are plural cmsLocaleIds or allCmsLocales, not singular
  cmsLocaleId. Omission targets the primary locale. Copy the current schema,
  not an older create payload; allCmsLocales copies content, not translations.
- The 100-created-item allowance counts locale expansion: 33 records in three
  locales fit; 34 do not. New staged items default to drafts.
- CMS locale IDs differ from site locale IDs. Localized variants share an item ID;
  address operations by Collection + item + CMS locale. Preserve locale-specific
  publishing state and intentional overrides. Primary-item deletion can remove
  secondary variants; use explicit unpublishing for visibility changes.
- Current hosted MCP does not support creating new localized CMS items, and the
  stable CLI does not expose equivalent locale writes. Use the Data API for that
  operation unless connected capability discovery establishes newer support.
- skipInvalidFiles defaults true on current insert/update endpoints, so an item
  write can succeed while skipping invalid media. Use false for a strict import
  or reconcile expected files when missing media is material to the task.
- Rich Text can contain wf-component markup with site-specific component/prop IDs.
  Preserve existing instance data-w-id on updates; omit it for new instances.
  Respect restrictions on populated slots, Collection Lists and secondary-locale
  creation. Do not strip valid component markup while changing surrounding copy.

## Publishing and imports

| Operation | Meaning |
| --- | --- |
| New staged item, isDraft true | Remains draft |
| New staged item, isDraft false | Queued; not proof of live publication |
| Set isDraft true on a live item | Holds staged changes; existing live content remains |
| Explicit live-item unpublish | Removes live content while retaining the CMS record |
| Archive | Live removal occurs on the next full-site publish |

Item publishing can return both successes and errors and can affect referenced
items. Include the relevant dependency scope; do not silently substitute a broad
site publish. Template/page publication and item publication are distinct. Use
staged/live reads or a published page when the result is genuinely uncertain.

Regular CMS CSV can match Item ID for updates; references resolve separately by
slug and Multi-reference CSV values use semicolons. File fields are unsupported.
Exports are locale-specific and asset URLs are not a self-contained backup.
Pilot a representative record for a substantial import; preserve mappings and
resume only incomplete work. Do not apply Ecommerce CSV semantics to this importer.

## Delivery and search, when relevant

Native Site Search has at most 60 results and no result pagination. Components
are excluded by default. Individual CMS-item publishing does not trigger automatic
reindexing. Browser filtering and native search do not automatically search the
entire CMS dataset; choose an index/server query if the requirement needs one.

The Content Delivery API at api-cdn.webflow.com serves cached live reads (120s
Enterprise, 300s otherwise at this baseline). Use the origin API for fresh write
verification when needed; cached visibility and search indexing are separate.
Keep administrative credentials out of browser code.

Sources:
- [Collections and item values](https://developers.webflow.com/data/docs/working-with-the-cms/manage-collections-and-items)
- [List filters](https://developers.webflow.com/data/reference/cms/collection-items/staged-items/list-items)
- [Field updates](https://developers.webflow.com/data/reference/cms/collection-fields/update)
- [Create items and locale linkage](https://developers.webflow.com/data/docs/working-with-the-cms/create-items)
- [Insert contract](https://developers.webflow.com/data/reference/cms/collection-items/staged-items/create-items)
- [Rich Text components](https://developers.webflow.com/data/docs/working-with-the-cms/components-in-rich-text)
- [Publishing](https://developers.webflow.com/data/docs/working-with-the-cms/publishing)
- [CMS CSV](https://help.webflow.com/hc/en-us/articles/33961290794771-How-do-I-import-content-into-the-Webflow-CMS)
- [Content delivery](https://developers.webflow.com/data/docs/working-with-the-cms/content-delivery)
- [Site Search](https://help.webflow.com/hc/en-us/articles/33961242348179-Site-search)
- [Page branching](https://help.webflow.com/hc/en-us/articles/46651751861139-Page-branching)
- [Rendering limits](https://help.webflow.com/hc/en-us/articles/33961370432275-Dynamic-content-limits)
- [Localized content](https://help.webflow.com/hc/en-us/articles/33961252209171-Localize-Collection-content)
