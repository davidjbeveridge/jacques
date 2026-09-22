# Interface intuition audit — Presentation Studio explicit demo — 2026-08-27

## Charter

- **Target:** `http://127.0.0.1:4176/#jacques-demo=1`, a local explicit demo.
- **Starting state:** No pending change; primary action color `#0a7f7a`; repository persistence unavailable.
- **Primary user goal and visible success condition:** Change the primary-action color and see a visibly pending, reviewable preview. Success is a changed preview CTA, `Preview changes: pending`, and an enabled `Review changes` action.
- **Novice profile:** A domain-naive reader with ordinary UI literacy and no prior JACQUES, daemon, session, or persistence knowledge.
- **Mode:** audit.
- **Permitted side effects:** Reversible, nonpersistent local-preview changes only; no repository files, network service, or host-skill scan.

## Estimated novice verdict

**Pass with friction (high confidence).** The visible task, validation, review state, and recovery paths all worked. The journey required careful reading, though: internal terminology makes the edit's consequence less plain than it should be, and the review dialog misses initial focus transfer.

## Cold visual pass

The desktop first screen reads as a Presentation Studio for changing a `Primary action` color and watching a resolved component preview. The hexadecimal `VALUE` field is the likely entry point because it sits directly beneath the editable variable. The `Continue ↗` preview CTA is visually prominent enough to be a competing first action. `Review changes` appears disabled in two positions, and the next edit step is visible without scrolling.

The initial visual reading also exposed unexplained internal terms: `Explicit demo`, `daemon request`, `Persistence`, and `workstation`. See [`cold-desktop`](artifacts/cold-desktop-1280x720.jpg).

## Captured artifacts

- `cold-desktop` — cold visual evidence; [`cold-desktop-1280x720.jpg`](artifacts/cold-desktop-1280x720.jpg).
- `mobile-layout` — behavioral viewport evidence; [`cold-mobile-390x844.jpg`](artifacts/cold-mobile-390x844.jpg). It was captured after the desktop journey, so it is not an independent cold reading.
- `valid-color` — behavioral commit evidence; [`valid-color-committed.jpg`](artifacts/valid-color-committed.jpg).
- `invalid-color` / `invalid-recovered` — behavioral validation and Escape-recovery evidence; [`invalid-color.jpg`](artifacts/invalid-color.jpg), [`invalid-color-escape-recovered.jpg`](artifacts/invalid-color-escape-recovered.jpg).
- `review-dialog` / `review-recovered` — behavioral dialog and Escape-recovery evidence; [`review-dialog.jpg`](artifacts/review-dialog.jpg), [`review-dialog-escape-recovered.jpg`](artifacts/review-dialog-escape-recovered.jpg).
- `mobile-no-overflow` — behavioral narrow-width evidence; [`mobile-no-horizontal-overflow.jpg`](artifacts/mobile-no-horizontal-overflow.jpg).

## Observed journey

| Step | Prediction and visible cue | Action | Result |
| --- | --- | --- | --- |
| Find the starting action | `Primary action`, its description, and the existing hexadecimal value point to the value field. | Chose the value field. | Correct without exploratory clicking. |
| Commit a valid color | The visible helper says Enter commits a nonpersistent local preview. | Entered `#3355ff`, then pressed Enter. | Preview CTA turned blue, preview state became pending, and review became enabled. |
| Trigger a safe validation error | The editable field accepts typed text. | Entered `not-a-color`. | Red treatment and `Use a six-digit hexadecimal color.` appeared. |
| Recover the accepted preview | Escape was tested as the reversible recovery action; it is not visibly signposted. | Pressed Escape. | `#3355ff` returned and the pending preview remained. |
| Review the change | `Review changes` became enabled after the valid edit. | Opened it, then pressed Escape. | The dialog made nonpersistence and unavailable repository application visible; Escape closed it and preserved the preview. |
| Check the narrow layout | The mobile layout stacks the editor ahead of preview content. | Attempted horizontal scrolling at 390 × 844. | No horizontal movement or clipping occurred. |

## Semantic and accessibility checks

These checks were performed only after the visible journey.

