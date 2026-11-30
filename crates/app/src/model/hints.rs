//! The brief's hints section: the hints already open, and what it takes to
//! open the next one. It never holds a hint that isn't open.

use quarry_challenges::{
    hints::{HintPolicy, HintState, hint_states},
    track::{Challenge, HINT_COUNT},
};
use quarry_store::progress::ProgressRow;

/// Why a hint can't open when the policy shows none.
pub const OFF: &str = "Hints are off";
/// Why a hint can't open when none is left.
pub const ALL_OPEN: &str = "All hints are open";

/// What can be done about the next hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// It can be opened by the button this labels, such as "Show hint 1".
    Show(String),
    /// Why it can't be opened.
    Blocked(String),
}

/// The hints section of the brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hints {
    /// "Hints", or "Hint 1 of 3" once one is open.
    pub caption: String,
    /// The open hints, first to last.
    pub open: Vec<String>,
    /// What can be done about the next hint, while one is left.
    pub next: Option<Next>,
}

/// The hints section for `challenge` with progress `row`, unless `policy`
/// shows no hints.
pub fn hints(policy: &dyn HintPolicy, challenge: &Challenge, row: &ProgressRow) -> Option<Hints> {
    let opened = usize::from(row.hints);
    policy.shows_hints().then(|| Hints {
        caption: caption(opened),
        open: challenge.hints.iter().take(opened).cloned().collect(),
        next: (opened < HINT_COUNT).then(|| next(policy, row)),
    })
}

/// What can be done about the next hint after `row`'s open ones.
pub fn next(policy: &dyn HintPolicy, row: &ProgressRow) -> Next {
    if !policy.shows_hints() {
        return Next::Blocked(OFF.to_owned());
    }
    let opened = usize::from(row.hints);
    let number = opened + 1;
    match hint_states(policy, row.wrong, opened).get(opened) {
        None | Some(HintState::Open) => Next::Blocked(ALL_OPEN.to_owned()),
        Some(HintState::Available) => Next::Show(format!("Show hint {number}")),
        Some(HintState::Locked { more_wrong }) => Next::Blocked(locked(number, *more_wrong)),
    }
}

/// "Hint 1 unlocks after 2 more wrong checks".
fn locked(number: usize, more_wrong: Option<u32>) -> String {
    match more_wrong {
        Some(1) => format!("Hint {number} unlocks after 1 more wrong check"),
        Some(more) => format!("Hint {number} unlocks after {more} more wrong checks"),
        None => format!("Hint {number} is locked"),
    }
}

fn caption(opened: usize) -> String {
    if opened == 0 {
        "Hints".to_owned()
    } else {
        format!("Hint {opened} of {HINT_COUNT}")
    }
}

/// Each policy's number in the store.
const POLICY_NUMBERS: [(i64, &str); 3] = [(0, "progressive"), (1, "always"), (2, "off")];

/// The number that stores the policy with id `id`, if it has one.
pub fn policy_number(id: &str) -> Option<i64> {
    let mut numbers = POLICY_NUMBERS.iter();
    numbers
        .find(|(_, known)| *known == id)
        .map(|(number, _)| *number)
}

/// The id of the policy stored as `number`; Progressive when there is none.
pub fn policy_id(number: Option<i64>) -> &'static str {
    POLICY_NUMBERS
        .iter()
        .find(|(known, _)| Some(*known) == number)
        .map_or(POLICY_NUMBERS[0].1, |(_, id)| *id)
}

#[cfg(test)]
mod tests;
