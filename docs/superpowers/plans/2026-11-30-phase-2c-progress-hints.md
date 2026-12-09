# Phase 2C: Progress, Streaks and Hints — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep progress across restarts, show it as segments and a streak, and offer progressive hints, Reveal solution and Start over clean, all of it only when asked for.

**Architecture:**
- **`quarry-challenges`:** `hints` holds the policies and the rules for opening a hint or revealing. `Verdict` hides its contents. The loader rejects empty hints.
- **`quarry-store`:** schema v4, `ProgressStore` and `Clock`, beside `DraftStore`.
- **`quarry-ui-kit`:** `components::segments`.
- **`app`:**
  - GPUI-free models (100% covered, mutation-tested): `model::{progress, streak, hints, standing}`, with `model::brief` and `model::verdict` extended. `model::attempts` goes.
  - `Workspace::new` takes `Saved` (tabs and progress). Saves go through `SaveQueue`, in order.
  - The brief gains the segments, the hints, the solution and Start over; the solved card gains the segments, "N of M solved" and the streak.
- **Status:** every task's code was built and gated in a prototype clone first, one commit per task. The commits were then replayed in order from the spec commit in a fresh clone, and each passed fmt, clippy, the quality checks, typos, complexity and the whole workspace test suite. The suite grew from 533 tests after Task 1 to 630 after Task 10, and `just check` passed at the end. Each task's code below is taken from those commits, and applying it task by task gives the same trees.

**Tech Stack:** Rust 1.98.1, `gpui-kit` =0.9.1, `rusqlite` 0.43.0. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md` (approved 2026-11-30). Parent: `docs/superpowers/specs/2026-11-04-quarry-design.md` §4.2, §4.3 and §5.5. ADR 0014 (written in Task 10).

## Global Constraints

- **Branch and commits:** work on `phase-2c-progress-hints`, which already holds the spec and this plan. Use Conventional Commits, with no trailers.
- **Help is asked for, never given.** No hint or solution appears without a click or a command.
- **Help stays out of the editor.** Hints and the solution can't be selected, copied or dragged, and nothing inserts them. The editor gets no completion, hover or inline suggestions.
- **An earned mark is never lowered.**
- **Nothing depends on color alone.** Every mark differs in shape or has text.
- **The card and the brief never show expected rows or values.**
- **Extension points:** new kinds of things go through traits and registries. New here: `HintPolicy`/`HintPolicyRegistry`, `ProgressStore` and `Clock`.
- **Dependency direction** (enforced by `cargo xtask check-deps`):
  - `engine` depends on no workspace crate.
  - `challenges` depends only on `engine`.
  - `store` depends on no workspace crate apart from `engine`.
  - `ui-kit` depends only on GPUI.
- **Coverage:**
  - `engine`, `challenges` and `store` need at least 95% lines and 90% regions.
  - `app` needs at least 80% lines and 70% regions.
  - Every file in `crates/app/src/model` stays at 100% lines.
- **Mutation testing:** 0 missed in `engine`, `challenges`, `store`, `crates/app/src/model` and `crates/app/src/sample`.
- **Per function:** at most 15 statements and 40 lines, cyclomatic ≤ 10, cognitive ≤ 15, ≤ 5 arguments and nesting ≤ 4. This applies to tests too.
- **Banned outside `#[test]` functions:** `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` and `dbg!`. No lint suppression attributes, and no `as` casts.
- **Motion:** every animation respects Reduce Motion through `cx.reduce_motion()`.
- **Contrast:** every color goes through a `Role` and is covered by `tests/contrast.rs`.
- **Headless testing:** tests find elements by id, so elements they look for call `.test_support()`. Every caller of `settle()` asserts it.
- **Every task ends with its gates passing.** Don't commit anything under `.superpowers/`.
- **Gate configuration:** don't change `deny.toml` or `.cargo/mutants.toml` without the user's approval, beyond the one exclusion in Task 2.
- **Merging:** only by the user, after the user's visual review.

## Where the plan departs from the spec

The prototype found these. All of them are in the code below.

1. **Segments take the strength of their glow,** not an optional `Pulse`, so ui-kit's component needs no clock. Task 10 updates the spec's §3.4.
2. **`ProgressStore`'s methods** are `load_progress`, `save_progress` and `save_hint_policy`, because `SqliteStore` already has `DraftStore`'s `load` and `save`. The policy is loaded with the rest of the progress.
3. **`Workspace::new` takes `Saved`,** which holds the tabs and the progress, to stay within five arguments.
4. **A failed save is tried again.** `SaveQueue` keeps it at the front and writes it before the next one.
5. **Return in the Reveal dialog.** gpui-kit's dialog handles Return itself, whichever button has the focus. The dialog's handler reveals only when Reveal has it, so keyboard users can reach Reveal and Cancel stays the default.
6. **`model::standing` is a module of its own,** shared by the brief, the card and the palette.
7. **The solved card is a snapshot.** Its segments, "N of M solved" and streak describe that check; the brief's segments are always current.
8. **Start Over Clean in a plain tab** says "Nothing to start over".

## Mutation testing

The run over the whole 2C diff tested 161 mutants: 140 caught, 20 unviable and 1 missed. The one missed replaced `<impl ProgressStore for Forgetful>::load_progress` with `Ok(Default::default())`, which is exactly what it returns, so no test can catch it. The user approved excluding it on 2026-11-30, as `.cargo/mutants.toml` already does for `DraftStore`. Task 2 adds the exclusion, so the final run must miss nothing.


---

### Task 1: Challenges: hint policies, and a private Verdict

`hints` holds the three policies, where each hint stands, and when the solution may be revealed. `Verdict` becomes a struct with private contents, so only its grading decides whether it is solved.

**Files:**
- Modify: `crates/challenges/src/check.rs`
- Modify: `crates/challenges/src/check/tests.rs`
- Create: `crates/challenges/src/hints.rs`
- Create: `crates/challenges/src/hints/tests.rs`
- Modify: `crates/challenges/src/lib.rs`

**Interfaces:**
- Consumes: `rules::Grading`, `track::HINT_COUNT`.
- Produces: `hints::{HintPolicy, HintPolicyRegistry, HintState, hint_states, can_reveal}`; `HintPolicy::{id, label, shows_hints, unlocked}`; `HintPolicyRegistry::{standard, policies, get}`; `hint_states(&dyn HintPolicy, wrong: u32, opened: usize) -> [HintState; HINT_COUNT]`; `can_reveal(&dyn HintPolicy, opened: usize) -> bool`. `Verdict::{of, grading, failure, is_solved}` keep their signatures.

- [ ] **Step 1: Write the failing tests**

Modify `crates/challenges/src/check/tests.rs`:
```diff
@@ -2,7 +2,7 @@ use std::time::Duration;
 
 use quarry_engine::error::EngineError;
 
-use super::{CheckError, Expectation, Verdict, check, check_with, expect};
+use super::{CheckError, Expectation, check, check_with, expect};
 use crate::{
     rules::CheckFailure,
     run::{LIMITS, Limits, RunError, Runner, Stop},
@@ -36,9 +36,8 @@ fn a_matching_answer_is_solved() {
     let challenge = challenge("SELECT title FROM albums WHERE year < 1965", false);
     let answer = "select TITLE from albums where year = 1959";
     let verdict = check(&template().unwrap(), &challenge, answer).unwrap();
-    assert!(verdict.is_solved());
     assert_eq!(verdict.failure(), None);
-    assert!(matches!(verdict, Verdict::Solved(_)));
+    assert!(verdict.is_solved());
 }
 
 #[test]
@@ -47,7 +46,6 @@ fn a_wrong_answer_reports_the_first_failure() {
     let answer = "SELECT title FROM albums ORDER BY year";
     let wrong = check(&template().unwrap(), &ordered, answer).unwrap();
     assert!(!wrong.is_solved());
-    assert!(matches!(wrong, Verdict::Wrong(_)));
     assert_eq!(wrong.failure(), Some(&CheckFailure::Order { row: 0 }));
     assert_eq!(wrong.grading().outcomes().len(), 4);
     let unordered = challenge("SELECT title FROM albums ORDER BY year DESC", false);
```

Create `crates/challenges/src/hints/tests.rs`:
```diff
@@ -0,0 +1,127 @@
+use super::{HintPolicy, HintPolicyRegistry, HintState, LOOKAHEAD, can_reveal, hint_states};
+
+const FAR: HintState = HintState::Locked { more_wrong: None };
+
+fn locked(more: u32) -> HintState {
+    HintState::Locked {
+        more_wrong: Some(more),
+    }
+}
+
+fn unlocked(id: &str) -> Vec<usize> {
+    let policies = HintPolicyRegistry::standard();
+    (0..6).map(|n| policies.get(id).unlocked(n)).collect()
+}
+
+/// Where the hints stand under policy `id`.
+fn states(id: &str, wrong: u32, opened: usize) -> [HintState; 3] {
+    let policies = HintPolicyRegistry::standard();
+    hint_states(policies.get(id), wrong, opened)
+}
+
+#[test]
+fn progressive_unlocks_one_hint_per_wrong_check_after_the_first() {
+    assert_eq!(unlocked("progressive"), [0, 0, 1, 2, 3, 3]);
+    let policies = HintPolicyRegistry::standard();
+    assert_eq!(policies.get("progressive").unlocked(u32::MAX), 3);
+}
+
+#[test]
+fn always_unlocks_every_hint_and_off_none() {
+    assert_eq!(unlocked("always"), [3; 6]);
+    assert_eq!(unlocked("off"), [0; 6]);
+}
+
+#[test]
+fn the_registry_lists_the_policies_default_first() {
+    let policies = HintPolicyRegistry::standard();
+    let all: Vec<(&str, &str, bool)> = policies
+        .policies()
+        .map(|policy| (policy.id(), policy.label(), policy.shows_hints()))
+        .collect();
+    assert_eq!(
+        all,
+        [
+            ("progressive", "Progressive", true),
+            ("always", "Always Available", true),
+            ("off", "Off", false)
+        ]
+    );
+}
+
+#[test]
+fn an_unknown_policy_is_progressive() {
+    let policies = HintPolicyRegistry::standard();
+    assert_eq!(policies.get("off").id(), "off");
+    assert_eq!(policies.get("nope").id(), "progressive");
+}
+
+#[test]
+fn the_next_hint_says_how_many_more_wrong_checks_it_takes() {
+    assert_eq!(states("progressive", 0, 0), [locked(2), FAR, FAR]);
+    assert_eq!(states("progressive", 1, 0), [locked(1), FAR, FAR]);
+    assert_eq!(
+        states("progressive", 2, 0),
+        [HintState::Available, FAR, FAR]
+    );
+    assert_eq!(
+        states("progressive", 2, 1),
+        [HintState::Open, locked(1), FAR]
+    );
+}
+
+#[test]
+fn hints_open_in_order_however_many_are_unlocked() {
+    assert_eq!(states("always", 0, 0), [HintState::Available, FAR, FAR]);
+    assert_eq!(
+        states("always", 0, 2),
+        [HintState::Open, HintState::Open, HintState::Available]
+    );
+    assert_eq!(states("always", 0, 3), [HintState::Open; 3]);
+}
+
+#[test]
+fn an_opened_hint_stays_open_under_a_stricter_policy() {
+    assert_eq!(
+        states("progressive", 0, 1),
+        [HintState::Open, locked(3), FAR]
+    );
+    assert_eq!(states("off", 9, 1), [HintState::Open, FAR, FAR]);
+}
+
+/// Unlocks the first hint after this many wrong checks.
+struct After(u32);
+
+impl HintPolicy for After {
+    fn id(&self) -> &'static str {
+        "after"
+    }
+
+    fn label(&self) -> &'static str {
+        "After"
+    }
+
+    fn shows_hints(&self) -> bool {
+        true
+    }
+
+    fn unlocked(&self, wrong: u32) -> usize {
+        usize::from(wrong >= self.0)
+    }
+}
+
+#[test]
+fn the_count_reaches_the_end_of_the_lookahead_and_no_further() {
+    let state = |n| hint_states(&After(n), 0, 0)[0];
+    assert_eq!(state(LOOKAHEAD), locked(LOOKAHEAD));
+    assert_eq!(state(LOOKAHEAD + 1), FAR);
+}
+
+#[test]
+fn the_solution_needs_every_hint_open_and_hints_shown() {
+    let policies = HintPolicyRegistry::standard();
+    assert!(!can_reveal(policies.get("progressive"), 2));
+    assert!(can_reveal(policies.get("progressive"), 3));
+    assert!(can_reveal(policies.get("always"), 3));
+    assert!(!can_reveal(policies.get("off"), 3));
+}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry-challenges`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

Modify `crates/challenges/src/check.rs`:
```diff
@@ -11,40 +11,32 @@ use crate::{
     track::Challenge,
 };
 
-/// What a check decided, with where every rule stands.
+/// What a check decided, with where every rule stands. Its grading alone
+/// says whether the answer is right, so the two can't disagree.
 #[derive(Debug, Clone, PartialEq, Eq)]
-pub enum Verdict {
-    /// The answer matches the solution.
-    Solved(Grading),
-    /// The answer is wrong; the grading says how.
-    Wrong(Grading),
+pub struct Verdict {
+    grading: Grading,
 }
 
 impl Verdict {
     /// The verdict `grading` gives: wrong when a rule failed.
     pub fn of(grading: Grading) -> Self {
-        if grading.failure().is_some() {
-            Self::Wrong(grading)
-        } else {
-            Self::Solved(grading)
-        }
+        Self { grading }
     }
 
     /// Every rule's outcome.
     pub fn grading(&self) -> &Grading {
-        match self {
-            Self::Solved(grading) | Self::Wrong(grading) => grading,
-        }
+        &self.grading
     }
 
     /// What was wrong, for a wrong answer.
     pub fn failure(&self) -> Option<&CheckFailure> {
-        self.grading().failure()
+        self.grading.failure()
     }
 
     /// Whether the answer is right.
     pub fn is_solved(&self) -> bool {
-        matches!(self, Self::Solved(_))
+        self.failure().is_none()
     }
 }
 
```

Create `crates/challenges/src/hints.rs`:
```diff
@@ -0,0 +1,163 @@
+//! Progressive hints (parent spec §5.5): which hints are open, which may be
+//! opened next, and when the solution may be revealed.
+//!
+//! Each rule is a [`HintPolicy`] in the [`HintPolicyRegistry`]; adding one
+//! is a new policy and one line in [`HintPolicyRegistry::standard`].
+
+use std::cmp::Ordering;
+
+use crate::track::HINT_COUNT;
+
+/// How far ahead [`hint_states`] looks for the wrong check that unlocks
+/// the next hint.
+const LOOKAHEAD: u32 = 16;
+
+/// When hints unlock.
+pub trait HintPolicy: Send + Sync {
+    /// Its stable id, such as "progressive".
+    fn id(&self) -> &'static str;
+
+    /// What the menu and the palette call it.
+    fn label(&self) -> &'static str;
+
+    /// Whether the brief shows hints at all.
+    fn shows_hints(&self) -> bool;
+
+    /// How many hints `wrong` wrong checks unlock, up to [`HINT_COUNT`].
+    fn unlocked(&self, wrong: u32) -> usize;
+}
+
+/// Hint 1 after two wrong checks, then one more per wrong check.
+struct Progressive;
+
+impl HintPolicy for Progressive {
+    fn id(&self) -> &'static str {
+        "progressive"
+    }
+
+    fn label(&self) -> &'static str {
+        "Progressive"
+    }
+
+    fn shows_hints(&self) -> bool {
+        true
+    }
+
+    fn unlocked(&self, wrong: u32) -> usize {
+        usize::try_from(wrong.saturating_sub(1)).map_or(HINT_COUNT, |n| n.min(HINT_COUNT))
+    }
+}
+
+/// Every hint from the start.
+struct Always;
+
+impl HintPolicy for Always {
+    fn id(&self) -> &'static str {
+        "always"
+    }
+
+    fn label(&self) -> &'static str {
+        "Always Available"
+    }
+
+    fn shows_hints(&self) -> bool {
+        true
+    }
+
+    fn unlocked(&self, _: u32) -> usize {
+        HINT_COUNT
+    }
+}
+
+/// No hints.
+struct Off;
+
+impl HintPolicy for Off {
+    fn id(&self) -> &'static str {
+        "off"
+    }
+
+    fn label(&self) -> &'static str {
+        "Off"
+    }
+
+    fn shows_hints(&self) -> bool {
+        false
+    }
+
+    fn unlocked(&self, _: u32) -> usize {
+        0
+    }
+}
+
+/// The policies, the default first.
+pub struct HintPolicyRegistry {
+    policies: Vec<Box<dyn HintPolicy>>,
+}
+
+impl HintPolicyRegistry {
+    /// Progressive, Always Available and Off.
+    pub fn standard() -> Self {
+        Self {
+            policies: vec![Box::new(Progressive), Box::new(Always), Box::new(Off)],
+        }
+    }
+
+    /// Every policy, the default first.
+    pub fn policies(&self) -> impl Iterator<Item = &dyn HintPolicy> {
+        self.policies.iter().map(AsRef::as_ref)
+    }
+
+    /// The policy with id `id`, or Progressive for an unknown id.
+    pub fn get(&self, id: &str) -> &dyn HintPolicy {
+        self.policies()
+            .find(|policy| policy.id() == id)
+            .unwrap_or(&Progressive)
+    }
+}
+
+/// Where one hint stands.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum HintState {
+    /// It has been opened.
+    Open,
+    /// It may be opened now.
+    Available,
+    /// It can't be opened yet.
+    Locked {
+        /// For the next hint, how many more wrong checks unlock it, if
+        /// wrong checks can.
+        more_wrong: Option<u32>,
+    },
+}
+
+/// Where each hint stands under `policy` after `wrong` wrong checks, when
+/// the first `opened` hints are open. An opened hint stays open whatever
+/// the policy says, and only the next one can be available.
+pub fn hint_states(policy: &dyn HintPolicy, wrong: u32, opened: usize) -> [HintState; HINT_COUNT] {
+    std::array::from_fn(|index| match index.cmp(&opened) {
+        Ordering::Less => HintState::Open,
+        Ordering::Equal => next_state(policy, wrong, opened),
+        Ordering::Greater => HintState::Locked { more_wrong: None },
+    })
+}
+
+/// Where the next hint stands, when `opened` hints are open.
+fn next_state(policy: &dyn HintPolicy, wrong: u32, opened: usize) -> HintState {
+    if policy.unlocked(wrong) > opened {
+        return HintState::Available;
+    }
+    HintState::Locked {
+        more_wrong: (1..=LOOKAHEAD)
+            .find(|more| policy.unlocked(wrong.saturating_add(*more)) > opened),
+    }
+}
+
+/// Whether the solution may be revealed: the policy shows hints and all of
+/// them are open.
+pub fn can_reveal(policy: &dyn HintPolicy, opened: usize) -> bool {
+    policy.shows_hints() && opened >= HINT_COUNT
+}
+
+#[cfg(test)]
+mod tests;
```

Modify `crates/challenges/src/lib.rs`:
```diff
@@ -4,6 +4,7 @@ pub mod catalog;
 pub mod check;
 pub mod embedded;
 pub mod error;
+pub mod hints;
 pub mod kind;
 pub mod rules;
 pub mod run;
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry-challenges`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 533 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/challenges/src/check.rs crates/challenges/src/check/tests.rs crates/challenges/src/hints.rs crates/challenges/src/hints/tests.rs crates/challenges/src/lib.rs
git commit -m "feat(challenges): hint policies, and a verdict its grading alone decides"
```

---

### Task 2: Store: schema v4, ProgressStore and Clock

Progress rows, the days that count towards the streak, and the hint policy's number. A row and its day are saved in one transaction, and a value out of range is clamped on load.

**Files:**
- Modify: `.cargo/mutants.toml`
- Create: `crates/store/src/clock.rs`
- Modify: `crates/store/src/lib.rs`
- Modify: `crates/store/src/migrations.rs`
- Create: `crates/store/src/progress.rs`
- Modify: `crates/store/src/sqlite.rs`
- Modify: `crates/store/tests/drafts.rs`
- Create: `crates/store/tests/progress.rs`

**Interfaces:**
- Consumes: `SqliteStore`, `drafts::Forgetful`, `migrations`, the `state` helpers.
- Produces: `progress::{MAX_HINTS, Mark, ProgressRow, Progress, ProgressStore}` with `load_progress() -> Result<Progress, StoreError>`, `save_progress(&ProgressRow, Option<i64>)` and `save_hint_policy(i64)`; `clock::{Clock, LocalClock}` with `today() -> Result<i64, StoreError>`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/store/tests/drafts.rs`:
```diff
@@ -96,7 +96,7 @@ fn leaves_a_newer_file_untouched() {
         error,
         Some(StoreError::TooNew {
             found: 5,
-            supported: 3
+            supported: 4
         })
     );
     assert_eq!(std::fs::read(&path).unwrap(), before);
```

Create `crates/store/tests/progress.rs`:
```diff
@@ -0,0 +1,153 @@
+//! The progress store round-trips progress through memory and a file.
+
+use std::collections::BTreeSet;
+
+use quarry_store::{
+    drafts::{DraftStore, Drafts},
+    error::StoreError,
+    progress::{Mark, Progress, ProgressRow, ProgressStore},
+    sqlite::SqliteStore,
+};
+use rusqlite::Connection;
+
+fn row(challenge: &str, mark: Mark) -> ProgressRow {
+    ProgressRow {
+        challenge: challenge.to_owned(),
+        checks: 7,
+        wrong: 4,
+        hints: 3,
+        revealed: true,
+        mark,
+    }
+}
+
+#[test]
+fn a_fresh_store_has_no_progress() {
+    let store = SqliteStore::in_memory().unwrap();
+    assert_eq!(store.load_progress(), Ok(Progress::default()));
+}
+
+#[test]
+fn rows_days_and_the_policy_round_trip_through_a_file() {
+    let dir = tempfile::tempdir().unwrap();
+    let path = dir.path().join("quarry.db");
+    let store = SqliteStore::open(&path).unwrap();
+    let solved = row("t/b", Mark::Hinted);
+    let fresh = ProgressRow {
+        challenge: "t/a".to_owned(),
+        checks: 1,
+        ..ProgressRow::default()
+    };
+    store.save_progress(&solved, Some(20_785)).unwrap();
+    store.save_progress(&fresh, None).unwrap();
+    store.save_hint_policy(2).unwrap();
+    drop(store);
+    let loaded = SqliteStore::open(&path).unwrap().load_progress();
+    let expected = Progress {
+        rows: vec![fresh, solved],
+        days: BTreeSet::from([20_785]),
+        hint_policy: Some(2),
+    };
+    assert_eq!(loaded, Ok(expected));
+}
+
+#[test]
+fn every_mark_round_trips() {
+    let store = SqliteStore::in_memory().unwrap();
+    for mark in [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean] {
+        store.save_progress(&row("t/a", mark), None).unwrap();
+        let loaded = store.load_progress().unwrap();
+        assert_eq!(loaded.rows, [row("t/a", mark)]);
+    }
+}
+
+#[test]
+fn a_day_counts_once_and_days_add_up() {
+    let store = SqliteStore::in_memory().unwrap();
+    for day in [5, 5, 6] {
+        store
+            .save_progress(&row("t/a", Mark::Clean), Some(day))
+            .unwrap();
+    }
+    let loaded = store.load_progress().unwrap();
+    assert_eq!(loaded.days, BTreeSet::from([5, 6]));
+    assert_eq!(loaded.rows.len(), 1);
+}
+
+#[test]
+fn saving_drafts_leaves_progress_and_the_policy_alone() {
+    let store = SqliteStore::in_memory().unwrap();
+    store.save_progress(&row("t/a", Mark::Clean), None).unwrap();
+    store.save_hint_policy(1).unwrap();
+    store.save(&Drafts::default()).unwrap();
+    let loaded = store.load_progress().unwrap();
+    assert_eq!(loaded.hint_policy, Some(1));
+    assert_eq!(loaded.rows, [row("t/a", Mark::Clean)]);
+}
+
+#[test]
+fn a_save_that_fails_changes_neither_the_row_nor_the_days() {
+    let dir = tempfile::tempdir().unwrap();
+    let path = dir.path().join("quarry.db");
+    let store = SqliteStore::open(&path).unwrap();
+    Connection::open(&path)
+        .unwrap()
+        .execute_batch(
+            "CREATE TRIGGER no_days BEFORE INSERT ON solve_days
+             BEGIN SELECT RAISE(ABORT, 'no days'); END;",
+        )
+        .unwrap();
+    let saved = store.save_progress(&row("t/a", Mark::Clean), Some(5));
+    assert!(matches!(saved, Err(StoreError::Sql(_))), "{saved:?}");
+    assert_eq!(store.load_progress(), Ok(Progress::default()));
+}
+
+#[test]
+fn values_out_of_range_are_clamped() {
+    let dir = tempfile::tempdir().unwrap();
+    let path = dir.path().join("quarry.db");
+    let store = SqliteStore::open(&path).unwrap();
+    Connection::open(&path)
+        .unwrap()
+        .execute_batch(
+            "INSERT INTO progress VALUES ('t/a', -1, 99999999999, 12, 5, 12),
+                                         ('t/b', 1, 2, -3, 0, -3);",
+        )
+        .unwrap();
+    let high = ProgressRow {
+        challenge: "t/a".to_owned(),
+        checks: 0,
+        wrong: u32::MAX,
+        hints: 3,
+        revealed: true,
+        mark: Mark::Clean,
+    };
+    let low = ProgressRow {
+        challenge: "t/b".to_owned(),
+        checks: 1,
+        wrong: 2,
+        ..ProgressRow::default()
+    };
+    assert_eq!(store.load_progress().unwrap().rows, [high, low]);
+}
+
+#[test]
+fn a_version_three_file_is_upgraded_with_no_progress() {
+    let dir = tempfile::tempdir().unwrap();
+    let path = dir.path().join("quarry.db");
+    Connection::open(&path)
+        .unwrap()
+        .execute_batch(
+            "CREATE TABLE drafts (id INTEGER PRIMARY KEY, position INTEGER NOT NULL,
+                 title TEXT NOT NULL, text TEXT NOT NULL, challenge TEXT);
+             CREATE TABLE state (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
+             CREATE TABLE closed_tabs (position INTEGER NOT NULL, title TEXT NOT NULL,
+                 text TEXT NOT NULL, challenge TEXT);
+             INSERT INTO drafts VALUES (5, 0, 'First spin', 'SELECT 1;', 'vinyl-vault/first-spin');
+             PRAGMA user_version = 3;",
+        )
+        .unwrap();
+    let store = SqliteStore::open(&path).unwrap();
+    assert_eq!(store.load_progress(), Ok(Progress::default()));
+    assert_eq!(store.load().unwrap().tabs.len(), 1);
+}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry-store`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

A new file that ends in its own `mod tests { … }` is written tests first: write that block, see it fail, then write the code above it.

Modify `.cargo/mutants.toml`:
```diff
@@ -10,6 +10,10 @@ exclude_globs = [
     "crates/app/src/main.rs",
 ]
 
-# `Forgetful::load` returns `Ok(Drafts::default())`, which is exactly what the
-# `Ok(Default::default())` mutant produces, so that mutant can never be caught.
-exclude_re = ["<impl DraftStore for Forgetful>::load"]
+# `Forgetful`'s loads return `Ok(Drafts::default())` and
+# `Ok(Progress::default())`, which is exactly what the `Ok(Default::default())`
+# mutants produce, so those mutants can never be caught.
+exclude_re = [
+    "<impl DraftStore for Forgetful>::load",
+    "<impl ProgressStore for Forgetful>::load_progress",
+]
```

Create `crates/store/src/clock.rs`:
```diff
@@ -0,0 +1,76 @@
+//! What day it is, for the streak.
+
+use rusqlite::Connection;
+
+use crate::error::StoreError;
+
+/// Tells the local calendar day.
+pub trait Clock: Send + Sync {
+    /// Today, as days since 1970-01-01.
+    ///
+    /// # Errors
+    /// Returns a [`StoreError`] when the day can't be told.
+    fn today(&self) -> Result<i64, StoreError>;
+}
+
+/// The Mac's clock and time zone, read through `SQLite`, so it needs no
+/// date library and works when the store's file doesn't.
+pub struct LocalClock;
+
+impl Clock for LocalClock {
+    fn today(&self) -> Result<i64, StoreError> {
+        let connection = Connection::open_in_memory()?;
+        Ok(day(&connection, "now")?)
+    }
+}
+
+/// The local calendar day of `moment`, a `SQLite` time string in UTC.
+fn day(connection: &Connection, moment: &str) -> Result<i64, rusqlite::Error> {
+    connection.query_row(
+        "SELECT unixepoch(date(?1, 'localtime')) / 86400",
+        [moment],
+        |row| row.get(0),
+    )
+}
+
+#[cfg(test)]
+mod tests {
+    use std::time::{SystemTime, UNIX_EPOCH};
+
+    use rusqlite::Connection;
+
+    use super::{Clock, LocalClock, day};
+
+    #[test]
+    fn consecutive_days_are_one_apart_across_a_month_end() {
+        let connection = Connection::open_in_memory().unwrap();
+        let before = day(&connection, "2026-02-28 12:00:00").unwrap();
+        let after = day(&connection, "2026-03-01 12:00:00").unwrap();
+        assert_eq!(after - before, 1);
+    }
+
+    #[test]
+    fn the_whole_local_day_is_one_day() {
+        let connection = Connection::open_in_memory().unwrap();
+        let start: String = connection
+            .query_row("SELECT datetime('2026-11-28 00:00:00', 'utc')", [], |row| {
+                row.get(0)
+            })
+            .unwrap();
+        let end: String = connection
+            .query_row("SELECT datetime('2026-11-28 23:59:59', 'utc')", [], |row| {
+                row.get(0)
+            })
+            .unwrap();
+        assert_eq!(day(&connection, &start), Ok(20_785));
+        assert_eq!(day(&connection, &end), Ok(20_785));
+    }
+
+    #[test]
+    fn today_is_within_a_day_of_utc() {
+        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
+        let utc = i64::try_from(now.as_secs() / 86_400).unwrap();
+        let today = LocalClock.today().unwrap();
+        assert!((today - utc).abs() <= 1, "{today} is far from {utc}");
+    }
+}
```

Modify `crates/store/src/lib.rs`:
```diff
@@ -1,10 +1,13 @@
 //! Local persistence: settings, connections, history, and progress.
 //!
-//! It stores the query tabs' drafts and the recently closed tabs. Each kind
-//! of data gets a trait ([`drafts::DraftStore`]) so the app can swap in a
-//! fake or a fallback.
+//! It stores the query tabs' drafts, the recently closed tabs, and progress
+//! through the challenges. Each kind of data gets a trait
+//! ([`drafts::DraftStore`], [`progress::ProgressStore`]) so the app can swap
+//! in a fake or a fallback.
 
+pub mod clock;
 pub mod drafts;
 pub mod error;
 mod migrations;
+pub mod progress;
 pub mod sqlite;
```

