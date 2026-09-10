# Automatic source releases

Every push to `main` (including a merged PR) triggers `.github/workflows/release.yml`.
It runs deterministic numbering and installer tests, tags the exact main commit,
and publishes a GitHub source release with generated change notes. It needs only
GitHub's built-in token; no model, external service, personal token, or package
installation is involved. GitHub-hosted runner minutes may count against the
account's Actions allowance. The job has a five-minute timeout.

## Choose the version

Edit `release.json` in your normal change:

```json
{
  "series": "0.1",
  "channel": "alpha"
}
```

| Intent | Change | Result |
| --- | --- | --- |
| Ordinary alpha iteration | Nothing | `v0.1.0-alpha.2`, then `.3`, etc. |
| New minor series | Set series to `0.2` | `v0.2.0-alpha.1` |
| New major series | Set series to `1.0` | `v1.0.0-alpha.1` |
| Beta | Set channel to `beta` | `v0.1.0-beta.1` |
| First stable release | Set series to `1.0`, channel to `stable` | `v1.0.0` |
| Routine stable iteration | Nothing | `v1.0.1`, then `v1.0.2` |
| Stable minor release | Set series to `1.1` | `v1.1.0` |
| Stable breaking release | Set series to `2.0` | `v2.0.0` |

Major means intentionally incompatible changes; minor means a new compatible
feature series; automatic patches cover ordinary changes. There is no inference
from commit wording. Never lower a series or move a series back from stable to
beta/alpha. Production gates in RELEASE-GATES.md still apply before selecting
stable; the automation does not certify those gates.

## Operation and recovery

- Release jobs serialize. During rapid pushes, GitHub can replace pending runs;
  a superseded commit is skipped and the latest main run publishes the snapshot.
  This is a release of current main, not a guarantee of one release per merge.
- Retrying the same commit reuses its tag. If tag creation succeeds and release
  publication fails, rerun the workflow before advancing main to finish it.
- Actions → Release main → Run workflow on main manually retries publication.
- Tags are never moved or force-pushed. Unknown `v*` tag formats, diverged tags,
  or multiple release tags on one commit stop publication for investigation.
- The workflow has `contents: write` to create tags and releases. It writes no
  commits, changes no source versions, and publishes no binaries or packages.
- Cargo versions remain independent (`0.1.0` currently). The Git tag identifies
  the source snapshot; package publishing/version synchronization is separate.
- Source releases run the small release/installer test gate. They do not rerun
  the full Rust/UI production acceptance matrix. Normal integration checks remain
  the responsibility of the merging task.

Local numbering tests: `node --test scripts/release.test.mjs`.
