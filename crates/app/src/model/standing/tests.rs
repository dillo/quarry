use quarry_challenges::catalog::Catalog;
use quarry_store::progress::Mark;

use super::{Standing, detail, standing};

fn vinyl(marks: &[Mark], current: usize) -> Option<Standing> {
    let (catalog, _) = Catalog::embedded();
    let track = catalog.track("vinyl-vault")?;
    Some(standing(track, marks, current))
}

const MARKS: [Mark; 5] = [
    Mark::Clean,
    Mark::Unsolved,
    Mark::Hinted,
    Mark::Revealed,
    Mark::Unsolved,
];

#[test]
fn every_challenge_has_a_segment_that_says_how_it_was_solved() {
    let standing = vinyl(&MARKS, 1).expect("the track");
    let tooltips: Vec<&str> = standing
        .segments
        .iter()
        .map(|segment| segment.tooltip.as_str())
        .collect();
    assert_eq!(
        tooltips,
        [
            "First spin: solved",
            "Crate digging: not solved yet",
            "New arrivals: solved with hints",
            "Every genre: solved, revealed",
            "Unknown origins: not solved yet",
        ]
    );
    let marks: Vec<Mark> = standing.segments.iter().map(|s| s.mark).collect();
    assert_eq!(marks, MARKS);
    assert_eq!(standing.current, 1);
}

#[test]
fn assisted_solves_count_as_solved() {
    let solved = |marks: &[Mark]| vinyl(marks, 0).map(|standing| standing.solved());
    assert_eq!(solved(&MARKS).as_deref(), Some("3 of 5 solved"));
    let none = solved(&[Mark::Unsolved; 5]);
    assert_eq!(none.as_deref(), Some("0 of 5 solved"));
}

#[test]
fn the_palette_tells_the_place_and_how_it_was_solved() {
    assert_eq!(
        detail("Vinyl Vault", 2, 5, Mark::Unsolved),
        "Vinyl Vault · 2 of 5"
    );
    let ends = [Mark::Clean, Mark::Hinted, Mark::Revealed].map(|mark| detail("T", 1, 1, mark));
    assert_eq!(
        ends,
        [
            "T · 1 of 1 · solved",
            "T · 1 of 1 · solved with hints",
            "T · 1 of 1 · solved, revealed"
        ]
    );
}
