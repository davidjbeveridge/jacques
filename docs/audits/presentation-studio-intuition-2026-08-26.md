# Presentation Studio intuition audit — 2026-08-26

## Charter

**Target:** local `studio/presentation-studio` preview at
`http://127.0.0.1:5173/`.

**Starting state:** default local preview; no authentication, persisted data,
or repository mutation path.

**Inferred primary goal (high confidence):** a domain-naive developer changes
the primary action color, sees the preview, recovers from a bad value, and
opens a review-only packet without writing the repository.

**Success signal:** a valid preview change is visible and the review dialog
states that it does not write to the repository.

**Scope:** audit-only first pass at 1280 × 720 and 390 × 844; reversible local
input only. No external side effects were permitted or performed.

## Initial result

Desktop passed with friction: the value field, live component preview, and
review action made the intended flow visible. The domain-specific terms
(`registry`, `provenance`, and `constraint`) assume design-system familiarity
but did not prevent the bounded task.

At 390 × 844 the fixed desktop layout clipped the editor and primary review
control, blocking the task without a clear horizontal-scroll cue. The audit
also observed an Escape recovery discrepancy after invalid input; Reset
remained a visible recovery path.

## Remediation and verification

- The Studio now stacks its regions at narrow widths, keeps `Review changes`
  visible before secondary controls, and has no horizontal overflow at 390 px.
- The non-writing modal action is now `View review packet`, rather than the
  ambiguous `Prepare packet`.
- An Escape recovery regression test was added. A follow-up local browser run
  restored `#0a7f7a`, cleared the error, and showed no console errors.
- The repeated 390 × 844 flow showed the labelled value field, valid preview
  change, visible review action, and review-only dialog without horizontal
  scrolling.

## Evidence and limits

The verified paths are local and reversible only. This is not an accessibility
conformance result and does not cover keyboard focus trapping, screen-reader
announcements, contrast, async/network failure, persistence, or the disabled
`View review packet` action. Those remain required future Studio evidence.
