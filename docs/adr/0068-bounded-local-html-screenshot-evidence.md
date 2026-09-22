# ADR 0068: Bounded local HTML screenshot evidence

## Status

Accepted for a narrow design-source fixture slice.

## Decision

JACQUES adds one fixture-level local rendered observation that composes, but does
not alter, the read-only HTML and screenshot intake routes. It validates one
checked-in UTF-8 HTML descriptor and exact source digest, serves an in-memory
snapshot only on loopback, opens a private local Chromium CDP session at a fixed
viewport, checks a small declared DOM/accessibility fact set, and captures two
identical PNGs. The captured PNG and its screenshot descriptor exist only in a
temporary workspace and are validated through the existing screenshot route.

The server accepts only one exact loopback request. A restrictive CSP, browser
network-reduction flags, resolver confinement, and CDP interception deny all
other page requests before continuation. The direct runner accepts no caller
path, URL, viewport, command, or output location.

## Consequences

This provides bounded runtime evidence for one static fixture and an exact
source-to-temporary-capture digest chain. It does not turn the existing source
intake inspections into general browser rendering, make a screenshot canonical,
or advance the full screenshot/HTML adapter release gates by itself. There is
no arbitrary input, remote access, upload, retained screenshot, visual diff or
quality claim, HTML sanitization/security guarantee, change packet, or broad
accessibility conformance. The accessibility observation is deliberately only
three local accessibility-tree facts, and the capture repeat check is only for
the unchanged fixture under the current local Chromium runtime.
