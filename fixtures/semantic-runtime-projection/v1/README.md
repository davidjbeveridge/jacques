# Locked semantic-projection authority fixture

This v1.1 workspace is deliberately adapter-neutral. It is the test authority
for projection work; generated adapter output belongs in the adapter fixtures.

Every surface resolves these shared values in light mode:

- `color.canvas`: `#0F4C81`
- `color.content`: `#ffffff`
- `typography.ui-family`: `Inter`
- `motion.feedback-duration`: `160ms` for web; `180ms` React Native, `220ms`
  SwiftUI, and `210ms` Compose

In dark mode, every surface changes `color.canvas` to `#102B3A` and
`color.content` to `#f7fafc`; `motion.feedback-duration` is `200ms` unless a
native profile override supplies the value above.

The required profile distinction is `layout.page-gutter`:

| Surface | Capability profile | Resolved gutter |
| --- | --- | --- |
| React | `react-web` | `24px` |
| Vue | `vue-web` | `22px` |
| Solid | `solid-web` | `20px` |
| Svelte | `svelte-web` | `18px` |
| React Native | `react-native` | `16px` |
| SwiftUI | `swiftui-ios` | `17px` |
| Compose | `compose-android` | `19px` |

The committed `jacques.lock.json` binds the manifest, registry, and brand
snapshot. Regenerate it only through `jacques lock generate` after changing one of
those inputs.
