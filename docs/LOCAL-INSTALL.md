# Local development install

`scripts/install-local.mjs` installs the already-built `jacques` executable and the seven canonical generic skills for local development. It does not build, download, invoke a model, contact a marketplace, or claim a native release.

From this checkout, after building the binary:

```sh
node scripts/install-local.mjs
```

The defaults are `~/.local/bin/jacques` and `~/.codex/skills`. Use explicit paths for an isolated install or a project-local setup:

```sh
node scripts/install-local.mjs \
  --binary target/debug/jacques \
  --prefix /path/to/prefix \
  --skills-dir /path/to/skills
```

The installer records SHA-256 checksums and fixed ownership receipts at `.jacques-local-install.json` beside the binary and skill tree. A repeat with identical inputs is unchanged. An installer-owned file may be updated when its installed checksum still matches the receipt. An unrelated file, symlink, or locally edited managed file causes the complete preflight to fail before any target is written. The source bundle is the seven names in `distribution/generic-skill-bundle/manifest.json`; each installs `SKILL.md`, `jacques-skill.yaml`, and any regular files under its `references/` directory.

Existing schema-version-1 installations can receive newly added references,
including Webflow mode, on reinstall. New paths must be unoccupied; the installer
does not adopt or overwrite unrelated files at those paths. Reference files have
the same ownership and local-edit protection as the core skill files.

This is an A2 local development adoption path. It requires an existing executable and does not configure PATH, services, plugins, authentication, or deployment.
