//! Progress segments: one bar per challenge of a track, marked with how it
//! was solved. Marks differ in shape as well as color.

use gpui_kit::{
    AnyElement, App, BoxShadow, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    component::tooltip::Tooltip, div, point, prelude::FluentBuilder, px,
};

use crate::{
    Aurora,
    palette::{Colors, Role},
    tokens::{radius, space},
};

/// How tall a segment is.
pub const HEIGHT: f32 = 5.0;
/// How tall the current segment is.
pub const CURRENT_HEIGHT: f32 = 9.0;
/// The amber dot's size, above its segment.
const DOT: f32 = 4.0;
/// How far a glowing segment's light reaches.
const GLOW_BLUR: f32 = 10.0;
/// The opacity of an unsolved segment's fill. It marks absence, so it is
/// faint on purpose.
const UNSOLVED: f32 = 0.3;

/// How a segment is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentMark {
    /// Not solved: a dim fill.
    Unsolved,
    /// Solved without help: a teal fill.
    Clean,
    /// Solved with hints: a teal fill under an amber dot.
    Hinted,
    /// Solved after a reveal: a teal outline.
    Revealed,
}

/// What draws a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkStyle {
    /// The fill, unless the segment is hollow.
    pub fill: Option<Role>,
    /// The outline, for a hollow segment.
    pub outline: Option<Role>,
    /// The dot above it.
    pub dot: Option<Role>,
}

impl SegmentMark {
    /// What draws this mark; an unsolved segment has nothing but its dim
    /// fill.
    pub fn style(self) -> MarkStyle {
        let (fill, outline, dot) = match self {
            Self::Unsolved => (None, None, None),
            Self::Clean => (Some(Role::Success), None, None),
            Self::Hinted => (Some(Role::Success), None, Some(Role::Warning)),
            Self::Revealed => (None, Some(Role::Success), None),
        };
        MarkStyle { fill, outline, dot }
    }
}

/// One challenge's segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// How it is marked.
    pub mark: SegmentMark,
    /// What it says on hover, such as "Crate digging: solved".
    pub tooltip: String,
}

/// A row of segments.
#[derive(IntoElement)]
pub struct Segments {
    id: ElementId,
    row: Vec<Segment>,
    current: Option<usize>,
    glow: f32,
}

impl Segments {
    /// `segments` in a row, left to right.
    pub fn new(id: impl Into<ElementId>, segments: Vec<Segment>) -> Self {
        Self {
            id: id.into(),
            row: segments,
            current: None,
            glow: 0.0,
        }
    }

    /// Makes segment `index` taller.
    #[must_use]
    pub fn current(mut self, index: usize) -> Self {
        self.current = Some(index);
        self
    }

    /// Lights the current segment, from 0 to 1.
    #[must_use]
    pub fn glow(mut self, strength: f32) -> Self {
        self.glow = strength;
        self
    }
}

impl RenderOnce for Segments {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = Aurora::colors(cx);
        let (current, glow) = (self.current, self.glow);
        div()
            .id(self.id)
            .w_full()
            .flex()
            .items_end()
            .gap(px(space::XS))
            .children(self.row.into_iter().enumerate().map(|(index, segment)| {
                let current = current == Some(index);
                let glow = if current { glow } else { 0.0 };
                column(index, segment, height(current), glow, &colors)
            }))
            .test_support()
    }
}

/// How tall a segment is.
fn height(current: bool) -> f32 {
    if current { CURRENT_HEIGHT } else { HEIGHT }
}

/// A segment's dot over its bar, with its tooltip. The dot's space is kept
/// without one, so a row is as tall whatever its marks.
fn column(index: usize, segment: Segment, height: f32, glow: f32, colors: &Colors) -> AnyElement {
    let style = segment.mark.style();
    let tooltip = SharedString::from(segment.tooltip);
    div()
        .id(index)
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .size(px(DOT))
                .rounded(px(radius::PILL))
                .when_some(style.dot, |dot, role| dot.bg(colors.get(role))),
        )
        .child(bar(style, height, glow, colors))
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .into_any_element()
}

/// A segment's bar, lit by `glow`.
fn bar(style: MarkStyle, height: f32, glow: f32, colors: &Colors) -> AnyElement {
    let hollow = style.outline.is_some();
    div()
        .w_full()
        .h(px(height))
        .rounded(px(radius::PILL))
        .when_some(style.fill, |bar, role| bar.bg(colors.get(role)))
        .when_some(style.outline, |bar, role| {
            bar.border_1().border_color(colors.get(role))
        })
        .when(style.fill.is_none() && !hollow, |bar| {
            bar.bg(colors.get(Role::TextMuted).opacity(UNSOLVED))
        })
        .when(glow > 0.0, |bar| bar.shadow(vec![light(glow, colors)]))
        .into_any_element()
}

/// The light around a glowing segment.
fn light(strength: f32, colors: &Colors) -> BoxShadow {
    BoxShadow {
        color: colors.get(Role::Pulse).opacity(strength),
        offset: point(px(0.), px(0.)),
        blur_radius: px(GLOW_BLUR),
        spread_radius: px(0.),
        inset: false,
    }
}

#[cfg(test)]
mod tests {
    use super::{CURRENT_HEIGHT, HEIGHT, MarkStyle, SegmentMark, height};
    use crate::palette::Role;

    #[test]
    fn every_mark_is_drawn_differently_without_relying_on_color() {
        let style = |fill, outline, dot| MarkStyle { fill, outline, dot };
        let teal = Some(Role::Success);
        assert_eq!(SegmentMark::Unsolved.style(), style(None, None, None));
        assert_eq!(SegmentMark::Clean.style(), style(teal, None, None));
        assert_eq!(
            SegmentMark::Hinted.style(),
            style(teal, None, Some(Role::Warning))
        );
        assert_eq!(SegmentMark::Revealed.style(), style(None, teal, None));
    }

    #[test]
    fn the_current_segment_is_taller() {
        assert!((height(true) - CURRENT_HEIGHT).abs() < f32::EPSILON);
        assert!((height(false) - HEIGHT).abs() < f32::EPSILON);
    }
}
