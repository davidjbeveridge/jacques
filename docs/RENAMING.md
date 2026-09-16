# Migrating to Jaques 0.2 alpha

The internal naming migration is breaking. The GitHub repository remains
`davidjbeveridge/jacques`; all executable and skill names use `jaques`.

| Previous name | New name |
| --- | --- |
| `uis` CLI and `uis-*` crates | `jaques` and `jaques-*` |
| `interface-system` entry skill | `jaques` |
| `bootstrap-ui-system` | `jaques-bootstrap` |
| `design-ui-change`, `plan-ui-change` | `jaques-design`, `jaques-plan` |
| `implement-ui-change`, `review-ui-change` | `jaques-implement`, `jaques-review` |
| `evolve-ui-system` | `jaques-evolve` |
| `ui-system.yaml`, `ui-system.lock.json` | `jaques.yaml`, `jaques.lock.json` |
| `.ui-system` state directory | `.jaques` |
| `uis` / `UIS` protocol, environment, schema and generated prefixes | `jaques` / `JAQUES` |

Build and install from this checkout using the README instructions. Start a new
agent task to refresh its skill catalog, then invoke `$jaques`.

For an existing consumer project, commit or back up its current state first.
Update its manifest and generated-file names, command invocations, schema IDs,
`x-uis` extensions, CSS prefixes, environment names, imports, and integration
configuration to their `jaques` equivalents. Regenerate its lock and bindings
using the new executable and rerun the project's own checks. Do not replace
hashes manually or treat the toolkit's fixture checks as application UI proof.

The installer creates the new skill names; it does not delete older installations
or migrate consumer projects. Remove obsolete skills and the old executable only
after consumers have migrated, preserving any local customizations. Existing
Git history remains the source for the original names and specification bytes.