Modify `crates/store/src/migrations.rs`:
```diff
@@ -20,10 +20,19 @@ const STEPS: &[&str] = &[
     );",
     "ALTER TABLE drafts ADD COLUMN challenge TEXT;
     ALTER TABLE closed_tabs ADD COLUMN challenge TEXT;",
+    "CREATE TABLE progress (
+        challenge TEXT PRIMARY KEY,
+        checks INTEGER NOT NULL,
+        wrong INTEGER NOT NULL,
+        hints INTEGER NOT NULL,
+        revealed INTEGER NOT NULL,
+        mark INTEGER NOT NULL
+    );
+    CREATE TABLE solve_days (day INTEGER PRIMARY KEY);",
 ];
 
 /// The schema version this build writes.
-pub const VERSION: i64 = 3;
+pub const VERSION: i64 = 4;
 
 /// Brings the schema up to [`VERSION`] in one transaction.
 ///
```

Create `crates/store/src/progress.rs`:
```diff
@@ -0,0 +1,145 @@
+//! How far each challenge has been taken, the days that count towards the
+//! streak, and the chosen hint policy.
+
+use std::collections::BTreeSet;
+
+use crate::{drafts::Forgetful, error::StoreError};
+
+/// How many hints a challenge can have open.
+pub const MAX_HINTS: u8 = 3;
+
+/// How a challenge was solved, at best; a better mark is greater.
+#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
+pub enum Mark {
+    /// Not solved yet.
+    #[default]
+    Unsolved,
+    /// Solved after its solution was revealed.
+    Revealed,
+    /// Solved with a hint open.
+    Hinted,
+    /// Solved without help.
+    Clean,
+}
+
+impl Mark {
+    /// The mark as it is stored.
+    pub fn code(self) -> i64 {
+        match self {
+            Self::Unsolved => 0,
+            Self::Revealed => 1,
+            Self::Hinted => 2,
+            Self::Clean => 3,
+        }
+    }
+
+    /// The mark stored as `code`; a code out of range is the nearest mark.
+    pub fn from_code(code: i64) -> Self {
+        match code {
+            ..=0 => Self::Unsolved,
+            1 => Self::Revealed,
+            2 => Self::Hinted,
+            3.. => Self::Clean,
+        }
+    }
+}
+
+/// One challenge's progress. `wrong`, `hints` and `revealed` belong to the
+/// current round, which starting over ends.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
+pub struct ProgressRow {
+    /// The challenge's full id, such as `vinyl-vault/first-spin`.
+    pub challenge: String,
+    /// Every check that gave a verdict.
+    pub checks: u32,
+    /// The round's wrong checks.
+    pub wrong: u32,
+    /// How many hints are open, up to [`MAX_HINTS`].
+    pub hints: u8,
+    /// Whether the solution is revealed.
+    pub revealed: bool,
+    /// How it was solved, at best.
+    pub mark: Mark,
+}
+
+/// Everything saved about progress.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
+pub struct Progress {
+    /// Every challenge with progress, by id.
+    pub rows: Vec<ProgressRow>,
+    /// The days that count towards the streak, as days since 1970-01-01.
+    pub days: BTreeSet<i64>,
+    /// The chosen hint policy's number, if one was chosen.
+    pub hint_policy: Option<i64>,
+}
+
+/// Loads and saves progress.
+pub trait ProgressStore: Send + Sync {
+    /// Reads all progress; a fresh store has none.
+    ///
+    /// # Errors
+    /// Returns a [`StoreError`] when the store cannot be read.
+    fn load_progress(&self) -> Result<Progress, StoreError>;
+
+    /// Replaces `row`'s challenge's progress and, for a solve that counts
+    /// towards the streak, adds the day it was solved on. Saves both or
+    /// neither.
+    ///
+    /// # Errors
+    /// Returns a [`StoreError`] when the store cannot be written.
+    fn save_progress(&self, row: &ProgressRow, solved_on: Option<i64>) -> Result<(), StoreError>;
+
+    /// Saves the chosen hint policy's number.
+    ///
+    /// # Errors
+    /// Returns a [`StoreError`] when the store cannot be written.
+    fn save_hint_policy(&self, policy: i64) -> Result<(), StoreError>;
+}
+
+impl ProgressStore for Forgetful {
+    fn load_progress(&self) -> Result<Progress, StoreError> {
+        Ok(Progress::default())
+    }
+
+    fn save_progress(&self, _: &ProgressRow, _: Option<i64>) -> Result<(), StoreError> {
+        Ok(())
+    }
+
+    fn save_hint_policy(&self, _: i64) -> Result<(), StoreError> {
+        Ok(())
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::{Mark, Progress, ProgressRow, ProgressStore};
+    use crate::{drafts::Forgetful, error::StoreError};
+
+    const MARKS: [Mark; 4] = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
+
+    #[test]
+    fn marks_are_numbered_from_worst_to_best() {
+        assert_eq!(MARKS.map(Mark::code), [0, 1, 2, 3]);
+        assert_eq!([0, 1, 2, 3].map(Mark::from_code), MARKS);
+        assert!(MARKS.is_sorted());
+    }
+
+    #[test]
+    fn a_code_out_of_range_is_the_nearest_mark() {
+        assert_eq!(Mark::from_code(-1), Mark::Unsolved);
+        assert_eq!(Mark::from_code(9), Mark::Clean);
+    }
+
+    #[test]
+    fn a_forgetful_store_keeps_no_progress() -> Result<(), StoreError> {
+        let row = ProgressRow {
+            challenge: "t/a".to_owned(),
+            checks: 1,
+            ..ProgressRow::default()
+        };
+        Forgetful.save_progress(&row, Some(1))?;
+        Forgetful.save_hint_policy(2)?;
+        assert_eq!(Forgetful.load_progress()?, Progress::default());
+        Ok(())
+    }
+}
```

Modify `crates/store/src/sqlite.rs`:
```diff
@@ -1,16 +1,18 @@
 //! The `SQLite` file behind every store trait.
 
 use std::{
+    collections::BTreeSet,
     path::Path,
     sync::{Mutex, MutexGuard, PoisonError},
 };
 
-use rusqlite::{Connection, OptionalExtension, params};
+use rusqlite::{Connection, OptionalExtension, Row, params};
 
 use crate::{
     drafts::{Draft, DraftStore, Drafts},
     error::StoreError,
     migrations,
+    progress::{MAX_HINTS, Mark, Progress, ProgressRow, ProgressStore},
 };
 
 /// Quarry's local database: one file, migrated on open.
@@ -178,3 +180,84 @@ impl DraftStore for SqliteStore {
         Ok(())
     }
 }
+
+/// Every challenge's progress, by id.
+fn load_rows(connection: &Connection) -> Result<Vec<ProgressRow>, StoreError> {
+    let mut statement = connection.prepare(
+        "SELECT challenge, checks, wrong, hints, revealed, mark FROM progress ORDER BY challenge",
+    )?;
+    let rows = statement.query_map([], progress_row)?;
+    Ok(rows.collect::<Result<Vec<_>, _>>()?)
+}
+
+/// One row of `progress`, with any number out of range clamped.
+fn progress_row(row: &Row<'_>) -> Result<ProgressRow, rusqlite::Error> {
+    Ok(ProgressRow {
+        challenge: row.get(0)?,
+        checks: counter(row.get(1)?),
+        wrong: counter(row.get(2)?),
+        hints: hints(row.get(3)?),
+        revealed: row.get::<_, i64>(4)? != 0,
+        mark: Mark::from_code(row.get(5)?),
+    })
+}
+
+/// A stored count, clamped into range.
+fn counter(value: i64) -> u32 {
+    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
+}
+
+/// A stored number of open hints, clamped into range.
+fn hints(value: i64) -> u8 {
+    u8::try_from(value.max(0)).map_or(MAX_HINTS, |n| n.min(MAX_HINTS))
+}
+
+/// The days that count towards the streak.
+fn load_days(connection: &Connection) -> Result<BTreeSet<i64>, StoreError> {
+    let mut statement = connection.prepare("SELECT day FROM solve_days")?;
+    let days = statement.query_map([], |row| row.get(0))?;
+    Ok(days.collect::<Result<BTreeSet<_>, _>>()?)
+}
+
+/// Replaces `row`'s challenge's progress.
+fn save_row(connection: &Connection, row: &ProgressRow) -> Result<(), StoreError> {
+    connection.execute(
+        "INSERT OR REPLACE INTO progress (challenge, checks, wrong, hints, revealed, mark)
+         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
+        params![
+            row.challenge,
+            row.checks,
+            row.wrong,
+            row.hints,
+            row.revealed,
+            row.mark.code()
+        ],
+    )?;
+    Ok(())
+}
+
+impl ProgressStore for SqliteStore {
+    fn load_progress(&self) -> Result<Progress, StoreError> {
+        let connection = self.connection();
+        Ok(Progress {
+            rows: load_rows(&connection)?,
+            days: load_days(&connection)?,
+            hint_policy: load_state(&connection, "hint_policy")?,
+        })
+    }
+
+    fn save_progress(&self, row: &ProgressRow, solved_on: Option<i64>) -> Result<(), StoreError> {
+        let mut connection = self.connection();
+        let transaction = connection.transaction()?;
+        save_row(&transaction, row)?;
+        if let Some(day) = solved_on {
+            transaction.execute("INSERT OR IGNORE INTO solve_days (day) VALUES (?1)", [day])?;
+        }
+        transaction.commit()?;
+        Ok(())
+    }
+
+    fn save_hint_policy(&self, policy: i64) -> Result<(), StoreError> {
+        save_state(&self.connection(), "hint_policy", policy)
+    }
+}
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry-store`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 547 tests pass.

- [ ] **Step 6: Commit**

```bash
git add .cargo/mutants.toml crates/store/src/clock.rs crates/store/src/lib.rs crates/store/src/migrations.rs crates/store/src/progress.rs crates/store/src/sqlite.rs crates/store/tests/drafts.rs crates/store/tests/progress.rs
git commit -m "feat(store): keep progress, solve days and the hint policy (schema v4)"
```

---

### Task 3: App: the progress and streak models

`model::progress` replaces `model::attempts`: every event of the spec's §4.1 returns the row to save and whether the day counts. `model::streak` counts consecutive days.

**Files:**
- Delete: `crates/app/src/model/attempts.rs`
- Modify: `crates/app/src/model/brief.rs`
- Modify: `crates/app/src/model/brief/tests.rs`
- Modify: `crates/app/src/model/mod.rs`
- Create: `crates/app/src/model/progress.rs`
- Create: `crates/app/src/model/progress/tests.rs`
- Create: `crates/app/src/model/streak.rs`
- Modify: `crates/app/src/views/workspace/challenges.rs`
- Modify: `crates/app/tests/app/brief.rs`

**Interfaces:**
- Consumes: Task 1's `Verdict`; Task 2's `ProgressRow`, `Mark`, `MAX_HINTS` and `Progress`.
- Produces: `model::progress::{Change { row, first_solve, counts }, Progress, can_start_over}` with `Progress::{new, of, marks, days, add_day, record, open_hint, reveal, start_over}`; `model::streak::{streak, label}`; `Workspace::progress()`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/app/src/model/brief/tests.rs`:
```diff
@@ -3,9 +3,9 @@ use quarry_challenges::{
     check::{CheckError, Expectation},
     track::{Challenge, Track},
 };
+use quarry_store::progress::ProgressRow;
 
 use super::{Brief, Expected, brief};
