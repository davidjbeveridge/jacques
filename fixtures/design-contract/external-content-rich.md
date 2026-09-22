---
version: alpha
name: External Content Rich Fixture
description: A source with foreign metadata and arbitrary narrative.
colors:
  primary: "#102b3a"
typography:
  body:
    fontFamily: Inter
    fontSize: 16px
    fontWeight: 400
    lineHeight: 1.5
rounded:
  md: 8px
spacing:
  md: 16px
components:
  button:
    backgroundColor: "{colors.primary}"
vendor-metadata:
  owner: external-system
  labels:
    - alpha
    - preserved
x-foreign:
  schema: https://example.test/design
  payload:
    enabled: true
    notes: Keep this block byte-for-byte in JACQUES exchange.
---
# External Content Rich Fixture

This body contains arbitrary Markdown, including **emphasis**, a link to
<https://example.test>, and a deliberately odd line ending in two spaces.  

## Narrative

> Foreign narrative must survive every safe projection.

```text
opaque: [content]
```

End.
