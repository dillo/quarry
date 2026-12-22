use std::collections::BTreeSet;

use quarry_challenges::{
    catalog::{Catalog, ChallengeId},
    check::{CheckError, Verdict},
    rules::{CheckFailure, Grading, RuleOutcome, RuleStatus},
};
use quarry_store::progress::{Mark, Progress as Saved, ProgressRow};

use super::{Change, Progress, can_start_over};

fn id() -> ChallengeId {
    ChallengeId::new("t", "a")
}

fn solved() -> Verdict {
    Verdict::of(Grading::new(Vec::new()))
}

fn wrong() -> Verdict {
    Verdict::of(Grading::new(vec![RuleOutcome {
        rule: "order",
        status: RuleStatus::Failed(CheckFailure::Order { row: 0 }),
    }]))
}

/// Challenge `t/a` with `mark`, `hints` open and the solution revealed or
/// not.
fn row(mark: Mark, hints: u8, revealed: bool) -> ProgressRow {
    ProgressRow {
        challenge: "t/a".to_owned(),
        checks: 5,
        wrong: 4,
        hints,
        revealed,
        mark,
    }
}

fn with(row: ProgressRow) -> Progress {
    Progress::new(Saved {
        rows: vec![row],
        ..Saved::default()
    })
}

/// What a solve does to `row`: the new mark, and whether it counts.
fn solve(row: ProgressRow) -> Option<(Mark, bool)> {
    let change = with(row).record(&id(), &Ok(solved()))?;
    Some((change.row.mark, change.counts))
}

#[test]
fn an_untouched_challenge_has_no_progress() {
    let row = Progress::default().of(&id());
    assert_eq!(row.challenge, "t/a");
    assert_eq!((row.checks, row.mark), (0, Mark::Unsolved));
}

#[test]
fn saved_progress_and_days_are_there() {
    let saved = row(Mark::Hinted, 1, false);
    let progress = Progress::new(Saved {
        rows: vec![saved.clone()],
        days: BTreeSet::from([4]),
        hint_policy: None,
    });
    assert_eq!(progress.of(&id()), saved);
    assert_eq!(progress.days(), &BTreeSet::from([4]));
}

#[test]
fn a_wrong_check_counts_as_an_attempt_and_towards_hints() {
    let mut progress = Progress::default();
    let change = progress.record(&id(), &Ok(wrong()));
    let expected = ProgressRow {
        challenge: "t/a".to_owned(),
        checks: 1,
        wrong: 1,
        ..ProgressRow::default()
    };
    assert_eq!(change, Some(Change::quiet(expected.clone())));
    assert_eq!(progress.of(&id()), expected);
}

#[test]
fn a_check_that_couldnt_run_changes_nothing() {
    let mut progress = Progress::default();
    assert_eq!(progress.record(&id(), &Err(CheckError::TimedOut)), None);
    assert_eq!(progress, Progress::default());
}

#[test]
fn challenges_are_counted_apart() {
    let mut progress = Progress::default();
    progress.record(&ChallengeId::new("t", "b"), &Ok(wrong()));
    assert_eq!(progress.of(&id()).checks, 0);
}

#[test]
fn a_solve_counts_as_an_attempt_but_not_as_wrong() {
    let mut progress = with(row(Mark::Unsolved, 0, false));
    let change = progress.record(&id(), &Ok(solved())).expect("a change");
    assert!(change.first_solve);
    assert_eq!((change.row.checks, change.row.wrong), (6, 4));
    let again = progress.record(&id(), &Ok(solved())).expect("a change");
    assert!(!again.first_solve);
    assert_eq!(again.row.checks, 7);
}

#[test]
fn a_first_solve_earns_the_mark_for_the_help_it_had_and_counts() {
    let first = |hints, revealed| solve(row(Mark::Unsolved, hints, revealed));
    assert_eq!(first(0, false), Some((Mark::Clean, true)));
    assert_eq!(first(1, false), Some((Mark::Hinted, true)));
    assert_eq!(first(3, true), Some((Mark::Revealed, true)));
}

#[test]
fn a_revealed_mark_can_be_bettered() {
    let again = |hints, revealed| solve(row(Mark::Revealed, hints, revealed));
    assert_eq!(again(3, true), Some((Mark::Revealed, false)));
    assert_eq!(again(1, false), Some((Mark::Hinted, false)));
    assert_eq!(again(0, false), Some((Mark::Clean, true)));
}

#[test]
fn a_hinted_mark_can_only_become_clean() {
    let again = |hints, revealed| solve(row(Mark::Hinted, hints, revealed));
    assert_eq!(again(3, true), Some((Mark::Hinted, false)));
    assert_eq!(again(1, false), Some((Mark::Hinted, false)));
    assert_eq!(again(0, false), Some((Mark::Clean, true)));
}

#[test]
fn a_clean_mark_is_kept_and_counts_once() {
    let again = |hints, revealed| solve(row(Mark::Clean, hints, revealed));
    assert_eq!(again(3, true), Some((Mark::Clean, false)));
    assert_eq!(again(1, false), Some((Mark::Clean, false)));
    assert_eq!(again(0, false), Some((Mark::Clean, false)));
}

#[test]
fn hints_open_one_at_a_time_up_to_three() {
    let mut progress = Progress::default();
    let mut open = || progress.open_hint(&id()).map(|change| change.row.hints);
    assert_eq!(
        [open(), open(), open(), open()],
        [Some(1), Some(2), Some(3), None]
    );
    assert_eq!(progress.of(&id()).hints, 3);
}

#[test]
fn a_solution_is_revealed_once() {
    let mut progress = Progress::default();
    let change = progress.reveal(&id()).expect("a change");
    assert!(change.row.revealed);
    assert!(!change.counts);
    assert_eq!(progress.reveal(&id()), None);
}

#[test]
fn starting_over_ends_the_round_and_keeps_the_mark_and_attempts() {
    let mut progress = with(row(Mark::Revealed, 3, true));
    let fresh = ProgressRow {
        wrong: 0,
        ..row(Mark::Revealed, 0, false)
    };
    assert_eq!(
        progress.start_over(&id()),
        Some(Change::quiet(fresh.clone()))
    );
    assert_eq!(progress.of(&id()), fresh);
}

#[test]
fn only_a_challenge_solved_with_help_can_start_over() {
    let marks = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
    assert_eq!(marks.map(can_start_over), [false, true, true, false]);
    let mut clean = with(row(Mark::Clean, 1, false));
    assert_eq!(clean.start_over(&id()), None);
    assert_eq!(clean.of(&id()).hints, 1);
}

#[test]
fn a_day_is_new_once() {
    let mut progress = Progress::default();
    assert!(progress.add_day(3));
    assert!(!progress.add_day(3));
    assert_eq!(progress.days(), &BTreeSet::from([3]));
}

#[test]
fn marks_follow_the_track_and_ignore_challenges_that_are_gone() {
    let (catalog, _) = Catalog::embedded();
    let track = catalog.track("vinyl-vault").expect("the track");
    let at = |id: &str, mark| ProgressRow {
        challenge: format!("vinyl-vault/{id}"),
        ..row(mark, 0, false)
    };
    let progress = Progress::new(Saved {
        rows: vec![
            at("crate-digging", Mark::Hinted),
            at("gone", Mark::Clean),
            at("new-arrivals", Mark::Clean),
        ],
        ..Saved::default()
    });
    let marks = progress.marks(track);
    assert_eq!(
        marks[..4],
        [Mark::Unsolved, Mark::Hinted, Mark::Clean, Mark::Unsolved]
    );
    assert_eq!(marks.len(), track.challenges.len());
}