-use crate::model::attempts::Tally;
 
 fn track() -> Track {
     Track {
@@ -44,16 +44,16 @@ fn ready(columns: &[&str], rows: usize) -> Expected {
 }
 
 fn of(expected: &Expected, ordered: bool, checks: u32) -> Brief {
-    let tally = Tally {
+    let row = ProgressRow {
         checks,
-        solved: false,
+        ..ProgressRow::default()
     };
     brief(
         &track(),
         &challenge(ordered),
         Position { index: 2, of: 5 },
         expected,
-        tally,
+        &row,
     )
 }
 
```

Create `crates/app/src/model/progress/tests.rs`:
```diff
@@ -0,0 +1,216 @@
+use std::collections::BTreeSet;
+
+use quarry_challenges::{
+    catalog::{Catalog, ChallengeId},
+    check::{CheckError, Verdict},
+    rules::{CheckFailure, Grading, RuleOutcome, RuleStatus},
+};
+use quarry_store::progress::{Mark, Progress as Saved, ProgressRow};
+
+use super::{Change, Progress, can_start_over};
+
+fn id() -> ChallengeId {
+    ChallengeId::new("t", "a")
+}
+
+fn solved() -> Verdict {
+    Verdict::of(Grading::new(Vec::new()))
+}
+
+fn wrong() -> Verdict {
+    Verdict::of(Grading::new(vec![RuleOutcome {
+        rule: "order",
+        status: RuleStatus::Failed(CheckFailure::Order { row: 0 }),
+    }]))
+}
+
+/// Challenge `t/a` with `mark`, `hints` open and the solution revealed or
+/// not.
+fn row(mark: Mark, hints: u8, revealed: bool) -> ProgressRow {
+    ProgressRow {
+        challenge: "t/a".to_owned(),
+        checks: 5,
+        wrong: 4,
+        hints,
+        revealed,
+        mark,
+    }
+}
+
+fn with(row: ProgressRow) -> Progress {
+    Progress::new(Saved {
+        rows: vec![row],
+        ..Saved::default()
+    })
+}
+
+/// What a solve does to `row`: the new mark, and whether it counts.
+fn solve(row: ProgressRow) -> Option<(Mark, bool)> {
+    let change = with(row).record(&id(), &Ok(solved()))?;
+    Some((change.row.mark, change.counts))
+}
+
+#[test]
+fn an_untouched_challenge_has_no_progress() {
+    let row = Progress::default().of(&id());
+    assert_eq!(row.challenge, "t/a");
+    assert_eq!((row.checks, row.mark), (0, Mark::Unsolved));
+}
+
+#[test]
+fn saved_progress_and_days_are_there() {
+    let saved = row(Mark::Hinted, 1, false);
+    let progress = Progress::new(Saved {
+        rows: vec![saved.clone()],
+        days: BTreeSet::from([4]),
+        hint_policy: None,
+    });
+    assert_eq!(progress.of(&id()), saved);
+    assert_eq!(progress.days(), &BTreeSet::from([4]));
+}
+
+#[test]
+fn a_wrong_check_counts_as_an_attempt_and_towards_hints() {
+    let mut progress = Progress::default();
+    let change = progress.record(&id(), &Ok(wrong()));
+    let expected = ProgressRow {
+        challenge: "t/a".to_owned(),
+        checks: 1,
+        wrong: 1,
+        ..ProgressRow::default()
+    };
+    assert_eq!(change, Some(Change::quiet(expected.clone())));
+    assert_eq!(progress.of(&id()), expected);
+}
+
+#[test]
+fn a_check_that_couldnt_run_changes_nothing() {
+    let mut progress = Progress::default();
+    assert_eq!(progress.record(&id(), &Err(CheckError::TimedOut)), None);
+    assert_eq!(progress, Progress::default());
+}
+
+#[test]
+fn challenges_are_counted_apart() {
+    let mut progress = Progress::default();
+    progress.record(&ChallengeId::new("t", "b"), &Ok(wrong()));
+    assert_eq!(progress.of(&id()).checks, 0);
+}
+
+#[test]
+fn a_solve_counts_as_an_attempt_but_not_as_wrong() {
+    let mut progress = with(row(Mark::Unsolved, 0, false));
+    let change = progress.record(&id(), &Ok(solved())).expect("a change");
+    assert!(change.first_solve);
+    assert_eq!((change.row.checks, change.row.wrong), (6, 4));
+    let again = progress.record(&id(), &Ok(solved())).expect("a change");
+    assert!(!again.first_solve);
+    assert_eq!(again.row.checks, 7);
+}
+
+#[test]
+fn a_first_solve_earns_the_mark_for_the_help_it_had_and_counts() {
+    let first = |hints, revealed| solve(row(Mark::Unsolved, hints, revealed));
+    assert_eq!(first(0, false), Some((Mark::Clean, true)));
+    assert_eq!(first(1, false), Some((Mark::Hinted, true)));
+    assert_eq!(first(3, true), Some((Mark::Revealed, true)));
+}
+
+#[test]
+fn a_revealed_mark_can_be_bettered() {
+    let again = |hints, revealed| solve(row(Mark::Revealed, hints, revealed));
+    assert_eq!(again(3, true), Some((Mark::Revealed, false)));
+    assert_eq!(again(1, false), Some((Mark::Hinted, false)));
+    assert_eq!(again(0, false), Some((Mark::Clean, true)));
+}
+
+#[test]
+fn a_hinted_mark_can_only_become_clean() {
+    let again = |hints, revealed| solve(row(Mark::Hinted, hints, revealed));
+    assert_eq!(again(3, true), Some((Mark::Hinted, false)));
+    assert_eq!(again(1, false), Some((Mark::Hinted, false)));
+    assert_eq!(again(0, false), Some((Mark::Clean, true)));
+}
+
+#[test]
+fn a_clean_mark_is_kept_and_counts_once() {
+    let again = |hints, revealed| solve(row(Mark::Clean, hints, revealed));
+    assert_eq!(again(3, true), Some((Mark::Clean, false)));
+    assert_eq!(again(1, false), Some((Mark::Clean, false)));
+    assert_eq!(again(0, false), Some((Mark::Clean, false)));
+}
+
+#[test]
+fn hints_open_one_at_a_time_up_to_three() {
+    let mut progress = Progress::default();
+    let mut open = || progress.open_hint(&id()).map(|change| change.row.hints);
+    assert_eq!(
+        [open(), open(), open(), open()],
+        [Some(1), Some(2), Some(3), None]
+    );
+    assert_eq!(progress.of(&id()).hints, 3);
+}
+
+#[test]
+fn a_solution_is_revealed_once() {
+    let mut progress = Progress::default();
+    let change = progress.reveal(&id()).expect("a change");
+    assert!(change.row.revealed);
+    assert!(!change.counts);
+    assert_eq!(progress.reveal(&id()), None);
+}
+
+#[test]
+fn starting_over_ends_the_round_and_keeps_the_mark_and_attempts() {
+    let mut progress = with(row(Mark::Revealed, 3, true));
+    let fresh = ProgressRow {
+        wrong: 0,
+        ..row(Mark::Revealed, 0, false)
+    };
+    assert_eq!(
+        progress.start_over(&id()),
+        Some(Change::quiet(fresh.clone()))
+    );
+    assert_eq!(progress.of(&id()), fresh);
+}
+
+#[test]
+fn only_a_challenge_solved_with_help_can_start_over() {
+    let marks = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
+    assert_eq!(marks.map(can_start_over), [false, true, true, false]);
+    let mut clean = with(row(Mark::Clean, 1, false));
+    assert_eq!(clean.start_over(&id()), None);
+    assert_eq!(clean.of(&id()).hints, 1);
+}
+
+#[test]
+fn a_day_is_new_once() {
+    let mut progress = Progress::default();
+    assert!(progress.add_day(3));
+    assert!(!progress.add_day(3));
+    assert_eq!(progress.days(), &BTreeSet::from([3]));
+}
+
+#[test]
+fn marks_follow_the_track_and_ignore_challenges_that_are_gone() {
+    let (catalog, _) = Catalog::embedded();
+    let track = catalog.track("vinyl-vault").expect("the track");
+    let at = |id: &str, mark| ProgressRow {
+        challenge: format!("vinyl-vault/{id}"),
+        ..row(mark, 0, false)
+    };
+    let progress = Progress::new(Saved {
+        rows: vec![
+            at("crate-digging", Mark::Hinted),
+            at("gone", Mark::Clean),
+            at("new-arrivals", Mark::Clean),
+        ],
+        ..Saved::default()
+    });
+    let marks = progress.marks(track);
+    assert_eq!(
+        marks[..4],
+        [Mark::Unsolved, Mark::Hinted, Mark::Clean, Mark::Unsolved]
+    );
+    assert_eq!(marks.len(), track.challenges.len());
+}
```

Modify `crates/app/tests/app/brief.rs`:
```diff
@@ -1,16 +1,17 @@
 //! The brief's data: each challenge's expected result, worked out in the
-//! background, and this session's attempts.
+//! background, and the attempts.
 
 use std::sync::Arc;
 
 use gpui_kit::{Entity, TestAppContext, VisualTestContext, test::TestWindowExt};
 use quarry::{
-    model::{attempts::Tally, brief::Expected},
+    model::brief::Expected,
     views::{inspector, workspace::Workspace},
 };
 use quarry_challenges::{catalog::ChallengeId, check::Expectation};
 use quarry_store::{
     drafts::{DraftStore, Drafts, Forgetful},
+    progress::{Mark, ProgressRow},
     sqlite::SqliteStore,
 };
 
@@ -35,8 +36,8 @@ fn expected(
     cx.update(|_, cx| known(cx))
 }
 
-fn tally(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Tally {
-    cx.update(|_, cx| workspace.read(cx).attempts().of(&first_spin()))
+fn progress(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
+    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
 }
 
 #[gpui_kit::test]
@@ -66,16 +67,19 @@ fn a_broken_solution_leaves_the_expectation_unavailable(cx: &mut TestAppContext)
 #[gpui_kit::test]
 fn verdicts_count_as_attempts_and_errors_dont(cx: &mut TestAppContext) {
     let (workspace, cx) = open(cx).expect("the sample database opens");
-    assert_eq!(tally(&workspace, cx), Tally::default());
+    assert_eq!(progress(&workspace, cx).checks, 0);
     check_first_spin(&workspace, cx, "SELECT nope FROM albums");
-    assert_eq!(tally(&workspace, cx), Tally::default());
+    assert_eq!(progress(&workspace, cx).checks, 0);
     check_first_spin(&workspace, cx, "SELECT title FROM albums");
     check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
     assert_eq!(
-        tally(&workspace, cx),
-        Tally {
+        progress(&workspace, cx),
+        ProgressRow {
+            challenge: first_spin().to_string(),
             checks: 2,
-            solved: true
+            wrong: 1,
+            mark: Mark::Clean,
+            ..ProgressRow::default()
         }
     );
 }
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

A new file that ends in its own `mod tests { … }` is written tests first: write that block, see it fail, then write the code above it.

Delete `crates/app/src/model/attempts.rs`:

```bash
git rm crates/app/src/model/attempts.rs
```

Modify `crates/app/src/model/brief.rs`:
```diff
@@ -8,8 +8,9 @@ use quarry_challenges::{
     check::{CheckError, Expectation},
     track::{Challenge, Track},
 };
+use quarry_store::progress::ProgressRow;
 
-use super::{attempts::Tally, format};
+use super::format;
 
 /// What a right answer looks like, as far as it is known.
 #[derive(Debug, Clone, Default, PartialEq, Eq)]
@@ -54,7 +55,7 @@ pub fn brief(
     challenge: &Challenge,
     position: Position,
     expected: &Expected,
-    tally: Tally,
+    row: &ProgressRow,
 ) -> Brief {
     Brief {
         place: format!(
@@ -70,7 +71,7 @@ pub fn brief(
             "Any order"
         },
         concepts: challenge.concepts.clone(),
-        attempts: format!("Attempts: {}", tally.checks),
+        attempts: format!("Attempts: {}", row.checks),
     }
 }
 
```

Modify `crates/app/src/model/mod.rs`:
```diff
@@ -3,7 +3,6 @@
 //! Nothing here depends on GPUI, so every rule is unit-tested and
 //! mutation-tested like the core crates.
 
-pub mod attempts;
 pub mod brief;
 pub mod closed_tabs;
 pub mod copy;
@@ -12,10 +11,12 @@ pub mod format;
 pub mod messages;
 pub mod palette;
 pub mod plan_tree;
+pub mod progress;
 pub mod save_order;
 pub mod schema_tree;
 pub mod statements;
 pub mod status;
+pub mod streak;
 pub mod tabs;
 pub mod target;
 pub mod verdict;
```

Create `crates/app/src/model/progress.rs`:
```diff
@@ -0,0 +1,171 @@
+//! How far each challenge has been taken: its checks, its open hints, and
+//! how it was solved. Every event says what to save.
+
+use std::collections::{BTreeMap, BTreeSet};
+
+use quarry_challenges::{
+    catalog::ChallengeId,
+    check::{CheckError, Verdict},
+    track::Track,
+};
+use quarry_store::progress::{MAX_HINTS, Mark, Progress as Saved, ProgressRow};
+
+/// What an event changed, to be saved.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Change {
+    /// The challenge's progress now.
+    pub row: ProgressRow,
+    /// Whether it solved the challenge for the first time.
+    pub first_solve: bool,
+    /// Whether the day counts towards the streak.
+    pub counts: bool,
+}
+
+impl Change {
+    /// A change that solved nothing.
+    fn quiet(row: ProgressRow) -> Self {
+        Self {
+            row,
+            first_solve: false,
+            counts: false,
+        }
+    }
+}
+
+/// Every challenge's progress, and the days that count towards the streak.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
+pub struct Progress {
+    rows: BTreeMap<String, ProgressRow>,
+    days: BTreeSet<i64>,
+}
+
+impl Progress {
+    /// The progress in `saved`.
+    pub fn new(saved: Saved) -> Self {
+        let rows = saved.rows.into_iter();
+        Self {
+            rows: rows.map(|row| (row.challenge.clone(), row)).collect(),
+            days: saved.days,
+        }
+    }
+
+    /// Challenge `id`'s progress; none yet for one never touched.
+    pub fn of(&self, id: &ChallengeId) -> ProgressRow {
+        let challenge = id.to_string();
+        self.rows.get(&challenge).cloned().unwrap_or(ProgressRow {
+            challenge,
+            ..ProgressRow::default()
+        })
+    }
+
+    /// How each of `track`'s challenges was solved, in play order.
+    pub fn marks(&self, track: &Track) -> Vec<Mark> {
+        let challenges = track.challenges.iter();
+        challenges
+            .map(|challenge| self.of(&ChallengeId::new(&track.slug, &challenge.id)).mark)
+            .collect()
+    }
+
+    /// The days that count towards the streak.
+    pub fn days(&self) -> &BTreeSet<i64> {
+        &self.days
+    }
+
+    /// Counts `day` towards the streak, and says whether it is new.
+    pub fn add_day(&mut self, day: i64) -> bool {
+        self.days.insert(day)
+    }
+
+    /// Counts a check of `id` that ended in `outcome`. A check that gave no
+    /// verdict, such as a failing query, changes nothing.
+    pub fn record(
+        &mut self,
+        id: &ChallengeId,
+        outcome: &Result<Verdict, CheckError>,
+    ) -> Option<Change> {
+        let verdict = outcome.as_ref().ok()?;
+        let mut row = self.of(id);
+        row.checks = row.checks.saturating_add(1);
+        let change = if verdict.is_solved() {
+            solve(row)
+        } else {
+            row.wrong = row.wrong.saturating_add(1);
+            Change::quiet(row)
+        };
+        Some(self.keep(change))
+    }
+
+    /// Opens `id`'s next hint, if one is left.
+    pub fn open_hint(&mut self, id: &ChallengeId) -> Option<Change> {
+        let mut row = self.of(id);
+        if row.hints >= MAX_HINTS {
+            return None;
+        }
+        row.hints += 1;
+        Some(self.keep(Change::quiet(row)))
+    }
+
+    /// Reveals `id`'s solution, unless it already is.
+    pub fn reveal(&mut self, id: &ChallengeId) -> Option<Change> {
+        let mut row = self.of(id);
+        if row.revealed {
+            return None;
+        }
+        row.revealed = true;
+        Some(self.keep(Change::quiet(row)))
+    }
+
+    /// Starts `id` over: its hints close, its solution hides and its wrong
+    /// checks reset. It keeps its mark and its attempts. Only a challenge
+    /// solved with help can start over.
+    pub fn start_over(&mut self, id: &ChallengeId) -> Option<Change> {
+        let row = self.of(id);
+        if !can_start_over(row.mark) {
+            return None;
+        }
+        Some(self.keep(Change::quiet(ProgressRow {
+            wrong: 0,
+            hints: 0,
+            revealed: false,
+            ..row
+        })))
+    }
+
+    fn keep(&mut self, change: Change) -> Change {
+        let row = change.row.clone();
+        self.rows.insert(row.challenge.clone(), row);
+        change
+    }
+}
+
+/// Whether a challenge with `mark` can start over: it was solved, with help.
+pub fn can_start_over(mark: Mark) -> bool {
+    matches!(mark, Mark::Revealed | Mark::Hinted)
+}
+
+/// The change a solve makes to `row`. A day counts for a first solve, and
+/// for lifting an assisted mark to clean.
+fn solve(mut row: ProgressRow) -> Change {
+    let before = row.mark;
+    row.mark = before.max(earned(&row));
+    let first_solve = before == Mark::Unsolved;
+    Change {
+        first_solve,
+        counts: first_solve || (before < Mark::Clean && row.mark == Mark::Clean),
+        row,
+    }
+}
+
+/// The mark a solve earns with the help `row` has had this round.
+fn earned(row: &ProgressRow) -> Mark {
+    if row.revealed {
+        Mark::Revealed
+    } else if row.hints > 0 {
+        Mark::Hinted
+    } else {
+        Mark::Clean
+    }
+}
+
+#[cfg(test)]
+mod tests;
```

Create `crates/app/src/model/streak.rs`:
```diff
@@ -0,0 +1,69 @@
+//! The streak: consecutive days with a solve that counts.
+
+use std::collections::BTreeSet;
+
+/// How many consecutive days among `days` end on `today`, or on the day
+/// before when today doesn't count yet. Later days are ignored.
+pub fn streak(days: &BTreeSet<i64>, today: i64) -> u32 {
+    let end = if days.contains(&today) {
+        today
+    } else {
+        today.saturating_sub(1)
+    };
+    let run = days
+        .range(..=end)
+        .rev()
+        .zip(0_i64..)
+        .take_while(|(day, back)| **day == end.saturating_sub(*back));
+    u32::try_from(run.count()).unwrap_or(u32::MAX)
+}
+
+/// "1-day streak", "4-day streak".
+pub fn label(streak: u32) -> String {
+    format!("{streak}-day streak")
+}
+
+#[cfg(test)]
+mod tests {
+    use std::collections::BTreeSet;
+
+    use super::{label, streak};
+
+    fn of(days: &[i64], today: i64) -> u32 {
+        streak(&BTreeSet::from_iter(days.iter().copied()), today)
+    }
+
+    #[test]
+    fn no_days_is_no_streak() {
+        assert_eq!(of(&[], 10), 0);
+    }
+
+    #[test]
+    fn consecutive_days_ending_today_count() {
+        assert_eq!(of(&[10], 10), 1);
+        assert_eq!(of(&[8, 9, 10], 10), 3);
+    }
+
+    #[test]
+    fn a_streak_ending_yesterday_still_stands() {
+        assert_eq!(of(&[8, 9], 10), 2);
+    }
+
+    #[test]
+    fn a_missed_day_ends_it() {
+        assert_eq!(of(&[7, 8], 10), 0);
+        assert_eq!(of(&[6, 7, 9, 10], 10), 2);
+    }
+
+    #[test]
+    fn days_after_today_are_ignored() {
+        assert_eq!(of(&[9, 10, 11, 12], 10), 2);
+        assert_eq!(of(&[11, 12], 10), 0);
+    }
+
+    #[test]
+    fn it_is_labelled_in_days() {
+        assert_eq!(label(1), "1-day streak");
+        assert_eq!(label(4), "4-day streak");
+    }
+}
```

Modify `crates/app/src/views/workspace/challenges.rs`:
```diff
@@ -17,8 +17,8 @@ use quarry_ui_kit::{Pulse, tokens::motion};
 use super::Workspace;
 use crate::{
     model::{
-        attempts::Attempts,
         brief::{self, Brief, Expected},
+        progress::Progress,
         tabs::TabId,
         verdict::Solve,
     },
@@ -30,12 +30,12 @@ use crate::{
 /// What ⌘⇧↵ says in a tab that isn't a challenge tab.
 pub const NOT_A_CHALLENGE: &str = "Check answer works in challenge tabs";
 
-/// The tracks, the sandbox of every open challenge tab, and this
-/// session's attempts.
+/// The tracks, the sandbox of every open challenge tab, and the
+/// progress made.
 pub(super) struct Challenges {
     tracks: Tracks,
     sandboxes: BTreeMap<TabId, Sandbox>,
-    attempts: Attempts,
+    progress: Progress,
 }
 
 impl Challenges {
@@ -52,7 +52,7 @@ impl Challenges {
         Self {
             tracks,
             sandboxes: BTreeMap::new(),
-            attempts: Attempts::default(),
+            progress: Progress::default(),
         }
     }
 }
@@ -224,7 +224,7 @@ impl Workspace {
         let Some(id) = self.challenge(tab).cloned() else {
             return;
         };
-        self.challenges.attempts.record(&id, outcome);
+        self.challenges.progress.record(&id, outcome);
         if outcome.as_ref().is_ok_and(Verdict::is_solved) {
             self.start_pulse(cx);
         }
@@ -253,7 +253,7 @@ impl Workspace {
         let title = |id: &ChallengeId| tracks.challenge(id).map(|(_, c)| c.title.clone());
         Solve {
             title: title(id).unwrap_or_default(),
-            attempt: self.challenges.attempts.of(id).checks,
+            attempt: self.challenges.progress.of(id).checks,
             next: tracks
                 .catalog()
                 .neighbours(id)
@@ -270,8 +270,8 @@ impl Workspace {
         let (track, challenge) = tracks.challenge(id)?;
         let position = tracks.catalog().position(id)?;
         let expected = tracks.expected(id);
-        let tally = self.challenges.attempts.of(id);
-        Some(brief::brief(track, challenge, position, &expected, tally))
+        let row = self.challenges.progress.of(id);
+        Some(brief::brief(track, challenge, position, &expected, &row))
     }
 
     /// The challenges before and after the active one; none outside a
@@ -314,9 +314,9 @@ impl Workspace {
         self.open_next_challenge(window, cx);
     }
 
-    /// This session's attempts.
-    pub fn attempts(&self) -> &Attempts {
-        &self.challenges.attempts
+    /// How far each challenge has been taken.
+    pub fn progress(&self) -> &Progress {
+        &self.challenges.progress
     }
 
     /// The open tab playing challenge `id`.
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 567 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/app/src/model/brief.rs crates/app/src/model/brief/tests.rs crates/app/src/model/mod.rs crates/app/src/model/progress.rs crates/app/src/model/progress/tests.rs crates/app/src/model/streak.rs crates/app/src/views/workspace/challenges.rs crates/app/tests/app/brief.rs
git commit -m "feat(app): progress and streak models replace session attempts"
```

---

### Task 4: App: keep progress, stop a closed tab's check, clear a finished pulse

The workspace loads progress once and saves each change in order on the background executor, warning in the status bar when it can't. Closing a tab stops its check, a finished pulse is cleared, and `PULSE` is pinned at 600 ms.

**Files:**
- Modify: `crates/app/src/main.rs`
- Modify: `crates/app/src/model/status.rs`
- Modify: `crates/app/src/shell/store.rs`
- Modify: `crates/app/src/shell/window.rs`
- Modify: `crates/app/src/views/workspace/challenges.rs`
- Modify: `crates/app/src/views/workspace/drafts.rs`
- Modify: `crates/app/src/views/workspace/layout.rs`
- Modify: `crates/app/src/views/workspace/mod.rs`
- Create: `crates/app/src/views/workspace/progress.rs`
- Modify: `crates/app/src/views/workspace/tabs.rs`
- Modify: `crates/app/tests/app/main.rs`
- Create: `crates/app/tests/app/progress.rs`
- Modify: `crates/app/tests/app/support.rs`
- Modify: `crates/app/tests/shell.rs`
- Modify: `crates/ui-kit/src/pulse.rs`

**Interfaces:**
- Consumes: Task 2's `ProgressStore` and `Clock`; Task 3's `Progress` and `Change`.
- Produces: `workspace::{Saved, SavedProgress, Save, SaveQueue}`; `Workspace::{keep, save_progress, progress_problem}`; `store::saved`; test helpers `progress_in`, `open_saved`, `FixedDay` and `TODAY`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/app/tests/app/main.rs`:
```diff
@@ -7,6 +7,7 @@ mod challenges;
 mod check;
 mod copy;
 mod palette;
+mod progress;
 mod runs;
 mod support;
 mod tabs;
```

Create `crates/app/tests/app/progress.rs`:
```diff
@@ -0,0 +1,246 @@
+//! Progress survives a restart, is saved in order, and is never overwritten
+//! after a failed load.
+
+use std::sync::{
+    Arc, Mutex, PoisonError,
+    atomic::{AtomicBool, Ordering},
+};
+
+use gpui_kit::{Entity, TestAppContext, VisualTestContext};
+use quarry::{
+    tracks::Tracks,
+    views::workspace::{Save, SaveQueue, Saved, SavedProgress, SavedTabs, Workspace},
+};
+use quarry_challenges::catalog::ChallengeId;
+use quarry_engine::error::EngineError;
+use quarry_store::{
+    drafts::Forgetful,
+    error::StoreError,
+    progress::{Mark, Progress, ProgressRow, ProgressStore},
+    sqlite::SqliteStore,
+};
+
+use super::{
+    challenges::open_challenge,
+    check::check_first_spin,
+    support::{FixedDay, TODAY, drawn, install, open, open_saved, progress_in, settle, write},
+};
+
+const SOLUTION: &str = "SELECT title, year FROM albums";
+const WRONG: &str = "SELECT title FROM albums";
+
+fn first_spin() -> ChallengeId {
+    ChallengeId::new("vinyl-vault", "first-spin")
+}
+
+fn with_progress(
+    cx: &mut TestAppContext,
+    progress: SavedProgress,
+) -> Result<(Entity<Workspace>, &mut VisualTestContext), EngineError> {
+    install(cx);
+    let tabs = SavedTabs {
+        store: Arc::new(Forgetful),
+        problem: None,
+    };
+    open_saved(cx, Saved { tabs, progress }, Tracks::embedded())
+}
+
+fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
+    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
+}
+
+/// A store whose loads or saves can fail, remembering every save.
+#[derive(Default)]
+struct Flaky {
+    failing_load: bool,
+    failing_save: AtomicBool,
+    saves: Mutex<Vec<(ProgressRow, Option<i64>)>>,
+}
+
+impl Flaky {
+    fn saved(&self) -> Vec<(ProgressRow, Option<i64>)> {
+        let saves = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
+        saves.clone()
+    }
+}
+
+impl ProgressStore for Flaky {
+    fn load_progress(&self) -> Result<Progress, StoreError> {
+        if self.failing_load {
+            return Err(StoreError::Sql("unreadable".to_owned()));
+        }
+        Ok(Progress::default())
+    }
+
+    fn save_progress(&self, row: &ProgressRow, day: Option<i64>) -> Result<(), StoreError> {
+        if self.failing_save.load(Ordering::SeqCst) {
+            return Err(StoreError::Sql("disk full".to_owned()));
+        }
+        let mut saves = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
+        saves.push((row.clone(), day));
+        Ok(())
+    }
+
+    fn save_hint_policy(&self, _: i64) -> Result<(), StoreError> {
+        Ok(())
+    }
+}
+
+#[gpui_kit::test]
+fn attempts_and_the_mark_survive_a_restart(cx: &mut TestAppContext) {
+    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
+    let saved = progress_in(store.clone(), TODAY);
+    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
+    check_first_spin(&workspace, cx, WRONG);
+    check_first_spin(&workspace, cx, SOLUTION);
+    let expected = row(&workspace, cx);
+    assert_eq!((expected.checks, expected.mark), (2, Mark::Clean));
+    assert!(settle(cx, |_, _| {
+        store
+            .load_progress()
+            .is_ok_and(|saved| saved.days.contains(&TODAY))
+    }));
+    let saved = progress_in(store, TODAY);
+    let (reopened, cx) = with_progress(cx, saved).expect("the sample database opens");
+    assert_eq!(row(&reopened, cx), expected);
+    let days = cx.update(|_, cx| reopened.read(cx).progress().days().clone());
+    assert!(days.contains(&TODAY));
+}
+
+#[gpui_kit::test]
+fn a_failed_load_starts_empty_and_writes_nothing(cx: &mut TestAppContext) {
+    let store = Arc::new(Flaky {
+        failing_load: true,
+        ..Flaky::default()
+    });
+    let saved = progress_in(store.clone(), TODAY);
+    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
+    assert!(drawn(cx, "drafts-warning"));
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
+    assert!(settle(cx, |_, _| true));
+    assert_eq!(store.saved(), []);
+    let problem = cx.update(|_, cx| workspace.read(cx).progress_problem().map(str::to_owned));
+    assert_eq!(problem.as_deref(), Some("unreadable"));
+}
+
+#[gpui_kit::test]
+fn a_failed_save_warns_and_is_made_up_for_by_the_next(cx: &mut TestAppContext) {
+    let store = Arc::new(Flaky::default());
+    store.failing_save.store(true, Ordering::SeqCst);
+    let saved = progress_in(store.clone(), TODAY);
+    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert!(settle(cx, |_, cx| workspace
+        .read(cx)
+        .progress_problem()
+        .is_some()));
+    assert!(drawn(cx, "drafts-warning"));
+    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
+    store.failing_save.store(false, Ordering::SeqCst);
+    check_first_spin(&workspace, cx, WRONG);
+    assert!(settle(cx, |_, cx| workspace
+        .read(cx)
+        .progress_problem()
+        .is_none()));
+    let written: Vec<(u32, Option<i64>)> = store
+        .saved()
+        .iter()
+        .map(|(row, day)| (row.checks, *day))
+        .collect();
+    assert_eq!(written, [(1, Some(TODAY)), (2, None)]);
+}
+
+#[gpui_kit::test]
+fn closing_the_window_writes_what_is_still_pending(cx: &mut TestAppContext) {
+    let store = Arc::new(Flaky::default());
+    store.failing_save.store(true, Ordering::SeqCst);
+    let saved = progress_in(store.clone(), TODAY);
+    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert!(settle(cx, |_, cx| workspace
+        .read(cx)
+        .progress_problem()
+        .is_some()));
+    store.failing_save.store(false, Ordering::SeqCst);
+    assert_eq!(store.saved(), []);
+    cx.update(|window, _| window.remove_window());
+    cx.run_until_parked();
+    assert_eq!(store.saved().len(), 1);
+}
+
+#[gpui_kit::test]
+fn a_clock_that_fails_saves_the_solve_without_a_day(cx: &mut TestAppContext) {
+    let store = Arc::new(Flaky::default());
+    let saved = SavedProgress {
+        clock: Arc::new(FixedDay(Err(StoreError::Sql("no clock".to_owned())))),
+        ..progress_in(store.clone(), TODAY)
+    };
+    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert!(settle(cx, |_, _| !store.saved().is_empty()));
+    let days: Vec<Option<i64>> = store.saved().iter().map(|(_, day)| *day).collect();
+    assert_eq!(days, [None]);
+    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
+}
+
+#[gpui_kit::test]
+fn closing_a_tab_stops_its_check_and_counts_nothing(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    write(&workspace, cx, SOLUTION);
+    cx.simulate_keystrokes("cmd-shift-enter");
+    let stop = cx.update(|_, cx| {
+        let tab = workspace.read(cx).active_tab().read(cx);
+        tab.check_stop().clone()
+    });
+    cx.simulate_keystrokes("cmd-w");
+    assert!(stop.is_stopped());
+}
+
+#[gpui_kit::test]
+fn a_check_result_for_a_closed_tab_is_dropped(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    cx.update(|window, cx| {
+        let editor = workspace.read(cx).editor(cx);
+        editor.update(cx, |state, cx| state.set_value(SOLUTION, window, cx));
+        window.dispatch_action(Box::new(quarry::shell::actions::CheckAnswer), cx);
+        window.dispatch_action(Box::new(quarry::shell::actions::CloseTab), cx);
+    });
+    assert!(settle(cx, |_, _| true));
+    assert_eq!(row(&workspace, cx).checks, 0);
+}
+
+#[gpui_kit::test]
+fn a_finished_pulse_is_cleared(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert!(settle(cx, |window, cx| {
+        window.draw(cx).clear(cx);
+        workspace.read(cx).pulse().is_none()
+    }));
+}
+
+#[test]
+fn saves_are_written_in_order_and_a_failed_one_is_kept() {
+    let store = Arc::new(Flaky::default());
+    store.failing_save.store(true, Ordering::SeqCst);
+    let queue = SaveQueue::new(store.clone());
+    let save = |checks| {
+        let row = ProgressRow {
+            checks,
+            ..ProgressRow::default()
+        };
+        queue.push(Save::Row(row, None));
+    };
+    save(1);
+    assert_eq!(queue.flush(), Err(StoreError::Sql("disk full".to_owned())));
+    save(2);
+    queue.push(Save::Policy(1));
+    store.failing_save.store(false, Ordering::SeqCst);
+    assert_eq!(queue.flush(), Ok(()));
+    let checks: Vec<u32> = store.saved().iter().map(|(row, _)| row.checks).collect();
+    assert_eq!(checks, [1, 2]);
+    assert_eq!((queue.flush(), store.saved().len()), (Ok(()), 2));
+}
```

Modify `crates/app/tests/app/support.rs`:
```diff
@@ -11,16 +11,33 @@ use quarry::{
     sample,
     shell::actions,
     tracks::Tracks,
-    views::workspace::{Databases, POLL, SavedTabs, Workspace},
+    views::workspace::{Databases, POLL, Saved, SavedProgress, SavedTabs, Workspace},
 };
 use quarry_challenges::{catalog::Catalog, embedded::RawTrack};
 use quarry_engine::error::EngineError;
-use quarry_store::drafts::{DraftStore, Forgetful};
+use quarry_store::{
+    clock::Clock,
+    drafts::{DraftStore, Forgetful},
+    error::StoreError,
+    progress::ProgressStore,
+};
 use quarry_ui_kit::{Aurora, Preference};
 
 /// How long a test waits for the session thread before giving up.
 const PATIENCE: Duration = Duration::from_secs(10);
 
+/// The day tests run on, unless they choose another.
+pub const TODAY: i64 = 20_785;
+
+/// A clock that always tells the same day, or fails.
+pub struct FixedDay(pub Result<i64, StoreError>);
+
+impl Clock for FixedDay {
+    fn today(&self) -> Result<i64, StoreError> {
+        self.0.clone()
+    }
+}
+
 /// Initializes GPUI, Quarry's actions and the Dark theme.
 pub fn install(cx: &mut TestAppContext) {
     let installed = cx.update(|cx| {
@@ -55,16 +72,38 @@ pub fn open_on(
     cx: &mut TestAppContext,
     store: Arc<dyn DraftStore>,
     tracks: Tracks,
+) -> Result<(Entity<Workspace>, &mut VisualTestContext), EngineError> {
+    let saved = Saved {
+        tabs: SavedTabs {
+            store,
+            problem: None,
+        },
+        progress: progress_in(Arc::new(Forgetful), TODAY),
+    };
+    open_saved(cx, saved, tracks)
+}
+
+/// Progress kept in `store`, on the day `today`.
+pub fn progress_in(store: Arc<dyn ProgressStore>, today: i64) -> SavedProgress {
+    SavedProgress {
+        store,
+        clock: Arc::new(FixedDay(Ok(today))),
+        problem: None,
+    }
+}
+
+/// A workspace on a fresh sample database and `tracks`, with what `saved`
+/// holds. Call [`install`] first.
+pub fn open_saved(
+    cx: &mut TestAppContext,
+    saved: Saved,
+    tracks: Tracks,
 ) -> Result<(Entity<Workspace>, &mut VisualTestContext), EngineError> {
     let databases = Databases {
         session: sample::open()?,
         name: sample::NAME.to_owned(),
         tracks,
     };
-    let saved = SavedTabs {
-        store,
-        problem: None,
-    };
     let mut opened = None;
     let handle = cx.add_window(|window, cx| {
         let workspace = cx.new(|cx| Workspace::new(databases, saved, window, cx));
```

Modify `crates/app/tests/shell.rs`:
```diff
@@ -14,7 +14,7 @@ fn the_main_window_opens_on_the_sample(cx: &mut TestAppContext) {
         gpui_kit::init(cx);
         actions::install(cx);
         assert_eq!(Aurora::install(Preference::Dark, cx), Ok(()));
-        window::open_main(store::saved_tabs(None), cx)
+        window::open_main(store::saved(None), cx)
     });
     assert_eq!(opened, Ok(()));
     assert_eq!(cx.windows().len(), 1);
@@ -99,13 +99,18 @@ fn a_store_that_cannot_open_keeps_nothing_and_says_why() {
     let dir = tempfile::tempdir().expect("a temporary folder");
     let blocker = dir.path().join("file");
     std::fs::write(&blocker, "not a folder").expect("a file");
-    let saved = store::saved_tabs(Some(&blocker.join("quarry.db")));
-    assert!(saved.problem.is_some_and(|p| p.starts_with("Cannot open")));
-    assert_eq!(saved.store.load(), Ok(Drafts::default()));
-    assert_eq!(saved.store.save(&Drafts::default()), Ok(()));
-    let none = store::saved_tabs(None);
+    let saved = store::saved(Some(&blocker.join("quarry.db")));
+    assert!(
+        saved
+            .tabs
+            .problem
+            .is_some_and(|p| p.starts_with("Cannot open"))
+    );
+    assert_eq!(saved.tabs.store.load(), Ok(Drafts::default()));
+    assert_eq!(saved.tabs.store.save(&Drafts::default()), Ok(()));
+    let none = store::saved(None);
     assert_eq!(
-        none.problem.as_deref(),
+        none.tabs.problem.as_deref(),
         Some("There is no home folder to save drafts in.")
     );
 }
@@ -113,8 +118,8 @@ fn a_store_that_cannot_open_keeps_nothing_and_says_why() {
 #[test]
 fn a_store_that_opens_has_no_problem() {
     let dir = tempfile::tempdir().expect("a temporary folder");
-    let saved = store::saved_tabs(Some(&dir.path().join("quarry.db")));
-    assert_eq!(saved.problem, None);
+    let saved = store::saved(Some(&dir.path().join("quarry.db")));
+    assert_eq!(saved.tabs.problem, None);
 }
 
 #[gpui_kit::test]
@@ -126,7 +131,7 @@ fn closing_the_last_window_is_noticed(cx: &mut TestAppContext) {
         actions::install(cx);
         assert_eq!(Aurora::install(Preference::Dark, cx), Ok(()));
         window::on_last_window_closed(cx, move |_| seen.set(true));
-        assert_eq!(window::open_main(store::saved_tabs(None), cx), Ok(()));
+        assert_eq!(window::open_main(store::saved(None), cx), Ok(()));
     });
     let windows = cx.windows();
     assert!(!closed.get());
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

Modify `crates/app/src/main.rs`:
```diff
@@ -14,7 +14,7 @@ fn main() {
             let started = Aurora::install(Preference::Dark, cx)
                 .map_err(|error| error.to_string())
                 .and_then(|()| {
-                    let saved = store::saved_tabs(store::default_path().as_deref());
+                    let saved = store::saved(store::default_path().as_deref());
                     window::open_main(saved, cx).map_err(|error| error.to_string())
                 });
             if let Err(error) = started {
```

Modify `crates/app/src/model/status.rs`:
```diff
@@ -93,17 +93,61 @@ fn rows_text(statement: &StatementOutput, total: u64) -> String {
     }
 }
 
+/// The warning that something isn't being saved.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct SaveWarning {
+    /// What isn't being saved.
+    pub text: &'static str,
+    /// Why not.
+    pub reason: String,
+}
+
+/// The warning for why `drafts` and `progress` aren't being saved, if
+/// either isn't. When neither is, the drafts' reason stands for both.
+pub fn save_warning(drafts: Option<&str>, progress: Option<&str>) -> Option<SaveWarning> {
+    let text = match (drafts, progress) {
+        (Some(_), Some(_)) => "Drafts and progress aren't being saved",
+        (Some(_), None) => "Drafts aren't being saved",
+        (None, _) => "Progress isn't being saved",
+    };
+    drafts.or(progress).map(|reason| SaveWarning {
+        text,
+        reason: reason.to_owned(),
+    })
+}
+
 #[cfg(test)]
 mod tests {
     use std::time::{Duration, Instant};
 
     use quarry_engine::{error::EngineError, result::Summary, session::RunEvent, value::Value};
 
-    use super::{Failure, failure, run_summary};
+    use super::{Failure, failure, run_summary, save_warning};
     use crate::model::statements::RunOutput;
 
     const MS: Duration = Duration::from_millis(3);
 
+    #[test]
+    fn the_save_warning_says_what_isnt_saved_and_why() {
+        let warning = |drafts, progress| {
+            save_warning(drafts, progress).map(|warning| (warning.text, warning.reason))
+        };
+        let full = |text, reason: &str| Some((text, reason.to_owned()));
+        assert_eq!(warning(None, None), None);
+        assert_eq!(
+            warning(Some("d"), None),
+            full("Drafts aren't being saved", "d")
+        );
+        assert_eq!(
+            warning(None, Some("p")),
+            full("Progress isn't being saved", "p")
+        );
+        assert_eq!(
+            warning(Some("d"), Some("p")),
+            full("Drafts and progress aren't being saved", "d")
+        );
+    }
+
     fn started(index: usize) -> RunEvent {
         RunEvent::Started { index, range: 0..1 }
     }
```

Modify `crates/app/src/shell/store.rs`:
```diff
@@ -5,9 +5,14 @@ use std::{
     sync::Arc,
 };
 
-use quarry_store::{drafts::Forgetful, sqlite::SqliteStore};
+use quarry_store::{
+    clock::LocalClock,
+    drafts::{DraftStore, Forgetful},
+    progress::ProgressStore,
+    sqlite::SqliteStore,
+};
 
-use crate::views::workspace::SavedTabs;
+use crate::views::workspace::{Saved, SavedProgress, SavedTabs};
 
 /// The store's folder under the home folder.
 pub const FOLDER: &str = "Library/Application Support/Quarry";
@@ -21,24 +26,36 @@ pub fn default_path() -> Option<PathBuf> {
     std::env::var_os("HOME").map(|home| PathBuf::from(home).join(FOLDER).join(FILE))
 }
 
-/// Opens the store at `path`. When it can't be opened, drafts live only
-/// as long as Quarry runs, and the reason says why.
-pub fn saved_tabs(path: Option<&Path>) -> SavedTabs {
+/// Opens the store at `path`. When it can't be opened, drafts and progress
+/// live only as long as Quarry runs, and the reason says why.
+pub fn saved(path: Option<&Path>) -> Saved {
     let Some(path) = path else {
-        return forgetful("There is no home folder to save drafts in.".to_owned());
+        return saved_in(
+            Arc::new(Forgetful),
+            Some("There is no home folder to save drafts in.".to_owned()),
+        );
     };
     match SqliteStore::open(path) {
-        Ok(store) => SavedTabs {
-            store: Arc::new(store),
-            problem: None,
-        },
-        Err(error) => forgetful(error.to_string()),
+        Ok(store) => saved_in(Arc::new(store), None),
+        Err(error) => saved_in(Arc::new(Forgetful), Some(error.to_string())),
     }
 }
 
-fn forgetful(problem: String) -> SavedTabs {
-    SavedTabs {
-        store: Arc::new(Forgetful),
-        problem: Some(problem),
+/// Everything kept in `store`, which keeps nothing when there is a
+/// `problem`.
+fn saved_in<S: DraftStore + ProgressStore + 'static>(
+    store: Arc<S>,
+    problem: Option<String>,
+) -> Saved {
+    Saved {
+        tabs: SavedTabs {
+            store: store.clone(),
+            problem: problem.clone(),
+        },
+        progress: SavedProgress {
+            store,
+            clock: Arc::new(LocalClock),
+            problem,
+        },
     }
 }
```

Modify `crates/app/src/shell/window.rs`:
```diff
@@ -10,7 +10,7 @@ use quarry_ui_kit::{Aurora, tokens::chrome};
 use crate::{
     sample,
     tracks::Tracks,
-    views::workspace::{Databases, SavedTabs, Workspace},
+    views::workspace::{Databases, Saved, Workspace},
 };
 
 /// The main window's initial size.
@@ -37,13 +37,13 @@ pub fn options(cx: &App) -> WindowOptions {
     }
 }
 
-/// Opens a workspace on a fresh sample database with the tabs in `saved`,
+/// Opens a workspace on a fresh sample database with what `saved` holds,
 /// and focuses its editor. The window follows the system's light and dark
 /// appearance.
 ///
 /// # Errors
 /// Returns the engine's error when the sample database cannot be opened.
-pub fn open_main(saved: SavedTabs, cx: &mut App) -> Result<(), EngineError> {
+pub fn open_main(saved: Saved, cx: &mut App) -> Result<(), EngineError> {
     let databases = Databases {
         session: sample::open()?,
         name: sample::NAME.to_owned(),
```

Modify `crates/app/src/views/workspace/challenges.rs`:
```diff
@@ -14,7 +14,10 @@ use quarry_engine::session::Session;
 use quarry_store::drafts::Draft;
 use quarry_ui_kit::{Pulse, tokens::motion};
 
-use super::Workspace;
+use super::{
+    Workspace,
+    progress::{ProgressKeeper, SavedProgress},
+};
 use crate::{
     model::{
         brief::{self, Brief, Expected},
@@ -35,7 +38,8 @@ pub const NOT_A_CHALLENGE: &str = "Check answer works in challenge tabs";
 pub(super) struct Challenges {
     tracks: Tracks,
     sandboxes: BTreeMap<TabId, Sandbox>,
-    progress: Progress,
+    pub(super) progress: Progress,
+    pub(super) keeper: ProgressKeeper,
 }
 
 impl Challenges {
@@ -47,12 +51,14 @@ impl Challenges {
         Some(challenge.title.clone())
     }
 
-    /// `tracks`, with no challenge tab open.
-    pub(super) fn new(tracks: Tracks) -> Self {
+    /// `tracks` with the progress in `saved`, and no challenge tab open.
+    pub(super) fn new(tracks: Tracks, saved: SavedProgress) -> Self {
+        let (keeper, progress) = ProgressKeeper::open(saved);
         Self {
             tracks,
             sandboxes: BTreeMap::new(),
-            progress: Progress::default(),
+            progress: Progress::new(progress),
+            keeper,
         }
     }
 }
@@ -224,7 +230,9 @@ impl Workspace {
         let Some(id) = self.challenge(tab).cloned() else {
             return;
         };
-        self.challenges.progress.record(&id, outcome);
+        if let Some(change) = self.challenges.progress.record(&id, outcome) {
+            self.keep(change, cx);
+        }
         if outcome.as_ref().is_ok_and(Verdict::is_solved) {
             self.start_pulse(cx);
         }
```

Modify `crates/app/src/views/workspace/drafts.rs`:
```diff
@@ -124,6 +124,7 @@ impl Workspace {
 
     /// Saves synchronously, for when the window closes or Quarry quits.
     pub(super) fn save_before_quit(&self, cx: &App) {
+        self.challenges.keeper.flush();
         let (generation, drafts) = self.numbered_snapshot(cx);
         let _ = save_in_order(&*self.store, &self.saves, generation, &drafts);
     }
```

Modify `crates/app/src/views/workspace/layout.rs`:
```diff
@@ -18,7 +18,10 @@ use quarry_ui_kit::{
 
 use super::{INSPECTOR_WIDTH, SIDEBAR_WIDTH, Workspace};
 use crate::{
-    model::{format, status},
+    model::{
+        format,
+        status::{self, SaveWarning},
+    },
     shell::actions::WORKSPACE,
 };
 
@@ -86,14 +89,14 @@ const GLOW_BLUR: f32 = 64.0;
 const GLOW_STRENGTH: f32 = 0.6;
 
 impl Workspace {
-    /// The pulse still running at `now`. While it or the theme's
-    /// cross-fade runs, the window keeps drawing frames.
-    fn animate(&self, now: Instant, window: &mut Window, cx: &Context<Self>) -> Option<Pulse> {
-        let pulsing = self.pulse.filter(|pulse| !pulse.is_done(now));
-        if Aurora::is_transitioning(cx) || pulsing.is_some() {
+    /// The pulse still running at `now`; a finished one is cleared. While
+    /// it or the theme's cross-fade runs, the window keeps drawing frames.
+    fn animate(&mut self, now: Instant, window: &mut Window, cx: &Context<Self>) -> Option<Pulse> {
+        self.pulse = self.pulse.filter(|pulse| !pulse.is_done(now));
+        if Aurora::is_transitioning(cx) || self.pulse.is_some() {
             window.request_animation_frame();
         }
-        pulsing
+        self.pulse
     }
 
     fn sidebar(&self, cx: &Context<Self>) -> AnyElement {
@@ -162,8 +165,9 @@ impl Workspace {
         let cursor = tab.editor().read(cx).cursor_position();
         let place = format::position(cursor.line, cursor.character);
         let mut bar = StatusBar::new().left(format!("● {}", self.database()));
-        if let Some(problem) = self.drafts_problem() {
-            bar = bar.left(drafts_warning(problem));
+        let (drafts, progress) = (self.drafts_problem(), self.progress_problem());
+        if let Some(warning) = status::save_warning(drafts, progress) {
+            bar = bar.left(save_warning(&warning));
         }
         if let Some(note) = self.note() {
             bar = bar.left(copy_note(note));
@@ -175,12 +179,13 @@ impl Workspace {
     }
 }
 
-/// The quiet warning that drafts aren't being saved, with the reason on hover.
-fn drafts_warning(problem: &str) -> AnyElement {
-    let reason = SharedString::from(problem.to_owned());
+/// The quiet warning that something isn't being saved, with the reason on
+/// hover.
+fn save_warning(warning: &SaveWarning) -> AnyElement {
+    let reason = SharedString::from(warning.reason.clone());
     div()
         .id("drafts-warning")
-        .child("Drafts aren't being saved")
+        .child(warning.text)
         .tooltip(move |window, cx| Tooltip::new(reason.clone()).build(window, cx))
         .test_support()
         .into_any_element()
```

Modify `crates/app/src/views/workspace/mod.rs`:
```diff
@@ -2,14 +2,16 @@
 //!
 //! This module owns the workspace's state and its window commands;
 //! [`tabs`] opens, closes and switches tabs, [`challenges`] gives
-//! challenge tabs their sandboxes, [`drafts`] saves them, [`runs`] submits
-//! runs and reads the schema, and [`layout`] draws it.
+//! challenge tabs their sandboxes, [`drafts`] saves them, [`progress`] saves
+//! progress, [`runs`] submits runs and reads the schema, and [`layout`]
+//! draws it.
 
 mod challenges;
 mod copy;
 mod drafts;
 mod layout;
 mod palette;
+mod progress;
 mod runs;
 mod tab_strip;
 mod tabs;
@@ -34,6 +36,7 @@ pub use self::{
     challenges::NOT_A_CHALLENGE,
     copy::NOTE_TIME,
     drafts::{AUTOSAVE, SavedTabs, save_in_order},
+    progress::{Save, SaveQueue, SavedProgress},
     tab_strip::tab_element_id,
 };
 use super::{
@@ -73,6 +76,14 @@ pub struct Databases {
     pub tracks: Tracks,
 }
 
+/// What a workspace was saved with: its tabs and the progress made.
+pub struct Saved {
+    /// The tabs and their drafts.
+    pub tabs: SavedTabs,
+    /// Progress through the challenges.
+    pub progress: SavedProgress,
+}
+
 /// The main window's content.
 ///
 /// Every tab in `tabs` has a view in `views`; challenge tabs also have a
@@ -106,15 +117,15 @@ pub struct Workspace {
 }
 
 impl Workspace {
-    /// A workspace on `databases`, with the tabs saved in `saved`.
+    /// A workspace on `databases`, with the tabs and progress in `saved`.
     pub fn new(
         databases: Databases,
-        saved: SavedTabs,
+        saved: Saved,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Self {
-        let (store, drafts, problem) = saved.open();
-        let challenges = Challenges::new(databases.tracks);
+        let (store, drafts, problem) = saved.tabs.open();
+        let challenges = Challenges::new(databases.tracks, saved.progress);
         let mut workspace = Self {
             session: databases.session,
             database: databases.name,
```

Create `crates/app/src/views/workspace/progress.rs`:
```diff
@@ -0,0 +1,173 @@
+//! Keeping progress: loaded when the workspace opens, and saved after every
+//! change, in order.
+
+use std::{
+    collections::VecDeque,
+    sync::{Arc, Mutex, MutexGuard, PoisonError},
+};
+
+use gpui_kit::{AppContext, Context};
+use quarry_store::{
+    clock::Clock,
+    drafts::Forgetful,
+    error::StoreError,
+    progress::{Progress as Saved, ProgressRow, ProgressStore},
+};
+
+use super::Workspace;
+use crate::model::progress::Change;
+
+/// Where progress is kept, and what tells the day.
+pub struct SavedProgress {
+    /// The store the workspace loads from and saves to.
+    pub store: Arc<dyn ProgressStore>,
+    /// Tells the day a challenge is solved on.
+    pub clock: Arc<dyn Clock>,
+    /// Why progress is not being kept across restarts, if it is not.
+    pub problem: Option<String>,
+}
+
+/// One thing to save.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Save {
+    /// A challenge's progress, and the day it was solved on when that
+    /// counts towards the streak.
+    Row(ProgressRow, Option<i64>),
+    /// The chosen hint policy's number.
+    Policy(i64),
+}
+
+impl Save {
+    fn write(&self, store: &dyn ProgressStore) -> Result<(), StoreError> {
+        match self {
+            Self::Row(row, day) => store.save_progress(row, *day),
+            Self::Policy(policy) => store.save_hint_policy(*policy),
+        }
+    }
+}
+
+/// The saves still to be written, oldest first. Only one thread writes at
+/// a time, and a save that fails stays at the front to be tried again.
+pub struct SaveQueue {
+    store: Arc<dyn ProgressStore>,
+    pending: Mutex<VecDeque<Save>>,
+    writing: Mutex<()>,
+}
+
+impl SaveQueue {
+    /// An empty queue writing to `store`.
+    pub fn new(store: Arc<dyn ProgressStore>) -> Self {
+        Self {
+            store,
+            pending: Mutex::default(),
+            writing: Mutex::default(),
+        }
+    }
+
+    /// Adds `save` after the ones still to be written.
+    pub fn push(&self, save: Save) {
+        lock(&self.pending).push_back(save);
+    }
+
+    /// Writes every pending save, after any other thread's writing.
+    ///
+    /// # Errors
+    /// Returns the first save's [`StoreError`]; it and the ones after it
+    /// stay pending.
+    pub fn flush(&self) -> Result<(), StoreError> {
+        let _writing = lock(&self.writing);
+        while let Some(save) = self.first() {
+            save.write(&*self.store)?;
+            lock(&self.pending).pop_front();
+        }
+        Ok(())
+    }
+
+    fn first(&self) -> Option<Save> {
+        lock(&self.pending).front().cloned()
+    }
+}
+
+/// `mutex`'s value; a panic while it was held leaves nothing to undo.
+fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
+    mutex.lock().unwrap_or_else(PoisonError::into_inner)
+}
+
+/// Saves progress, and knows why it may not be kept.
+pub(super) struct ProgressKeeper {
+    queue: Arc<SaveQueue>,
+    clock: Arc<dyn Clock>,
+    open_problem: Option<String>,
+    save_problem: Option<String>,
+}
+
+impl ProgressKeeper {
+    /// The keeper, and the progress `saved` holds. A store that cannot be
+    /// read is replaced by one that keeps nothing, so a later save never
+    /// overwrites what it holds.
+    pub(super) fn open(saved: SavedProgress) -> (Self, Saved) {
+        let (store, progress, problem) = match saved.store.load_progress() {
+            Ok(progress) => (saved.store, progress, saved.problem),
+            Err(error) => {
+                let problem = saved.problem.or(Some(error.to_string()));
+                let forgetful: Arc<dyn ProgressStore> = Arc::new(Forgetful);
+                (forgetful, Saved::default(), problem)
+            }
+        };
+        let keeper = Self {
+            queue: Arc::new(SaveQueue::new(store)),
+            clock: saved.clock,
+            open_problem: problem,
+            save_problem: None,
+        };
+        (keeper, progress)
+    }
+
+    /// Today, unless the clock can't tell.
+    pub(super) fn today(&self) -> Option<i64> {
+        self.clock.today().ok()
+    }
+
+    /// Writes every pending save now, for when the window closes or Quarry
+    /// quits.
+    pub(super) fn flush(&self) {
+        let _ = self.queue.flush();
+    }
+}
+
+impl Workspace {
+    /// Why progress isn't being saved, if it isn't.
+    pub fn progress_problem(&self) -> Option<&str> {
+        let keeper = &self.challenges.keeper;
+        keeper
+            .save_problem
+            .as_deref()
+            .or(keeper.open_problem.as_deref())
+    }
+
+    /// Saves `change`, counting today towards the streak when it counts.
+    /// Returns today when that is new to the streak.
+    pub(super) fn keep(&mut self, change: Change, cx: &mut Context<Self>) -> Option<i64> {
+        let today = change
+            .counts
+            .then(|| self.challenges.keeper.today())
+            .flatten();
+        self.save_progress(Save::Row(change.row, today), cx);
+        today.filter(|day| self.challenges.progress.add_day(*day))
+    }
+
+    /// Saves `save` on the background executor, after the saves before it.
+    pub(super) fn save_progress(&mut self, save: Save, cx: &mut Context<Self>) {
+        let queue = Arc::clone(&self.challenges.keeper.queue);
+        queue.push(save);
+        cx.spawn(async move |this, cx| {
+            let saved = cx.background_spawn(async move { queue.flush() }).await;
+            let _ = this.update(cx, |workspace, cx| {
+                workspace.challenges.keeper.save_problem =
+                    saved.err().map(|error| error.to_string());
+                cx.notify();
+            });
+        })
+        .detach();
+    }
+}
```

Modify `crates/app/src/views/workspace/tabs.rs`:
```diff
@@ -48,13 +48,16 @@ impl Workspace {
     }
 
     /// Closes the active tab and remembers it for reopening, even when it
-    /// is the only one and a fresh tab takes its place.
+    /// is the only one and a fresh tab takes its place. Its check stops.
     pub(super) fn close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
         let closing = self.tabs.active_id();
         self.remember(closing, cx);
         let opened = self.tabs.close(closing);
         self.drop_sandbox(closing);
         let closed = self.views.remove(&closing);
+        if let Some(tab) = &closed {
+            tab.read(cx).check_stop().stop();
+        }
         // A run that is cut off never emits `RunEnded`, so read the schema for it.
         if closed.is_some_and(|tab| tab.read(cx).output(cx).is_running()) {
             self.read_schema(cx);
```

Modify `crates/ui-kit/src/pulse.rs`:
```diff
@@ -76,4 +76,9 @@ mod tests {
         assert!(instant.is_done(start));
         assert!(instant.opacity(start).abs() < 1e-6);
     }
+
+    #[test]
+    fn the_pulse_on_a_solve_lasts_600_ms() {
+        assert_eq!(crate::tokens::motion::PULSE, Duration::from_millis(600));
+    }
 }
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 578 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/app/src/main.rs crates/app/src/model/status.rs crates/app/src/shell/store.rs crates/app/src/shell/window.rs crates/app/src/views/workspace/challenges.rs crates/app/src/views/workspace/drafts.rs crates/app/src/views/workspace/layout.rs crates/app/src/views/workspace/mod.rs crates/app/src/views/workspace/progress.rs crates/app/src/views/workspace/tabs.rs crates/app/tests/app/main.rs crates/app/tests/app/progress.rs crates/app/tests/app/support.rs crates/app/tests/shell.rs crates/ui-kit/src/pulse.rs
git commit -m "feat(app): progress is kept across restarts; closing a tab stops its check"
```

---

### Task 5: ui-kit: progress segments

One bar per challenge, with marks that differ in shape as well as color, and their contrast tests.

**Files:**
- Modify: `crates/ui-kit/examples/gallery.rs`
- Modify: `crates/ui-kit/src/components/mod.rs`
- Create: `crates/ui-kit/src/components/segments.rs`
- Modify: `crates/ui-kit/tests/contrast.rs`

**Interfaces:**
- Consumes: `Role::{Success, Warning, Pulse, TextMuted}`.
- Produces: `components::segments::{Segments, Segment, SegmentMark, MarkStyle}`; `Segments::new(id, Vec<Segment>)`, `.current(usize)` and `.glow(f32)`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/ui-kit/tests/contrast.rs`:
```diff
@@ -8,7 +8,9 @@
 use quarry_ui_kit::{
     Palette, Role,
     color::{contrast, flatten, to_hex},
-    components::{badge::Tone, button::accent_hover_stops, kbd::ON_ACCENT_CHIP_WASH},
+    components::{
+        badge::Tone, button::accent_hover_stops, kbd::ON_ACCENT_CHIP_WASH, segments::SegmentMark,
+    },
 };
 
 const BODY: [Role; 10] = [
@@ -153,3 +155,22 @@ fn the_focus_ring_stands_out_on_every_surface() {
         );
     }
 }
+
+#[test]
+fn every_progress_mark_stands_out_on_every_surface() {
+    let marks = [
+        SegmentMark::Clean,
+        SegmentMark::Hinted,
+        SegmentMark::Revealed,
+    ];
+    let roles: Vec<Role> = marks
+        .map(SegmentMark::style)
+        .into_iter()
+        .flat_map(|style| [style.fill, style.outline, style.dot])
+        .flatten()
+        .collect();
+    assert_eq!(roles.len(), 4);
+    for palette in [Palette::aurora(), Palette::dawn()] {
+        assert_eq!(failures(&palette, &roles, 3.0), Vec::<String>::new());
+    }
+}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry-ui-kit`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

A new file that ends in its own `mod tests { … }` is written tests first: write that block, see it fail, then write the code above it.

Modify `crates/ui-kit/examples/gallery.rs`:
```diff
@@ -13,6 +13,7 @@ use quarry_ui_kit::{
         badge::{Badge, Tone},
         button::{Button, ButtonVariant},
         segmented::SegmentedControl,
+        segments::{Segment, SegmentMark, Segments},
         sidebar_item::SidebarItem,
         status_bar::StatusBar,
         surface::{glass_panel, sidebar_surface, window_background},
@@ -104,7 +105,8 @@ fn workspace(cx: &App) -> impl IntoElement {
                 .gap(px(space::MD))
                 .child(code_sample(cx))
                 .child(actions())
-                .child(badges()),
+                .child(badges())
+                .child(segments()),
         )
 }
 
@@ -154,6 +156,22 @@ fn badges() -> impl IntoElement {
         .child(Badge::new("4 rows", Tone::Neutral))
 }
 
+fn segments() -> impl IntoElement {
+    let marks = [
+        SegmentMark::Clean,
+        SegmentMark::Hinted,
+        SegmentMark::Revealed,
+        SegmentMark::Unsolved,
+    ];
+    let row = marks.map(|mark| Segment {
+        mark,
+        tooltip: format!("{mark:?}"),
+    });
+    div()
+        .w(px(240.))
+        .child(Segments::new("segments", row.to_vec()).current(1).glow(0.8))
+}
+
 fn status_bar() -> impl IntoElement {
     StatusBar::new()
         .left(div().child("● Playground · orbital.db"))
```

Modify `crates/ui-kit/src/components/mod.rs`:
```diff
@@ -4,6 +4,7 @@ pub mod badge;
 pub mod button;
 pub mod kbd;
 pub mod segmented;
+pub mod segments;
 pub mod sidebar_item;
 pub mod status_bar;
 pub mod surface;
```

Create `crates/ui-kit/src/components/segments.rs`:
```diff
@@ -0,0 +1,208 @@
+//! Progress segments: one bar per challenge of a track, marked with how it
+//! was solved. Marks differ in shape as well as color.
+
+use gpui_kit::{
+    AnyElement, App, BoxShadow, ElementId, InteractiveElement, IntoElement, ParentElement,
+    RenderOnce, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
+    component::tooltip::Tooltip, div, point, prelude::FluentBuilder, px,
+};
+
+use crate::{
+    Aurora,
+    palette::{Colors, Role},
+    tokens::{radius, space},
+};
+
+/// How tall a segment is.
+pub const HEIGHT: f32 = 5.0;
+/// How tall the current segment is.
+pub const CURRENT_HEIGHT: f32 = 9.0;
+/// The amber dot's size, above its segment.
+const DOT: f32 = 4.0;
+/// How far a glowing segment's light reaches.
+const GLOW_BLUR: f32 = 10.0;
+/// The opacity of an unsolved segment's fill. It marks absence, so it is
+/// faint on purpose.
+const UNSOLVED: f32 = 0.3;
+
+/// How a segment is marked.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum SegmentMark {
+    /// Not solved: a dim fill.
+    Unsolved,
+    /// Solved without help: a teal fill.
+    Clean,
+    /// Solved with hints: a teal fill under an amber dot.
+    Hinted,
+    /// Solved after a reveal: a teal outline.
+    Revealed,
+}
+
+/// What draws a mark.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct MarkStyle {
+    /// The fill, unless the segment is hollow.
+    pub fill: Option<Role>,
+    /// The outline, for a hollow segment.
+    pub outline: Option<Role>,
+    /// The dot above it.
+    pub dot: Option<Role>,
+}
+
+impl SegmentMark {
+    /// What draws this mark; an unsolved segment has nothing but its dim
+    /// fill.
+    pub fn style(self) -> MarkStyle {
+        let (fill, outline, dot) = match self {
+            Self::Unsolved => (None, None, None),
+            Self::Clean => (Some(Role::Success), None, None),
+            Self::Hinted => (Some(Role::Success), None, Some(Role::Warning)),
+            Self::Revealed => (None, Some(Role::Success), None),
+        };
+        MarkStyle { fill, outline, dot }
+    }
+}
+
+/// One challenge's segment.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Segment {
+    /// How it is marked.
+    pub mark: SegmentMark,
+    /// What it says on hover, such as "Crate digging: solved".
+    pub tooltip: String,
+}
+
+/// A row of segments.
+#[derive(IntoElement)]
+pub struct Segments {
+    id: ElementId,
+    row: Vec<Segment>,
+    current: Option<usize>,
+    glow: f32,
+}
+
+impl Segments {
+    /// `segments` in a row, left to right.
+    pub fn new(id: impl Into<ElementId>, segments: Vec<Segment>) -> Self {
+        Self {
+            id: id.into(),
+            row: segments,
+            current: None,
+            glow: 0.0,
+        }
+    }
+
+    /// Makes segment `index` taller.
+    #[must_use]
+    pub fn current(mut self, index: usize) -> Self {
+        self.current = Some(index);
+        self
+    }
+
+    /// Lights the current segment, from 0 to 1.
+    #[must_use]
+    pub fn glow(mut self, strength: f32) -> Self {
+        self.glow = strength;
+        self
+    }
+}
+
+impl RenderOnce for Segments {
+    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
+        let colors = Aurora::colors(cx);
+        let (current, glow) = (self.current, self.glow);
+        div()
+            .id(self.id)
+            .w_full()
+            .flex()
+            .items_end()
+            .gap(px(space::XS))
+            .children(self.row.into_iter().enumerate().map(|(index, segment)| {
+                let current = current == Some(index);
+                let glow = if current { glow } else { 0.0 };
+                column(index, segment, height(current), glow, &colors)
+            }))
+            .test_support()
+    }
+}
+
+/// How tall a segment is.
+fn height(current: bool) -> f32 {
+    if current { CURRENT_HEIGHT } else { HEIGHT }
+}
+
+/// A segment's dot over its bar, with its tooltip.
+fn column(index: usize, segment: Segment, height: f32, glow: f32, colors: &Colors) -> AnyElement {
+    let style = segment.mark.style();
+    let tooltip = SharedString::from(segment.tooltip);
+    div()
+        .id(index)
+        .flex_1()
+        .flex()
+        .flex_col()
+        .items_center()
+        .gap(px(2.))
+        .children(style.dot.map(|role| {
+            div()
+                .size(px(DOT))
+                .rounded(px(radius::PILL))
+                .bg(colors.get(role))
+        }))
+        .child(bar(style, height, glow, colors))
+        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
+        .into_any_element()
+}
+
+/// A segment's bar, lit by `glow`.
+fn bar(style: MarkStyle, height: f32, glow: f32, colors: &Colors) -> AnyElement {
+    let hollow = style.outline.is_some();
+    div()
+        .w_full()
+        .h(px(height))
+        .rounded(px(radius::PILL))
+        .when_some(style.fill, |bar, role| bar.bg(colors.get(role)))
+        .when_some(style.outline, |bar, role| {
+            bar.border_1().border_color(colors.get(role))
+        })
+        .when(style.fill.is_none() && !hollow, |bar| {
+            bar.bg(colors.get(Role::TextMuted).opacity(UNSOLVED))
+        })
+        .when(glow > 0.0, |bar| bar.shadow(vec![light(glow, colors)]))
+        .into_any_element()
+}
+
+/// The light around a glowing segment.
+fn light(strength: f32, colors: &Colors) -> BoxShadow {
+    BoxShadow {
+        color: colors.get(Role::Pulse).opacity(strength),
+        offset: point(px(0.), px(0.)),
+        blur_radius: px(GLOW_BLUR),
+        spread_radius: px(0.),
+        inset: false,
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::{CURRENT_HEIGHT, HEIGHT, MarkStyle, SegmentMark, height};
+    use crate::palette::Role;
+
+    #[test]
+    fn every_mark_is_drawn_differently_without_relying_on_color() {
+        let style = |fill, outline, dot| MarkStyle { fill, outline, dot };
+        let teal = Some(Role::Success);
+        assert_eq!(SegmentMark::Unsolved.style(), style(None, None, None));
+        assert_eq!(SegmentMark::Clean.style(), style(teal, None, None));
+        assert_eq!(
+            SegmentMark::Hinted.style(),
+            style(teal, None, Some(Role::Warning))
+        );
+        assert_eq!(SegmentMark::Revealed.style(), style(None, teal, None));
+    }
+
+    #[test]
+    fn the_current_segment_is_taller() {
+        assert!((height(true) - CURRENT_HEIGHT).abs() < f32::EPSILON);
+        assert!((height(false) - HEIGHT).abs() < f32::EPSILON);
+    }
+}
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry-ui-kit`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 581 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/ui-kit/examples/gallery.rs crates/ui-kit/src/components/mod.rs crates/ui-kit/src/components/segments.rs crates/ui-kit/tests/contrast.rs
git commit -m "feat(ui-kit): progress segments"
```

---

### Task 6: App: hints in the brief, the policy commands and Show Next Hint

The brief lists the open hints and offers the next one, or says when it unlocks. Commands choose the policy and open the next hint.

**Files:**
- Modify: `crates/app/src/model/brief.rs`
- Modify: `crates/app/src/model/brief/tests.rs`
- Create: `crates/app/src/model/hints.rs`
- Create: `crates/app/src/model/hints/tests.rs`
- Modify: `crates/app/src/model/mod.rs`
- Modify: `crates/app/src/shell/actions.rs`
- Modify: `crates/app/src/views/inspector/brief.rs`
- Create: `crates/app/src/views/inspector/hints.rs`
- Modify: `crates/app/src/views/inspector/mod.rs`
- Modify: `crates/app/src/views/workspace/challenges.rs`
- Create: `crates/app/src/views/workspace/hints.rs`
- Modify: `crates/app/src/views/workspace/layout.rs`
- Modify: `crates/app/src/views/workspace/mod.rs`
- Create: `crates/app/tests/app/hints.rs`
- Modify: `crates/app/tests/app/main.rs`
- Modify: `crates/app/tests/shell.rs`

**Interfaces:**
- Consumes: Task 1's `hints`; Task 3's `Progress::open_hint`; Task 4's `keep` and `save_progress`.
- Produces: `model::hints::{Hints, Next, hints, next, policy_number, policy_id, OFF, ALL_OPEN}`; `brief::Help`; actions `ShowNextHint`, `HintsProgressive`, `HintsAlways` and `HintsOff`; `Workspace::{hint_policy, open_next_hint}`; `HINTS_NEED_A_CHALLENGE`; `inspector::{HINTS, SHOW_HINT}`; `actions::menus(policy: &str)`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/app/src/model/brief/tests.rs`:
```diff
@@ -1,11 +1,12 @@
 use quarry_challenges::{
     catalog::Position,
     check::{CheckError, Expectation},
+    hints::HintPolicyRegistry,
     track::{Challenge, Track},
 };
 use quarry_store::progress::ProgressRow;
 
-use super::{Brief, Expected, brief};
+use super::{Brief, Expected, Help, brief};
 
 fn track() -> Track {
     Track {
@@ -44,6 +45,7 @@ fn ready(columns: &[&str], rows: usize) -> Expected {
 }
 
 fn of(expected: &Expected, ordered: bool, checks: u32) -> Brief {
+    let policies = HintPolicyRegistry::standard();
     let row = ProgressRow {
         checks,
         ..ProgressRow::default()
@@ -53,7 +55,10 @@ fn of(expected: &Expected, ordered: bool, checks: u32) -> Brief {
         &challenge(ordered),
         Position { index: 2, of: 5 },
         expected,
-        &row,
+        &Help {
+            policy: policies.get("off"),
+            row: &row,
+        },
     )
 }
 
@@ -72,6 +77,7 @@ fn the_brief_places_and_tells_the_challenge() {
             ],
             order: "Any order",
             concepts: vec!["SELECT".to_owned(), "columns".to_owned()],
+            hints: None,
             attempts: "Attempts: 2".to_owned(),
         }
     );
```

Create `crates/app/src/model/hints/tests.rs`:
```diff
@@ -0,0 +1,131 @@
+use quarry_challenges::{
+    catalog::{Catalog, ChallengeId},
+    hints::{HintPolicy, HintPolicyRegistry},
+    track::Challenge,
+};
+use quarry_store::progress::ProgressRow;
+
+use super::{ALL_OPEN, Hints, Next, OFF, hints, next, policy_id, policy_number};
+
+fn challenge() -> Option<Challenge> {
+    let (catalog, _) = Catalog::embedded();
+    let id = ChallengeId::new("vinyl-vault", "first-spin");
+    let (_, challenge) = catalog.challenge(&id)?;
+    Some(challenge.clone())
+}
+
+fn row(wrong: u32, hints: u8) -> ProgressRow {
+    ProgressRow {
+        wrong,
+        hints,
+        ..ProgressRow::default()
+    }
+}
+
+/// The section under policy `id`.
+fn section(id: &str, wrong: u32, opened: u8) -> Option<Hints> {
+    let policies = HintPolicyRegistry::standard();
+    hints(policies.get(id), &challenge()?, &row(wrong, opened))
+}
+
+/// The next step under policy `id`.
+fn step(id: &str, wrong: u32, opened: u8) -> Next {
+    let policies = HintPolicyRegistry::standard();
+    next(policies.get(id), &row(wrong, opened))
+}
+
+fn blocked(reason: &str) -> Next {
+    Next::Blocked(reason.to_owned())
+}
+
+#[test]
+fn nothing_is_open_at_first() {
+    let hints = section("progressive", 0, 0).expect("a section");
+    assert_eq!(hints.caption, "Hints");
+    assert_eq!(hints.open, Vec::<String>::new());
+    let locked = blocked("Hint 1 unlocks after 2 more wrong checks");
+    assert_eq!(hints.next, Some(locked));
+}
+
+#[test]
+fn only_opened_hints_are_there() {
+    let challenge = challenge().expect("the challenge");
+    let hints = section("always", 0, 2).expect("a section");
+    assert_eq!(hints.caption, "Hint 2 of 3");
+    assert_eq!(hints.open, challenge.hints[..2]);
+    assert_eq!(hints.next, Some(Next::Show("Show hint 3".to_owned())));
+}
+
+#[test]
+fn with_every_hint_open_there_is_no_next() {
+    let hints = section("progressive", 4, 3).expect("a section");
+    assert_eq!(hints.caption, "Hint 3 of 3");
+    assert_eq!(hints.open.len(), 3);
+    assert_eq!(hints.next, None);
+}
+
+#[test]
+fn off_has_no_section_even_with_hints_open() {
+    assert_eq!(section("off", 4, 3), None);
+}
+
+#[test]
+fn the_next_hint_unlocks_shows_or_says_why_not() {
+    assert_eq!(
+        step("progressive", 1, 0),
+        blocked("Hint 1 unlocks after 1 more wrong check")
+    );
+    assert_eq!(
+        step("progressive", 2, 0),
+        Next::Show("Show hint 1".to_owned())
+    );
+    assert_eq!(step("always", 0, 3), blocked(ALL_OPEN));
+    assert_eq!(step("off", 9, 0), blocked(OFF));
+}
+
+/// Shows hints but never unlocks one.
+struct Never;
+
+impl HintPolicy for Never {
+    fn id(&self) -> &'static str {
+        "never"
+    }
+
+    fn label(&self) -> &'static str {
+        "Never"
+    }
+
+    fn shows_hints(&self) -> bool {
+        true
+    }
+
+    fn unlocked(&self, _: u32) -> usize {
+        0
+    }
+}
+
+#[test]
+fn a_hint_wrong_checks_cant_unlock_is_just_locked() {
+    assert_eq!(next(&Never, &row(0, 0)), blocked("Hint 1 is locked"));
+}
+
+#[test]
+fn every_policy_has_its_own_number() {
+    let policies = HintPolicyRegistry::standard();
+    for policy in policies.policies() {
+        let number = policy_number(policy.id());
+        assert!(number.is_some(), "{} has no number", policy.id());
+        assert_eq!(policy_id(number), policy.id());
+    }
+    assert_eq!(
+        ["progressive", "always", "off"].map(policy_number),
+        [Some(0), Some(1), Some(2)]
+    );
+}
+
+#[test]
+fn an_unknown_policy_has_no_number_and_an_unknown_number_is_progressive() {
+    assert_eq!(policy_number("nope"), None);
+    assert_eq!(policy_id(Some(9)), "progressive");
+    assert_eq!(policy_id(None), "progressive");
+}
```

Create `crates/app/tests/app/hints.rs`:
```diff
@@ -0,0 +1,186 @@
+//! Hints: wrong checks unlock them, only a click or a command opens them,
+//! and the hint policy is chosen by commands.
+
+use std::sync::Arc;
+
+use gpui_kit::{Action, Entity, TestAppContext, VisualTestContext, test::TestWindowExt};
+use quarry::{
+    model::hints::{ALL_OPEN, Hints, Next, OFF},
+    shell::actions::{HintsAlways, HintsOff, HintsProgressive, ShowNextHint},
+    tracks::Tracks,
+    views::{
+        inspector,
+        workspace::{HINTS_NEED_A_CHALLENGE, Saved, SavedTabs, Workspace},
+    },
+};
+use quarry_challenges::catalog::ChallengeId;
+use quarry_store::{
+    drafts::Forgetful,
+    progress::{Mark, ProgressRow, ProgressStore},
+    sqlite::SqliteStore,
+};
+
+use super::{
+    challenges::open_challenge,
+    check::check_first_spin,
+    support::{TODAY, drawn, install, open, open_saved, progress_in, settle},
+};
+
+const WRONG: &str = "SELECT title FROM albums";
+const SOLUTION: &str = "SELECT title, year FROM albums";
+
+fn first_spin() -> ChallengeId {
+    ChallengeId::new("vinyl-vault", "first-spin")
+}
+
+fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
+    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
+}
+
+/// The brief's hints section.
+fn section(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Hints> {
+    cx.update(|_, cx| workspace.read(cx).active_brief())?.hints
+}
+
+fn note(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
+    cx.update(|_, cx| workspace.read(cx).note().map(str::to_owned))
+}
+
+fn policy(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> &'static str {
+    cx.update(|_, cx| workspace.read(cx).hint_policy().id())
+}
+
+fn act(cx: &mut VisualTestContext, action: impl Action) {
+    cx.update(|window, cx| window.dispatch_action(Box::new(action), cx));
+    cx.run_until_parked();
+}
+
+#[gpui_kit::test]
+fn wrong_checks_unlock_hints_but_nothing_opens_unasked(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, WRONG);
+    assert!(drawn(cx, inspector::HINTS));
+    assert!(!drawn(cx, inspector::SHOW_HINT));
+    for _ in 0..5 {
+        check_first_spin(&workspace, cx, WRONG);
+    }
+    assert_eq!(row(&workspace, cx).hints, 0);
+    let hints = section(&workspace, cx).expect("a section");
+    assert_eq!(hints.open, Vec::<String>::new());
+    assert!(drawn(cx, inspector::SHOW_HINT));
+    cx.update(|window, cx| window.click(inspector::SHOW_HINT, cx));
+    let hints = section(&workspace, cx).expect("a section");
+    assert_eq!(hints.caption, "Hint 1 of 3");
+    assert_eq!(hints.open.len(), 1);
+}
+
+#[gpui_kit::test]
+fn the_command_opens_hints_in_turn_then_says_all_are_open(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    for opened in 1..=3 {
+        act(cx, ShowNextHint);
+        assert_eq!(row(&workspace, cx).hints, opened);
+        assert_eq!(note(&workspace, cx), None);
+    }
+    act(cx, ShowNextHint);
+    assert_eq!(row(&workspace, cx).hints, 3);
+    assert_eq!(note(&workspace, cx).as_deref(), Some(ALL_OPEN));
+    assert!(!drawn(cx, inspector::SHOW_HINT));
+}
+
+#[gpui_kit::test]
+fn the_command_says_why_no_hint_opens(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    act(cx, ShowNextHint);
+    assert_eq!(
+        note(&workspace, cx).as_deref(),
+        Some(HINTS_NEED_A_CHALLENGE)
+    );
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, ShowNextHint);
+    assert_eq!(
+        note(&workspace, cx).as_deref(),
+        Some("Hint 1 unlocks after 2 more wrong checks")
+    );
+    act(cx, HintsOff);
+    act(cx, ShowNextHint);
+    assert_eq!(note(&workspace, cx).as_deref(), Some(OFF));
+    assert_eq!(row(&workspace, cx).hints, 0);
+}
+
+#[gpui_kit::test]
+fn a_solve_with_a_hint_open_is_hinted(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    act(cx, ShowNextHint);
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert_eq!(row(&workspace, cx).mark, Mark::Hinted);
+}
+
+#[gpui_kit::test]
+fn off_hides_open_hints_and_another_policy_brings_them_back(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    act(cx, ShowNextHint);
+    act(cx, HintsOff);
+    assert_eq!(policy(&workspace, cx), "off");
+    assert!(!drawn(cx, inspector::HINTS));
+    act(cx, HintsProgressive);
+    assert_eq!(policy(&workspace, cx), "progressive");
+    let hints = section(&workspace, cx).expect("a section");
+    assert_eq!(hints.open.len(), 1);
+    let locked = "Hint 2 unlocks after 3 more wrong checks".to_owned();
+    assert_eq!(hints.next, Some(Next::Blocked(locked)));
+}
+
+#[gpui_kit::test]
+fn the_policy_and_open_hints_survive_a_restart(cx: &mut TestAppContext) {
+    install(cx);
+    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
+    let saved = |store: &Arc<SqliteStore>| Saved {
+        tabs: SavedTabs {
+            store: Arc::new(Forgetful),
+            problem: None,
+        },
+        progress: progress_in(store.clone(), TODAY),
+    };
+    let (workspace, cx) =
+        open_saved(cx, saved(&store), Tracks::embedded()).expect("the sample database opens");
+    assert_eq!(policy(&workspace, cx), "progressive");
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    act(cx, ShowNextHint);
+    assert!(settle(cx, |_, _| {
+        store
+            .load_progress()
+            .is_ok_and(|saved| saved.hint_policy == Some(1) && !saved.rows.is_empty())
+    }));
+    let (reopened, cx) =
+        open_saved(cx, saved(&store), Tracks::embedded()).expect("the sample database opens");
+    assert_eq!(policy(&reopened, cx), "always");
+    assert_eq!(row(&reopened, cx).hints, 1);
+}
+
+#[gpui_kit::test]
+fn hint_text_cant_be_selected_or_copied(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_challenge(&workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    act(cx, ShowNextHint);
+    let before = cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string());
+    assert!(drawn(cx, inspector::HINTS));
+    cx.update(|window, cx| window.click(inspector::HINTS, cx));
+    cx.simulate_keystrokes("cmd-a cmd-c");
+    let hint = section(&workspace, cx).expect("a section").open.remove(0);
+    let copied = cx
+        .update(|_, cx| cx.read_from_clipboard())
+        .and_then(|item| item.text())
+        .unwrap_or_default();
+    assert!(!copied.contains(&hint), "copied {copied:?}");
+    let after = cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string());
+    assert_eq!(after, before);
+}
```

Modify `crates/app/tests/app/main.rs`:
```diff
@@ -6,6 +6,7 @@ mod brief;
 mod challenges;
 mod check;
 mod copy;
+mod hints;
 mod palette;
 mod progress;
 mod runs;
```

Modify `crates/app/tests/shell.rs`:
```diff
@@ -3,8 +3,9 @@
 
 use std::{cell::Cell, path::Path, rc::Rc};
 
-use gpui_kit::{MenuItem, TestAppContext, px};
+use gpui_kit::{Menu, MenuItem, TestAppContext, px};
 use quarry::shell::{actions, store, window};
+use quarry_challenges::hints::HintPolicyRegistry;
 use quarry_store::drafts::Drafts;
 use quarry_ui_kit::{Aurora, Preference};
 
@@ -35,14 +36,21 @@ fn the_window_has_a_transparent_titlebar_and_the_default_size(cx: &mut TestAppCo
 }
 
 #[test]
-fn every_command_but_the_other_copy_formats_has_a_key_binding() {
+fn every_command_but_the_copy_formats_and_hints_has_a_key_binding() {
     let bound: Vec<&str> = actions::key_bindings()
         .iter()
         .map(|binding| binding.action().name())
         .collect();
-    let unbound = ["quarry::CopyCsv", "quarry::CopyJson"];
+    let unbound = [
+        "quarry::CopyCsv",
+        "quarry::CopyJson",
+        "quarry::ShowNextHint",
+        "quarry::HintsProgressive",
+        "quarry::HintsAlways",
+        "quarry::HintsOff",
+    ];
     let commands = actions::commands();
-    assert_eq!(commands.len(), 21);
+    assert_eq!(commands.len(), 25);
     for command in commands {
         let name = (command.action)().name();
         assert!(
@@ -52,35 +60,70 @@ fn every_command_but_the_other_copy_formats_has_a_key_binding() {
     }
 }
 
+/// Every item's name in `menus`, a submenu's after its menu's, and whether
+/// it is checked.
+fn menu_items(menus: &[Menu]) -> Vec<(String, bool)> {
+    menus
+        .iter()
+        .flat_map(|menu| &menu.items)
+        .flat_map(|item| match item {
+            MenuItem::Action { name, checked, .. } => vec![(name.to_string(), *checked)],
+            MenuItem::Submenu(menu) => menu_items(std::slice::from_ref(menu)),
+            _ => Vec::new(),
+        })
+        .collect()
+}
+
 #[test]
 fn the_menus_are_the_command_table_in_order() {
-    let menus = actions::menus();
+    let menus = actions::menus("progressive");
     let names: Vec<&str> = menus.iter().map(|menu| menu.name.as_ref()).collect();
     assert_eq!(names, ["Quarry", "File", "Edit", "Query", "View"]);
-    let items: Vec<String> = menus
-        .iter()
-        .flat_map(|menu| &menu.items)
-        .filter_map(|item| match item {
-            MenuItem::Action { name, .. } => Some(name.to_string()),
-            _ => None,
-        })
+    let items: Vec<String> = menu_items(&menus)
+        .into_iter()
+        .map(|(name, _)| name)
         .collect();
     let labels: Vec<&str> = actions::commands()
         .iter()
-        .map(|command| command.label)
+        .map(|command| command.label.trim_start_matches("Hints: "))
         .collect();
     assert_eq!(items, labels);
     assert_eq!(items[3..6], ["Copy as TSV", "Copy as CSV", "Copy as JSON"]);
-    assert_eq!(
-        items[6..11],
-        [
-            "Run Statement",
-            "Run All",
-            "Check Answer",
-            "Explain",
-            "Cancel"
-        ]
-    );
+    assert_eq!(items[6..8], ["Run Statement", "Run All"]);
+}
+
+#[test]
+fn the_current_hint_policy_is_checked_in_the_hints_submenu() {
+    let submenus = |policy| {
+        let menus = actions::menus(policy);
+        let items = menus.into_iter().flat_map(|menu| menu.items);
+        items
+            .filter_map(|item| match item {
+                MenuItem::Submenu(menu) => Some((menu.name.to_string(), menu_items(&[menu]))),
+                _ => None,
+            })
+            .collect::<Vec<_>>()
+    };
+    let off = submenus("off");
+    assert_eq!(off.len(), 1);
+    assert_eq!(off[0].0, "Hints");
+    let checked: Vec<bool> = off[0].1.iter().map(|(_, checked)| *checked).collect();
+    assert_eq!(checked, [false, false, true]);
+    assert!(submenus("progressive")[0].1[0].1);
+}
+
+#[test]
+fn every_hint_policy_has_a_command() {
+    let policies = HintPolicyRegistry::standard();
+    let known: Vec<(String, &str)> = policies
+        .policies()
+        .map(|policy| (format!("Hints: {}", policy.label()), policy.id()))
+        .collect();
+    let commands: Vec<(String, &str)> = actions::commands()
+        .iter()
+        .filter_map(|command| Some((command.label.to_owned(), command.hint_policy?)))
+        .collect();
+    assert_eq!(commands, known);
 }
 
 #[test]
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

Modify `crates/app/src/model/brief.rs`:
```diff
@@ -6,11 +6,15 @@
 use quarry_challenges::{
     catalog::Position,
     check::{CheckError, Expectation},
+    hints::HintPolicy,
     track::{Challenge, Track},
 };
 use quarry_store::progress::ProgressRow;
 
-use super::format;
+use super::{
+    format,
+    hints::{self, Hints},
+};
 
 /// What a right answer looks like, as far as it is known.
 #[derive(Debug, Clone, Default, PartialEq, Eq)]
@@ -45,18 +49,30 @@ pub struct Brief {
     pub order: &'static str,
     /// The concepts it practises.
     pub concepts: Vec<String>,
+    /// The hints section, unless hints are off.
+    pub hints: Option<Hints>,
     /// "Attempts: 2".
     pub attempts: String,
 }
 
+/// What decides the help a challenge shows.
+#[derive(Clone, Copy)]
+pub struct Help<'a> {
+    /// What unlocks hints.
+    pub policy: &'a dyn HintPolicy,
+    /// The challenge's progress.
+    pub row: &'a ProgressRow,
+}
+
 /// The brief for `challenge`, challenge `position` of `track`.
 pub fn brief(
     track: &Track,
     challenge: &Challenge,
     position: Position,
     expected: &Expected,
-    row: &ProgressRow,
+    help: &Help<'_>,
 ) -> Brief {
+    let Help { policy, row } = *help;
     Brief {
         place: format!(
             "{} · Challenge {} of {}",
@@ -71,6 +87,7 @@ pub fn brief(
             "Any order"
         },
         concepts: challenge.concepts.clone(),
+        hints: hints::hints(policy, challenge, row),
         attempts: format!("Attempts: {}", row.checks),
     }
 }
```

Create `crates/app/src/model/hints.rs`:
```diff
@@ -0,0 +1,97 @@
+//! The brief's hints section: the hints already open, and what it takes to
+//! open the next one. It never holds a hint that isn't open.
+
+use quarry_challenges::{
+    hints::{HintPolicy, HintState, hint_states},
+    track::{Challenge, HINT_COUNT},
+};
+use quarry_store::progress::ProgressRow;
+
+/// Why a hint can't open when the policy shows none.
+pub const OFF: &str = "Hints are off";
+/// Why a hint can't open when none is left.
+pub const ALL_OPEN: &str = "All hints are open";
+
+/// What can be done about the next hint.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Next {
+    /// It can be opened by the button this labels, such as "Show hint 1".
+    Show(String),
+    /// Why it can't be opened.
+    Blocked(String),
+}
+
+/// The hints section of the brief.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Hints {
+    /// "Hints", or "Hint 1 of 3" once one is open.
+    pub caption: String,
+    /// The open hints, first to last.
+    pub open: Vec<String>,
+    /// What can be done about the next hint, while one is left.
+    pub next: Option<Next>,
+}
+
+/// The hints section for `challenge` with progress `row`, unless `policy`
+/// shows no hints.
+pub fn hints(policy: &dyn HintPolicy, challenge: &Challenge, row: &ProgressRow) -> Option<Hints> {
+    let opened = usize::from(row.hints);
+    policy.shows_hints().then(|| Hints {
+        caption: caption(opened),
+        open: challenge.hints.iter().take(opened).cloned().collect(),
+        next: (opened < HINT_COUNT).then(|| next(policy, row)),
+    })
+}
+
+/// What can be done about the next hint after `row`'s open ones.
+pub fn next(policy: &dyn HintPolicy, row: &ProgressRow) -> Next {
+    if !policy.shows_hints() {
+        return Next::Blocked(OFF.to_owned());
+    }
+    let opened = usize::from(row.hints);
+    let number = opened + 1;
+    match hint_states(policy, row.wrong, opened).get(opened) {
+        None | Some(HintState::Open) => Next::Blocked(ALL_OPEN.to_owned()),
+        Some(HintState::Available) => Next::Show(format!("Show hint {number}")),
+        Some(HintState::Locked { more_wrong }) => Next::Blocked(locked(number, *more_wrong)),
+    }
+}
+
+/// "Hint 1 unlocks after 2 more wrong checks".
+fn locked(number: usize, more_wrong: Option<u32>) -> String {
+    match more_wrong {
+        Some(1) => format!("Hint {number} unlocks after 1 more wrong check"),
+        Some(more) => format!("Hint {number} unlocks after {more} more wrong checks"),
+        None => format!("Hint {number} is locked"),
+    }
+}
+
+fn caption(opened: usize) -> String {
+    if opened == 0 {
+        "Hints".to_owned()
+    } else {
+        format!("Hint {opened} of {HINT_COUNT}")
+    }
+}
+
+/// Each policy's number in the store.
+const POLICY_NUMBERS: [(i64, &str); 3] = [(0, "progressive"), (1, "always"), (2, "off")];
+
+/// The number that stores the policy with id `id`, if it has one.
+pub fn policy_number(id: &str) -> Option<i64> {
+    let mut numbers = POLICY_NUMBERS.iter();
+    numbers
+        .find(|(_, known)| *known == id)
+        .map(|(number, _)| *number)
+}
+
+/// The id of the policy stored as `number`; Progressive when there is none.
+pub fn policy_id(number: Option<i64>) -> &'static str {
+    POLICY_NUMBERS
+        .iter()
+        .find(|(known, _)| Some(*known) == number)
+        .map_or(POLICY_NUMBERS[0].1, |(_, id)| *id)
+}
+
+#[cfg(test)]
+mod tests;
```

Modify `crates/app/src/model/mod.rs`:
```diff
@@ -8,6 +8,7 @@ pub mod closed_tabs;
 pub mod copy;
 pub mod drain;
 pub mod format;
+pub mod hints;
 pub mod messages;
 pub mod palette;
 pub mod plan_tree;
```

Modify `crates/app/src/shell/actions.rs`:
```diff
@@ -23,6 +23,14 @@ actions!(
         PreviousChallenge,
         /// Opens the challenge after the active one.
         NextChallenge,
+        /// Opens the active challenge's next hint.
+        ShowNextHint,
+        /// Unlocks hints as wrong checks add up.
+        HintsProgressive,
+        /// Unlocks every hint from the start.
+        HintsAlways,
+        /// Shows no hints.
+        HintsOff,
         /// Opens a new query tab.
         NewTab,
         /// Closes the active query tab.
@@ -109,33 +117,53 @@ pub struct Command {
     pub action: fn() -> Box<dyn Action>,
     /// The menu the command is in.
     pub menu: &'static str,
+    /// The id of the hint policy it chooses, if it chooses one. Those
+    /// commands share a submenu of their menu, with the current one checked.
+    pub hint_policy: Option<&'static str>,
 }
 
-/// Every command, menu by menu, in menu order.
-pub fn commands() -> Vec<Command> {
-    let command = |label, action, menu| Command {
+/// The submenu of the hint policies. Their labels start with it, so the
+/// palette's read on their own.
+pub const HINTS_MENU: &str = "Hints";
+
+/// The command that chooses the hint policy with id `id`.
+fn hint_policy(label: &'static str, id: &'static str, action: fn() -> Box<dyn Action>) -> Command {
+    Command {
+        label,
+        action,
+        menu: "Query",
+        hint_policy: Some(id),
+    }
+}
+
+/// A command without a hint policy.
+fn command(label: &'static str, action: fn() -> Box<dyn Action>, menu: &'static str) -> Command {
+    Command {
         label,
         action,
         menu,
-    };
-    vec![
+        hint_policy: None,
+    }
+}
+
+/// Every command, menu by menu, in menu order.
+pub fn commands() -> Vec<Command> {
+    let mut commands = vec![
         command("Quit Quarry", || Box::new(Quit), APP_MENU),
         command("New Tab", || Box::new(NewTab), "File"),
         command("Close Tab", || Box::new(CloseTab), "File"),
         command("Copy as TSV", || Box::new(CopyTsv), "Edit"),
         command("Copy as CSV", || Box::new(CopyCsv), "Edit"),
         command("Copy as JSON", || Box::new(CopyJson), "Edit"),
-        command("Run Statement", || Box::new(RunStatement), "Query"),
-        command("Run All", || Box::new(RunAll), "Query"),
-        command("Check Answer", || Box::new(CheckAnswer), "Query"),
-        command("Explain", || Box::new(Explain), "Query"),
-        command("Cancel", || Box::new(CancelRun), "Query"),
-        command(
-            "Previous Challenge",
-            || Box::new(PreviousChallenge),
-            "Query",
-        ),
-        command("Next Challenge", || Box::new(NextChallenge), "Query"),
+    ];
+    commands.extend(query_commands());
+    commands.extend(view_commands());
+    commands
+}
+
+/// The View menu's commands.
+fn view_commands() -> Vec<Command> {
+    vec![
         command("Open Palette", || Box::new(OpenPalette), "View"),
         command("Next Tab", || Box::new(NextTab), "View"),
         command("Previous Tab", || Box::new(PreviousTab), "View"),
@@ -147,8 +175,31 @@ pub fn commands() -> Vec<Command> {
     ]
 }
 
-/// The macOS menu bar, made from [`commands`].
-pub fn menus() -> Vec<Menu> {
+/// The Query menu's commands: runs, checks, challenges and hints.
+fn query_commands() -> Vec<Command> {
+    let query = |label, action| command(label, action, "Query");
+    vec![
+        query("Run Statement", || Box::new(RunStatement)),
+        query("Run All", || Box::new(RunAll)),
+        query("Check Answer", || Box::new(CheckAnswer)),
+        query("Explain", || Box::new(Explain)),
+        query("Cancel", || Box::new(CancelRun)),
+        query("Previous Challenge", || Box::new(PreviousChallenge)),
+        query("Next Challenge", || Box::new(NextChallenge)),
+        query("Show Next Hint", || Box::new(ShowNextHint)),
+        hint_policy("Hints: Progressive", "progressive", || {
+            Box::new(HintsProgressive)
+        }),
+        hint_policy("Hints: Always Available", "always", || {
+            Box::new(HintsAlways)
+        }),
+        hint_policy("Hints: Off", "off", || Box::new(HintsOff)),
+    ]
+}
+
+/// The macOS menu bar, made from [`commands`], with the hint policy
+/// `policy` checked.
+pub fn menus(policy: &str) -> Vec<Menu> {
     let commands = commands();
     let mut names: Vec<&str> = Vec::new();
     for command in &commands {
@@ -158,19 +209,33 @@ pub fn menus() -> Vec<Menu> {
     }
     names
         .into_iter()
-        .map(|name| {
-            let items = commands.iter().filter(|command| command.menu == name);
-            Menu::new(name).items(items.map(menu_item))
-        })
+        .map(|name| menu(name, &commands, policy))
         .collect()
 }
 
-fn menu_item(command: &Command) -> MenuItem {
+/// Menu `name`: its commands, then its hint policies in a submenu.
+fn menu(name: &'static str, commands: &[Command], policy: &str) -> Menu {
+    let (policies, plain): (Vec<&Command>, Vec<&Command>) = commands
+        .iter()
+        .filter(|command| command.menu == name)
+        .partition(|command| command.hint_policy.is_some());
+    let submenu = (!policies.is_empty()).then(|| {
+        let items = policies.into_iter().map(|item| menu_item(item, policy));
+        MenuItem::submenu(Menu::new(HINTS_MENU).items(items))
+    });
+    let items = plain.into_iter().map(|item| menu_item(item, policy));
+    Menu::new(name).items(items.chain(submenu))
+}
+
+/// `command`'s menu item, checked when it chooses the policy `policy`.
+fn menu_item(command: &Command, policy: &str) -> MenuItem {
+    let prefix = format!("{HINTS_MENU}: ");
+    let name = command.label.strip_prefix(&prefix);
     MenuItem::Action {
-        name: command.label.into(),
+        name: name.unwrap_or(command.label).into(),
         action: (command.action)(),
         os_action: None,
-        checked: false,
+        checked: command.hint_policy == Some(policy),
         disabled: false,
     }
 }
@@ -178,6 +243,6 @@ fn menu_item(command: &Command) -> MenuItem {
 /// Registers the bindings, the menu bar and the app-wide actions.
 pub fn install(cx: &mut App) {
     cx.bind_keys(key_bindings());
-    cx.set_menus(menus());
+    cx.set_menus(menus("progressive"));
     cx.on_action(|_: &Quit, cx| cx.quit());
 }
```

Modify `crates/app/src/views/inspector/brief.rs`:
```diff
@@ -15,7 +15,7 @@ use quarry_ui_kit::{
     tokens::{space, text},
 };
 
-use super::{BRIEF, InspectorView};
+use super::{BRIEF, InspectorView, hints};
 use crate::{model::brief::Brief, views::workspace::Workspace};
 
 /// The id of the brief's title.
@@ -38,11 +38,9 @@ impl InspectorView for BriefView {
     }
 
     fn render(&self, workspace: &Workspace, cx: &Context<Workspace>) -> AnyElement {
-        let colors = Aurora::colors(cx);
         let root = div()
             .id(BRIEF)
             .size_full()
-            .overflow_y_scroll()
             .flex()
             .flex_col()
             .gap(px(space::MD))
@@ -50,15 +48,31 @@ impl InspectorView for BriefView {
         let Some(brief) = workspace.active_brief() else {
             return root.test_support().into_any_element();
         };
-        root.child(story(&brief, &colors))
-            .child(expected(&brief, &colors))
-            .child(concepts(&brief))
+        root.child(body(&brief, cx))
             .child(footer(&brief, workspace, cx))
             .test_support()
             .into_any_element()
     }
 }
 
+/// Everything above the footer, which scrolls when it doesn't fit.
+fn body(brief: &Brief, cx: &Context<Workspace>) -> AnyElement {
+    let colors = Aurora::colors(cx);
+    div()
+        .id("brief-body")
+        .flex_1()
+        .min_h_0()
+        .overflow_y_scroll()
+        .flex()
+        .flex_col()
+        .gap(px(space::MD))
+        .child(story(brief, &colors))
+        .child(expected(brief, &colors))
+        .child(concepts(brief))
+        .children(brief.hints.as_ref().map(|hints| hints::section(hints, cx)))
+        .into_any_element()
+}
+
 /// The place, the title and the prompt.
 fn story(brief: &Brief, colors: &Colors) -> AnyElement {
     div()
@@ -125,7 +139,6 @@ fn footer(brief: &Brief, workspace: &Workspace, cx: &Context<Workspace>) -> AnyE
         workspace.open_next_challenge(window, cx);
     });
     div()
-        .mt_auto()
         .flex()
         .items_center()
         .justify_between()
@@ -174,7 +187,7 @@ fn step(
 }
 
 /// A small upper-case section label.
-fn caption(label: String, colors: &Colors) -> AnyElement {
+pub(super) fn caption(label: String, colors: &Colors) -> AnyElement {
     div()
         .text_size(px(text::CAPTION))
         .text_color(colors.get(Role::TextMuted))
```

Create `crates/app/src/views/inspector/hints.rs`:
```diff
@@ -0,0 +1,109 @@
+//! The brief's hints section. Its text is plain, so it can't be selected,
+//! copied or dragged into the editor.
+
+use gpui_kit::{
+    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, TestSupportExt,
+    div, px,
+};
+use quarry_challenges::track::HINT_COUNT;
+use quarry_ui_kit::{
+    Aurora, Role,
+    components::button::Button,
+    palette::Colors,
+    tokens::{MONO_FONT, radius, space, text},
+};
+
+use super::brief::caption;
+use crate::{
+    model::hints::{Hints, Next},
+    views::workspace::Workspace,
+};
+
+/// The id of the hints section.
+pub const HINTS: &str = "brief-hints";
+/// The id of the Show hint button.
+pub const SHOW_HINT: &str = "brief-show-hint";
+
+/// The size of a hint's dot.
+const DOT: f32 = 6.0;
+/// The opacity of a dot whose hint isn't open.
+const CLOSED: f32 = 0.3;
+
+/// The dots, the open hints and the next step.
+pub(super) fn section(hints: &Hints, cx: &Context<Workspace>) -> AnyElement {
+    let colors = Aurora::colors(cx);
+    let cards = hints
+        .open
+        .iter()
+        .enumerate()
+        .map(|(index, hint)| card(hint, is_code(index), &colors));
+    div()
+        .id(HINTS)
+        .flex()
+        .flex_col()
+        .gap(px(space::SM))
+        .child(caption(hints.caption.clone(), &colors))
+        .child(dots(hints.open.len(), &colors))
+        .children(cards)
+        .children(hints.next.as_ref().map(|next| step(next, cx)))
+        .test_support()
+        .into_any_element()
+}
+
+/// Whether hint `index` is the skeleton, the last one.
+fn is_code(index: usize) -> bool {
+    index + 1 == HINT_COUNT
+}
+
+/// One dot per hint, amber for the open ones.
+fn dots(open: usize, colors: &Colors) -> AnyElement {
+    let dot = |index: usize| {
+        let color = if index < open {
+            colors.get(Role::Warning)
+        } else {
+            colors.get(Role::TextMuted).opacity(CLOSED)
+        };
+        div().size(px(DOT)).rounded(px(radius::PILL)).bg(color)
+    };
+    div()
+        .flex()
+        .gap(px(space::XS))
+        .children((0..HINT_COUNT).map(dot))
+        .into_any_element()
+}
+
+/// `content` on a quiet card, in the code font when it is code.
+pub(super) fn card(content: &str, code: bool, colors: &Colors) -> AnyElement {
+    let card = div()
+        .p(px(space::SM))
+        .rounded(px(radius::SM))
+        .border_1()
+        .border_color(colors.get(Role::Border))
+        .text_color(colors.get(Role::TextSecondary))
+        .child(content.to_owned());
+    if code {
+        return card
+            .font_family(MONO_FONT)
+            .text_size(px(text::SMALL))
+            .into_any_element();
+    }
+    card.into_any_element()
+}
+
+/// The Show hint button, or why the next hint is locked.
+fn step(next: &Next, cx: &Context<Workspace>) -> AnyElement {
+    match next {
+        Next::Show(label) => div()
+            .flex()
+            .child(
+                Button::new(SHOW_HINT, label.clone())
+                    .on_click(cx.listener(Workspace::click_next_hint)),
+            )
+            .into_any_element(),
+        Next::Blocked(reason) => div()
+            .text_size(px(text::SMALL))
+            .text_color(Aurora::colors(cx).get(Role::TextMuted))
+            .child(reason.clone())
+            .into_any_element(),
+    }
+}
```

Modify `crates/app/src/views/inspector/mod.rs`:
```diff
@@ -6,8 +6,12 @@
 
 mod brief;
 mod empty;
+mod hints;
 
-pub use self::brief::{NEXT, PREV, TITLE};
+pub use self::{
+    brief::{NEXT, PREV, TITLE},
+    hints::{HINTS, SHOW_HINT},
+};
 
 use gpui_kit::{AnyElement, Context};
 
```

Modify `crates/app/src/views/workspace/challenges.rs`:
```diff
@@ -8,6 +8,7 @@ use gpui_kit::{AppContext, Context, Window};
 use quarry_challenges::{
     catalog::{ChallengeId, Neighbours},
     check::{self, CheckError, Verdict},
+    hints::HintPolicyRegistry,
     track::Challenge,
 };
 use quarry_engine::session::Session;
@@ -20,7 +21,8 @@ use super::{
 };
 use crate::{
     model::{
-        brief::{self, Brief, Expected},
+        brief::{self, Brief, Expected, Help},
+        hints,
         progress::Progress,
         tabs::TabId,
         verdict::Solve,
@@ -40,6 +42,8 @@ pub(super) struct Challenges {
     sandboxes: BTreeMap<TabId, Sandbox>,
     pub(super) progress: Progress,
     pub(super) keeper: ProgressKeeper,
+    pub(super) policies: HintPolicyRegistry,
+    pub(super) policy: &'static str,
 }
 
 impl Challenges {
@@ -57,6 +61,8 @@ impl Challenges {
         Self {
             tracks,
             sandboxes: BTreeMap::new(),
+            policies: HintPolicyRegistry::standard(),
+            policy: hints::policy_id(progress.hint_policy),
             progress: Progress::new(progress),
             keeper,
         }
@@ -279,7 +285,11 @@ impl Workspace {
         let position = tracks.catalog().position(id)?;
         let expected = tracks.expected(id);
         let row = self.challenges.progress.of(id);
-        Some(brief::brief(track, challenge, position, &expected, &row))
+        let help = Help {
+            policy: self.hint_policy(),
+            row: &row,
+        };
+        Some(brief::brief(track, challenge, position, &expected, &help))
     }
 
     /// The challenges before and after the active one; none outside a
```

Create `crates/app/src/views/workspace/hints.rs`:
```diff
@@ -0,0 +1,81 @@
+//! Hints in challenge tabs: which policy unlocks them, and opening the next
+//! one.
+
+use gpui_kit::{ClickEvent, Context, Window};
+use quarry_challenges::hints::HintPolicy;
+
+use super::{Workspace, progress::Save};
+use crate::{
+    model::hints::{self, Next},
+    shell::actions::{self, HintsAlways, HintsOff, HintsProgressive, ShowNextHint},
+};
+
+/// What a hint command says in a tab that isn't a challenge tab.
+pub const HINTS_NEED_A_CHALLENGE: &str = "Hints work in challenge tabs";
+
+impl Workspace {
+    /// The policy that unlocks hints.
+    pub fn hint_policy(&self) -> &dyn HintPolicy {
+        self.challenges.policies.get(self.challenges.policy)
+    }
+
+    /// Opens the active challenge's next hint, or says in the status bar
+    /// why it can't.
+    pub fn open_next_hint(&mut self, cx: &mut Context<Self>) {
+        let Some(id) = self.active_challenge().cloned() else {
+            self.show_note(HINTS_NEED_A_CHALLENGE.to_owned(), cx);
+            return;
+        };
+        let row = self.challenges.progress.of(&id);
+        if let Next::Blocked(reason) = hints::next(self.hint_policy(), &row) {
+            self.show_note(reason, cx);
+            return;
+        }
+        if let Some(change) = self.challenges.progress.open_hint(&id) {
+            self.keep(change, cx);
+        }
+        cx.notify();
+    }
+
+    /// Chooses the hint policy with id `id`, saves it and checks its menu
+    /// item.
+    fn choose_hint_policy(&mut self, id: &'static str, cx: &mut Context<Self>) {
+        self.challenges.policy = id;
+        if let Some(number) = hints::policy_number(id) {
+            self.save_progress(Save::Policy(number), cx);
+        }
+        cx.set_menus(actions::menus(id));
+        cx.notify();
+    }
+
+    /// Opens the next hint, for the brief's button.
+    pub fn click_next_hint(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
+        self.open_next_hint(cx);
+    }
+
+    pub(super) fn show_next_hint(
+        &mut self,
+        _: &ShowNextHint,
+        _: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.open_next_hint(cx);
+    }
+
+    pub(super) fn hints_progressive(
+        &mut self,
+        _: &HintsProgressive,
+        _: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.choose_hint_policy("progressive", cx);
+    }
+
+    pub(super) fn hints_always(&mut self, _: &HintsAlways, _: &mut Window, cx: &mut Context<Self>) {
+        self.choose_hint_policy("always", cx);
+    }
+
+    pub(super) fn hints_off(&mut self, _: &HintsOff, _: &mut Window, cx: &mut Context<Self>) {
+        self.choose_hint_policy("off", cx);
+    }
+}
```

Modify `crates/app/src/views/workspace/layout.rs`:
```diff
@@ -3,8 +3,8 @@
 use std::time::Instant;
 
 use gpui_kit::{
-    AnyElement, BoxShadow, Context, InteractiveElement, IntoElement, ParentElement, Render,
-    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
+    AnyElement, BoxShadow, Context, Div, InteractiveElement, IntoElement, ParentElement, Render,
+    SharedString, Stateful, StatefulInteractiveElement, Styled, TestSupportExt, Window,
     component::tooltip::Tooltip, div, point, prelude::FluentBuilder, px,
 };
 use quarry_ui_kit::{
@@ -37,9 +37,6 @@ impl Render for Workspace {
             .on_action(cx.listener(Self::run_statement))
             .on_action(cx.listener(Self::run_all))
             .on_action(cx.listener(Self::explain))
-            .on_action(cx.listener(Self::check_answer))
-            .on_action(cx.listener(Self::previous_challenge))
-            .on_action(cx.listener(Self::next_challenge))
             .on_action(cx.listener(Self::cancel))
             .on_action(cx.listener(Self::new_tab))
             .on_action(cx.listener(Self::close_tab))
@@ -54,6 +51,7 @@ impl Render for Workspace {
             .on_action(cx.listener(Self::copy_csv))
             .on_action(cx.listener(Self::copy_json))
             .on_action(cx.listener(Self::open_palette))
+            .map(|root| Self::challenge_actions(root, cx))
             .size_full()
             .relative()
             .flex()
@@ -89,6 +87,17 @@ const GLOW_BLUR: f32 = 64.0;
 const GLOW_STRENGTH: f32 = 0.6;
 
 impl Workspace {
+    /// `root`, handling the challenge commands.
+    fn challenge_actions(root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
+        root.on_action(cx.listener(Self::check_answer))
+            .on_action(cx.listener(Self::previous_challenge))
+            .on_action(cx.listener(Self::next_challenge))
+            .on_action(cx.listener(Self::show_next_hint))
+            .on_action(cx.listener(Self::hints_progressive))
+            .on_action(cx.listener(Self::hints_always))
+            .on_action(cx.listener(Self::hints_off))
+    }
+
     /// The pulse still running at `now`; a finished one is cleared. While
     /// it or the theme's cross-fade runs, the window keeps drawing frames.
     fn animate(&mut self, now: Instant, window: &mut Window, cx: &Context<Self>) -> Option<Pulse> {
```

Modify `crates/app/src/views/workspace/mod.rs`:
```diff
@@ -9,6 +9,7 @@
 mod challenges;
 mod copy;
 mod drafts;
+mod hints;
 mod layout;
 mod palette;
 mod progress;
@@ -36,6 +37,7 @@ pub use self::{
     challenges::NOT_A_CHALLENGE,
     copy::NOTE_TIME,
     drafts::{AUTOSAVE, SavedTabs, save_in_order},
+    hints::HINTS_NEED_A_CHALLENGE,
     progress::{Save, SaveQueue, SavedProgress},
     tab_strip::tab_element_id,
 };
@@ -52,7 +54,7 @@ use crate::{
         statements::RunOutput,
         tabs::{Tab, TabId, TabList},
     },
-    shell::actions::{CycleTheme, FocusEditor, FocusSidebar, ToggleInspector, ToggleSidebar},
+    shell::actions::{self, CycleTheme, FocusEditor, FocusSidebar, ToggleInspector, ToggleSidebar},
     tracks::Tracks,
 };
 
@@ -153,12 +155,19 @@ impl Workspace {
             shown_palette: WeakEntity::new_invalid(),
             _quit: Self::save_on_quit(cx),
         };
-        workspace.add_views(&drafts, window, cx);
-        workspace.read_schema(cx);
-        Self::save_on_close(window.window_handle().window_id(), cx);
+        workspace.start(&drafts, window, cx);
         workspace
     }
 
+    /// Opens the saved tabs, reads the schema, checks the hint policy's menu
+    /// item, and saves when the window closes.
+    fn start(&mut self, drafts: &Drafts, window: &mut Window, cx: &mut Context<Self>) {
+        self.add_views(drafts, window, cx);
+        self.read_schema(cx);
+        cx.set_menus(actions::menus(self.challenges.policy));
+        Self::save_on_close(window.window_handle().window_id(), cx);
+    }
+
     /// Saves the tabs when the app quits, for as long as the subscription
     /// lives.
     fn save_on_quit(cx: &mut Context<Self>) -> Subscription {
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 598 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/app/src/model/brief.rs crates/app/src/model/brief/tests.rs crates/app/src/model/hints.rs crates/app/src/model/hints/tests.rs crates/app/src/model/mod.rs crates/app/src/shell/actions.rs crates/app/src/views/inspector/brief.rs crates/app/src/views/inspector/hints.rs crates/app/src/views/inspector/mod.rs crates/app/src/views/workspace/challenges.rs crates/app/src/views/workspace/hints.rs crates/app/src/views/workspace/layout.rs crates/app/src/views/workspace/mod.rs crates/app/tests/app/hints.rs crates/app/tests/app/main.rs crates/app/tests/shell.rs
git commit -m "feat(app): hints in the brief, hint policy commands and Show Next Hint"
```

---

### Task 7: App: Reveal Solution and Start Over Clean

Reveal asks first, with the focus on Cancel. Start over ends the round, stops a running check and replaces the text in one undo step.

**Files:**
- Modify: `crates/app/src/model/brief.rs`
- Modify: `crates/app/src/model/brief/tests.rs`
- Modify: `crates/app/src/model/hints.rs`
- Modify: `crates/app/src/model/hints/tests.rs`
- Modify: `crates/app/src/shell/actions.rs`
- Modify: `crates/app/src/views/inspector/brief.rs`
- Modify: `crates/app/src/views/inspector/hints.rs`
- Modify: `crates/app/src/views/inspector/mod.rs`
- Modify: `crates/app/src/views/query_tab/check.rs`
- Modify: `crates/app/src/views/workspace/challenges.rs`
- Modify: `crates/app/src/views/workspace/layout.rs`
- Modify: `crates/app/src/views/workspace/mod.rs`
- Create: `crates/app/src/views/workspace/reveal.rs`
- Modify: `crates/app/tests/app/main.rs`
- Create: `crates/app/tests/app/reveal.rs`
- Modify: `crates/app/tests/shell.rs`

**Interfaces:**
- Consumes: Task 3's `reveal`, `start_over` and `can_start_over`; Task 6's `Hints` and `HINTS_NEED_A_CHALLENGE`.
- Produces: `model::hints::{reveal_blocked, reveal_body, OPEN_ALL_FIRST, ALREADY_REVEALED}`; `Hints::{can_reveal, solution}`; `Brief::start_over`; actions `RevealSolution` and `StartOverClean`; `workspace::{NOTHING_TO_START_OVER, REVEAL_CONFIRM, REVEAL_CANCEL}`; `inspector::{REVEAL, SOLUTION, START_OVER}`; `QueryTab::start_over`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/app/src/model/brief/tests.rs`:
```diff
@@ -4,7 +4,7 @@ use quarry_challenges::{
     hints::HintPolicyRegistry,
     track::{Challenge, Track},
 };
-use quarry_store::progress::ProgressRow;
+use quarry_store::progress::{Mark, ProgressRow};
 
 use super::{Brief, Expected, Help, brief};
 
@@ -78,6 +78,7 @@ fn the_brief_places_and_tells_the_challenge() {
             order: "Any order",
             concepts: vec!["SELECT".to_owned(), "columns".to_owned()],
             hints: None,
+            start_over: false,
             attempts: "Attempts: 2".to_owned(),
         }
     );
@@ -119,3 +120,29 @@ fn a_result_becomes_ready_or_unavailable() {
         Expected::Unavailable
     );
 }
+
+#[test]
+fn a_challenge_solved_with_help_can_start_over_even_with_hints_off() {
+    let policies = HintPolicyRegistry::standard();
+    let start_over = |mark| {
+        let row = ProgressRow {
+            mark,
+            ..ProgressRow::default()
+        };
+        let help = Help {
+            policy: policies.get("off"),
+            row: &row,
+        };
+        let position = Position { index: 2, of: 5 };
+        brief(
+            &track(),
+            &challenge(true),
+            position,
+            &Expected::Pending,
+            &help,
+        )
+        .start_over
+    };
+    let marks = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
+    assert_eq!(marks.map(start_over), [false, true, true, false]);
+}
```

Modify `crates/app/src/model/hints/tests.rs`:
```diff
@@ -3,9 +3,12 @@ use quarry_challenges::{
     hints::{HintPolicy, HintPolicyRegistry},
     track::Challenge,
 };
-use quarry_store::progress::ProgressRow;
+use quarry_store::progress::{Mark, ProgressRow};
 
-use super::{ALL_OPEN, Hints, Next, OFF, hints, next, policy_id, policy_number};
+use super::{
+    ALL_OPEN, ALREADY_REVEALED, Hints, Next, OFF, OPEN_ALL_FIRST, hints, next, policy_id,
+    policy_number, reveal_blocked, reveal_body,
+};
 
 fn challenge() -> Option<Challenge> {
     let (catalog, _) = Catalog::embedded();
@@ -129,3 +132,54 @@ fn an_unknown_policy_has_no_number_and_an_unknown_number_is_progressive() {
     assert_eq!(policy_id(Some(9)), "progressive");
     assert_eq!(policy_id(None), "progressive");
 }
+
+/// Why the solution can't be revealed under policy `id`.
+fn blocked_reveal(id: &str, opened: u8, revealed: bool) -> Option<&'static str> {
+    let policies = HintPolicyRegistry::standard();
+    let row = ProgressRow {
+        revealed,
+        ..row(9, opened)
+    };
+    reveal_blocked(policies.get(id), &row)
+}
+
+#[test]
+fn the_solution_may_be_revealed_once_every_hint_is_open() {
+    assert_eq!(
+        blocked_reveal("progressive", 2, false),
+        Some(OPEN_ALL_FIRST)
+    );
+    assert_eq!(blocked_reveal("progressive", 3, false), None);
+    assert_eq!(blocked_reveal("always", 3, false), None);
+    assert_eq!(blocked_reveal("always", 3, true), Some(ALREADY_REVEALED));
+    assert_eq!(blocked_reveal("off", 3, false), Some(OFF));
+    assert_eq!(blocked_reveal("off", 3, true), Some(OFF));
+}
+
+#[test]
+fn the_section_offers_the_reveal_and_holds_the_solution_only_once_revealed() {
+    let policies = HintPolicyRegistry::standard();
+    let challenge = challenge().expect("the challenge");
+    let of = |opened, revealed| {
+        let row = ProgressRow {
+            revealed,
+            ..row(0, opened)
+        };
+        let hints = hints(policies.get("always"), &challenge, &row).expect("a section");
+        (hints.can_reveal, hints.solution)
+    };
+    assert_eq!(of(2, false), (false, None));
+    assert_eq!(of(3, false), (true, None));
+    assert_eq!(of(3, true), (false, Some(challenge.solution.clone())));
+}
+
+#[test]
+fn the_dialog_says_what_a_reveal_does_to_the_mark() {
+    assert_eq!(
+        reveal_body(Mark::Unsolved),
+        "This solve will be marked as revealed. You can start over clean afterwards."
+    );
+    for mark in [Mark::Revealed, Mark::Hinted, Mark::Clean] {
+        assert_eq!(reveal_body(mark), "Your solved mark won't change.");
+    }
+}
```

Modify `crates/app/tests/app/main.rs`:
```diff
@@ -9,6 +9,7 @@ mod copy;
 mod hints;
 mod palette;
 mod progress;
+mod reveal;
 mod runs;
 mod support;
 mod tabs;
```

Create `crates/app/tests/app/reveal.rs`:
```diff
@@ -0,0 +1,332 @@
+//! Revealing the solution, after a confirmation, and starting over clean.
+
+use std::sync::Arc;
+
+use gpui_kit::{
+    Action, Entity, TestAppContext, VisualTestContext, component::WindowExt, test::TestWindowExt,
+};
+use quarry::{
+    model::{
+        hints::{ALREADY_REVEALED, OFF, OPEN_ALL_FIRST},
+        verdict::CheckState,
+    },
+    shell::actions::{
+        CheckAnswer, HintsAlways, HintsOff, RevealSolution, ShowNextHint, StartOverClean,
+    },
+    tracks::Tracks,
+    views::{
+        inspector,
+        workspace::{
+            HINTS_NEED_A_CHALLENGE, NOTHING_TO_START_OVER, REVEAL_CANCEL, REVEAL_CONFIRM, Saved,
+            SavedTabs, Workspace,
+        },
+    },
+};
+use quarry_challenges::catalog::ChallengeId;
+use quarry_store::{
+    drafts::Forgetful,
+    progress::{Mark, ProgressRow, ProgressStore},
+    sqlite::SqliteStore,
+};
+
+use super::{
+    challenges::open_challenge,
+    check::check_first_spin,
+    support::{TODAY, drawn, install, open, open_saved, progress_in, settle, write},
+};
+
+const SOLUTION: &str = "SELECT title, year FROM albums;";
+const SKELETON: &str = "SELECT ___, ___\nFROM ___;";
+
+fn first_spin() -> ChallengeId {
+    ChallengeId::new("vinyl-vault", "first-spin")
+}
+
+fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
+    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
+}
+
+fn note(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
+    cx.update(|_, cx| workspace.read(cx).note().map(str::to_owned))
+}
+
+fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
+    cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string())
+}
+
+fn check_state(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> CheckState {
+    cx.update(|_, cx| {
+        let tab = workspace.read(cx).active_tab().read(cx);
+        tab.check_state().clone()
+    })
+}
+
+/// The solution the brief shows.
+fn shown(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
+    let brief = cx.update(|_, cx| workspace.read(cx).active_brief())?;
+    brief.hints?.solution
+}
+
+fn act(cx: &mut VisualTestContext, action: impl Action) {
+    cx.update(|window, cx| window.dispatch_action(Box::new(action), cx));
+    cx.run_until_parked();
+}
+
+/// Waits until the dialog has closed and focus is back where it was.
+fn closed(cx: &mut VisualTestContext) -> bool {
+    settle(cx, |window, cx| {
+        !window.has_active_dialog(cx) && window.focused(cx).is_some()
+    })
+}
+
+/// Opens First spin, with every hint open.
+fn open_hints(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
+    open_challenge(workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    for _ in 0..3 {
+        act(cx, ShowNextHint);
+    }
+}
+
+/// Opens every hint, then the dialog with the brief's button.
+fn open_dialog(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
+    open_hints(workspace, cx);
+    assert!(drawn(cx, inspector::REVEAL));
+    cx.update(|window, cx| window.click(inspector::REVEAL, cx));
+    cx.run_until_parked();
+    assert!(cx.update(WindowExt::has_active_dialog));
+    assert!(drawn(cx, REVEAL_CONFIRM));
+}
+
+#[gpui_kit::test]
+fn reveal_asks_first_then_shows_the_solution(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_dialog(&workspace, cx);
+    assert!(!row(&workspace, cx).revealed);
+    assert_eq!(shown(&workspace, cx), None);
+    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
+    assert!(closed(cx));
+    assert!(row(&workspace, cx).revealed);
+    assert_eq!(shown(&workspace, cx).as_deref(), Some(SOLUTION));
+    assert_eq!(text(&workspace, cx), SKELETON);
+    assert!(!drawn(cx, inspector::REVEAL));
+    assert!(drawn(cx, inspector::SOLUTION));
+}
+
+#[gpui_kit::test]
+fn neither_return_escape_nor_cancel_reveals(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_dialog(&workspace, cx);
+    cx.simulate_keystrokes("enter");
+    assert!(closed(cx));
+    for escape in [true, false] {
+        act(cx, RevealSolution);
+        assert!(cx.update(WindowExt::has_active_dialog));
+        assert!(drawn(cx, REVEAL_CANCEL));
+        if escape {
+            cx.simulate_keystrokes("escape");
+        } else {
+            cx.update(|window, cx| window.click(REVEAL_CANCEL, cx));
+        }
+        assert!(closed(cx));
+    }
+    assert!(!row(&workspace, cx).revealed);
+    assert_eq!(shown(&workspace, cx), None);
+    assert_eq!(text(&workspace, cx), SKELETON);
+}
+
+#[gpui_kit::test]
+fn the_cancel_button_has_the_focus(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_dialog(&workspace, cx);
+    let focused = cx.update(|window, _| {
+        let find = |id| window.try_find(id).and_then(|found| found.focused());
+        (find(REVEAL_CANCEL), find(REVEAL_CONFIRM))
+    });
+    assert_eq!(focused, (Some(true), Some(false)));
+}
+
+#[gpui_kit::test]
+fn the_keyboard_can_reach_reveal(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_dialog(&workspace, cx);
+    cx.simulate_keystrokes("tab");
+    assert!(drawn(cx, REVEAL_CONFIRM));
+    let focused = cx.update(|window, _| {
+        let found = window.try_find(REVEAL_CONFIRM)?;
+        found.focused()
+    });
+    assert_eq!(focused, Some(true));
+    cx.simulate_keystrokes("enter");
+    assert!(closed(cx));
+    assert!(row(&workspace, cx).revealed);
+}
+
+#[gpui_kit::test]
+fn the_reveal_command_says_why_it_cant(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    let refused = |cx: &mut VisualTestContext| {
+        act(cx, RevealSolution);
+        assert!(!cx.update(WindowExt::has_active_dialog));
+        note(&workspace, cx)
+    };
+    assert_eq!(refused(cx).as_deref(), Some(HINTS_NEED_A_CHALLENGE));
+    open_challenge(&workspace, cx, &first_spin());
+    assert_eq!(refused(cx).as_deref(), Some(OPEN_ALL_FIRST));
+    act(cx, HintsOff);
+    assert_eq!(refused(cx).as_deref(), Some(OFF));
+    open_dialog(&workspace, cx);
+    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
+    assert!(closed(cx));
+    assert_eq!(refused(cx).as_deref(), Some(ALREADY_REVEALED));
+}
+
+/// Reveals First spin's solution, then solves it.
+fn solve_revealed(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
+    open_dialog(workspace, cx);
+    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
+    assert!(closed(cx));
+    check_first_spin(workspace, cx, SOLUTION);
+}
+
+#[gpui_kit::test]
+fn starting_over_ends_the_round_but_keeps_the_mark(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    solve_revealed(&workspace, cx);
+    assert_eq!(row(&workspace, cx).mark, Mark::Revealed);
+    assert!(drawn(cx, inspector::START_OVER));
+    cx.update(|window, cx| window.click(inspector::START_OVER, cx));
+    let over = row(&workspace, cx);
+    assert_eq!((over.hints, over.wrong, over.revealed), (0, 0, false));
+    assert_eq!((over.checks, over.mark), (1, Mark::Revealed));
+    assert_eq!(check_state(&workspace, cx), CheckState::Idle);
+    assert_eq!(text(&workspace, cx), SKELETON);
+}
+
+#[gpui_kit::test]
+fn a_solve_without_help_after_starting_over_is_clean(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    solve_revealed(&workspace, cx);
+    act(cx, StartOverClean);
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
+    assert!(!drawn(cx, inspector::START_OVER));
+}
+
+/// Solves First spin with one hint open, so it can start over.
+fn solve_hinted(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
+    open_challenge(workspace, cx, &first_spin());
+    act(cx, HintsAlways);
+    act(cx, ShowNextHint);
+    check_first_spin(workspace, cx, SOLUTION);
+}
+
+#[gpui_kit::test]
+fn undo_brings_back_the_text_start_over_replaced(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    solve_hinted(&workspace, cx);
+    act(cx, StartOverClean);
+    assert_eq!(text(&workspace, cx), SKELETON);
+    cx.update(|window, cx| {
+        let editor = workspace.read(cx).editor(cx);
+        editor.update(cx, |state, cx| state.focus(window, cx));
+    });
+    cx.simulate_keystrokes("cmd-z");
+    assert_eq!(text(&workspace, cx), SOLUTION);
+    assert_eq!(row(&workspace, cx).hints, 0);
+    assert_eq!(row(&workspace, cx).mark, Mark::Hinted);
+}
+
+#[gpui_kit::test]
+fn start_over_stops_a_running_check_so_it_counts_nothing(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    solve_hinted(&workspace, cx);
+    cx.update(|window, cx| window.dispatch_action(Box::new(CheckAnswer), cx));
+    assert_eq!(check_state(&workspace, cx), CheckState::Checking);
+    let stop = cx.update(|_, cx| {
+        let tab = workspace.read(cx).active_tab().read(cx);
+        tab.check_stop().clone()
+    });
+    assert!(!stop.is_stopped());
+    cx.update(|window, cx| window.dispatch_action(Box::new(StartOverClean), cx));
+    assert!(settle(cx, |_, _| true));
+    assert!(stop.is_stopped());
+    let after = row(&workspace, cx);
+    assert_eq!((after.checks, after.mark), (1, Mark::Hinted));
+    assert_eq!(check_state(&workspace, cx), CheckState::Idle);
+}
+
+#[gpui_kit::test]
+fn start_over_needs_an_assisted_solve(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    let refused = |cx: &mut VisualTestContext| {
+        let before = text(&workspace, cx);
+        act(cx, StartOverClean);
+        assert_eq!(text(&workspace, cx), before);
+        note(&workspace, cx)
+    };
+    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
+    open_challenge(&workspace, cx, &first_spin());
+    write(&workspace, cx, "SELECT 1");
+    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
+    check_first_spin(&workspace, cx, SOLUTION);
+    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
+}
+
+#[gpui_kit::test]
+fn under_off_start_over_stays_and_the_solution_hides(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    solve_revealed(&workspace, cx);
+    act(cx, HintsOff);
+    assert!(!drawn(cx, inspector::SOLUTION));
+    assert!(drawn(cx, inspector::START_OVER));
+    act(cx, HintsAlways);
+    assert!(drawn(cx, inspector::SOLUTION));
+}
+
+#[gpui_kit::test]
+fn a_reveal_and_a_start_over_are_saved(cx: &mut TestAppContext) {
+    install(cx);
+    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
+    let saved = Saved {
+        tabs: SavedTabs {
+            store: Arc::new(Forgetful),
+            problem: None,
+        },
+        progress: progress_in(store.clone(), TODAY),
+    };
+    let (workspace, cx) =
+        open_saved(cx, saved, Tracks::embedded()).expect("the sample database opens");
+    let stored = |cx: &mut VisualTestContext, done: fn(&ProgressRow) -> bool| {
+        settle(cx, |_, _| {
+            let rows = store.load_progress().map(|saved| saved.rows);
+            rows.is_ok_and(|rows| rows.iter().any(done))
+        })
+    };
+    open_dialog(&workspace, cx);
+    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
+    assert!(closed(cx));
+    assert!(stored(cx, |row| row.revealed));
+    check_first_spin(&workspace, cx, SOLUTION);
+    act(cx, StartOverClean);
+    assert!(stored(cx, |row| {
+        !row.revealed && row.hints == 0 && row.mark == Mark::Revealed
+    }));
+}
+
+#[gpui_kit::test]
+fn the_revealed_solution_cant_be_selected_or_copied(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    open_dialog(&workspace, cx);
+    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
+    assert!(closed(cx));
+    assert!(drawn(cx, inspector::SOLUTION));
+    cx.update(|window, cx| window.click(inspector::SOLUTION, cx));
+    cx.simulate_keystrokes("cmd-a cmd-c");
+    let copied = cx
+        .update(|_, cx| cx.read_from_clipboard())
+        .and_then(|item| item.text())
+        .unwrap_or_default();
+    assert!(!copied.contains("title, year"), "copied {copied:?}");
+    assert_eq!(text(&workspace, cx), SKELETON);
+}
```

Modify `crates/app/tests/shell.rs`:
```diff
@@ -45,12 +45,14 @@ fn every_command_but_the_copy_formats_and_hints_has_a_key_binding() {
         "quarry::CopyCsv",
         "quarry::CopyJson",
         "quarry::ShowNextHint",
+        "quarry::RevealSolution",
+        "quarry::StartOverClean",
         "quarry::HintsProgressive",
         "quarry::HintsAlways",
         "quarry::HintsOff",
     ];
     let commands = actions::commands();
-    assert_eq!(commands.len(), 25);
+    assert_eq!(commands.len(), 27);
     for command in commands {
         let name = (command.action)().name();
         assert!(
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

Modify `crates/app/src/model/brief.rs`:
```diff
@@ -14,6 +14,7 @@ use quarry_store::progress::ProgressRow;
 use super::{
     format,
     hints::{self, Hints},
+    progress,
 };
 
 /// What a right answer looks like, as far as it is known.
@@ -51,6 +52,8 @@ pub struct Brief {
     pub concepts: Vec<String>,
     /// The hints section, unless hints are off.
     pub hints: Option<Hints>,
+    /// Whether it can start over clean.
+    pub start_over: bool,
     /// "Attempts: 2".
     pub attempts: String,
 }
@@ -88,6 +91,7 @@ pub fn brief(
         },
         concepts: challenge.concepts.clone(),
         hints: hints::hints(policy, challenge, row),
+        start_over: progress::can_start_over(row.mark),
         attempts: format!("Attempts: {}", row.checks),
     }
 }
```

Modify `crates/app/src/model/hints.rs`:
```diff
@@ -2,15 +2,19 @@
 //! open the next one. It never holds a hint that isn't open.
 
 use quarry_challenges::{
-    hints::{HintPolicy, HintState, hint_states},
+    hints::{HintPolicy, HintState, can_reveal, hint_states},
     track::{Challenge, HINT_COUNT},
 };
-use quarry_store::progress::ProgressRow;
+use quarry_store::progress::{Mark, ProgressRow};
 
 /// Why a hint can't open when the policy shows none.
 pub const OFF: &str = "Hints are off";
 /// Why a hint can't open when none is left.
 pub const ALL_OPEN: &str = "All hints are open";
+/// Why the solution can't be revealed while a hint is left.
+pub const OPEN_ALL_FIRST: &str = "Open all three hints first";
+/// Why the solution can't be revealed again.
+pub const ALREADY_REVEALED: &str = "The solution is already revealed";
 
 /// What can be done about the next hint.
 #[derive(Debug, Clone, PartialEq, Eq)]
@@ -30,6 +34,10 @@ pub struct Hints {
     pub open: Vec<String>,
     /// What can be done about the next hint, while one is left.
     pub next: Option<Next>,
+    /// Whether the solution can be revealed.
+    pub can_reveal: bool,
+    /// The solution, once revealed.
+    pub solution: Option<String>,
 }
 
 /// The hints section for `challenge` with progress `row`, unless `policy`
@@ -40,9 +48,33 @@ pub fn hints(policy: &dyn HintPolicy, challenge: &Challenge, row: &ProgressRow)
         caption: caption(opened),
         open: challenge.hints.iter().take(opened).cloned().collect(),
         next: (opened < HINT_COUNT).then(|| next(policy, row)),
+        can_reveal: reveal_blocked(policy, row).is_none(),
+        solution: row.revealed.then(|| challenge.solution.clone()),
     })
 }
 
+/// Why the solution can't be revealed, if it can't.
+pub fn reveal_blocked(policy: &dyn HintPolicy, row: &ProgressRow) -> Option<&'static str> {
+    if !policy.shows_hints() {
+        Some(OFF)
+    } else if row.revealed {
+        Some(ALREADY_REVEALED)
+    } else if can_reveal(policy, usize::from(row.hints)) {
+        None
+    } else {
+        Some(OPEN_ALL_FIRST)
+    }
+}
+
+/// What the dialog says a reveal does to a challenge marked `mark`.
+pub fn reveal_body(mark: Mark) -> &'static str {
+    if mark == Mark::Unsolved {
+        "This solve will be marked as revealed. You can start over clean afterwards."
+    } else {
+        "Your solved mark won't change."
+    }
+}
+
 /// What can be done about the next hint after `row`'s open ones.
 pub fn next(policy: &dyn HintPolicy, row: &ProgressRow) -> Next {
     if !policy.shows_hints() {
```

Modify `crates/app/src/shell/actions.rs`:
```diff
@@ -25,6 +25,10 @@ actions!(
         NextChallenge,
         /// Opens the active challenge's next hint.
         ShowNextHint,
+        /// Asks whether to reveal the active challenge's solution.
+        RevealSolution,
+        /// Starts the active challenge over, to solve it without help.
+        StartOverClean,
         /// Unlocks hints as wrong checks add up.
         HintsProgressive,
         /// Unlocks every hint from the start.
@@ -187,6 +191,8 @@ fn query_commands() -> Vec<Command> {
         query("Previous Challenge", || Box::new(PreviousChallenge)),
         query("Next Challenge", || Box::new(NextChallenge)),
         query("Show Next Hint", || Box::new(ShowNextHint)),
+        query("Reveal Solution…", || Box::new(RevealSolution)),
+        query("Start Over Clean", || Box::new(StartOverClean)),
         hint_policy("Hints: Progressive", "progressive", || {
             Box::new(HintsProgressive)
         }),
```

Modify `crates/app/src/views/inspector/brief.rs`:
```diff
@@ -18,6 +18,8 @@ use quarry_ui_kit::{
 use super::{BRIEF, InspectorView, hints};
 use crate::{model::brief::Brief, views::workspace::Workspace};
 
+/// The id of the Start over clean button.
+pub const START_OVER: &str = "brief-start-over";
 /// The id of the brief's title.
 pub const TITLE: &str = "brief-title";
 /// The id of the brief's Prev button.
@@ -70,6 +72,18 @@ fn body(brief: &Brief, cx: &Context<Workspace>) -> AnyElement {
         .child(expected(brief, &colors))
         .child(concepts(brief))
         .children(brief.hints.as_ref().map(|hints| hints::section(hints, cx)))
+        .children(brief.start_over.then(|| start_over(cx)))
+        .into_any_element()
+}
+
+/// The Start over clean button.
+fn start_over(cx: &Context<Workspace>) -> AnyElement {
+    div()
+        .flex()
+        .child(
+            Button::new(START_OVER, "Start over clean")
+                .on_click(cx.listener(Workspace::click_start_over)),
+        )
         .into_any_element()
 }
 
```

Modify `crates/app/src/views/inspector/hints.rs`:
```diff
@@ -23,6 +23,10 @@ use crate::{
 pub const HINTS: &str = "brief-hints";
 /// The id of the Show hint button.
 pub const SHOW_HINT: &str = "brief-show-hint";
+/// The id of the Reveal solution button.
+pub const REVEAL: &str = "brief-reveal";
+/// The id of the revealed solution.
+pub const SOLUTION: &str = "brief-solution";
 
 /// The size of a hint's dot.
 const DOT: f32 = 6.0;
@@ -46,6 +50,8 @@ pub(super) fn section(hints: &Hints, cx: &Context<Workspace>) -> AnyElement {
         .child(dots(hints.open.len(), &colors))
         .children(cards)
         .children(hints.next.as_ref().map(|next| step(next, cx)))
+        .children(hints.can_reveal.then(|| reveal(cx)))
+        .children(hints.solution.as_ref().map(|sql| solution(sql, &colors)))
         .test_support()
         .into_any_element()
 }
@@ -73,7 +79,7 @@ fn dots(open: usize, colors: &Colors) -> AnyElement {
 }
 
 /// `content` on a quiet card, in the code font when it is code.
-pub(super) fn card(content: &str, code: bool, colors: &Colors) -> AnyElement {
+fn card(content: &str, code: bool, colors: &Colors) -> AnyElement {
     let card = div()
         .p(px(space::SM))
         .rounded(px(radius::SM))
@@ -107,3 +113,26 @@ fn step(next: &Next, cx: &Context<Workspace>) -> AnyElement {
             .into_any_element(),
     }
 }
+
+/// The Reveal solution button.
+fn reveal(cx: &Context<Workspace>) -> AnyElement {
+    div()
+        .flex()
+        .child(
+            Button::new(REVEAL, "Reveal solution…").on_click(cx.listener(Workspace::click_reveal)),
+        )
+        .into_any_element()
+}
+
+/// The revealed solution.
+fn solution(sql: &str, colors: &Colors) -> AnyElement {
+    div()
+        .id(SOLUTION)
+        .flex()
+        .flex_col()
+        .gap(px(space::SM))
+        .child(caption("Solution".to_owned(), colors))
+        .child(card(sql, true, colors))
+        .test_support()
+        .into_any_element()
+}
```

Modify `crates/app/src/views/inspector/mod.rs`:
```diff
@@ -9,8 +9,8 @@ mod empty;
 mod hints;
 
 pub use self::{
-    brief::{NEXT, PREV, TITLE},
-    hints::{HINTS, SHOW_HINT},
+    brief::{NEXT, PREV, START_OVER, TITLE},
+    hints::{HINTS, REVEAL, SHOW_HINT, SOLUTION},
 };
 
 use gpui_kit::{AnyElement, Context};
```

Modify `crates/app/src/views/query_tab/check.rs`:
```diff
@@ -3,7 +3,7 @@
 
 use std::sync::Arc;
 
-use gpui_kit::{AppContext, Context};
+use gpui_kit::{AppContext, Context, Window};
 use quarry_challenges::{
     check,
     run::{LIMITS, Runner, Stop},
@@ -56,6 +56,18 @@ impl QueryTab {
         Runner::stoppable(LIMITS, self.check_stop.clone())
     }
 
+    /// Stops a running check, forgets the latest one, and replaces the
+    /// editor's text with `skeleton` in one undo step.
+    pub fn start_over(&mut self, skeleton: &str, window: &mut Window, cx: &mut Context<Self>) {
+        self.check_stop.stop();
+        self.checking = None;
+        self.check = CheckState::Idle;
+        self.editor.update(cx, |editor, cx| {
+            editor.replace_all(skeleton.to_owned(), window, cx);
+        });
+        cx.notify();
+    }
+
     /// Tells the feedback card about the challenge the latest check was
     /// for.
     pub fn set_solve(&mut self, solve: Solve, cx: &mut Context<Self>) {
```

Modify `crates/app/src/views/workspace/challenges.rs`:
```diff
@@ -177,7 +177,7 @@ impl Workspace {
     }
 
     /// The active challenge's track slug and challenge.
-    fn active_challenge_details(&self) -> Option<(String, Challenge)> {
+    pub(super) fn active_challenge_details(&self) -> Option<(String, Challenge)> {
         self.details(self.active_challenge()?)
     }
 
```

Modify `crates/app/src/views/workspace/layout.rs`:
```diff
@@ -93,6 +93,8 @@ impl Workspace {
             .on_action(cx.listener(Self::previous_challenge))
             .on_action(cx.listener(Self::next_challenge))
             .on_action(cx.listener(Self::show_next_hint))
+            .on_action(cx.listener(Self::reveal_solution))
+            .on_action(cx.listener(Self::start_over_clean))
             .on_action(cx.listener(Self::hints_progressive))
             .on_action(cx.listener(Self::hints_always))
             .on_action(cx.listener(Self::hints_off))
```

Modify `crates/app/src/views/workspace/mod.rs`:
```diff
@@ -13,6 +13,7 @@ mod hints;
 mod layout;
 mod palette;
 mod progress;
+mod reveal;
 mod runs;
 mod tab_strip;
 mod tabs;
@@ -39,6 +40,7 @@ pub use self::{
     drafts::{AUTOSAVE, SavedTabs, save_in_order},
     hints::HINTS_NEED_A_CHALLENGE,
     progress::{Save, SaveQueue, SavedProgress},
+    reveal::{NOTHING_TO_START_OVER, REVEAL_CANCEL, REVEAL_CONFIRM},
     tab_strip::tab_element_id,
 };
 use super::{
```

Create `crates/app/src/views/workspace/reveal.rs`:
```diff
@@ -0,0 +1,166 @@
+//! Revealing the active challenge's solution, after a confirmation, and
+//! starting a challenge over to solve it without help.
+
+use std::rc::Rc;
+
+use gpui_kit::{
+    App, ClickEvent, Context, FocusHandle, ParentElement, Window,
+    component::{WindowExt, button::Button, dialog::DialogFooter},
+    px,
+};
+use quarry_challenges::catalog::ChallengeId;
+
+use super::{HINTS_NEED_A_CHALLENGE, Workspace};
+use crate::{
+    model::hints,
+    shell::actions::{RevealSolution, StartOverClean},
+};
+
+/// What Start Over Clean says when the active challenge has no assisted
+/// solve.
+pub const NOTHING_TO_START_OVER: &str = "Nothing to start over";
+/// The id of the dialog's Reveal button.
+pub const REVEAL_CONFIRM: &str = "reveal-confirm";
+/// The id of the dialog's Cancel button.
+pub const REVEAL_CANCEL: &str = "reveal-cancel";
+
+/// The dialog's title.
+const TITLE: &str = "Reveal the solution?";
+/// The dialog's width.
+const WIDTH: f32 = 400.0;
+
+impl Workspace {
+    /// Asks whether to reveal the active challenge's solution, or says in
+    /// the status bar why it can't be.
+    pub fn ask_to_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(id) = self.active_challenge().cloned() else {
+            self.show_note(HINTS_NEED_A_CHALLENGE.to_owned(), cx);
+            return;
+        };
+        let row = self.challenges.progress.of(&id);
+        if let Some(reason) = hints::reveal_blocked(self.hint_policy(), &row) {
+            self.show_note(reason.to_owned(), cx);
+            return;
+        }
+        open_dialog(id, hints::reveal_body(row.mark), window, cx);
+    }
+
+    /// Reveals challenge `id`'s solution.
+    fn reveal(&mut self, id: &ChallengeId, cx: &mut Context<Self>) {
+        if let Some(change) = self.challenges.progress.reveal(id) {
+            self.keep(change, cx);
+        }
+        cx.notify();
+    }
+
+    /// Starts the active challenge over, or says in the status bar that
+    /// there is nothing to start over.
+    pub fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let id = self.active_challenge().cloned();
+        let change = id.and_then(|id| self.challenges.progress.start_over(&id));
+        let Some((change, (_, challenge))) = change.zip(self.active_challenge_details()) else {
+            self.show_note(NOTHING_TO_START_OVER.to_owned(), cx);
+            return;
+        };
+        self.keep(change, cx);
+        let tab = self.active_tab().clone();
+        tab.update(cx, |tab, cx| {
+            tab.start_over(&challenge.skeleton, window, cx);
+        });
+        cx.notify();
+    }
+
+    /// Asks to reveal, for the brief's button.
+    pub fn click_reveal(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
+        self.ask_to_reveal(window, cx);
+    }
+
+    /// Starts over, for the brief's button.
+    pub fn click_start_over(
+        &mut self,
+        _: &ClickEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.start_over(window, cx);
+    }
+
+    pub(super) fn reveal_solution(
+        &mut self,
+        _: &RevealSolution,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.ask_to_reveal(window, cx);
+    }
+
+    pub(super) fn start_over_clean(
+        &mut self,
+        _: &StartOverClean,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.start_over(window, cx);
+    }
+}
+
+/// Opens the dialog that reveals challenge `id`'s solution, saying `body`.
+/// Cancel has the focus. Return closes the dialog whichever button has it,
+/// so it reveals only from Reveal.
+fn open_dialog(
+    id: ChallengeId,
+    body: &'static str,
+    window: &mut Window,
+    cx: &mut Context<Workspace>,
+) {
+    let [confirm, cancel] = [cx.focus_handle(), cx.focus_handle()];
+    let shown = cancel.clone();
+    let workspace = cx.weak_entity();
+    let reveal: Reveal = Rc::new(move |cx| {
+        let _ = workspace.update(cx, |workspace, cx| workspace.reveal(&id, cx));
+    });
+    window.open_dialog(cx, move |dialog, _, _| {
+        let on_return = Rc::clone(&reveal);
+        let focused = confirm.clone();
+        dialog
+            .w(px(WIDTH))
+            .centered()
+            .close_button(false)
+            .title(TITLE)
+            .child(body)
+            .footer(
+                DialogFooter::new()
+                    .child(confirm_button(Rc::clone(&reveal), &confirm))
+                    .child(cancel_button(&cancel)),
+            )
+            .on_ok(move |_, window, cx| {
+                if focused.is_focused(window) {
+                    on_return(cx);
+                }
+                true
+            })
+    });
+    window.focus(&shown, cx);
+}
+
+/// Reveals the solution the dialog asks about.
+type Reveal = Rc<dyn Fn(&mut App)>;
+
+/// The Reveal button: closes the dialog and reveals.
+fn confirm_button(reveal: Reveal, focus: &FocusHandle) -> Button {
+    Button::new(REVEAL_CONFIRM)
+        .label("Reveal")
+        .track_focus(focus)
+        .on_click(move |_, window, cx| {
+            window.close_dialog(cx);
+            reveal(cx);
+        })
+}
+
+/// The Cancel button.
+fn cancel_button(focus: &FocusHandle) -> Button {
+    Button::new(REVEAL_CANCEL)
+        .label("Cancel")
+        .track_focus(focus)
+        .on_click(|_, window, cx| window.close_dialog(cx))
+}
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 615 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/app/src/model/brief.rs crates/app/src/model/brief/tests.rs crates/app/src/model/hints.rs crates/app/src/model/hints/tests.rs crates/app/src/shell/actions.rs crates/app/src/views/inspector/brief.rs crates/app/src/views/inspector/hints.rs crates/app/src/views/inspector/mod.rs crates/app/src/views/query_tab/check.rs crates/app/src/views/workspace/challenges.rs crates/app/src/views/workspace/layout.rs crates/app/src/views/workspace/mod.rs crates/app/src/views/workspace/reveal.rs crates/app/tests/app/main.rs crates/app/tests/app/reveal.rs crates/app/tests/shell.rs
git commit -m "feat(app): Reveal Solution and Start Over Clean"
```

---

### Task 8: App: track progress in the brief, on the solved card and in the palette

The track's segments in the brief and on the card, "N of M solved", the streak line, the glow on a first solve, and how each challenge was solved in its palette row.

**Files:**
- Modify: `crates/app/src/model/brief.rs`
- Modify: `crates/app/src/model/brief/tests.rs`
- Modify: `crates/app/src/model/mod.rs`
- Create: `crates/app/src/model/standing.rs`
- Create: `crates/app/src/model/standing/tests.rs`
- Modify: `crates/app/src/model/verdict.rs`
- Modify: `crates/app/src/model/verdict/tests.rs`
- Modify: `crates/app/src/views/inspector/brief.rs`
- Modify: `crates/app/src/views/inspector/mod.rs`
- Modify: `crates/app/src/views/mod.rs`
- Modify: `crates/app/src/views/palette/challenges.rs`
- Modify: `crates/app/src/views/query_tab/check.rs`
- Modify: `crates/app/src/views/query_tab/mod.rs`
- Modify: `crates/app/src/views/results/check.rs`
- Create: `crates/app/src/views/segments.rs`
- Modify: `crates/app/src/views/workspace/challenges.rs`
- Modify: `crates/app/tests/app/brief.rs`
- Modify: `crates/app/tests/app/check.rs`
- Modify: `crates/app/tests/app/palette.rs`

**Interfaces:**
- Consumes: Task 3's `Progress::marks` and `streak`; Task 5's `Segments`; Task 6's `Help`.
- Produces: `model::standing::{Standing, Segment, standing, detail}`; `Help::marks`; `Brief::standing`; `Solve::{standing, streak}`; `Card::{standing, streak}`; `Footer::text`; `QueryTab::{set_solve(Solve, Option<Pulse>), glow}`; `inspector::SEGMENTS` and `results::check::SEGMENTS`.

- [ ] **Step 1: Write the failing tests**

Modify `crates/app/src/model/brief/tests.rs`:
```diff
@@ -7,6 +7,7 @@ use quarry_challenges::{
 use quarry_store::progress::{Mark, ProgressRow};
 
 use super::{Brief, Expected, Help, brief};
+use crate::model::standing::Standing;
 
 fn track() -> Track {
     Track {
@@ -58,6 +59,7 @@ fn of(expected: &Expected, ordered: bool, checks: u32) -> Brief {
         &Help {
             policy: policies.get("off"),
             row: &row,
+            marks: &[],
         },
     )
 }
@@ -77,6 +79,10 @@ fn the_brief_places_and_tells_the_challenge() {
             ],
             order: "Any order",
             concepts: vec!["SELECT".to_owned(), "columns".to_owned()],
+            standing: Standing {
+                segments: Vec::new(),
+                current: 1,
+            },
             hints: None,
             start_over: false,
             attempts: "Attempts: 2".to_owned(),
@@ -132,6 +138,7 @@ fn a_challenge_solved_with_help_can_start_over_even_with_hints_off() {
         let help = Help {
             policy: policies.get("off"),
             row: &row,
+            marks: &[],
         };
         let position = Position { index: 2, of: 5 };
         brief(
```

Create `crates/app/src/model/standing/tests.rs`:
```diff
@@ -0,0 +1,66 @@
+use quarry_challenges::catalog::Catalog;
+use quarry_store::progress::Mark;
+
+use super::{Standing, detail, standing};
+
+fn vinyl(marks: &[Mark], current: usize) -> Option<Standing> {
+    let (catalog, _) = Catalog::embedded();
+    let track = catalog.track("vinyl-vault")?;
+    Some(standing(track, marks, current))
+}
+
+const MARKS: [Mark; 5] = [
+    Mark::Clean,
+    Mark::Unsolved,
+    Mark::Hinted,
+    Mark::Revealed,
+    Mark::Unsolved,
+];
+
+#[test]
+fn every_challenge_has_a_segment_that_says_how_it_was_solved() {
+    let standing = vinyl(&MARKS, 1).expect("the track");
+    let tooltips: Vec<&str> = standing
+        .segments
+        .iter()
+        .map(|segment| segment.tooltip.as_str())
+        .collect();
+    assert_eq!(
+        tooltips,
+        [
+            "First spin: solved",
+            "Crate digging: not solved yet",
+            "New arrivals: solved with hints",
+            "Every genre: solved, revealed",
+            "Unknown origins: not solved yet",
+        ]
+    );
+    let marks: Vec<Mark> = standing.segments.iter().map(|s| s.mark).collect();
+    assert_eq!(marks, MARKS);
+    assert_eq!(standing.current, 1);
+}
+
+#[test]
+fn assisted_solves_count_as_solved() {
+    let solved = |marks: &[Mark]| vinyl(marks, 0).map(|standing| standing.solved());
+    assert_eq!(solved(&MARKS).as_deref(), Some("3 of 5 solved"));
+    let none = solved(&[Mark::Unsolved; 5]);
+    assert_eq!(none.as_deref(), Some("0 of 5 solved"));
+}
+
+#[test]
+fn the_palette_tells_the_place_and_how_it_was_solved() {
+    assert_eq!(
+        detail("Vinyl Vault", 2, 5, Mark::Unsolved),
+        "Vinyl Vault · 2 of 5"
+    );
+    let ends = [Mark::Clean, Mark::Hinted, Mark::Revealed].map(|mark| detail("T", 1, 1, mark));
+    assert_eq!(
+        ends,
+        [
+            "T · 1 of 1 · solved",
+            "T · 1 of 1 · solved with hints",
+            "T · 1 of 1 · solved, revealed"
+        ]
+    );
+}
```

Modify `crates/app/src/model/verdict/tests.rs`:
```diff
@@ -5,6 +5,7 @@ use quarry_challenges::{
 use quarry_engine::error::EngineError;
 
 use super::{Card, CheckState, Footer, Line, Mark, Solve, Tone, card};
+use crate::model::standing::{Segment, Standing};
 
 fn outcome(rule: &'static str, status: RuleStatus) -> RuleOutcome {
     RuleOutcome { rule, status }
@@ -15,6 +16,19 @@ fn solve(next: Option<&str>) -> Solve {
         title: "First spin".to_owned(),
         attempt: 3,
         next: next.map(str::to_owned),
+        standing: standing(),
+        streak: None,
+    }
+}
+
+/// One challenge, solved.
+fn standing() -> Standing {
+    Standing {
+        segments: vec![Segment {
+            mark: quarry_store::progress::Mark::Clean,
+            tooltip: "First spin: solved".to_owned(),
+        }],
+        current: 0,
     }
 }
 
@@ -57,6 +71,8 @@ fn a_solve_names_the_challenge_the_attempt_and_whats_next() {
             headline: "First spin: solved".to_owned(),
             subline: Some("Attempt 3".to_owned()),
             lines: Vec::new(),
+            standing: Some(standing()),
+            streak: None,
             footer: Some(Footer::Next("Crate digging".to_owned())),
         }
     );
@@ -265,3 +281,37 @@ fn a_failed_copy_gives_the_engine_error() {
     assert_eq!(copy.subline.as_deref(), Some("Query cancelled."));
     assert!(copy.lines.is_empty());
 }
+
+#[test]
+fn only_a_solve_shows_the_standing() {
+    assert_eq!(graded(Vec::new()).standing, Some(standing()));
+    let wrong = graded(vec![outcome(
+        "columns",
+        RuleStatus::Failed(CheckFailure::Order { row: 0 }),
+    )]);
+    assert_eq!((wrong.standing, wrong.streak), (None, None));
+    assert_eq!(errored(CheckError::TimedOut).standing, None);
+}
+
+#[test]
+fn the_streak_shows_when_the_solve_extended_it() {
+    let solve = Solve {
+        streak: Some(4),
+        ..solve(None)
+    };
+    let solved = card(&Ok(Verdict::of(Grading::new(Vec::new()))), &solve);
+    assert_eq!(solved.streak.as_deref(), Some("4-day streak"));
+}
+
+#[test]
+fn the_footer_says_how_many_are_solved_and_whats_next() {
+    let next = Footer::Next("Crate digging".to_owned());
+    assert_eq!(
+        next.text(&standing()),
+        "1 of 1 solved. Next up: Crate digging"
+    );
+    assert_eq!(
+        Footer::Last.text(&standing()),
+        "1 of 1 solved. Last challenge"
+    );
+}
```

Modify `crates/app/tests/app/brief.rs`:
```diff
@@ -197,3 +197,16 @@ fn next_does_nothing_in_a_plain_tab(cx: &mut TestAppContext) {
     assert_eq!(active(&workspace, cx), None);
     assert_eq!(tab_count(&workspace, cx), 1);
 }
+
+#[gpui_kit::test]
+fn the_brief_shows_the_tracks_segments(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    let standing = cx
+        .update(|_, cx| workspace.read(cx).active_brief())
+        .expect("a brief")
+        .standing;
+    assert_eq!((standing.current, standing.segments.len()), (0, 5));
+    assert_eq!(standing.segments[0].tooltip, "First spin: solved");
+    assert!(drawn(cx, inspector::SEGMENTS));
+}
```

Modify `crates/app/tests/app/check.rs`:
```diff
@@ -250,4 +250,66 @@ fn reduced_motion_solves_without_a_pulse(cx: &mut TestAppContext) {
     assert!(!pulsed(&workspace, cx));
     let card = card(&workspace, cx).expect("a card");
     assert_eq!(card.headline, "First spin: solved");
+    assert!(!glows(&workspace, cx));
+}
+
+/// The active tab's card's "N of M solved" and streak.
+fn standing(
+    workspace: &Entity<Workspace>,
+    cx: &mut VisualTestContext,
+) -> Option<(String, Option<String>)> {
+    let card = card(workspace, cx)?;
+    Some((card.standing?.solved(), card.streak))
+}
+
+/// Whether the active tab's card has a glowing segment.
+fn glows(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
+    cx.update(|_, cx| {
+        let tab = workspace.read(cx).active_tab().read(cx);
+        tab.glow().is_some()
+    })
+}
+
+#[gpui_kit::test]
+fn a_first_solve_shows_the_track_the_streak_and_a_glow(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, "SELECT title FROM albums");
+    assert_eq!(standing(&workspace, cx), None);
+    assert!(!glows(&workspace, cx));
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    let first = ("1 of 5 solved".to_owned(), Some("1-day streak".to_owned()));
+    assert_eq!(standing(&workspace, cx), Some(first));
+    assert!(glows(&workspace, cx));
+    assert!(drawn(cx, results::check::SEGMENTS));
+}
+
+#[gpui_kit::test]
+fn solving_again_neither_glows_nor_tells_the_streak(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    let again = ("1 of 5 solved".to_owned(), None);
+    assert_eq!(standing(&workspace, cx), Some(again));
+    assert!(!glows(&workspace, cx));
+}
+
+#[gpui_kit::test]
+fn a_second_challenge_solved_today_leaves_the_streak_unsaid(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    let next = ChallengeId::new("vinyl-vault", "crate-digging");
+    open_challenge(&workspace, cx, &next);
+    write(
+        &workspace,
+        cx,
+        "SELECT title, year FROM albums WHERE year < 1975",
+    );
+    cx.simulate_keystrokes("cmd-shift-enter");
+    assert!(settle(cx, |_, cx| {
+        let tab = workspace.read(cx).active_tab().read(cx);
+        matches!(tab.check_state(), CheckState::Done(_))
+    }));
+    let second = ("2 of 5 solved".to_owned(), None);
+    assert_eq!(standing(&workspace, cx), Some(second));
+    assert!(glows(&workspace, cx));
 }
```

Modify `crates/app/tests/app/palette.rs`:
```diff
@@ -7,7 +7,10 @@ use quarry::{
     views::{palette::dialog::PaletteGroup, workspace::Workspace},
 };
 
-use super::support::{drawn, open, phase, settle};
+use super::{
+    check::check_first_spin,
+    support::{drawn, open, phase, settle},
+};
 
 /// Whether the editor of the active tab has focus.
 fn editor_focused(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
@@ -234,3 +237,24 @@ fn picking_a_challenge_opens_it(cx: &mut TestAppContext) {
     assert_eq!(opened.as_deref(), Some("vinyl-vault/crate-digging"));
     assert!(editor_focused(&workspace, cx));
 }
+
+#[gpui_kit::test]
+fn a_solved_challenge_is_marked_in_its_row(cx: &mut TestAppContext) {
+    let (workspace, cx) = open(cx).expect("the sample database opens");
+    check_first_spin(&workspace, cx, "SELECT title, year FROM albums");
+    search(cx, "");
+    let details = cx.update(|_, cx| {
+        let palette = workspace.read(cx).palette();
+        let groups = palette.map(|p| p.read(cx).groups()).unwrap_or_default();
+        let challenges = groups.into_iter().find(|group| group.title == "Challenges");
+        let items = challenges.map(|group| group.items).unwrap_or_default();
+        items
+            .into_iter()
+            .map(|item| item.detail)
+            .collect::<Vec<_>>()
+    });
+    assert_eq!(
+        details[..2],
+        ["Vinyl Vault · 1 of 5 · solved", "Vinyl Vault · 2 of 5"]
+    );
+}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

A new file that ends in its own `mod tests { … }` is written tests first: write that block, see it fail, then write the code above it.

Modify `crates/app/src/model/brief.rs`:
```diff
@@ -9,12 +9,13 @@ use quarry_challenges::{
     hints::HintPolicy,
     track::{Challenge, Track},
 };
-use quarry_store::progress::ProgressRow;
+use quarry_store::progress::{Mark, ProgressRow};
 
 use super::{
     format,
     hints::{self, Hints},
     progress,
+    standing::{self, Standing},
 };
 
 /// What a right answer looks like, as far as it is known.
@@ -40,6 +41,8 @@ impl From<Result<Expectation, CheckError>> for Expected {
 pub struct Brief {
     /// "Vinyl Vault · Challenge 2 of 5".
     pub place: String,
+    /// How its track stands.
+    pub standing: Standing,
     /// The challenge's title.
     pub title: String,
     /// Its story.
@@ -58,13 +61,15 @@ pub struct Brief {
     pub attempts: String,
 }
 
-/// What decides the help a challenge shows.
+/// What decides the help and the progress a challenge shows.
 #[derive(Clone, Copy)]
 pub struct Help<'a> {
     /// What unlocks hints.
     pub policy: &'a dyn HintPolicy,
     /// The challenge's progress.
     pub row: &'a ProgressRow,
+    /// How each of its track's challenges was solved.
+    pub marks: &'a [Mark],
 }
 
 /// The brief for `challenge`, challenge `position` of `track`.
@@ -75,12 +80,13 @@ pub fn brief(
     expected: &Expected,
     help: &Help<'_>,
 ) -> Brief {
-    let Help { policy, row } = *help;
+    let Help { policy, row, marks } = *help;
     Brief {
         place: format!(
             "{} · Challenge {} of {}",
             track.title, position.index, position.of
         ),
+        standing: standing::standing(track, marks, position.index.saturating_sub(1)),
         title: challenge.title.clone(),
         prompt: challenge.prompt.clone(),
         expected: expected_lines(expected),
```

Modify `crates/app/src/model/mod.rs`:
```diff
@@ -15,6 +15,7 @@ pub mod plan_tree;
 pub mod progress;
 pub mod save_order;
 pub mod schema_tree;
+pub mod standing;
 pub mod statements;
 pub mod status;
 pub mod streak;
```

Create `crates/app/src/model/standing.rs`:
```diff
@@ -0,0 +1,72 @@
+//! How a track stands: how each of its challenges was solved.
+
+use quarry_challenges::track::Track;
+use quarry_store::progress::Mark;
+
+/// One challenge's segment.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Segment {
+    /// How it was solved.
+    pub mark: Mark,
+    /// What it says on hover, such as "Crate digging: solved".
+    pub tooltip: String,
+}
+
+/// A track's segments, seen from one of its challenges.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
+pub struct Standing {
+    /// One per challenge, in play order.
+    pub segments: Vec<Segment>,
+    /// Which one is the challenge it is seen from.
+    pub current: usize,
+}
+
+impl Standing {
+    /// "3 of 5 solved"; help doesn't matter.
+    pub fn solved(&self) -> String {
+        let segments = self.segments.iter();
+        let solved = segments.filter(|segment| segment.mark != Mark::Unsolved);
+        format!("{} of {} solved", solved.count(), self.segments.len())
+    }
+}
+
+/// How `track` stands when its challenges are marked `marks`, seen from
+/// challenge `current`.
+pub fn standing(track: &Track, marks: &[Mark], current: usize) -> Standing {
+    let challenges = track.challenges.iter().zip(marks);
+    let segments = challenges.map(|(challenge, mark)| Segment {
+        mark: *mark,
+        tooltip: format!(
+            "{}: {}",
+            challenge.title,
+            how(*mark).unwrap_or("not solved yet")
+        ),
+    });
+    Standing {
+        segments: segments.collect(),
+        current,
+    }
+}
+
+/// A challenge's detail in the palette: challenge `number` of `count` in
+/// `track`, such as "Vinyl Vault · 2 of 5 · solved".
+pub fn detail(track: &str, number: usize, count: usize, mark: Mark) -> String {
+    let place = format!("{track} · {number} of {count}");
+    match how(mark) {
+        Some(how) => format!("{place} · {how}"),
+        None => place,
+    }
+}
+
+/// How a challenge marked `mark` was solved, if it was.
+fn how(mark: Mark) -> Option<&'static str> {
+    match mark {
+        Mark::Unsolved => None,
+        Mark::Clean => Some("solved"),
+        Mark::Hinted => Some("solved with hints"),
+        Mark::Revealed => Some("solved, revealed"),
+    }
+}
+
+#[cfg(test)]
+mod tests;
```

Modify `crates/app/src/model/verdict.rs`:
```diff
@@ -9,7 +9,7 @@ use quarry_challenges::{
     run::LIMITS,
 };
 
-use super::format;
+use super::{format, standing::Standing, streak};
 
 /// Where a challenge tab's latest check is.
 #[derive(Debug, Clone, Default, PartialEq, Eq)]
@@ -74,8 +74,20 @@ pub enum Footer {
     Last,
 }
 
+impl Footer {
+    /// "3 of 5 solved. Next up: <title>", or "3 of 5 solved. Last
+    /// challenge".
+    pub fn text(&self, standing: &Standing) -> String {
+        let next = match self {
+            Self::Next(title) => format!("Next up: {title}"),
+            Self::Last => "Last challenge".to_owned(),
+        };
+        format!("{}. {next}", standing.solved())
+    }
+}
+
 /// What the card needs to know beyond the check: the challenge's title,
-/// which attempt this was, and the next challenge's title.
+/// which attempt this was, what comes next, and the progress made.
 #[derive(Debug, Clone, Default, PartialEq, Eq)]
 pub struct Solve {
     /// The challenge's title.
@@ -84,6 +96,10 @@ pub struct Solve {
     pub attempt: u32,
     /// The next challenge's title, if there is one.
     pub next: Option<String>,
+    /// How the challenge's track stands.
+    pub standing: Standing,
+    /// The streak, if this check extended it.
+    pub streak: Option<u32>,
 }
 
 /// A finished check, as the feedback card shows it.
@@ -97,6 +113,10 @@ pub struct Card {
     pub subline: Option<String>,
     /// Each rule's line, for a wrong answer.
     pub lines: Vec<Line>,
+    /// How the track stands, after a solve.
+    pub standing: Option<Standing>,
+    /// "4-day streak", when the solve extended it.
+    pub streak: Option<String>,
     /// What follows a solve.
     pub footer: Option<Footer>,
 }
@@ -108,6 +128,8 @@ impl Card {
             headline: headline.to_owned(),
             subline,
             lines: Vec::new(),
+            standing: None,
+            streak: None,
             footer: None,
         }
     }
@@ -129,6 +151,8 @@ fn solved(solve: &Solve) -> Card {
         &format!("{}: solved", solve.title),
         Some(format!("Attempt {}", solve.attempt)),
     );
+    card.standing = Some(solve.standing.clone());
+    card.streak = solve.streak.map(streak::label);
     card.footer = Some(solve.next.clone().map_or(Footer::Last, Footer::Next));
     card
 }
```

Modify `crates/app/src/views/inspector/brief.rs`:
```diff
@@ -16,8 +16,13 @@ use quarry_ui_kit::{
 };
 
 use super::{BRIEF, InspectorView, hints};
-use crate::{model::brief::Brief, views::workspace::Workspace};
+use crate::{
+    model::brief::Brief,
+    views::{segments::segments, workspace::Workspace},
+};
 
+/// The id of the track's segments.
+pub const SEGMENTS: &str = "brief-segments";
 /// The id of the Start over clean button.
 pub const START_OVER: &str = "brief-start-over";
 /// The id of the brief's title.
@@ -94,6 +99,7 @@ fn story(brief: &Brief, colors: &Colors) -> AnyElement {
         .flex_col()
         .gap(px(space::XS))
         .child(caption(brief.place.clone(), colors))
+        .child(segments(SEGMENTS, &brief.standing))
         .child(
             div()
                 .id(TITLE)
```

Modify `crates/app/src/views/inspector/mod.rs`:
```diff
@@ -9,7 +9,7 @@ mod empty;
 mod hints;
 
 pub use self::{
-    brief::{NEXT, PREV, START_OVER, TITLE},
+    brief::{NEXT, PREV, SEGMENTS, START_OVER, TITLE},
     hints::{HINTS, REVEAL, SHOW_HINT, SOLUTION},
 };
 
```

Modify `crates/app/src/views/mod.rs`:
```diff
@@ -7,4 +7,5 @@ pub mod poll;
 pub mod query_tab;
 pub mod results;
 pub mod schema;
+mod segments;
 pub mod workspace;
```

Modify `crates/app/src/views/palette/challenges.rs`:
```diff
@@ -4,7 +4,10 @@ use gpui_kit::{App, Context, Window};
 use quarry_challenges::catalog::ChallengeId;
 
 use super::PaletteSource;
-use crate::{model::palette::PaletteItem, views::workspace::Workspace};
+use crate::{
+    model::{palette::PaletteItem, standing},
+    views::workspace::Workspace,
+};
 
 /// The challenges, track by track, in play order.
 pub struct Challenges;
@@ -22,12 +25,13 @@ impl PaletteSource for Challenges {
         let mut items = Vec::new();
         for track in workspace.tracks().catalog().tracks() {
             let count = track.challenges.len();
-            for (index, challenge) in track.challenges.iter().enumerate() {
+            let marks = workspace.progress().marks(track);
+            for (index, (challenge, mark)) in track.challenges.iter().zip(marks).enumerate() {
                 items.push(PaletteItem {
                     source: self.id(),
                     key: ChallengeId::new(&track.slug, &challenge.id).to_string(),
                     label: challenge.title.clone(),
-                    detail: format!("{} · {} of {count}", track.title, index + 1),
+                    detail: standing::detail(&track.title, index + 1, count, mark),
                 });
             }
         }
```

Modify `crates/app/src/views/query_tab/check.rs`:
```diff
@@ -11,6 +11,8 @@ use quarry_challenges::{
     track::Challenge,
 };
 
+use quarry_ui_kit::Pulse;
+
 use super::{QueryTab, QueryTabEvent};
 use crate::{
     model::verdict::{CheckState, Solve},
@@ -69,9 +71,10 @@ impl QueryTab {
     }
 
     /// Tells the feedback card about the challenge the latest check was
-    /// for.
-    pub fn set_solve(&mut self, solve: Solve, cx: &mut Context<Self>) {
+    /// for, and lights its segment while `glow` lasts.
+    pub fn set_solve(&mut self, solve: Solve, glow: Option<Pulse>, cx: &mut Context<Self>) {
         self.solve = solve;
+        self.glow = glow;
         cx.notify();
     }
 
@@ -80,6 +83,11 @@ impl QueryTab {
         &self.solve
     }
 
+    /// What lights the card's current segment, after a first solve.
+    pub fn glow(&self) -> Option<Pulse> {
+        self.glow
+    }
+
     /// Stay here: hides the solved card's buttons until the next check.
     pub fn stay(&mut self, cx: &mut Context<Self>) {
         self.stayed = true;
```

Modify `crates/app/src/views/query_tab/mod.rs`:
```diff
@@ -23,6 +23,7 @@ use quarry_challenges::{
     run::Stop,
 };
 use quarry_engine::session::{RunEvent, RunHandle};
+use quarry_ui_kit::Pulse;
 
 use super::{
     editor,
@@ -74,6 +75,7 @@ pub struct QueryTab {
     checking: Option<Task<()>>,
     check_stop: Stop,
     solve: Solve,
+    glow: Option<Pulse>,
     stayed: bool,
     _edits: Subscription,
 }
@@ -107,6 +109,7 @@ impl QueryTab {
             checking: None,
             check_stop: Stop::default(),
             solve: Solve::default(),
+            glow: None,
             stayed: false,
             _edits: edits,
         }
```

Modify `crates/app/src/views/results/check.rs`:
```diff
@@ -1,12 +1,14 @@
 //! The Check view: the feedback card for the latest check. A wrong answer
 //! lists where every rule stands; a solve offers the next challenge.
 
+use std::time::Instant;
+
 use gpui_kit::{
     AnyElement, ClickEvent, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
     StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
 };
 use quarry_ui_kit::{
-    Aurora, Role,
+    Aurora, Pulse, Role,
     components::button::{Button, ButtonVariant},
     palette::Colors,
     tokens::{space, text},
@@ -14,15 +16,23 @@ use quarry_ui_kit::{
 
 use super::{CHECK, ResultView};
 use crate::{
-    model::verdict::{self, Card, CheckState, Footer, Line, Mark, Tone},
-    views::query_tab::QueryTab,
+    model::{
+        standing::Standing,
+        verdict::{self, Card, CheckState, Footer, Line, Mark, Tone},
+    },
+    views::{query_tab::QueryTab, segments::segments},
 };
 
 /// The id of the card's Next challenge button.
 pub const NEXT_CHALLENGE: &str = "card-next";
+/// The id of the card's segments.
+pub const SEGMENTS: &str = "card-segments";
 /// The id of the card's Stay here button.
 pub const STAY_HERE: &str = "card-stay";
 
+/// The width of the card's segments.
+const SEGMENTS_WIDTH: f32 = 320.0;
+
 /// The feedback card for the latest Check answer.
 pub struct CheckView;
 
@@ -51,7 +61,7 @@ impl ResultView for CheckView {
             CheckState::Checking => note("Checking…", &colors),
             CheckState::Done(outcome) => {
                 let card = verdict::card(outcome, tab.solve());
-                card_element(&card, tab.stayed(), cx)
+                card_element(&card, tab, cx)
             }
         };
         root.child(body).test_support().into_any_element()
@@ -67,7 +77,7 @@ fn note(message: &'static str, colors: &Colors) -> AnyElement {
 }
 
 /// The card: its header, its checklist and, after a solve, what's next.
-fn card_element(card: &Card, stayed: bool, cx: &Context<QueryTab>) -> AnyElement {
+fn card_element(card: &Card, tab: &QueryTab, cx: &Context<QueryTab>) -> AnyElement {
     let colors = Aurora::colors(cx);
     div()
         .flex()
@@ -75,14 +85,34 @@ fn card_element(card: &Card, stayed: bool, cx: &Context<QueryTab>) -> AnyElement
         .gap(px(space::MD))
         .child(header(card, &colors))
         .children((!card.lines.is_empty()).then(|| checklist(&card.lines, &colors)))
+        .children(
+            card.standing
+                .as_ref()
+                .map(|standing| progress(standing, tab.glow())),
+        )
+        .children(
+            card.streak
+                .clone()
+                .map(|streak| div().text_color(colors.get(Role::Text)).child(streak)),
+        )
         .children(
             card.footer
                 .as_ref()
-                .map(|footer| next_up(footer, stayed, cx)),
+                .zip(card.standing.as_ref())
+                .map(|(footer, standing)| next_up(footer, standing, tab.stayed(), cx)),
         )
         .into_any_element()
 }
 
+/// The track's segments, the challenge's own lit while `glow` lasts.
+fn progress(standing: &Standing, glow: Option<Pulse>) -> AnyElement {
+    let light = glow.map_or(0.0, |pulse| pulse.opacity(Instant::now()));
+    div()
+        .max_w(px(SEGMENTS_WIDTH))
+        .child(segments(SEGMENTS, standing).glow(light))
+        .into_any_element()
+}
+
 /// The mark, the headline and the subline.
 fn header(card: &Card, colors: &Colors) -> AnyElement {
     let (glyph, role) = match card.tone {
@@ -145,16 +175,17 @@ fn checklist(lines: &[Line], colors: &Colors) -> AnyElement {
         .into_any_element()
 }
 
-/// "Next up: …" with Next challenge and Stay here, or "Last challenge".
-fn next_up(footer: &Footer, stayed: bool, cx: &Context<QueryTab>) -> AnyElement {
+/// "3 of 5 solved. Next up: …" with Next challenge and Stay here, or
+/// "3 of 5 solved. Last challenge".
+fn next_up(
+    footer: &Footer,
+    standing: &Standing,
+    stayed: bool,
+    cx: &Context<QueryTab>,
+) -> AnyElement {
     let colors = Aurora::colors(cx);
-    let Footer::Next(title) = footer else {
-        return div()
-            .text_color(colors.get(Role::TextSecondary))
-            .child("Last challenge")
-            .into_any_element();
-    };
-    let buttons = (!stayed).then(|| {
+    let offers_next = matches!(footer, Footer::Next(_));
+    let buttons = (offers_next && !stayed).then(|| {
         div()
             .flex()
             .gap(px(space::SM))
@@ -176,7 +207,7 @@ fn next_up(footer: &Footer, stayed: bool, cx: &Context<QueryTab>) -> AnyElement
         .child(
             div()
                 .text_color(colors.get(Role::TextSecondary))
-                .child(format!("Next up: {title}")),
+                .child(footer.text(standing)),
         )
         .children(buttons)
         .into_any_element()
```

Create `crates/app/src/views/segments.rs`:
```diff
@@ -0,0 +1,46 @@
+//! Draws how a track stands, in the brief and on the solved card.
+
+use quarry_store::progress::Mark;
+use quarry_ui_kit::components::segments::{Segment, SegmentMark, Segments};
+
+use crate::model::standing::Standing;
+
+/// `standing`'s segments, as the element `id`.
+pub fn segments(id: &'static str, standing: &Standing) -> Segments {
+    let row = standing.segments.iter().map(|segment| Segment {
+        mark: mark(segment.mark),
+        tooltip: segment.tooltip.clone(),
+    });
+    Segments::new(id, row.collect()).current(standing.current)
+}
+
+fn mark(mark: Mark) -> SegmentMark {
+    match mark {
+        Mark::Unsolved => SegmentMark::Unsolved,
+        Mark::Revealed => SegmentMark::Revealed,
+        Mark::Hinted => SegmentMark::Hinted,
+        Mark::Clean => SegmentMark::Clean,
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use quarry_store::progress::Mark;
+    use quarry_ui_kit::components::segments::SegmentMark;
+
+    use super::mark;
+
+    #[test]
+    fn every_mark_has_its_segment() {
+        let marks = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
+        assert_eq!(
+            marks.map(mark),
+            [
+                SegmentMark::Unsolved,
+                SegmentMark::Revealed,
+                SegmentMark::Hinted,
+                SegmentMark::Clean
+            ]
+        );
+    }
+}
```

Modify `crates/app/src/views/workspace/challenges.rs`:
```diff
@@ -24,6 +24,8 @@ use crate::{
         brief::{self, Brief, Expected, Help},
         hints,
         progress::Progress,
+        standing::{self, Standing},
+        streak,
         tabs::TabId,
         verdict::Solve,
     },
@@ -236,15 +238,16 @@ impl Workspace {
         let Some(id) = self.challenge(tab).cloned() else {
             return;
         };
-        if let Some(change) = self.challenges.progress.record(&id, outcome) {
-            self.keep(change, cx);
-        }
+        let change = self.challenges.progress.record(&id, outcome);
+        let first_solve = change.as_ref().is_some_and(|change| change.first_solve);
+        let today = change.and_then(|change| self.keep(change, cx));
         if outcome.as_ref().is_ok_and(Verdict::is_solved) {
             self.start_pulse(cx);
         }
-        let solve = self.solve(&id);
+        let solve = self.solve(&id, today);
+        let glow = self.pulse.filter(|_| first_solve);
         if let Some(view) = self.views.get(&tab) {
-            view.update(cx, |tab, cx| tab.set_solve(solve, cx));
+            view.update(cx, |tab, cx| tab.set_solve(solve, glow, cx));
         }
         cx.notify();
     }
@@ -261,22 +264,39 @@ impl Workspace {
         self.pulse
     }
 
-    /// What the card needs to know about challenge `id`.
-    fn solve(&self, id: &ChallengeId) -> Solve {
+    /// What the card needs to know about challenge `id`; `today` is a day
+    /// its check was the first to count towards the streak.
+    fn solve(&self, id: &ChallengeId, today: Option<i64>) -> Solve {
         let tracks = &self.challenges.tracks;
+        let progress = &self.challenges.progress;
         let title = |id: &ChallengeId| tracks.challenge(id).map(|(_, c)| c.title.clone());
         Solve {
             title: title(id).unwrap_or_default(),
-            attempt: self.challenges.progress.of(id).checks,
+            attempt: progress.of(id).checks,
             next: tracks
                 .catalog()
                 .neighbours(id)
                 .next
                 .as_ref()
                 .and_then(title),
+            standing: self.standing(id).unwrap_or_default(),
+            streak: today.map(|today| streak::streak(progress.days(), today)),
         }
     }
 
+    /// How challenge `id`'s track stands.
+    fn standing(&self, id: &ChallengeId) -> Option<Standing> {
+        let tracks = &self.challenges.tracks;
+        let (track, _) = tracks.challenge(id)?;
+        let position = tracks.catalog().position(id)?;
+        let marks = self.challenges.progress.marks(track);
+        Some(standing::standing(
+            track,
+            &marks,
+            position.index.saturating_sub(1),
+        ))
+    }
+
     /// The active challenge's brief, if the active tab is a challenge tab.
     pub fn active_brief(&self) -> Option<Brief> {
         let id = self.active_challenge()?;
@@ -288,6 +308,7 @@ impl Workspace {
         let help = Help {
             policy: self.hint_policy(),
             row: &row,
+            marks: &self.challenges.progress.marks(track),
         };
         Some(brief::brief(track, challenge, position, &expected, &help))
     }
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 627 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/app/src/model/brief.rs crates/app/src/model/brief/tests.rs crates/app/src/model/mod.rs crates/app/src/model/standing.rs crates/app/src/model/standing/tests.rs crates/app/src/model/verdict.rs crates/app/src/model/verdict/tests.rs crates/app/src/views/inspector/brief.rs crates/app/src/views/inspector/mod.rs crates/app/src/views/mod.rs crates/app/src/views/palette/challenges.rs crates/app/src/views/query_tab/check.rs crates/app/src/views/query_tab/mod.rs crates/app/src/views/results/check.rs crates/app/src/views/segments.rs crates/app/src/views/workspace/challenges.rs crates/app/tests/app/brief.rs crates/app/tests/app/check.rs crates/app/tests/app/palette.rs
git commit -m "feat(app): track progress in the brief, on the solved card and in the palette"
```

---

### Task 9: Content: no empty hints, and a softer one

The loader rejects an empty hint, no hint may equal its solution, and unknown-origins' second hint no longer names the whole clause.

**Files:**
- Modify: `content/tracks/vinyl-vault/challenges.toml`
- Modify: `crates/challenges/src/track.rs`
- Modify: `crates/challenges/src/track/tests.rs`
- Modify: `crates/challenges/tests/content.rs`

**Interfaces:**
- Consumes: `track::parse`, `ContentError::Field`.
- Produces: Nothing new.

- [ ] **Step 1: Write the failing tests**

Modify `crates/challenges/src/track/tests.rs`:
```diff
@@ -170,6 +170,21 @@ fn there_must_be_exactly_three_hints() {
     }
 }
 
+#[test]
+fn no_hint_may_be_empty() {
+    for bad in ["[\"\", \"b\", \"c\"]", "[\"a\", \"b\", \" \\n\"]"] {
+        assert_eq!(
+            field_error("hints", bad),
+            Ok(ContentError::Field {
+                file: "test-pressings/challenges.toml".to_owned(),
+                challenge: "ok".to_owned(),
+                field: "hints",
+                problem: "must not hold an empty hint",
+            })
+        );
+    }
+}
+
 #[test]
 fn verify_is_refused_until_mutation_challenges_exist() {
     let error = field_error("verify", "\"SELECT 1\"").unwrap();
```

Modify `crates/challenges/tests/content.rs`:
```diff
@@ -175,3 +175,32 @@ fn wrong_rows_and_wrong_order_are_caught() {
         Ok(Some(CheckFailure::Order { row: 0 }))
     );
 }
+
+/// `sql` without its whitespace, case or closing semicolon.
+fn plain(sql: &str) -> String {
+    let bare: String = sql.chars().filter(|c| !c.is_whitespace()).collect();
+    bare.trim_end_matches(';').to_lowercase()
+}
+
+#[test]
+fn no_hint_is_the_solution() {
+    for track in catalog().tracks() {
+        for challenge in &track.challenges {
+            for hint in &challenge.hints {
+                let name = format!("{}/{}", track.slug, challenge.id);
+                assert_ne!(plain(hint), plain(&challenge.solution), "{name}");
+            }
+        }
+    }
+}
+
+#[test]
+fn the_second_hint_of_unknown_origins_names_no_whole_clause() {
+    let catalog = catalog();
+    let id = ChallengeId::new("vinyl-vault", "unknown-origins");
+    let (_, challenge) = catalog.challenge(&id).expect("the challenge");
+    assert_eq!(
+        challenge.hints[1],
+        "SQL has a special comparison, IS, for values that are missing."
+    );
+}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo nextest run -p quarry-challenges`
Expected: compile errors or failures for the names and behavior above.

- [ ] **Step 3: Implement**

Modify `content/tracks/vinyl-vault/challenges.toml`:
```diff
@@ -86,7 +86,7 @@ concepts = ["NULL handling"]
 solution = "SELECT name FROM artists WHERE country IS NULL;"
 hints = [
     "An unknown country is stored as NULL, which isn't equal to anything, not even NULL.",
-    "Test for NULL with IS NULL, not with =.",
+    "SQL has a special comparison, IS, for values that are missing.",
     "SELECT name FROM artists WHERE country ___ ___;",
 ]
 skeleton = "SELECT name\nFROM artists\nWHERE ___;"
```

Modify `crates/challenges/src/track.rs`:
```diff
@@ -145,6 +145,8 @@ fn check(file: &str, entry: &Entry) -> Result<(), ContentError> {
         Some(("solution", "must not be empty"))
     } else if entry.hints.len() != HINT_COUNT {
         Some(("hints", "must hold exactly 3 hints"))
+    } else if entry.hints.iter().any(|hint| hint.trim().is_empty()) {
+        Some(("hints", "must not hold an empty hint"))
     } else if entry.verify.is_some() {
         Some((
             "verify",
```

- [ ] **Step 4: Run the tests**

Run: `cargo nextest run -p quarry-challenges`
Expected: all pass.

- [ ] **Step 5: Run the gates**

Run: `just fmt lint quality typos complexity && cargo nextest run --workspace`
Expected: no violations, and 630 tests pass.

- [ ] **Step 6: Commit**

```bash
git add content/tracks/vinyl-vault/challenges.toml crates/challenges/src/track.rs crates/challenges/src/track/tests.rs crates/challenges/tests/content.rs
git commit -m "feat(challenges): reject empty hints and soften a direct one"
```

---

### Task 10: Docs: ADR 0014, the README and the specs

Record the decisions in ADR 0014, move the README to Phase 2C, add 2C2 to the slice table, and note 2C in the parent spec's §4.3 and §5.5.

**Files:**
- Modify: `README.md`
- Create: `docs/adr/0014-progress-and-hints.md`
- Modify: `docs/superpowers/specs/2026-11-04-quarry-design.md`
- Modify: `docs/superpowers/specs/2026-11-16-phase-2a-challenge-core-design.md`
- Modify: `docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md`

**Interfaces:**
- Consumes: —
- Produces: `docs/adr/0014-progress-and-hints.md`.

- [ ] **Step 1: Write the docs**

Modify `README.md`:
```diff
@@ -2,7 +2,7 @@
 
 A native macOS SQL client for learning SQL by hand and for real work, built in Rust with GPUI.
 
-> **Status:** Phase 2B. On top of Phase 1's query tabs, scripts, plans, copying and ⌘K palette, you can open Vinyl Vault's first five challenges from ⌘K, each in its own tab on a fresh copy of the track's database, read its brief in the inspector (⌘⌥I), check your answer with ⌘⇧↵ and see what's different rule by rule, and move between challenges with ⌘⌥[ and ⌘⌥]. See the [design spec](docs/superpowers/specs/2026-11-04-quarry-design.md).
+> **Status:** Phase 2C. On top of Phase 1's query tabs, scripts, plans, copying and ⌘K palette, you can open Vinyl Vault's first five challenges from ⌘K, each in its own tab on a fresh copy of the track's database, read its brief in the inspector (⌘⌥I), check your answer with ⌘⇧↵ and see what's different rule by rule, and move between challenges with ⌘⌥[ and ⌘⌥]. Progress and your streak are kept across restarts, and hints unlock as you go (or always, or never), up to revealing the solution. See the [design spec](docs/superpowers/specs/2026-11-04-quarry-design.md).
 
 - Built-in SQLite playground with story-driven SQL challenge tracks
 - PostgreSQL and MySQL connections for everyday work
```

Create `docs/adr/0014-progress-and-hints.md`:
```diff
@@ -0,0 +1,26 @@
+# ADR 0014: Progress and hints
+
+- **Status:** Accepted
+- **Date:** 2026-11-30
+
+## Context
+Phase 2C (`docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md`) keeps progress across restarts and adds the three-tier hints of the parent spec's §5.5. It replaces 2B's session-only attempts (ADR 0013). Help must be asked for, stay out of the editor, and leave an honest mark on the solve without ever lowering one already earned.
+
+## Decision
+- **Progress has its own store trait and tables.** `ProgressStore` sits beside `DraftStore` in schema v4: `progress`, a row per challenge, and `solve_days`, a row per counted day. One transaction writes a row and its day. The hint policy is a number in `state`, saved on its own so that saving drafts never overwrites it. A row with a value out of range is clamped on load.
+- **A store that can't be read is never written.** Progress then starts empty, stays in memory, and the status bar says so.
+- **Saves are queued.** `SaveQueue` writes one save at a time, in order, on the background executor. A failed save stays at the front and is tried again with the next one. Closing the window or quitting writes what is pending.
+- **Events own the rules.** `model::progress` turns a check, an opened hint, a reveal or a start over into the row to save, and says whether the day counts. A solve's mark is what the round's help allows: revealed, hinted or clean. Only a better mark replaces the old one.
+- **The day comes from a `Clock`.** `LocalClock` asks an in-memory SQLite for the local day, so it works when the store's file doesn't. If it fails, the solve is saved without a day.
+- **The streak is computed, never stored.** `model::streak` counts the consecutive days ending today or yesterday, and ignores later ones. A first solve counts, and so does lifting an assisted mark to clean.
+- **Hint rules are policies.** `HintPolicy` implementations live in `HintPolicyRegistry`: Progressive, Always Available and Off. An opened hint stays open under a stricter policy; Off hides it. The policies are commands in a Hints submenu of Query, with the current one checked, and in ⌘K as "Hints: …".
+- **Hints and the solution are plain text elements.** gpui-kit selects text only in elements that opt in, so they can't be selected, copied or dragged. No command puts them in the editor.
+- **Reveal asks first.** The dialog gives Cancel the focus. gpui-kit's dialog handles Return itself, whichever button has the focus, so the dialog's handler reveals only when Reveal has it. Start over clean doesn't ask: it replaces the text in one undo step and keeps the mark. It also stops a running check, so an answer from before it can't count as clean.
+- **Marks differ in shape.** `components::segments` draws a dim fill, a teal fill, a teal fill under an amber dot, or a teal outline. Every mark is checked at 3:1 on every surface except the dim fill, which marks absence. It takes the strength of its glow, from 0 to 1, rather than a `Pulse`, so it needs no clock.
+- **The solved card is a snapshot.** Its segments, "N of M solved" and streak describe the moment of that check. The brief's segments are always current.
+
+## Consequences
+- A new hint policy needs a number in `model::hints` and a command; tests fail without either.
+- An older Quarry refuses a v4 file and leaves it untouched.
+- Progress for a removed challenge stays in the store and isn't shown.
+- Show row diff and Reveal expected result move to slice 2C2, because grading must first keep the actual rows.
```

Modify `docs/superpowers/specs/2026-11-04-quarry-design.md`:
```diff
@@ -176,7 +176,7 @@ Reference mockups are in `docs/design/mockups/` (`visual-direction.html`, `light
 - **Right:**
   - An **aurora pulse**: about 600 ms of teal light across the window.
   - The progress segment glows, and the card reads "8 of 12 solved. Next up: …" with Next challenge and Stay here buttons.
-- Phase 2B builds the card, the brief and the pulse with attempts kept for the session only; the progress glow, "N of M solved", Show row diff and Reveal expected result come with 2C's progress and hint policy. The pulse is a teal glow at the window's edges rather than a wash across it, because a wash lowers text contrast below the gate (ADR 0013).
+- Phase 2B builds the card, the brief and the pulse with attempts kept for the session only; the progress glow and "N of M solved" come in 2C, and Show row diff and Reveal expected result in 2C2. The pulse is a teal glow at the window's edges rather than a wash across it, because a wash lowers text contrast below the gate (ADR 0013).
 
 ## 5. Challenges
 
@@ -226,6 +226,7 @@ Each rule returns a structured `CheckFailure` that the UI turns into plain langu
 - **Default policy:** hint 1 unlocks after 2 wrong checks, then one more hint per additional wrong check. **Reveal solution** appears only after all three hints are open, and asks for confirmation.
 - **Settings › Hints:** Progressive (default), Always available or Off.
 - **Progress:** solving with hints still counts as solved and keeps the streak going. Hint use is marked with an amber dot, and a revealed solution with an outlined segment. Track cards offer "Re-solve N assisted challenges clean."
+- Phase 2C builds the hints, the policies, Reveal solution and the marks (ADR 0014). Until there is a Settings screen, commands choose the policy. Start over clean is a button in the brief; the track cards come with Home in 2D.
 
 ### 5.6 MVP content (about 36 challenges)
 
```

Modify `docs/superpowers/specs/2026-11-16-phase-2a-challenge-core-design.md`:
```diff
@@ -11,6 +11,7 @@ Phase 2 ("Challenges") is split into five slices:
 | **2A** (this spec) | The `challenges` crate core: content format and loader, in-memory sandboxes, the Query kind and the grading pipeline. A thin end-to-end path in the app, plus a first part of Vinyl Vault |
 | 2B | The brief inspector, the feedback card, the aurora pulse, Prev/Next |
 | 2C | Progress and streaks in `store`, progressive hints (`HintPolicy`), Reveal solution |
+| 2C2 | Show row diff and Reveal expected result, with grading keeping the actual rows |
 | 2D | The Mutation kind, the on-disk template with a persistent working copy and "Reset track database", `cargo xtask gen-seed`, the Home screen |
 | 2E | The rest of Vinyl Vault, Orbital Agency, Metro Lines and `content/COVERAGE.md` |
 
```

Modify `docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md`:
```diff
@@ -101,7 +101,7 @@ Free of GPUI, 100% line coverage, mutation-tested.
 - **Saving:** each event saves its row on the background executor. Saves run one at a time in the order the events happened, and closing the window or quitting waits for those still pending.
 - **Hints section:** a part of the brief, drawn as plain text elements.
 - **Reveal dialog:** gpui-kit's dialog, as the palette uses.
-- **Segments:** `ui-kit/components/segments`, which takes a list of states, the current index and an optional `Pulse`.
+- **Segments:** `ui-kit/components/segments`, which takes a list of states, the current index and the strength of its glow.
 - **Commands:** rows in the existing command table. The current policy's menu item is checked, which rebuilds the menus when the policy changes. If the menu API has no submenus, the policies sit directly in Query as "Hints: Progressive" and so on; the palette always uses those labels.
 
 ## 4. Behaviour
```

- [ ] **Step 2: Run every gate**

Run: `just check`
Expected: exit 0, and 630 tests pass.

Run: `git diff main...HEAD > /tmp/2c.diff && just mutants /tmp/2c.diff`
Expected: 0 missed.

- [ ] **Step 3: Commit**

```bash
git add README.md docs/adr/0014-progress-and-hints.md docs/superpowers/specs/2026-11-04-quarry-design.md docs/superpowers/specs/2026-11-16-phase-2a-challenge-core-design.md docs/superpowers/specs/2026-11-28-phase-2c-progress-hints-design.md
git commit -m "docs: ADR 0014, the README and spec notes for 2C"
```
