use super::{HintPolicy, HintPolicyRegistry, HintState, LOOKAHEAD, can_reveal, hint_states};

const FAR: HintState = HintState::Locked { more_wrong: None };

fn locked(more: u32) -> HintState {
    HintState::Locked {
        more_wrong: Some(more),
    }
}

fn unlocked(id: &str) -> Vec<usize> {
    let policies = HintPolicyRegistry::standard();
    (0..6).map(|n| policies.get(id).unlocked(n)).collect()
}

/// Where the hints stand under policy `id`.
fn states(id: &str, wrong: u32, opened: usize) -> [HintState; 3] {
    let policies = HintPolicyRegistry::standard();
    hint_states(policies.get(id), wrong, opened)
}

#[test]
fn progressive_unlocks_one_hint_per_wrong_check_after_the_first() {
    assert_eq!(unlocked("progressive"), [0, 0, 1, 2, 3, 3]);
    let policies = HintPolicyRegistry::standard();
    assert_eq!(policies.get("progressive").unlocked(u32::MAX), 3);
}

#[test]
fn always_unlocks_every_hint_and_off_none() {
    assert_eq!(unlocked("always"), [3; 6]);
    assert_eq!(unlocked("off"), [0; 6]);
}

#[test]
fn the_registry_lists_the_policies_default_first() {
    let policies = HintPolicyRegistry::standard();
    let all: Vec<(&str, &str, bool)> = policies
        .policies()
        .map(|policy| (policy.id(), policy.label(), policy.shows_hints()))
        .collect();
    assert_eq!(
        all,
        [
            ("progressive", "Progressive", true),
            ("always", "Always Available", true),
            ("off", "Off", false)
        ]
    );
}

#[test]
fn an_unknown_policy_is_progressive() {
    let policies = HintPolicyRegistry::standard();
    assert_eq!(policies.get("off").id(), "off");
    assert_eq!(policies.get("nope").id(), "progressive");
}

#[test]
fn the_next_hint_says_how_many_more_wrong_checks_it_takes() {
    assert_eq!(states("progressive", 0, 0), [locked(2), FAR, FAR]);
    assert_eq!(states("progressive", 1, 0), [locked(1), FAR, FAR]);
    assert_eq!(
        states("progressive", 2, 0),
        [HintState::Available, FAR, FAR]
    );
    assert_eq!(
        states("progressive", 2, 1),
        [HintState::Open, locked(1), FAR]
    );
}

#[test]
fn hints_open_in_order_however_many_are_unlocked() {
    assert_eq!(states("always", 0, 0), [HintState::Available, FAR, FAR]);
    assert_eq!(
        states("always", 0, 2),
        [HintState::Open, HintState::Open, HintState::Available]
    );
    assert_eq!(states("always", 0, 3), [HintState::Open; 3]);
}

#[test]
fn an_opened_hint_stays_open_under_a_stricter_policy() {
    assert_eq!(
        states("progressive", 0, 1),
        [HintState::Open, locked(3), FAR]
    );
    assert_eq!(states("off", 9, 1), [HintState::Open, FAR, FAR]);
}

/// Unlocks the first hint after this many wrong checks.
struct After(u32);

impl HintPolicy for After {
    fn id(&self) -> &'static str {
        "after"
    }

    fn label(&self) -> &'static str {
        "After"
    }

    fn shows_hints(&self) -> bool {
        true
    }

    fn unlocked(&self, wrong: u32) -> usize {
        usize::from(wrong >= self.0)
    }
}

#[test]
fn the_count_reaches_the_end_of_the_lookahead_and_no_further() {
    let state = |n| hint_states(&After(n), 0, 0)[0];
    assert_eq!(state(LOOKAHEAD), locked(LOOKAHEAD));
    assert_eq!(state(LOOKAHEAD + 1), FAR);
}

#[test]
fn the_solution_needs_every_hint_open_and_hints_shown() {
    let policies = HintPolicyRegistry::standard();
    assert!(!can_reveal(policies.get("progressive"), 2));
    assert!(can_reveal(policies.get("progressive"), 3));
    assert!(can_reveal(policies.get("always"), 3));
    assert!(!can_reveal(policies.get("off"), 3));
}
