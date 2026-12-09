//! How far each challenge has been taken: its checks, its open hints, and
//! how it was solved. Every event says what to save.

use std::collections::{BTreeMap, BTreeSet};

use quarry_challenges::{
    catalog::ChallengeId,
    check::{CheckError, Verdict},
    track::Track,
};
use quarry_store::progress::{MAX_HINTS, Mark, Progress as Saved, ProgressRow};

/// What an event changed, to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The challenge's progress now.
    pub row: ProgressRow,
    /// Whether it solved the challenge for the first time.
    pub first_solve: bool,
    /// Whether the day counts towards the streak.
    pub counts: bool,
}

impl Change {
    /// A change that solved nothing.
    fn quiet(row: ProgressRow) -> Self {
        Self {
            row,
            first_solve: false,
            counts: false,
        }
    }
}

/// Every challenge's progress, and the days that count towards the streak.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    rows: BTreeMap<String, ProgressRow>,
    days: BTreeSet<i64>,
}

impl Progress {
    /// The progress in `saved`.
    pub fn new(saved: Saved) -> Self {
        let rows = saved.rows.into_iter();
        Self {
            rows: rows.map(|row| (row.challenge.clone(), row)).collect(),
            days: saved.days,
        }
    }

    /// Challenge `id`'s progress; none yet for one never touched.
    pub fn of(&self, id: &ChallengeId) -> ProgressRow {
        let challenge = id.to_string();
        self.rows.get(&challenge).cloned().unwrap_or(ProgressRow {
            challenge,
            ..ProgressRow::default()
        })
    }

    /// How each of `track`'s challenges was solved, in play order.
    pub fn marks(&self, track: &Track) -> Vec<Mark> {
        let challenges = track.challenges.iter();
        challenges
            .map(|challenge| self.of(&ChallengeId::new(&track.slug, &challenge.id)).mark)
            .collect()
    }

    /// The days that count towards the streak.
    pub fn days(&self) -> &BTreeSet<i64> {
        &self.days
    }

    /// Counts `day` towards the streak, and says whether it is new.
    pub fn add_day(&mut self, day: i64) -> bool {
        self.days.insert(day)
    }

    /// Counts a check of `id` that ended in `outcome`. A check that gave no
    /// verdict, such as a failing query, changes nothing.
    pub fn record(
        &mut self,
        id: &ChallengeId,
        outcome: &Result<Verdict, CheckError>,
    ) -> Option<Change> {
        let verdict = outcome.as_ref().ok()?;
        let mut row = self.of(id);
        row.checks = row.checks.saturating_add(1);
        let change = if verdict.is_solved() {
            solve(row)
        } else {
            row.wrong = row.wrong.saturating_add(1);
            Change::quiet(row)
        };
        Some(self.keep(change))
    }

    /// Opens `id`'s next hint, if one is left.
    pub fn open_hint(&mut self, id: &ChallengeId) -> Option<Change> {
        let mut row = self.of(id);
        if row.hints >= MAX_HINTS {
            return None;
        }
        row.hints += 1;
        Some(self.keep(Change::quiet(row)))
    }

    /// Reveals `id`'s solution, unless it already is.
    pub fn reveal(&mut self, id: &ChallengeId) -> Option<Change> {
        let mut row = self.of(id);
        if row.revealed {
            return None;
        }
        row.revealed = true;
        Some(self.keep(Change::quiet(row)))
    }

    /// Starts `id` over: its hints close, its solution hides and its wrong
    /// checks reset. It keeps its mark and its attempts. Only a challenge
    /// solved with help can start over.
    pub fn start_over(&mut self, id: &ChallengeId) -> Option<Change> {
        let row = self.of(id);
        if !can_start_over(row.mark) {
            return None;
        }
        Some(self.keep(Change::quiet(ProgressRow {
            wrong: 0,
            hints: 0,
            revealed: false,
            ..row
        })))
    }

    fn keep(&mut self, change: Change) -> Change {
        let row = change.row.clone();
        self.rows.insert(row.challenge.clone(), row);
        change
    }
}

/// Whether a challenge with `mark` can start over: it was solved, with help.
pub fn can_start_over(mark: Mark) -> bool {
    matches!(mark, Mark::Revealed | Mark::Hinted)
}

/// The change a solve makes to `row`. A day counts for a first solve, and
/// for lifting an assisted mark to clean.
fn solve(mut row: ProgressRow) -> Change {
    let before = row.mark;
    row.mark = before.max(earned(&row));
    let first_solve = before == Mark::Unsolved;
    Change {
        first_solve,
        counts: first_solve || (before < Mark::Clean && row.mark == Mark::Clean),
        row,
    }
}

/// The mark a solve earns with the help `row` has had this round.
fn earned(row: &ProgressRow) -> Mark {
    if row.revealed {
        Mark::Revealed
    } else if row.hints > 0 {
        Mark::Hinted
    } else {
        Mark::Clean
    }
}

#[cfg(test)]
mod tests;
