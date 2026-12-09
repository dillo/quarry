# Phase 2C: progress, streaks and hints

Status: approved in brainstorming on 2026-11-28. Parent spec: `2026-11-04-quarry-design.md` (§4.2, §4.3, §5.5). Previous slice: `2026-11-19-phase-2b-brief-feedback-design.md`. The table of Phase 2 slices is in §1 of `2026-11-16-phase-2a-challenge-core-design.md`.

## 1. Scope

**In 2C:**
- **Progress** that survives restarts (store schema v4): attempts, solves, and how each challenge was solved.
- **Progress segments** in the brief and on the solved card, "N of M solved", and solved marks in the palette.
- **The streak,** shown on the solved card when a solve extends it.
- **Progressive hints** in the brief, behind a `HintPolicy` with three modes.
- **Reveal solution,** with a confirmation, and **Start over clean.**
- Follow-ups from the 2B review:
  - `Verdict`'s variants become private;
  - closing a tab stops its check;
  - `PULSE` is pinned by a test, and the workspace clears a finished pulse.

**Not in 2C:**
- Show row diff and Reveal expected result. They become slice **2C2**, between 2C and 2D, because grading must first keep the actual rows. 2B's spec and ADR 0013 placed them in 2C; this spec replaces that.
- Home, its greeting and nudge, track cards and "Re-solve N assisted challenges clean" (2D).
- The sidebar's track list and its progress rings (2D).
- A Settings screen. The hint mode is set by commands until there is one.

## 2. Global constraints

Every constraint in §2 of the 2A and 2B specs still applies, including 2B's rule that the card and the brief never show expected rows or values. Dependency versions are those on `main` (rusqlite 0.43.0, gpui-kit 0.9.1). 2C adds no dependency.

In addition:
- **Help is asked for, never given.** No hint or solution appears without a click or a command.
- **Help stays out of the editor.** Hints and the solution can't be selected, copied or dragged, and nothing inserts them.
- **An earned mark is never lowered.**
- **Nothing depends on color alone.** Every mark differs in shape or has text.

## 3. Architecture

### 3.1 `quarry-challenges`

**`hints`**, a new module:
- `HintPolicy` is a trait:
  - `id() -> &'static str`, the value that is saved;
  - `label() -> &'static str`;
  - `shows_hints() -> bool`;
  - `unlocked(wrong: u32) -> usize`, from 0 to 3.
- `HintPolicyRegistry::standard()` holds the three policies. `get(id)` falls back to Progressive for an unknown id.

| Id | Label | Shows hints | Unlocked after 0, 1, 2, 3, 4+ wrong checks |
|---|---|---|---|
| `progressive` (default) | Progressive | yes | 0, 0, 1, 2, 3 |
| `always` | Always Available | yes | 3, 3, 3, 3, 3 |
| `off` | Off | no | 0, 0, 0, 0, 0 |

- `hint_states(policy, wrong, opened) -> [HintState; HINT_COUNT]`, where `HintState` is `Open`, `Available`, or `Locked { more_wrong: Option<u32> }`.
  - The first `opened` hints are `Open`, whatever the policy says now.
  - Only the next hint can be `Available`.
  - `more_wrong` is how many more wrong checks unlock the next hint. It is `None` for later hints, and whenever more wrong checks wouldn't unlock it.
- `can_reveal(policy, opened) -> bool` is true when the policy shows hints and all three are open.

**`check`**: `Verdict` becomes a struct with private contents. `of`, `grading`, `failure` and `is_solved` keep their signatures.

### 3.2 `quarry-store`: schema v4

```sql
CREATE TABLE progress (
    challenge TEXT PRIMARY KEY,
    checks INTEGER NOT NULL,
    wrong INTEGER NOT NULL,
    hints INTEGER NOT NULL,
    revealed INTEGER NOT NULL,
    mark INTEGER NOT NULL
);
CREATE TABLE solve_days (day INTEGER PRIMARY KEY);
```

- `challenge` is the full id, as in `drafts`. `checks` counts every attempt. `wrong`, `hints` and `revealed` describe the current round, which Start over clean ends.
- `mark` is 0 unsolved, 1 revealed, 2 hinted, 3 clean.
- `day` is the local calendar day as a count of days since 1970-01-01.
- `ProgressStore` is a trait, separate from `DraftStore`:
  - `load() -> Result<Progress, StoreError>`;
  - `save(&ProgressRow, solved_on: Option<i64>) -> Result<(), StoreError>`, which replaces the row and adds the day in one transaction. The saved mark is the better of the stored one and the row's, so a second Quarry process on the same file can't lower it. A day already there is left alone.
