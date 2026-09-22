# ADR 0040: Read-only component-promotion planning

## Decision

JACQUES v1 accepts a versioned promotion request with repository-relative, digest-bound candidate, registry, change-packet, and search-evidence inputs. The core consumes caller-supplied bytes only. The CLI requires a declared workspace root and `--dry-run`, reads only declared normalized paths beneath that root, and returns a deterministic `planned`, `blocked`, or `invalid` proposal.

## Consequences

No command promotes a component, creates a target, assigns an owner, invents a consumer, changes an API, migrates code, crawls a repository, reaches an external repository, or calls MCP/Studio. `unspecified` targets and unknown search coverage block planning rather than being guessed. A future mutation-capable workflow needs separate authority, target contracts, and review gates.
