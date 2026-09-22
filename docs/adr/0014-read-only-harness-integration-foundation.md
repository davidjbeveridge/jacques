# ADR 0014: bounded revision-protected Codex harness integration

## Status

Accepted for the first Section-29 vertical slice.

## Context

JACQUES must fit into an existing agent harness without replacing it. Early
integration must not treat a detected local convention as authorization to
change instructions, MCP configuration, hooks, or host state.

## Decision

`jacques harness detect` and `jacques harness inspect` inspect a fixed, documented set
of repository-local paths plus manifest-declared validation commands. They do
not search user directories, inspect process configuration, execute a command,
read Git configuration, or walk arbitrary files. Any recognized path that
resolves through a symlink outside the workspace fails closed.

`jacques harness integrate --target codex --dry-run` creates a stable proposal and
revision for the fixed workspace-root `AGENTS.md`. The revision is a
deterministic digest of the reviewed workspace device/inode identity,
`jacques.yaml`, and pre-write `AGENTS.md` state. Workspace-root symbolic
links are refused. It preserves all existing bytes and adds only missing
Section-29.4 JACQUES instruction pointers, using canonical normalized instruction
lines rather than substring matches.

`jacques harness integrate --target codex --expected-revision <digest> --write` is
the only mutation. It requires both explicit flags, opens the root and target
descriptor-relatively without following links, re-reads the revision inputs,
serializes JACQUES writers, then appends to an already-open file or exclusively
creates root `AGENTS.md`; it never replaces an existing instruction file. The
visible target is rechecked before and after mutation. Drift, symlinks,
non-regular files, invalid UTF-8, and unsupported hosts fail closed.

## Consequences

The slice supports a deliberate no-harness result, a bounded patch proposal,
and one revision-protected instruction append. It is not global Codex
detection, host configuration discovery, MCP configuration validation, hook
execution, mutation of other harness files, bootstrap/export support, or proof
of a global harness integration.