- A row holding a value out of range is clamped into range on load, a number that isn't an integer reads as 0, and a row whose `challenge` isn't text is skipped, so one bad row never hides the rest. A hint policy that isn't an integer reads as none chosen.
- `Clock` is a trait with `today() -> Result<i64, StoreError>`. `LocalClock` asks an in-memory SQLite for `unixepoch(date('now', 'localtime')) / 86400`, so it works when the store's file doesn't.
- `Forgetful` implements `ProgressStore` too.
- The hint policy's id is saved in `state`, whose values are integers: `hint_policy` holds 0 for `progressive`, 1 for `always` and 2 for `off`. The mapping lives in the app. It is read and written through `ProgressStore::{load_hint_policy, save_hint_policy}`, so saving drafts never overwrites it.
- A v3 file upgrades in place, and a file newer than v4 is refused and left untouched.

### 3.3 App models

Free of GPUI, 100% line coverage, mutation-tested.

| Module | Responsibility |
|---|---|
| `model/progress` (replaces `attempts`) | `Progress`: each challenge's entry, and the events of §4.1. Every event returns the row to save and whether the day counts |
| `model/streak` | `streak(days, today) -> u32` |
| `model/brief` (extended) | The segments, the hints section and which buttons it has |
| `model/verdict` (extended) | The card's segments, "N of M solved" and the streak line |
| `model/palette` detail | The solved mark in a challenge's row |

### 3.4 App views and workspace

- **Loading:** `Workspace::new` receives the progress store and the clock beside `SavedTabs`. Progress is loaded once.
- **Saving:** each event saves its row on the background executor. Saves run one at a time in the order the events happened, and closing the window or quitting waits for those still pending.
- **Hints section:** a part of the brief, drawn as plain text elements.
- **Reveal dialog:** gpui-kit's dialog, as the palette uses.
- **Segments:** `ui-kit/components/segments`, which takes a list of states, the current index and the strength of its glow.
- **Commands:** rows in the existing command table. The current policy's menu item is checked, which rebuilds the menus when the policy changes. If the menu API has no submenus, the policies sit directly in Query as "Hints: Progressive" and so on; the palette always uses those labels.

## 4. Behaviour

### 4.1 Progress events

| Event | Effect |
|---|---|
| A check is wrong | `checks` and `wrong` go up by 1 |
| A check can't run (an error) | Nothing |
| A check is solved | `checks` goes up by 1; `mark` becomes the better of `mark` and this solve's |
| A hint is opened | `hints` goes up by 1, to at most 3 |
| The solution is revealed | `revealed` becomes true |
| Start over clean | `wrong`, `hints` and `revealed` reset; `checks` and `mark` stay |

- A solve's mark is revealed if `revealed`, otherwise hinted if `hints > 0`, otherwise clean. Clean is better than hinted, which is better than revealed.
- The state when the check finishes decides. Opening a hint during a check makes that solve hinted.
- Start over clean stops any check running for that challenge, so an answer from before it can't count as clean.
- Closing a tab stops its check, and a result that still arrives is dropped.
- Wrong checks after a solve still count and still unlock hints.
- Progress for a challenge that no longer exists is kept, but isn't shown or counted.

### 4.2 The streak

- A day counts when a solve is a challenge's first, or when it lifts an assisted mark to clean. Going from revealed to hinted doesn't count, nor does solving again otherwise.
- The streak is the run of consecutive days ending today, or ending yesterday if today doesn't count yet. Otherwise it is 0. Days after today are ignored, so a clock set back does no harm.
- The card says "1-day streak" or "4-day streak" when the solve counted and today wasn't counted before.
- If the clock fails, the solve is saved without a day.

### 4.3 The brief

From top to bottom, with what 2C adds in bold:
1. "Vinyl Vault · Challenge 2 of 5", **then the track's segments**.
2. The title and the prompt, the expected result, order, and the concept tags.
3. **Hints**, when the policy shows them:
   - three dots, amber for each hint opened, and "Hint 1 of 3" (just "Hints" before the first);
   - each opened hint's text, the third in the code font;
   - the next hint: **Show hint 1**, or "Hint 1 unlocks after 2 more wrong checks" ("after 1 more wrong check");
   - **Reveal solution…** when `can_reveal` and it isn't revealed yet;
   - the solution in the code font, once revealed.
4. **Start over clean**, when the challenge is solved and its mark isn't clean. It shows under every policy, Off included.
5. ‹ Prev, "Attempts: N" and Next ›, which stay at the bottom while the rest scrolls.

Under Off, opened hints and a revealed solution are hidden, and come back if the policy changes.

### 4.4 Reveal solution

