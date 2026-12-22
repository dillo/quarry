//! How a track stands: how each of its challenges was solved.

use quarry_challenges::track::Track;
use quarry_store::progress::Mark;

/// One challenge's segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// How it was solved.
    pub mark: Mark,
    /// What it says on hover, such as "Crate digging: solved".
    pub tooltip: String,
}

/// A track's segments, seen from one of its challenges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    /// One per challenge, in play order.
    pub segments: Vec<Segment>,
    /// Which one is the challenge it is seen from.
    pub current: usize,
}

impl Standing {
    /// "3 of 5 solved"; help doesn't matter.
    pub fn solved(&self) -> String {
        let segments = self.segments.iter();
        let solved = segments.filter(|segment| segment.mark != Mark::Unsolved);
        format!("{} of {} solved", solved.count(), self.segments.len())
    }
}

/// How `track` stands when its challenges are marked `marks`, seen from
/// challenge `current`.
pub fn standing(track: &Track, marks: &[Mark], current: usize) -> Standing {
    let challenges = track.challenges.iter().zip(marks);
    let segments = challenges.map(|(challenge, mark)| Segment {
        mark: *mark,
        tooltip: format!(
            "{}: {}",
            challenge.title,
            how(*mark).unwrap_or("not solved yet")
        ),
    });
    Standing {
        segments: segments.collect(),
        current,
    }
}

/// A challenge's detail in the palette: challenge `number` of `count` in
/// `track`, such as "Vinyl Vault · 2 of 5 · solved".
pub fn detail(track: &str, number: usize, count: usize, mark: Mark) -> String {
    let place = format!("{track} · {number} of {count}");
    match how(mark) {
        Some(how) => format!("{place} · {how}"),
        None => place,
    }
}

/// How a challenge marked `mark` was solved, if it was.
fn how(mark: Mark) -> Option<&'static str> {
    match mark {
        Mark::Unsolved => None,
        Mark::Clean => Some("solved"),
        Mark::Hinted => Some("solved with hints"),
        Mark::Revealed => Some("solved, revealed"),
    }
}

#[cfg(test)]
mod tests;
