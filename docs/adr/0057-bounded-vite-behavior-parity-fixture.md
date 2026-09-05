# ADR 0057: bounded Vite behavior-parity fixture

## Status

Accepted for one fixture-level cross-framework behavior-evidence slice.

## Decision

The locked React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite production SSR
fixtures share one intentionally small post-hydration behavior contract. Each
validator checks the server markup before browser launch, then verifies a
controlled toggle, an uncontrolled input whose typed value survives that
controlled rerender, slot/children content, a child-to-parent event, and a
CSS Modules-scoped two-pixel frame. It also rejects client exceptions,
console/log failures, and a production development-bridge global.

The same shared fixture control is a native, stable-named button with
`aria-pressed`; each fixture also exposes its result in a visible,
`role="status"`, polite, atomic live region. The private local Chromium CDP
session brings the page forward, focuses that button, and drives Enter, Space,
then Enter through `Input.dispatchKeyEvent`. It verifies the resulting visible
state and the browser accessibility-tree role, name, pressed state, and live
region semantics after each change.

The behavior checks run only after each fixture has established the existing
bounded local server, manifest-only in-memory static serving, fresh-copy build,
and private local Chromium CDP session. They add no general component runtime,
cross-framework abstraction, application routing, state ownership model, or
new adapter write path.

## Consequences

This is evidence for one equivalent example of controlled and uncontrolled
state, children/slots, event flow, styling containment, one keyboard-operable
control, and one browser accessibility-tree contract across four locked Vite
fixtures. It is not proof of complete state families, keyboard traversal or
shortcut behavior, screen-reader announcement delivery, contrast, assistive
technology coverage, routing, visual comparison, arbitrary host support, or
adapter conformance.
