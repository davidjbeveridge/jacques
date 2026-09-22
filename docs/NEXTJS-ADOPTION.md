# Next.js binding increment

The `generate next-bindings` route is for a React/Next.js application with
exactly one `app/layout.tsx` or `app/layout.jsx`. It generates presentation CSS;
it does not rewrite components, configure Next.js, start a server, or provide
a Next.js live-preview bridge. `src/app` is outside this initial increment.

For TradeAssembly Studio the intended manifest surface is `webapp`, the adapter
is `jacques/react`, and its generated root is `webapp/app`. The root layout must
side-effect import `./jacques.presentation.generated.css`. Adoption must establish
the manifest and presentation registry before these commands can work.

```sh
jacques generate next-bindings plan --workspace /path/to/consumer --surface web --json > next-plan.json
jacques generate next-bindings apply --workspace /path/to/consumer --plan-file next-plan.json --json
jacques generate next-bindings validate --workspace /path/to/consumer --surface web --json
```

The existing safe writer checks declared ownership, source/target drift, and
plan identity. A second application of an unchanged accepted plan is unchanged.
Changes to the layout or registry require a fresh plan. Existing Vite routes
retain their own fixed input set and behavior.

Studio's actual source has not been migrated by this increment. Local
installation/adoption is packet A2, followed by one visible Studio change in
A3. Use the consumer's own development and release checks when applying it.
