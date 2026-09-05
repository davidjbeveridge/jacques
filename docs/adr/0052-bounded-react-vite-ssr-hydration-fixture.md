# ADR 0052: bounded React/Vite SSR and hydration fixture

## Status

Accepted for one fixture-level production SSR and hydration evidence slice.

## Decision

The locked React/Vite fixture has a separate production SSR client entry,
server entry, and HTML input. Its local server selects the built manifest
entry, snapshots only its recursively manifest-referenced JavaScript and CSS
assets through no-follow descriptors, and serves that in-memory allowlist only.
It rejects traversal, directories, the manifest itself, and unlisted assets,
then binds port zero on loopback. Validation builds in a fresh temporary copy,
with bounded process/network/CDP waits and process-group cleanup.
It is intentionally limited to macOS and Linux, and fails closed on Windows
and other hosts until equivalent process-tree cleanup and no-follow containment
exist there.
Chromium receives a private temporary profile and a port-zero debugging endpoint
that the validator verifies through that profile's `DevToolsActivePort` record.

The validation first checks pre-hydration server HTML. It then uses local
Chromium CDP to await an explicit hydration signal, invoke one click handler,
drive the shared named native control through Enter and Space, inspect its
accessible name/pressed state plus its visible live-status output in the
browser accessibility tree, and reject console/log failures or a production
development-bridge global.

## Consequences

This is fixture evidence for one non-streaming React/Vite SSR and hydration
path. It is not evidence for Next.js, streaming/server components, routing,
full keyboard or accessibility conformance, actual screen-reader announcements,
other hosts, Windows support, or adapter conformance.
