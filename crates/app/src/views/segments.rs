//! Draws how a track stands, in the brief and on the solved card.

use quarry_store::progress::Mark;
use quarry_ui_kit::components::segments::{Segment, SegmentMark, Segments};

use crate::model::standing::Standing;

/// `standing`'s segments, as the element `id`.
pub fn segments(id: &'static str, standing: &Standing) -> Segments {
    let row = standing.segments.iter().map(|segment| Segment {
        mark: mark(segment.mark),
        tooltip: segment.tooltip.clone(),
    });
    Segments::new(id, row.collect()).current(standing.current)
}

fn mark(mark: Mark) -> SegmentMark {
    match mark {
        Mark::Unsolved => SegmentMark::Unsolved,
        Mark::Revealed => SegmentMark::Revealed,
        Mark::Hinted => SegmentMark::Hinted,
        Mark::Clean => SegmentMark::Clean,
    }
}

#[cfg(test)]
mod tests {
    use quarry_store::progress::Mark;
    use quarry_ui_kit::components::segments::SegmentMark;

    use super::mark;

    #[test]
    fn every_mark_has_its_segment() {
        let marks = [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean];
        assert_eq!(
            marks.map(mark),
            [
                SegmentMark::Unsolved,
                SegmentMark::Revealed,
                SegmentMark::Hinted,
                SegmentMark::Clean
            ]
        );
    }
}
