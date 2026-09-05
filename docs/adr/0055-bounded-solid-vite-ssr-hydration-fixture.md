# ADR 0055: bounded Solid/Vite SSR and hydration fixture

## Status

Accepted for one fixture-level production SSR and hydration evidence slice.

## Decision

The locked Solid/Vite fixture has separate hydratable production client and
server compiler configurations, a server entry that emits both server markup
and Solid's hydration bootstrap, and an SSR HTML input. Its local server selects
the built manifest entry, snapshots only recursively manifest-referenced
JavaScript and CSS assets through no-follow descriptors, and serves that
in-memory allowlist only. It rejects traversal, directories, the manifest
itself, and unlisted assets, then binds port zero on loopback. Validation builds
in a fresh temporary copy, with bounded process/network/CDP waits and
process-group cleanup.

It is intentionally limited to macOS and Linux, and fails closed on Windows and
other hosts until equivalent process-tree cleanup and no-follow containment
exist there. Chromium receives a private temporary profile and a port-zero
debugging endpoint that the validator verifies through that profile's
`DevToolsActivePort` record.

Validation first checks server-rendered pre-hydration HTML. Local Chromium CDP
then waits for an explicit post-mount signal, invokes one click handler, and
drives the shared named native control through Enter and Space, inspects its
accessible name/pressed state plus its visible live-status output in the
browser accessibility tree, and rejects client exceptions, console/log
failures, or a production development-bridge global.

## Consequences

This is evidence for one non-streaming Solid/Vite SSR and hydration fixture. It
is not evidence for SolidStart, streaming, routing, full keyboard or
accessibility conformance, actual screen-reader announcements, other Solid
hosts, Windows support, or adapter conformance.
