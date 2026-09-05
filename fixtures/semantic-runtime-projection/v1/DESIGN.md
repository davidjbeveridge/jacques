# Semantic runtime projection fixture

This locked v1.1 fixture is the shared authority for adapter-projection tests.
It deliberately declares React, Vue, Solid, Svelte, React Native, SwiftUI, and
Compose surfaces.  Every surface resolves the same semantic vocabulary, while
`layout.page-gutter` proves capability-profile selection and the dark mode
proves mode selection.

Generated adapter artifacts do not belong here.  Adapter implementations must
consume the locked semantic resolution rather than define a second authority.
