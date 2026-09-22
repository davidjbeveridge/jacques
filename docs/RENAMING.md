# Correcting Jaques to Jacques 0.3 alpha

The prior `jaques` spelling was wrong. The GitHub repository remains
`davidjbeveridge/jacques`; all executable and skill names now use `jacques`.

| Previous name | New name |
| --- | --- |
| `jaques` CLI and `jaques-*` crates | `jacques` and `jacques-*` |
| `jaques` entry skill | `jacques` |
| `jaques-*` specialist skills | `jacques-*` specialist skills |
| `jaques.yaml`, `jaques.lock.json` | `jacques.yaml`, `jacques.lock.json` |
| `.jaques` state directory | `.jacques` |
| `jaques` / `JAQUES` protocol, environment, schema and generated prefixes | `jacques` / `JACQUES` |

Build and install from this checkout using the README instructions. Start a new
agent task to refresh its skill catalog, then invoke `$jacques`.

For an existing consumer project, commit or back up its current state first.
Update its manifest and generated-file names, command invocations, schema IDs,
`x-uis` extensions, CSS prefixes, environment names, imports, and integration
configuration to their `jacques` equivalents. Regenerate its lock and bindings
using the new executable and rerun the project's own checks. Do not replace
hashes manually or treat the toolkit's fixture checks as application UI proof.

The installer creates the corrected skill names; it does not delete older installations
or migrate consumer projects. Remove obsolete skills and the old executable only
after consumers have migrated, preserving any local customizations. Existing
Git history remains the source for the original names and specification bytes.
