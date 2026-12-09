//! Components rendered in a headless window: layout, ids and click callbacks.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext,
    TestSupportExt, VisualTestContext, Window, div, px, test::TestWindowExt,
};
use quarry_ui_kit::{
    Aurora, Colors, Preference,
    components::{
        badge::{Badge, Tone},
        button::{Button, ButtonVariant},
        segmented::SegmentedControl,
        segments::{Segment, SegmentMark, Segments},
        sidebar_item::SidebarItem,
        status_bar::StatusBar,
        surface::{glass_panel, sidebar_surface, window_background},
        tabs::{Tab, tab_bar},
    },
};

/// Records clicks and the last segment chosen.
#[derive(Default)]
struct Probe {
    clicks: Cell<usize>,
    segment: Cell<Option<usize>>,
    tab_clicks: Cell<usize>,
    row_clicks: Cell<usize>,
}

struct Gallery {
    probe: Rc<Probe>,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = Aurora::colors(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(window_background(&colors))
            .child(self.navigation(&colors))
            .child(glass_panel(&colors).child(Badge::new("JOIN", Tone::Accent)))
            .child(self.controls())
            .child(
                div().id("status").test_support().child(
                    StatusBar::new()
                        .left("● Playground")
                        .right("4 rows · 2.1 ms"),
                ),
            )
    }
}

impl Gallery {
    fn navigation(&self, colors: &Colors) -> impl IntoElement {
        let (row, tab) = (Rc::clone(&self.probe), Rc::clone(&self.probe));
        div()
            .child(
                sidebar_surface(colors).child(
                    SidebarItem::new("item", "astronauts")
                        .trailing("42")
                        .selected(true)
                        .on_click(move |_, _, _| row.row_clicks.set(row.row_clicks.get() + 1)),
                ),
            )
            .child(
                tab_bar()
                    .child(
                        Tab::new("tab", "Scratch")
                            .selected(true)
                            .on_click(move |_, _, _| tab.tab_clicks.set(tab.tab_clicks.get() + 1)),
                    )
                    .child(Tab::new("tab-2", "Query 2")),
            )
    }

    fn controls(&self) -> impl IntoElement {
        let (clicks, segment) = (Rc::clone(&self.probe), Rc::clone(&self.probe));
        div()
            .child(
                Button::new("run", "Run")
                    .variant(ButtonVariant::Primary)
                    .shortcut("⌘↵")
                    .on_click(move |_, _, _| clicks.clicks.set(clicks.clicks.get() + 1)),
            )
            .child(
                SegmentedControl::new("mode", ["Playground", "Connections"])
                    .on_change(move |index, _, _| segment.segment.set(Some(index))),
            )
            .child(SegmentedControl::new("plain", ["One", "Two"]))
    }
}

fn open(cx: &mut TestAppContext) -> (&mut VisualTestContext, Rc<Probe>) {
    let installed = cx.update(|cx| {
        gpui_kit::init(cx);
        Aurora::install(Preference::Dark, cx)
    });
    assert_eq!(installed, Ok(()));
    let probe = Rc::new(Probe::default());
    let view_probe = Rc::clone(&probe);
    let (_, cx) = cx.add_window_view(move |_, _| Gallery { probe: view_probe });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, probe)
}

#[gpui_kit::test]
fn every_component_lays_out_with_a_visible_size(cx: &mut TestAppContext) {
    let (cx, _) = open(cx);
    cx.update(|window, _| {
        for id in ["item", "tab", "tab-2", "run", "mode", "status"] {
            let bounds = window.find(id).bounds();
            assert!(
                bounds.size.width > px(0.) && bounds.size.height > px(0.),
                "{id}: {bounds:?}"
            );
        }
    });
}

#[gpui_kit::test]
fn clicking_a_button_runs_its_handler(cx: &mut TestAppContext) {
    let (cx, probe) = open(cx);
    cx.update(|window, cx| window.click("run", cx));
    assert_eq!(probe.clicks.get(), 1);
}

#[gpui_kit::test]
fn a_segment_reports_its_index(cx: &mut TestAppContext) {
    let (cx, probe) = open(cx);
    cx.update(|window, cx| window.within("mode").click(("segment", 1_usize), cx));
    assert_eq!(probe.segment.get(), Some(1));
    cx.update(|window, cx| window.within("mode").click(("segment", 0_usize), cx));
    assert_eq!(probe.segment.get(), Some(0));
}

#[gpui_kit::test]
fn the_selected_tab_sits_left_of_the_next(cx: &mut TestAppContext) {
    let (cx, _) = open(cx);
    cx.update(|window, _| {
        let (first, second) = (window.find("tab").bounds(), window.find("tab-2").bounds());
        assert!(first.origin.x < second.origin.x);
        assert_eq!(first.origin.y, second.origin.y);
    });
}

#[gpui_kit::test]
fn clicking_a_tab_runs_its_handler(cx: &mut TestAppContext) {
    let (cx, probe) = open(cx);
    cx.update(|window, cx| window.click("tab", cx));
    assert_eq!(probe.tab_clicks.get(), 1);
}

#[gpui_kit::test]
fn clicking_a_sidebar_row_runs_its_handler(cx: &mut TestAppContext) {
    let (cx, probe) = open(cx);
    cx.update(|window, cx| window.click("item", cx));
    assert_eq!(probe.row_clicks.get(), 1);
}

#[gpui_kit::test]
fn a_segmented_control_without_a_handler_ignores_clicks(cx: &mut TestAppContext) {
    let (cx, probe) = open(cx);
    cx.update(|window, cx| window.within("plain").click(("segment", 1_usize), cx));
    assert_eq!(probe.segment.get(), None);
    assert_eq!((probe.clicks.get(), probe.tab_clicks.get()), (0, 0));
    assert_eq!(probe.row_clicks.get(), 0);
}

/// A row of segments per mark, each named after its place in [`MARKS`].
struct Rows;

const MARKS: [SegmentMark; 4] = [
    SegmentMark::Unsolved,
    SegmentMark::Clean,
    SegmentMark::Hinted,
    SegmentMark::Revealed,
];

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |(index, mark)| {
            let segment = |mark| Segment {
                mark,
                tooltip: String::new(),
            };
            let row = vec![segment(SegmentMark::Clean), segment(mark)];
            [0, 1].map(|current| {
                Segments::new(("row", 2 * index + current), row.clone()).current(current)
            })
        };
        div().children(MARKS.into_iter().enumerate().flat_map(row))
    }
}

#[gpui_kit::test]
fn a_row_of_segments_is_as_tall_whatever_the_marks(cx: &mut TestAppContext) {
    let installed = cx.update(|cx| {
        gpui_kit::init(cx);
        Aurora::install(Preference::Dark, cx)
    });
    assert_eq!(installed, Ok(()));
    let (_, cx) = cx.add_window_view(|_, _| Rows);
    let heights = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let rows = 0..2 * MARKS.len();
        rows.map(|row| window.find(("row", row)).bounds().size.height)
            .collect::<Vec<_>>()
    });
    assert_eq!(heights, vec![heights[0]; 2 * MARKS.len()]);
    assert!(heights[0] > px(0.));
}
