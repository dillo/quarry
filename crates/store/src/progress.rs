//! How far each challenge has been taken, the days that count towards the
//! streak, and the chosen hint policy.

use std::collections::BTreeSet;

use crate::{drafts::Forgetful, error::StoreError};

/// How many hints a challenge can have open.
pub const MAX_HINTS: u8 = 3;

/// How a challenge was solved, at best; a better mark is greater.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// Not solved yet.
    #[default]
    Unsolved,
    /// Solved after its solution was revealed.
    Revealed,
    /// Solved with a hint open.
    Hinted,
    /// Solved without help.
    Clean,
}

impl Mark {
    /// The mark as it is stored.
    pub fn code(self) -> i64 {
        match self {
            Self::Unsolved => 0,
            Self::Revealed => 1,
            Self::Hinted => 2,
            Self::Clean => 3,
        }
    }

    /// The mark stored as `code`; a code out of range is the nearest mark.
    pub fn from_code(code: i64) -> Self {
        match code {
            ..=0 => Self::Unsolved,
            1 => Self::Revealed,
            2 => Self::Hinted,
            3.. => Self::Clean,
        }
    }
}

/// One challenge's progress. `wrong`, `hints` and `revealed` belong to the
/// current round, which starting over ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressRow {
    /// The challenge's full id, such as `vinyl-vault/first-spin`.
    pub challenge: String,
    /// Every check that gave a verdict.
    pub checks: u32,
    /// The round's wrong checks.
    pub wrong: u32,
    /// How many hints are open, up to [`MAX_HINTS`].
    pub hints: u8,
    /// Whether the solution is revealed.
    pub revealed: bool,
    /// How it was solved, at best.
    pub mark: Mark,
}

/// Everything saved about progress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// Every challenge with progress, by id.
    pub rows: Vec<ProgressRow>,
    /// The days that count towards the streak, as days since 1970-01-01.
    pub days: BTreeSet<i64>,
    /// The chosen hint policy's number, if one was chosen.
    pub hint_policy: Option<i64>,
}

/// Loads and saves progress.
pub trait ProgressStore: Send + Sync {
    /// Reads all progress; a fresh store has none.
    ///
    /// # Errors
    /// Returns a [`StoreError`] when the store cannot be read.
    fn load_progress(&self) -> Result<Progress, StoreError>;

    /// Replaces `row`'s challenge's progress, keeping the better of the
    /// stored mark and `row`'s, and, for a solve that counts towards the
    /// streak, adds the day it was solved on. Saves both or neither.
    ///
    /// # Errors
    /// Returns a [`StoreError`] when the store cannot be written.
    fn save_progress(&self, row: &ProgressRow, solved_on: Option<i64>) -> Result<(), StoreError>;

    /// Saves the chosen hint policy's number.
    ///
    /// # Errors
    /// Returns a [`StoreError`] when the store cannot be written.
    fn save_hint_policy(&self, policy: i64) -> Result<(), StoreError>;
}

impl ProgressStore for Forgetful {
    fn load_progress(&self) -> Result<Progress, StoreError> {
        Ok(Progress::default())
    }

    fn save_progress(&self, _: &ProgressRow, _: Option<i64>) -> Result<(), StoreError> {
        Ok(())
    }

    fn save_hint_policy(&self, _: i64) -> Result<(), StoreError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Mark, Progress, ProgressRow, ProgressStore};
    use crate::{drafts::Forgetful, error::StoreError};

    const MARKS: [Mark; 4] = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];

    #[test]
    fn marks_are_numbered_from_worst_to_best() {
        assert_eq!(MARKS.map(Mark::code), [0, 1, 2, 3]);
        assert_eq!([0, 1, 2, 3].map(Mark::from_code), MARKS);
        assert!(MARKS.is_sorted());
    }

    #[test]
    fn a_code_out_of_range_is_the_nearest_mark() {
        assert_eq!(Mark::from_code(-1), Mark::Unsolved);
        assert_eq!(Mark::from_code(9), Mark::Clean);
    }

    #[test]
    fn a_forgetful_store_keeps_no_progress() -> Result<(), StoreError> {
        let row = ProgressRow {
            challenge: "t/a".to_owned(),
            checks: 1,
            ..ProgressRow::default()
        };
        Forgetful.save_progress(&row, Some(1))?;
        Forgetful.save_hint_policy(2)?;
        assert_eq!(Forgetful.load_progress()?, Progress::default());
        Ok(())
    }
}
