# Local HTML screenshot evidence fixture

This is one bounded rendered-observation fixture that links the existing local
HTML and screenshot intake routes. Run it with no arguments:

```text
node scripts/validate-html-screenshot-evidence.mjs
node scripts/test-html-screenshot-evidence.mjs
```

The direct runner accepts no path, URL, viewport, command, or output argument.
It uses only:

- `fixtures/html-screenshot-evidence/artifacts/local-capture.html`;
- its checked-in `jacques-html-intake` descriptor;
- its checked-in evidence contract; and
- a local Chromium-family executable already present on the host. Set
  `JACQUES_CHROME_BIN` only when the executable is not discoverable in the local
  Puppeteer cache. The runner never downloads a browser or dependencies.

## What the runner proves

Before rendering, it invokes the existing offline HTML `validate` and
`inspect` routes. The inspected path, digest, and value-free lexical structure
must match the checked-in contract. It then serves the exact in-memory source
bytes from a port-zero `127.0.0.1` server, at exactly `/fixture.html`.

Chromium receives a private temporary profile, loopback-only debugging address,
fixed 960×640 scale-1 viewport, network-reduction flags, a host resolver rule
that maps non-loopback host names away, and CDP request interception. The page
may continue only its exact loopback document request; every other page request
is failed before it is continued. The server itself accepts only that same GET
route. A restrictive response CSP permits only inline style for the static
fixture and denies script, connection, image, media, frame, object, font, form,
and base loads.

The runner checks these declared facts only:

- document title, one `main`, heading text, button text, and live-status text;
- accessibility-tree heading role/name/level;
- accessibility-tree button role/name; and
- accessibility-tree status role, polite live setting, and atomic setting.

It captures the unchanged page twice through local CDP and requires byte-for-
byte equality. The first PNG, its generated `jacques-screenshot-intake` descriptor,
and the generated temporary manifest live only beneath a `mkdtemp` directory.
The existing offline screenshot `validate` and `inspect` routes must accept
that generated descriptor, including its observed SHA-256 and dimensions. The
temporary directory is removed whether the run passes or fails.

The emitted JSON contains only the source digest, fixed viewport, declared
facts, loopback request counts, and PNG digest/dimensions. It contains no HTML,
image bytes, paths to temporary output, or remote URLs.

## Regression/refusal coverage

`test-html-screenshot-evidence.mjs` proves that the runner:

- does not alter the checked-in HTML or create a checked-in PNG;
- rejects a source digest drift before starting a browser;
- rejects a declared DOM mismatch after local rendering;
- rejects an attempted meta-refresh non-loopback navigation; and
- rejects a changed capture viewport before starting a browser.

## Boundaries

This is fixture-specific evidence, not a general HTML or screenshot adapter.
The core v1 HTML and screenshot intake routes remain source-only inspections;
this runner does not change their contracts or make their metadata a rendered
claim. It does not accept arbitrary HTML/URLs, crawl, sanitize, fetch a remote
page, upload output, compare a capture with a golden image, decode/OCR pixels,
assess visual quality, create a change packet, or establish provenance or
canonical design-source authority.

The three accessibility-tree facts are not a screen-reader, keyboard-flow,
focus-order, contrast, or accessibility-conformance audit. The byte-equal
double capture is limited to this unchanged fixture in its current local
Chromium runtime; it is not a cross-browser or cross-host visual-reproducibility
claim. The Unix-only source readers fail closed on hosts without their existing
safe reader support.
