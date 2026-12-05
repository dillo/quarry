# ADR 0014: Progress and hints

- **Status:** Accepted
- **Date:** 2026-11-30

## Context
Phase 2C (`docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md`) keeps progress across restarts and adds the three-tier hints of the parent spec's §5.5. It replaces 2B's session-only attempts (ADR 0013), and amends ADR 0013 on where the row diff and Reveal expected result go: slice 2C2, not 2C. Help must be asked for, stay out of the editor, and leave an honest mark on the solve without ever lowering one already earned.

## Decision
- **Progress has its own store trait and tables.** `ProgressStore` sits beside `DraftStore` in schema v4: `progress`, a row per challenge, and `solve_days`, a row per counted day. One transaction writes a row and its day. The hint policy is a number in `state`, saved on its own so that saving drafts never overwrites it. A save keeps the better of the stored mark and its own, so a second process can't lower one. A row with a value out of range is clamped on load, and one that isn't an integer reads as 0.
- **A store that can't be read is never written.** Progress then starts empty, stays in memory, and the status bar says so.
- **Saves are queued.** `SaveQueue` writes one save at a time, in order, on the background executor. A failed save stays at the front and is tried again with the next one. Closing the window or quitting writes what is pending.
- **Events own the rules.** `model::progress` turns a check, an opened hint, a reveal or a start over into the row to save, and says whether the day counts. A solve's mark is what the round's help allows: revealed, hinted or clean. Only a better mark replaces the old one.
- **The day comes from a `Clock`.** `LocalClock` asks an in-memory SQLite for the local day, so it works when the store's file doesn't. If it fails, the solve is saved without a day.
- **The streak is computed, never stored.** `model::streak` counts the consecutive days ending today or yesterday, and ignores later ones. A first solve counts, and so does lifting an assisted mark to clean.
- **Hint rules are policies.** `HintPolicy` implementations live in `HintPolicyRegistry`: Progressive, Always Available and Off. An opened hint stays open under a stricter policy; Off hides it. The policies are commands in a Hints submenu of Query, with the current one checked, and in ⌘K as "Hints: …".
- **Hints and the solution are plain text elements.** gpui-kit selects text only in elements that opt in, so they can't be selected, copied or dragged. No command puts them in the editor.
- **Reveal asks first.** The dialog gives Cancel the focus. gpui-kit's dialog handles Return itself, whichever button has the focus, so the dialog's handler reveals only when Reveal has it. Start over clean doesn't ask: it replaces the text in one undo step and keeps the mark. It also stops a running check, so an answer from before it can't count as clean.
- **Marks differ in shape.** `components::segments` draws a dim fill, a teal fill, a teal fill under an amber dot, or a teal outline. Every mark is checked at 3:1 on every surface except the dim fill, which marks absence. It takes the strength of its glow, from 0 to 1, rather than a `Pulse`, so it needs no clock.
- **The solved card is a snapshot.** Its segments, "N of M solved" and streak describe the moment of that check. The brief's segments are always current.

## Consequences
- A new hint policy needs a number in `model::hints` and a command; tests fail without either.
- An older Quarry refuses a v4 file and leaves it untouched.
- Progress for a removed challenge stays in the store and isn't shown.
- Show row diff and Reveal expected result move to slice 2C2, because grading must first keep the actual rows.
