# Native Webflow implementation

Read for the affected design/implementation task, not as a site-wide audit.
Baseline checked 2026-11-05. These are preferred practices; keep sound existing
conventions and use current tool schemas for exact operations.

Contents: [Components](#components-props-slots-and-variants),
[Styles](#classes-variables-and-responsive-structure),
[Assets and code](#assets-motion-and-custom-code),
[Code components](#code-components-when-needed),
[Content and discovery](#content-accessibility-and-discovery).

## Components, props, slots and variants

- Extract a component when a repeated pattern has stable semantics or shared
  maintenance value. Keep one-off layout local. Prefer a few coherent components
  over a universal section controlled by dozens of unrelated switches.
- Use **props** for editable content and meaningful choices, **variants** for
  deliberate visual alternatives, and **slots** for composition. Give controls
  clear names, useful defaults and sensible missing/optional-content behavior.
- Organize reusable components and variables by function with readable names and
  concise descriptions. Keep semantic tokens tied to a coherent type/spacing/color
  scale; do not create near-duplicate tokens or components for incidental differences.
- Keep a stable component shell. Expose content and composition needed by editors
  without turning every CSS property into a public control. Use semantic heading
  choices where the same component appears in different document contexts.
- Distinguish edits to the main component from instance overrides. Preserve prop
  and slot IDs during refactors; deleting/recreating controls can discard instance
  bindings or content. A customized or cleared slot is an override and stops
  inheriting main defaults until reset.
- Check the current parent/element restrictions for the Slot element when placing
  one. Do not infer a blanket prohibition on composing components containing slots.
- Reuse shared components and libraries intentionally. Duplicating or unlinking a
  component does not automatically isolate its shared classes. Make a local class
  or variant only when its ownership should actually differ.
- For Collection cards, keep the query/list layout with the list and expose the
  item's display fields through component props. Nested Collection Lists cannot
  be placed inside components; do not design around a nonexistent capability.
- For rich-text callouts, use purpose-built components with static editor-facing
  props and useful slot defaults. They cannot contain Collection Lists or rely on
  editable slot contents/CMS-bound props there. Item-only publishing uses the main
  component version from the last full-site publish.

## Classes, variables and responsive structure

- Read existing selectors and variable collections before creating new ones.
  Follow the site's naming convention; do not impose a new framework as part of
  a repair. Reuse semantic spacing, color, typography and sizing variables.
- Separate reusable utilities from component-owned selectors. Prefer a reusable
  base class plus a deliberate modifier over duplicated near-identical classes
  or long chains of arbitrary combo classes. Keep state selectors scoped.
- Inspect relevant selector consumers before changing a global class. In MCP,
  `set_style` replaces the element's style list: send the intended complete list,
  not just a newly added class. Preserve unrelated responsive/state rules.
- Do not remove apparently unused classes without considering CMS, component
  props, custom attributes and scripts that refer to them dynamically.
- Use semantic sections, headings, links, buttons and form controls. Prefer Grid
  or Flexbox and content-driven sizing; use absolute positioning for intentional
  overlays rather than the primary responsive layout.
- Respect breakpoint inheritance. Correct the base rule or narrow override that
  owns the problem; avoid compensating overrides across every breakpoint. Handle
  long text, optional media and empty content in the affected component.

## Assets, motion and custom code

- Keep useful initial content visible, especially the hero. Do not hide the page
  until an animation library or interaction initializes. Prefer transform/opacity
  motion, honor reduced-motion preferences, and keep motion purposeful.
- Choose appropriate image dimensions and formats; reserve dimensions/aspect
  ratios to reduce layout shifts. Lazy-load offscreen images, not the likely LCP
  image. Prioritize only genuinely critical assets. API/CSV-imported images may
  lack responsive variants, so inspect actual srcset/sizes when that matters.
- Use a small intentional font set and weight range. Avoid redundant font loads,
  oversized background video and scripts that provide little value to this page.
- Give each library one loading owner. Before adding GSAP or another dependency,
  inspect existing site/page/component loading. Do not load it repeatedly.
- Scope custom CSS and JS to the owned component or explicit data attributes.
  Avoid brittle generated-class selectors, global overrides and DOM restructuring
  that breaks Designer bindings. Initialize predictably, handle repeated
  instances and clean up listeners/observers when the runtime requires it.
- Keep browser code small and understandable. Add a dependency only for a concrete
  benefit. Keep API tokens and other secrets on the server or in the tool host.
- Preserve existing custom code when editing script registrations. Some setters
  replace the complete list; read and merge only the intended change.
- Enable asynchronous JS/per-page CSS publishing optimizations only when compatible
  with actual dependencies and library usage. A toggle is not proof of a faster
  or correct page. For a reported performance issue, measure the relevant bottleneck
  and make a focused change; do not impose generic byte budgets or repeated audits.

## Code components when needed

Use a code component when native elements cannot reasonably express the required
behavior. Keep its prop/slot API intentional and preserve native editor usability.
Code components use separate React roots and Shadow DOM: do not assume shared
React Context across roots or that site classes automatically style shadow content.
Choose effective library/component SSR settings explicitly for indexable initial
content; do not assume a universal SSR default across CLI and library versions.
Keep hydrated behavior consistent with initial output and defer noncritical work.

## Content, accessibility and discovery

- Preserve clear heading hierarchy, meaningful link text, useful alt text,
  visible focus, labeled controls and keyboard operation in what you change.
  Make error/empty states useful; do not rely only on color or hover.
- Bind Collection-page titles, descriptions, Open Graph content and structured
  data to appropriate fields. Use intentional defaults rather than blank tags.
  Preserve public URLs; plan redirects when changing slugs.
- Keep canonical/indexing decisions deliberate. Use crawlable links for pagination;
  a client-side filter only sees records it has loaded. Do not assume search bots
  click Load More. Avoid emitting duplicate or invented structured data.
- Match product offers and variant markup to actual price, availability and URLs.
  Preserve semantic initial HTML for core content rather than requiring a large
  browser-side fetch/render step for basic discovery.
- Treat form field names as integration contracts. A Custom Action bypasses
  native Webflow storage/email handling; use it only intentionally. Preserve
  destination configuration and private upload access. Verify downstream delivery
  when that delivery is the task or an observed uncertainty, not after every edit.

Sources:
- [Components](https://help.webflow.com/hc/en-us/articles/33961303934611-Components-overview)
- [MCP Data tools](https://developers.webflow.com/mcp/tools/data-tools)
- [Props](https://help.webflow.com/hc/en-us/articles/33961219350547-Component-properties)
- [Variants](https://help.webflow.com/hc/en-us/articles/51307110086547-Component-variants)
- [Slots](https://help.webflow.com/hc/en-us/articles/33961195339923-Slots)
- [Classes](https://help.webflow.com/hc/en-us/articles/33961311094419-Classes)
- [Rich Text components](https://help.webflow.com/hc/en-us/articles/55024205780627-Components-in-rich-text)
- [Code-component architecture](https://developers.webflow.com/code-components/component-architecture)
- [Code-component styling](https://developers.webflow.com/code-components/styling-components)
- [Dynamic content limits](https://help.webflow.com/hc/en-us/articles/33961370432275-Dynamic-content-limits)
- [Forms](https://help.webflow.com/hc/en-us/articles/33961347548563-How-do-I-add-forms-in-Webflow)
- [Crawlable pagination](https://developers.google.com/search/docs/specialty/ecommerce/pagination-and-incremental-page-loading)
- [Product variants](https://developers.google.com/search/docs/appearance/structured-data/product-variants)
- [LCP](https://web.dev/articles/optimize-lcp), [layout shift](https://web.dev/articles/optimize-cls), [responsiveness](https://web.dev/articles/optimize-inp)
- [GSAP in Webflow](https://gsap.com/resources/Webflow/)
