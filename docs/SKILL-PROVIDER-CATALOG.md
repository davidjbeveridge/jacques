# Skill provider catalog v1

The external skill-provider catalog is an explicit, versioned input. It names
candidate providers and binds both `SKILL.md` and `jacques-skill.yaml` by normalized
relative path and SHA-256 digest. A catalog entry is usable only when its skill
document and descriptor both match the declared digests.

This is catalog verification, not host discovery. JACQUES does not search a home
directory, installed-host locations, environment-derived paths, networks, or
arbitrary directories for providers. A `user`, `bundled`, or `fallback` source
is considered only when the caller explicitly supplies it in the catalog.

For a capability, resolution precedence is exact: explicit user-selected skill,
repository binding, workspace catalog provider, user catalog provider, bundled
catalog provider, then fallback catalog provider. Within a catalog source,
entries retain their declared order; a provider must also satisfy the requested
binding or descriptor capability.

Discovery and resolution are inspection-only. They do not execute a skill,
follow its instructions, establish trust, or grant repository write authority.
Mutation remains subject to the separate route and authorization contracts.

## CLI input

Pass each trusted catalog deliberately; its path is an input only and is not
included in discovery or resolution output:

```text
jacques skills discover --workspace . --provider-catalog /chosen/catalog.yaml --json
jacques skills resolve review.novice-usability --workspace . \
  --provider-catalog /chosen/catalog.yaml --host codex --json
```

`--host` applies to resolution and defaults to `codex`. A provider whose
descriptor does not support that host is ineligible. Supplying a catalog does
not change repository-local behavior or make a provider executable.

## Current platform boundary

Catalog ingestion currently uses the Unix no-follow descriptor-relative read
route. On Windows and other unsupported hosts it refuses the catalog rather
than weakening containment checks. Repository-local discovery remains
available; a cross-platform equivalent is still required before release.
