# Releases

`main` is the passing integration branch. Future or experimental work belongs on
a short-lived feature branch and reaches `main` only after its bounded acceptance
checks pass. A release is an explicit action after integration; ordinary pushes
do not create tags, GitHub Releases, or hosted build jobs.

GitHub Actions are intentionally not used. This workflow consumes no Codex
quota. It uses local deterministic tools and the authenticated GitHub CLI only
when publication is requested.

## Prepare a version

From a clean, current `main`, choose the next semantic version:

```sh
# Next alpha or beta in the existing series
node scripts/release.mjs prepare --bump prerelease --channel alpha
node scripts/release.mjs prepare --bump prerelease --channel beta

# Promote the existing prerelease to stable
node scripts/release.mjs prepare --bump prerelease --channel stable

# Start a new feature or breaking-change series
node scripts/release.mjs prepare --bump minor --channel alpha
node scripts/release.mjs prepare --bump major --channel alpha
```

`prepare` changes `release.json`, the Rust workspace version, plugin manifest,
Studio package and lockfile, the Cargo lockfile when needed, and the plugin
integrity manifest. Review, commit, and push those changes to `main`.

Use a prerelease channel while the roadmap remains incomplete. A stable release
requires the applicable evidence in [RELEASE-GATES.md](RELEASE-GATES.md); the
tooling does not infer that certification from a passing build.

## Publish a release

After the version commit is the exact tip of `origin/main`:

```sh
node scripts/release.mjs publish
```

Publication refuses a dirty or stale checkout, a non-`main` branch, inconsistent
source versions, an existing tag pointing elsewhere, or an unsupported build
host. It runs `scripts/validate-foundation.sh`, builds the release binary, checks
`jacques --version`, and attaches these files to the GitHub Release:

- `jacques-vVERSION-aarch64-apple-darwin.tar.gz` on Apple Silicon Macs (or the
  corresponding Intel macOS target)
- a SHA-256 checksum file

The archive contains the native binary, all seven skills, local installer,
generic-skill manifest, and license. Install it with:

```sh
node scripts/install-local.mjs --binary bin/jacques
```

The first local release build is for the host macOS architecture. Other targets
need a verified native build before they are advertised or attached.
