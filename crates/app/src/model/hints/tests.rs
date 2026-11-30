use quarry_challenges::{
    catalog::{Catalog, ChallengeId},
    hints::{HintPolicy, HintPolicyRegistry},
    track::Challenge,
};
use quarry_store::progress::ProgressRow;

use super::{ALL_OPEN, Hints, Next, OFF, hints, next, policy_id, policy_number};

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
