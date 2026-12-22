//! The streak: consecutive days with a solve that counts.

use std::collections::BTreeSet;

/// How many consecutive days among `days` end on `today`, or on the day
/// before when today doesn't count yet. Later days are ignored.
pub fn streak(days: &BTreeSet<i64>, today: i64) -> u32 {
    let end = if days.contains(&today) {
        today
    } else {
        today.saturating_sub(1)
    };
    let run = days
        .range(..=end)
        .rev()
        .zip(0_i64..)
        .take_while(|(day, back)| **day == end.saturating_sub(*back));
    u32::try_from(run.count()).unwrap_or(u32::MAX)
}

/// "1-day streak", "4-day streak".
pub fn label(streak: u32) -> String {
    format!("{streak}-day streak")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{label, streak};

    fn of(days: &[i64], today: i64) -> u32 {
        streak(&BTreeSet::from_iter(days.iter().copied()), today)
    }

    #[test]
    fn no_days_is_no_streak() {
        assert_eq!(of(&[], 10), 0);
    }

    #[test]
    fn consecutive_days_ending_today_count() {
        assert_eq!(of(&[10], 10), 1);
        assert_eq!(of(&[8, 9, 10], 10), 3);
    }

    #[test]
    fn a_streak_ending_yesterday_still_stands() {
        assert_eq!(of(&[8, 9], 10), 2);
    }

    #[test]
    fn a_missed_day_ends_it() {
        assert_eq!(of(&[7, 8], 10), 0);
        assert_eq!(of(&[6, 7, 9, 10], 10), 2);
    }

    #[test]
    fn days_after_today_are_ignored() {
        assert_eq!(of(&[9, 10, 11, 12], 10), 2);
        assert_eq!(of(&[11, 12], 10), 0);
    }

    #[test]
    fn it_is_labelled_in_days() {
        assert_eq!(label(1), "1-day streak");
        assert_eq!(label(4), "4-day streak");
    }
}
