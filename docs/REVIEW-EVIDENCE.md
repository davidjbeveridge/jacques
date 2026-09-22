# Read-only review evidence

Run `jacques review evidence --workspace <root> --descriptor <relative YAML> --json`.
The descriptor has `schemaVersion: "1.0"`, `kind: jacques-review-evidence`, one
content-addressed `bundle`, and `materials` containing every authored review
reference exactly once. Each item is `{ id, path, sha256 }`.

The route is read-only and bounded to 16 MiB per selected file. It rejects
escaping, symlinked, missing, non-regular, oversized, duplicate, orphan,
missing, or digest-mismatched material. Output is one JSON object containing
only paths, ids, digests, diagnostics, and explicit limitations—never file
contents.

## Policy-aware review bundles

When `jacques.yaml` declares `policy.deviations`, use a
`jacques-review-bundle` with `schemaVersion: "1.1"`. It must declare the fixed
workspace-manifest material and the same strict-simple deviation collection:

```yaml
workspaceManifest:
  id: workspace-manifest
  path: jacques.yaml
  description: Authored workspace manifest containing declared policy deviations.
policyDeviations:
  schemaVersion: jacques-policy-deviations/v1
  policyId: strict-simple
  items:
    - id: allow-runtime-css-in-js
      ruleId: strict-simple.runtime-css-in-js
      surfaceIds: [web]
      reason: Required temporarily while the owned editor surface is migrated.
```

The evidence descriptor must include `workspace-manifest` at `jacques.yaml`
with its SHA-256 alongside every other authored reference. Resolution reads it
through the same no-follow boundary, validates the manifest, compares the
declared collections independent of item and surface ordering, and emits
`jacques-review-evidence-resolution/v2` with normalized `policyDeviations` only
on an exact match.

Version-1 review bundles and evidence remain unchanged: they resolve only
their declared material and do not inspect ambient manifests. They cannot
produce a policy-deviation review result. This contract records an exception;
it does not detect prohibited source use, grant approval, manage expiry, or
assert any review finding is true.
