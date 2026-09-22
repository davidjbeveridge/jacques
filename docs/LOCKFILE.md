# JACQUES local lockfile

`jacques.lock.json` is the generated resolution snapshot for a JACQUES
workspace. The exact artifact requirement is in specification section 6.2.

The current implementation is deliberately local-only and has two immutable
wire shapes:

- **v1.0** is retained byte-for-byte for graph-free manifests, including a
  graph-free manifest that itself uses schema version 1.1. It records only the
  workspace's implicit system and repository, declared registry and adapter
  requirements, and legacy surface compatibility.
- **v1.1** is selected only when the manifest declares a local workspace graph:
  `repositories`, `systems`, or a nonempty surface `consumes` edge. It records
  the exact local repository and system paths, their ownership and source,
  typed system/surface consumer relationships, and each surface-to-system
  resolved compatibility version. A graph declaration requires manifest v1.1.

Both shapes leave package resolution and cross-repository synchronization
empty or `null`. Neither discovers, contacts, or invents remote systems,
packages, repositories, or synchronization state.

For a graph-bound v1.1 lockfile, generation and validation reopen every
declared repository, system, and surface root through the workspace's
no-follow boundary before resolving the lockfile. A missing or symlinked root
refuses rather than being followed. A supplied v1.0 lockfile for a declared
graph is rejected with `JACQUES-LOCK-009`; regenerate it instead of editing its
schema version.

Generate a proposed canonical file without writing:

```sh
jacques lock generate --workspace .
```

Validate the fixed root file:

```sh
jacques lock validate --workspace .
```

The validator requires byte-for-byte canonical JSON as well as matching
current manifest, declared registry, and—where applicable—brand inputs. Do not
edit the lockfile manually. There is no `lock write` or `lock sync` command
yet; a later scoped generated-file plan/apply operation will own persistence.