- The dialog is titled "Reveal the solution?" and has **Reveal** and **Cancel**. Cancel has the focus, so neither Return nor Escape reveals.
- The body is "This solve will be marked as revealed. You can start over clean afterwards." If the challenge is already solved, it is "Your solved mark won't change."

### 4.5 Start over clean

- It applies the event, stops a running check, returns the Check view to its idle state and replaces the editor's text with the skeleton in one undo step.
- It asks for no confirmation: ⌘Z restores the text and the mark is kept.
- ⌘Z doesn't restore the round's hints or reveal, so checking the restored answer earns Clean. This is accepted: the answer is the user's to keep.

### 4.6 Segments and the solved card

| State | Look | Tooltip |
|---|---|---|
| Unsolved | Dim fill | "Crate digging: not solved yet" |
| Clean | Teal fill | "Crate digging: solved" |
| Hinted | Teal fill with an amber dot | "Crate digging: solved with hints" |
| Revealed | Teal outline | "Crate digging: solved, revealed" |

- The current challenge's segment is taller. Fills, outlines and the dot use existing roles or new ones, checked as non-text at 3:1 on every surface; the dim fill marks absence and is exempt.
- The solved card shows "Attempt N", the segments, then "3 of 5 solved. Next up: …" with the two buttons, or "3 of 5 solved. Last challenge". N and M cover the challenge's track.
- On a challenge's first solve, its segment on the card glows for `PULSE`. Under Reduce Motion it doesn't.

### 4.7 Palette and commands

- A challenge row's detail ends in "· solved", "· solved with hints" or "· solved, revealed".
- Query gains Hints (Progressive, Always Available, Off), Show Next Hint, Reveal Solution… and Start Over Clean, none with a shortcut.
- When a command can't apply, the status bar says why: "Hints work in challenge tabs", "Hints are off", "Hint 1 unlocks after 2 more wrong checks", "All hints are open", "Open all three hints first", "The solution is already revealed", or "Nothing to start over".

### 4.8 Content

- unknown-origins' hint 2 becomes "SQL has a special comparison, IS, for values that are missing." The others stay.
- The loader rejects an empty hint.

## 5. Errors

- **Progress can't be loaded:** the session starts with none, keeps it in memory and writes nothing, so the file is never overwritten. The status bar says so.
- **A save fails:** progress continues in memory, and the status-bar note about the store applies until a save works.
- **An unknown hint policy:** Progressive.
- **A template that fails:** no tab opens, as in 2B, so there is nothing to hint.
- **A solution that fails:** hints still work; the rest is as in 2B.

## 6. Testing

- **`challenges`:** each policy at every wrong count; each hint state; opened hints after a policy change; `can_reveal`; the registry's fallback; empty hints rejected.
- **Content:** no hint equals its solution, ignoring case and whitespace.
- **`store`:** v3 to v4 in place; a newer file refused; rows, days and the policy round-trip; a failed save changes neither the row nor the days; out-of-range values clamped; values that aren't integers read as 0; a save never lowers the mark; saving drafts leaves the policy alone; the clock's day.
- **Models:** every event; every pair of old and new mark; which solves count; streaks across gaps, yesterday, month ends and future days.
- **`ui-kit`:** segment states, the contrast of every mark, and `PULSE` at 600 ms.
- **App (GPUI tests):**
  - wrong checks unlock hints, and nothing opens unasked;
  - reveal after three hints, with Cancel as the default;
  - start over, with and without a check running, and ⌘Z;
  - closing a tab mid-check counts nothing;
  - everything is there after a restart;
  - a failed load writes nothing, and a failed save shows the note;
  - the segments, "N of M", the streak line, the glow, and no glow under Reduce Motion;
  - palette marks, each policy command and each note;
  - hint and solution text can't be selected or copied;
  - the pulse is cleared when it is done.

## 7. Tasks

1. Challenges: `hints`, and `Verdict`'s private contents.
2. Store: schema v4, `ProgressStore` and `Clock`.
3. App: `model/progress` (replacing `attempts`) and `model/streak`.
4. App: load and save progress; stop a check when its tab closes; clear a finished pulse and pin `PULSE`.
5. ui-kit: the segments and their contrast tests.
6. App: the hints section, the policy commands and Show Next Hint.
7. App: Reveal Solution and Start Over Clean.
8. App: segments in the brief and on the card, "N of M solved", the streak line, the glow and the palette marks.
9. Content: unknown-origins' hint 2, the loader's empty-hint rule and the content test.
10. ADR 0014 "Progress and hints", the README, the slice table in the 2A spec (2C2), and notes in the parent spec's §4.3 and §5.5.

As in 1C–2B, a verified prototype is built first, and the plan is generated from it.
