use quarry_challenges::{
    catalog::{Catalog, ChallengeId},
    hints::{HintPolicy, HintPolicyRegistry},
    track::Challenge,
};
use quarry_store::progress::{Mark, ProgressRow};

use super::{
    ALL_OPEN, ALREADY_REVEALED, Hints, Next, OFF, OPEN_ALL_FIRST, hints, next, policy_id,
    policy_number, reveal_blocked, reveal_body,
};

fn challenge() -> Option<Challenge> {
    let (catalog, _) = Catalog::embedded();
    let id = ChallengeId::new("vinyl-vault", "first-spin");
    let (_, challenge) = catalog.challenge(&id)?;
    Some(challenge.clone())
}

fn row(wrong: u32, hints: u8) -> ProgressRow {
    ProgressRow {
        wrong,
        hints,
        ..ProgressRow::default()
    }
}

/// The section under policy `id`.
fn section(id: &str, wrong: u32, opened: u8) -> Option<Hints> {
    let policies = HintPolicyRegistry::standard();
    hints(policies.get(id), &challenge()?, &row(wrong, opened))
}

/// The next step under policy `id`.
fn step(id: &str, wrong: u32, opened: u8) -> Next {
    let policies = HintPolicyRegistry::standard();
    next(policies.get(id), &row(wrong, opened))
}

fn blocked(reason: &str) -> Next {
    Next::Blocked(reason.to_owned())
}

#[test]
fn nothing_is_open_at_first() {
    let hints = section("progressive", 0, 0).expect("a section");
    assert_eq!(hints.caption, "Hints");
    assert_eq!(hints.open, Vec::<String>::new());
    let locked = blocked("Hint 1 unlocks after 2 more wrong checks");
    assert_eq!(hints.next, Some(locked));
}

#[test]
fn only_opened_hints_are_there() {
    let challenge = challenge().expect("the challenge");
    let hints = section("always", 0, 2).expect("a section");
    assert_eq!(hints.caption, "Hint 2 of 3");
    assert_eq!(hints.open, challenge.hints[..2]);
    assert_eq!(hints.next, Some(Next::Show("Show hint 3".to_owned())));
}

#[test]
fn with_every_hint_open_there_is_no_next() {
    let hints = section("progressive", 4, 3).expect("a section");
    assert_eq!(hints.caption, "Hint 3 of 3");
    assert_eq!(hints.open.len(), 3);
    assert_eq!(hints.next, None);
}

#[test]
fn off_has_no_section_even_with_hints_open() {
    assert_eq!(section("off", 4, 3), None);
}

#[test]
fn the_next_hint_unlocks_shows_or_says_why_not() {
    assert_eq!(
        step("progressive", 1, 0),
        blocked("Hint 1 unlocks after 1 more wrong check")
    );
    assert_eq!(
        step("progressive", 2, 0),
        Next::Show("Show hint 1".to_owned())
    );
    assert_eq!(step("always", 0, 3), blocked(ALL_OPEN));
    assert_eq!(step("off", 9, 0), blocked(OFF));
}

/// Shows hints but never unlocks one.
struct Never;

impl HintPolicy for Never {
    fn id(&self) -> &'static str {
        "never"
    }

    fn label(&self) -> &'static str {
        "Never"
    }

    fn shows_hints(&self) -> bool {
        true
    }

    fn unlocked(&self, _: u32) -> usize {
        0
    }
}

#[test]
fn a_hint_wrong_checks_cant_unlock_is_just_locked() {
    assert_eq!(next(&Never, &row(0, 0)), blocked("Hint 1 is locked"));
}

#[test]
fn every_policy_has_its_own_number() {
    let policies = HintPolicyRegistry::standard();
    for policy in policies.policies() {
        let number = policy_number(policy.id());
        assert!(number.is_some(), "{} has no number", policy.id());
        assert_eq!(policy_id(number), policy.id());
    }
    assert_eq!(
        ["progressive", "always", "off"].map(policy_number),
        [Some(0), Some(1), Some(2)]
    );
}

#[test]
fn an_unknown_policy_has_no_number_and_an_unknown_number_is_progressive() {
    assert_eq!(policy_number("nope"), None);
    assert_eq!(policy_id(Some(9)), "progressive");
    assert_eq!(policy_id(None), "progressive");
}

/// Why the solution can't be revealed under policy `id`.
fn blocked_reveal(id: &str, opened: u8, revealed: bool) -> Option<&'static str> {
    let policies = HintPolicyRegistry::standard();
    let row = ProgressRow {
        revealed,
        ..row(9, opened)
    };
    reveal_blocked(policies.get(id), &row)
}

#[test]
fn the_solution_may_be_revealed_once_every_hint_is_open() {
    assert_eq!(
        blocked_reveal("progressive", 2, false),
        Some(OPEN_ALL_FIRST)
    );
    assert_eq!(blocked_reveal("progressive", 3, false), None);
    assert_eq!(blocked_reveal("always", 3, false), None);
    assert_eq!(blocked_reveal("always", 3, true), Some(ALREADY_REVEALED));
    assert_eq!(blocked_reveal("off", 3, false), Some(OFF));
    assert_eq!(blocked_reveal("off", 3, true), Some(OFF));
}

#[test]
fn the_section_offers_the_reveal_and_holds_the_solution_only_once_revealed() {
    let policies = HintPolicyRegistry::standard();
    let challenge = challenge().expect("the challenge");
    let of = |opened, revealed| {
        let row = ProgressRow {
            revealed,
            ..row(0, opened)
        };
        let hints = hints(policies.get("always"), &challenge, &row).expect("a section");
        (hints.can_reveal, hints.solution)
    };
    assert_eq!(of(2, false), (false, None));
    assert_eq!(of(3, false), (true, None));
    assert_eq!(of(3, true), (false, Some(challenge.solution.clone())));
}

#[test]
fn the_dialog_says_what_a_reveal_does_to_the_mark() {
    assert_eq!(
        reveal_body(Mark::Unsolved),
        "This solve will be marked as revealed. You can start over clean afterwards."
    );
    for mark in [Mark::Revealed, Mark::Hinted, Mark::Clean] {
        assert_eq!(reveal_body(mark), "Your solved mark won't change.");
    }
}
