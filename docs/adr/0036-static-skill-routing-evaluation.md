# ADR 0036: Static skill-routing evaluation

## Status

Accepted for a bounded foundation.

## Decision

Add a versioned `uis-skill-evaluation` fixture format and an in-memory Rust
validator. A case supplies only checked-in descriptors to the evaluator. It
proves that the exact canonical `interface-system` entry point, the fixed
scenario-specific specialist stage-to-skill mapping and full route sequence,
and descriptor-declared repository mutation capability agree with a static
expected route. Duplicate supplied descriptor identities and duplicate external
provider bindings fail rather than being silently overwritten or repeated.

The checked-in cases cover an approved naïve UI change
(`design → plan → implement → review`) and an approved system-adoption route
covering all six specialists. Negative cases prove that a mutating route is
rejected without explicit approval, a specialist cannot be substituted for its
canonical stage, an unsupplied provider cannot be claimed, and an explicitly
bound `interface-intuition-audit` provider must declare cold-visual-pass-before-
source-inspection ordering in its supplied descriptor metadata. Mutation
authority is checked for the entry, every route, and every external binding.

## Boundaries

This is static contract evidence, not skill execution. It does not parse or
simulate arbitrary user prompts, execute instructions, inspect a repository,
scan a home directory or host/user/bundled installation, discover an installed
provider, prove a handoff was followed, or authorize a mutation. External
providers enter only through an explicitly supplied catalog or test descriptor;
catalog verification binds both `SKILL.md` and `uis-skill.yaml` by digest.

## Consequences

The Phase-3 skill artifacts now have a deterministic routing and authority
regression guard. The catalog is an explicit input, not external-provider
discovery or an execution/write-authority mechanism. Behavioral evaluation,
host integration, real delegation, plugin packaging, arbitrary-prompt coverage,
and broader external-provider binding remain separate work.
