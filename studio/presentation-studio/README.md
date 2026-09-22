# Presentation Studio

The Studio is a SolidJS/Vite client for the bounded same-origin local preview
daemon. A daemon launch URL supplies a 256-bit nonce only in its fragment; the
client moves a valid nonce into session storage, removes the fragment, and
sends it only as `X-JACQUES-Nonce` to the fixed `/api/studio` endpoints. It never
falls back to demo data when a daemon request fails.

The daemon controls all accepted preview state: allowlisted registry metadata,
resolved values, mode/profile, overrides, and undo/redo/reset. The Studio does
not convert preview edits into repository files and does not execute arbitrary
style or code edits.

An explicit `jacques serve` launch may bind one already-approved review plan:

```bash
jacques serve --workspace <root> --plan-file <private-plan.json> \
  --review-evidence <evidence.yaml>
```

That exposes a separate “Apply reviewed change” dialog. It shows only the plan
ID, target, and digests, requires a specific confirmation, applies the same
locked runtime route as `jacques change apply`, and then requires a Studio restart.
It does not save the current preview or create a Git commit. The demo and
`jacques mcp` modes never expose repository apply.

For deliberately local visual work without a daemon, use the visibly marked,
nonpersistent `#jacques-demo=1` fragment. It is never selected implicitly.

```bash
npm install
npm run dev
npm run test
npm run check
npm run build
```

The reference concept is retained in
[`design/presentation-studio-concept-v1.png`](design/presentation-studio-concept-v1.png).
