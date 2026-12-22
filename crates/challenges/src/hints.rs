//! Progressive hints (parent spec §5.5): which hints are open, which may be
//! opened next, and when the solution may be revealed.
//!
//! Each rule is a [`HintPolicy`] in the [`HintPolicyRegistry`]; adding one
//! is a new policy and one line in [`HintPolicyRegistry::standard`].

use std::cmp::Ordering;

use crate::track::HINT_COUNT;

/// How far ahead [`hint_states`] looks for the wrong check that unlocks
/// the next hint.
const LOOKAHEAD: u32 = 16;

/// When hints unlock.
pub trait HintPolicy: Send + Sync {
    /// Its stable id, such as "progressive".
    fn id(&self) -> &'static str;

    /// What the menu and the palette call it.
    fn label(&self) -> &'static str;

    /// Whether the brief shows hints at all.
    fn shows_hints(&self) -> bool;

    /// How many hints `wrong` wrong checks unlock, up to [`HINT_COUNT`].
    fn unlocked(&self, wrong: u32) -> usize;
}

/// Hint 1 after two wrong checks, then one more per wrong check.
struct Progressive;

impl HintPolicy for Progressive {
    fn id(&self) -> &'static str {
        "progressive"
    }

    fn label(&self) -> &'static str {
        "Progressive"
    }

    fn shows_hints(&self) -> bool {
        true
    }

    fn unlocked(&self, wrong: u32) -> usize {
        usize::try_from(wrong.saturating_sub(1)).map_or(HINT_COUNT, |n| n.min(HINT_COUNT))
    }
}

/// Every hint from the start.
struct Always;

impl HintPolicy for Always {
    fn id(&self) -> &'static str {
        "always"
    }

    fn label(&self) -> &'static str {
        "Always Available"
    }

    fn shows_hints(&self) -> bool {
        true
    }

    fn unlocked(&self, _: u32) -> usize {
        HINT_COUNT
    }
}

/// No hints.
struct Off;

impl HintPolicy for Off {
    fn id(&self) -> &'static str {
        "off"
    }

    fn label(&self) -> &'static str {
        "Off"
    }

    fn shows_hints(&self) -> bool {
        false
    }

    fn unlocked(&self, _: u32) -> usize {
        0
    }
}

/// The policies, the default first.
pub struct HintPolicyRegistry {
    policies: Vec<Box<dyn HintPolicy>>,
}

impl HintPolicyRegistry {
    /// Progressive, Always Available and Off.
    pub fn standard() -> Self {
        Self {
            policies: vec![Box::new(Progressive), Box::new(Always), Box::new(Off)],
        }
    }

    /// Every policy, the default first.
    pub fn policies(&self) -> impl Iterator<Item = &dyn HintPolicy> {
        self.policies.iter().map(AsRef::as_ref)
    }

    /// The policy with id `id`, or Progressive for an unknown id.
    pub fn get(&self, id: &str) -> &dyn HintPolicy {
        self.policies()
            .find(|policy| policy.id() == id)
            .unwrap_or(&Progressive)
    }
}

/// Where one hint stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintState {
    /// It has been opened.
    Open,
    /// It may be opened now.
    Available,
    /// It can't be opened yet.
    Locked {
        /// For the next hint, how many more wrong checks unlock it, if
        /// wrong checks can.
        more_wrong: Option<u32>,
    },
}

/// Where each hint stands under `policy` after `wrong` wrong checks, when
/// the first `opened` hints are open. An opened hint stays open whatever
/// the policy says, and only the next one can be available.
pub fn hint_states(policy: &dyn HintPolicy, wrong: u32, opened: usize) -> [HintState; HINT_COUNT] {
    std::array::from_fn(|index| match index.cmp(&opened) {
        Ordering::Less => HintState::Open,
        Ordering::Equal => next_state(policy, wrong, opened),
        Ordering::Greater => HintState::Locked { more_wrong: None },
    })
}

/// Where the next hint stands, when `opened` hints are open.
fn next_state(policy: &dyn HintPolicy, wrong: u32, opened: usize) -> HintState {
    if policy.unlocked(wrong) > opened {
        return HintState::Available;
    }
    HintState::Locked {
        more_wrong: (1..=LOOKAHEAD)
            .find(|more| policy.unlocked(wrong.saturating_add(*more)) > opened),
    }
}

/// Whether the solution may be revealed: the policy shows hints and all of
/// them are open.
pub fn can_reveal(policy: &dyn HintPolicy, opened: usize) -> bool {
    policy.shows_hints() && opened >= HINT_COUNT
}

#[cfg(test)]
mod tests;
