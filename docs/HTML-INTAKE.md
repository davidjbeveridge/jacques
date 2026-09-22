# HTML capture intake v1

This is a narrow, local inspection foundation. It reads exactly one explicitly
selected repository-relative YAML descriptor and one declared local HTML file.

```text
jacques design inspect html --workspace <dir> --descriptor <repository-relative-path> [--json]
jacques design validate html --workspace <dir> --descriptor <repository-relative-path> [--json]
```

The nested form remains accepted. The descriptor is:

```yaml
schemaVersion: 1
kind: jacques-html-intake
html:
  path: artifacts/local-capture.html
  contentType: text/html
  digest: sha256:<64 lowercase hexadecimal characters>
```

On Unix both files use no-follow descriptor-relative reads, with fixed limits
of 256 KiB for the descriptor and 2 MiB for HTML. The safe projection contains
only normalized path, content type, digest, fixed structural tag counts, and
value-free warning codes. It intentionally omits source text, titles, URLs,
attribute/form values, and `x-*` extension data.

This route does not execute, render, fetch, sanitize, browser-test, parse DOM
semantics, assess accessibility, discover files, write, upload, or create a
review/change packet. The lexical parser provides bounded metadata and warnings
only; it is not an HTML rendering or conformance engine.
