# Screenshot intake v1

This is a narrow, local inspection foundation, not visual understanding or a
browser-testing system. It reads exactly one explicitly selected,
repository-relative descriptor and one declared PNG or JPEG.

```text
jacques design inspect screenshot --workspace <dir> --descriptor <repository-relative-path> [--json]
jacques design validate screenshot --workspace <dir> --descriptor <repository-relative-path> [--json]
```

The earlier nested forms remain accepted. The descriptor has this fixed shape:

```yaml
schemaVersion: 1
kind: jacques-screenshot-intake
screenshot:
  path: artifacts/local-preview.jpg
  format: jpeg # png is also supported
  digest: sha256:<64 lowercase hexadecimal characters>
  width: 1280
  height: 720
  provenance:
    origin: local-manual # or local-tool
    capturedAt: "2026-08-27T00:00:00Z" # optional authored declaration
```

On Unix the descriptor and image are read through no-follow,
descriptor-relative handles and fixed limits (256 KiB descriptor; 32 MiB
image). The result includes only repository-relative path, container format,
digest, declared local provenance, and dimensions parsed from PNG IHDR or JPEG
SOF metadata. `capturedAt` and `origin` are declarations; JACQUES does not verify
them.

This route does not search files, scan a home directory, write anything,
decode pixels, OCR text, inspect EXIF, judge a visual result, capture a
browser, upload an image, contact a network service, or create a review/change
packet. PNG/JPEG container metadata is necessary evidence, not a visual claim.