- The value input has the native label `VALUE` and an `aria-describedby` relationship to the helper text. The invalid helper text changes to the visible correction message, but the input did not expose `aria-invalid` during the invalid state.
- The review modal exposes `role="dialog"`, `aria-modal="true"`, and an accessible heading. On opening, focus remained on the `Review changes` trigger behind the overlay rather than moving into the dialog. Escape closed the dialog and returned focus to that trigger.
- At 390 px, document and body widths matched the viewport and `scrollX` remained zero after the horizontal-scroll attempt.

These targeted checks do not establish accessibility conformance.

## Gate scores

| Gate | Score | Status | Evidence IDs | Notes |
| --- | ---: | --- | --- | --- |
| Discover | 2 | observed | `cold-desktop` | Purpose and start action become clear after reading, but the preview CTA competes and mobile drops the full product title. |
| Understand | 2 | observed | `cold-desktop`, `review-dialog` | Commit and preview-only guidance is visible, but implementation terminology obscures consequences. |
| Act | 2 | observed | `valid-color` | The task succeeds after following the point-of-need Enter instruction. |
| Recover | 2 | observed | `invalid-color`, `invalid-recovered`, `review-recovered` | Correction guidance and dialog close behavior work; Escape is not signposted. |
| Confirm | 3 | observed | `valid-color`, `review-dialog` | Color, pending state, enabled review, and dialog explanation provide redundant confirmation. |

## Findings

### UI-001 — Internal session terminology obscures what the edit affects

- **Severity:** medium
- **Evidence:** Visual — the state panel says `Explicit local demo — no daemon request was made` and `Persistence: none`.
- **Impact:** A newcomer must translate implementation terms to know whether the change is saved or affects repository files.
- **Root cause:** Implementation language is used instead of the user-facing consequence.
- **Smallest effective recommendation:** Replace the copy with `Local demo — changes affect this preview only` and `Saved to repository: No.`
- **Acceptance test:** In a cold visual pass, a reviewer can state whether the edit persists or changes repository files without opening the review dialog.
- **Confidence:** high

### UI-002 — Review dialog does not move focus into the modal

- **Severity:** medium
- **Evidence:** Semantic — the dialog has `role="dialog"` and `aria-modal="true"`, but focus remains on the trigger behind the overlay; behavioral — Escape restores the trigger focus.
- **Impact:** Keyboard and assistive-technology users may not enter the dialog context or reach its actions predictably.
- **Root cause:** The opening routine does not assign initial dialog focus.
- **Smallest effective recommendation:** On open, focus the heading or `Return to preview`; contain Tab navigation; retain the existing focus restoration on close.
- **Acceptance test:** After opening, the active element is inside the dialog; Tab cannot leave it; Escape closes it and restores `Review changes` focus.
- **Confidence:** high

### UI-003 — Invalid color state lacks an invalid semantic

- **Severity:** low
- **Evidence:** Visual — the field gets red treatment and correction text; semantic — the helper relation updates but `aria-invalid` is absent.
- **Impact:** The corrective text is visible, but assistive technology may not identify the field as invalid.
- **Root cause:** Invalid-state semantics are not exposed on the input.
- **Smallest effective recommendation:** Set `aria-invalid="true"` for invalid input and clear it after correction or Escape recovery.
- **Acceptance test:** An invalid entry exposes `aria-invalid="true"` and the correction text through `aria-describedby`; Escape restores the accepted value and clears invalid state.
- **Confidence:** high

## Coverage limits

- The mobile first-render capture happened after the desktop walkthrough. It is valid narrow-layout evidence but not an independent, product-naive cold pass.
- `Continue`, light/dark switching, workstation selection, undo, redo, Reset, footer review, repository application, reload persistence, server/network errors, touch interaction, zoom, screen-reader announcements, contrast, and complete keyboard tab order were not tested.
- Modal focus trapping was not exhaustively tested; only initial focus and Escape return were checked.
- No repository files or Studio source were modified by the audit. The report contains no population-usability claim.

## Remediation follow-up

After this audit, the Studio source changed to address all three findings: plain-language local-demo and repository-save copy, initial dialog focus with a bounded Tab trap and return-focus behavior, and `aria-invalid` on invalid color input. The Studio unit/build/package gate passed afterward. This historical report does **not** substitute that test evidence for a new cold visual pass; rerun the audit before treating its novice verdict as evidence for the remediated build.
