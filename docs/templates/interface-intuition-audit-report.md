# Interface intuition audit — [target] — [YYYY-MM-DD]

> Template only. This is not audit evidence and must not be published as a
> completed audit without a true cold pass and a matching complete evidence JSON.

## Charter

- **Target:**
- **Starting state:**
- **Primary user goal and visible success condition:**
- **Novice profile:**
- **Mode:** audit
- **Permitted side effects:** none

## Estimated novice verdict

State the verdict and confidence. Do not make population-usability claims.

## Cold visual pass

Record the first-screen interpretation before any source, DOM, accessibility,
console, network, route, or documentation inspection. Link the corresponding
captured artifact by its evidence ID.

## Captured artifacts

List post-cold-pass artifacts separately from cold-pass evidence. For each,
record its ID, path, evidence type (`behavioral`, `semantic`, or
`accessibility`), and observation. Do not label later evidence as cold-pass
evidence or reuse a cold-pass ID.

## Observed journey

For each action, record prediction, visible control used, result, hesitation or
wrong turn, and recovery. Separate visual, behavioral, semantic, inferred, and
untested evidence.

## Semantic and accessibility checks

After the journey, record only targeted checks that explain observed friction.
Name the inspected semantic/accessibility evidence, its result, and anything
unavailable. This section does not establish accessibility conformance.

## Gate scores

| Gate | Status | Evidence IDs | Notes |
|---|---|---|---|
| Discover | | | |
| Understand | | | |
| Act | | | |
| Recover | | | |
| Confirm | | | |

## Findings

For every finding: evidence class, user impact, root cause, smallest effective
recommendation, acceptance test, and confidence.

## Coverage limits

List untested states, viewport/text-scaling limits, semantic/accessibility
limits, blocked actions, and any remaining risk. Do not infer missing evidence.
