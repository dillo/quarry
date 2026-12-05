//! Draws the workspace: sidebar, the query tab, status bar.

use std::time::Instant;

use gpui_kit::{
    AnyElement, BoxShadow, Context, Div, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Stateful, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    component::tooltip::Tooltip, div, point, prelude::FluentBuilder, px,
};
use quarry_ui_kit::{
    Aurora, Colors, Pulse, Role,
    components::{
        status_bar::StatusBar,
        surface::{sidebar_surface, window_background},
    },
    tokens::{chrome, space, text},
};

use super::{INSPECTOR_WIDTH, SIDEBAR_WIDTH, Workspace};
use crate::{
    model::{
        format,
        status::{self, SaveWarning},
    },
    shell::actions::WORKSPACE,
};

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let pulsing = self.animate(now, window, cx);
        let colors = Aurora::colors(cx);
        div()
            .id("workspace")
            .key_context(WORKSPACE)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::run_statement))
            .on_action(cx.listener(Self::run_all))
            .on_action(cx.listener(Self::explain))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::new_tab))
            .on_action(cx.listener(Self::close_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::toggle_inspector))
            .on_action(cx.listener(Self::focus_sidebar))
            .on_action(cx.listener(Self::focus_editor))
            .on_action(cx.listener(Self::cycle_theme))
            .on_action(cx.listener(Self::copy_tsv))
            .on_action(cx.listener(Self::copy_csv))
            .on_action(cx.listener(Self::copy_json))
            .on_action(cx.listener(Self::open_palette))
            .map(|root| Self::challenge_actions(root, cx))
            .size_full()
            .relative()
            .flex()
            .bg(window_background(&colors))
            .text_color(colors.get(Role::Text))
            .when(self.sidebar_open, |root| root.child(self.sidebar(cx)))
            .child(self.center(cx))
            .when(self.inspector_open, |root| root.child(self.inspector(cx)))
            .children(pulsing.map(|pulse| glow(pulse.opacity(now), &colors)))
    }
}

/// The aurora pulse: teal light glowing in from the window's edges, at
/// `opacity` of its peak. It has no hitbox, so clicks pass through.
fn glow(opacity: f32, colors: &Colors) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .shadow(vec![BoxShadow {
            color: colors.get(Role::Pulse).opacity(opacity * GLOW_STRENGTH),
            offset: point(px(0.), px(0.)),
            blur_radius: px(GLOW_BLUR),
            spread_radius: px(0.),
            inset: true,
        }])
        .into_any_element()
}

/// How far the glow reaches into the window.
const GLOW_BLUR: f32 = 64.0;

/// The glow's alpha at its peak.
const GLOW_STRENGTH: f32 = 0.6;

impl Workspace {
    /// `root`, handling the challenge commands.
    fn challenge_actions(root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::check_answer))
            .on_action(cx.listener(Self::previous_challenge))
            .on_action(cx.listener(Self::next_challenge))
            .on_action(cx.listener(Self::show_next_hint))
            .on_action(cx.listener(Self::reveal_solution))
            .on_action(cx.listener(Self::start_over_clean))
            .on_action(cx.listener(Self::hints_progressive))
            .on_action(cx.listener(Self::hints_always))
            .on_action(cx.listener(Self::hints_off))
    }

    /// The pulse still running at `now`; a finished one is cleared. While
    /// it or the theme's cross-fade runs, the window keeps drawing frames.
    fn animate(&mut self, now: Instant, window: &mut Window, cx: &Context<Self>) -> Option<Pulse> {
        self.pulse = self.pulse.filter(|pulse| !pulse.is_done(now));
        if Aurora::is_transitioning(cx) || self.pulse.is_some() {
            window.request_animation_frame();
        }
        self.pulse
    }

    fn sidebar(&self, cx: &Context<Self>) -> AnyElement {
        let colors = Aurora::colors(cx);
        sidebar_surface(&colors)
            .id("sidebar")
            .track_focus(&self.sidebar_focus)
            .tab_group()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .pt(px(chrome::TITLEBAR_HEIGHT))
            .px(px(space::SM))
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(
                div()
                    .px(px(space::SM))
                    .text_size(px(text::CAPTION))
                    .text_color(colors.get(Role::TextMuted))
                    .child("TABLES"),
            )
            .child(self.schema.clone())
            .into_any_element()
    }

    /// The right column: the first inspector view that applies.
    fn inspector(&self, cx: &Context<Self>) -> AnyElement {
        let colors = Aurora::colors(cx);
        let view = self.inspector.pick(self);
        sidebar_surface(&colors)
            .id("inspector")
            .w(px(INSPECTOR_WIDTH))
            .flex_none()
            .h_full()
            .pt(px(chrome::TITLEBAR_HEIGHT))
            .px(px(space::MD))
            .pb(px(space::MD))
            .children(view.map(|view| view.render(self, cx)))
            .test_support()
            .into_any_element()
    }

    fn center(&self, cx: &Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .child(self.tab_strip(cx))
            .child(
                div()
                    .flex_1()
                    .px(px(space::MD))
                    .pb(px(space::SM))
                    .child(self.active_tab().clone()),
            )
            .child(self.status_bar(cx))
            .into_any_element()
    }

    fn status_bar(&self, cx: &Context<Self>) -> AnyElement {
        let tab = self.active_tab().read(cx);
        let output = tab.output(cx);
        let summary = status::run_summary(output, output.elapsed(Instant::now()));
        let cursor = tab.editor().read(cx).cursor_position();
        let place = format::position(cursor.line, cursor.character);
        let mut bar = StatusBar::new().left(format!("● {}", self.database()));
        let (drafts, progress) = (self.drafts_problem(), self.progress_problem());
        if let Some(warning) = status::save_warning(drafts, progress) {
            bar = bar.left(save_warning(&warning));
        }
        if let Some(note) = self.note() {
            bar = bar.left(copy_note(note));
        }
        div()
            .id("status")
            .child(bar.right(format!("{summary} · {place}")))
            .into_any_element()
    }
}

/// The quiet warning that something isn't being saved, with the reason on
/// hover.
fn save_warning(warning: &SaveWarning) -> AnyElement {
    let reason = SharedString::from(warning.reason.clone());
    div()
        .id("drafts-warning")
        .child(warning.text)
        .tooltip(move |window, cx| Tooltip::new(reason.clone()).build(window, cx))
        .test_support()
        .into_any_element()
}

/// What the last copy took, as in "Copied 12 rows as CSV".
fn copy_note(note: &str) -> AnyElement {
    div()
        .id("copy-note")
        .child(note.to_owned())
        .test_support()
        .into_any_element()
}
