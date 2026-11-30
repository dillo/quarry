//! The brief's hints section. Its text is plain, so it can't be selected,
//! copied or dragged into the editor.

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, TestSupportExt,
    div, px,
};
use quarry_challenges::track::HINT_COUNT;
use quarry_ui_kit::{
    Aurora, Role,
    components::button::Button,
    palette::Colors,
    tokens::{MONO_FONT, radius, space, text},
};

use super::brief::caption;
use crate::{
    model::hints::{Hints, Next},
    views::workspace::Workspace,
};

/// The id of the hints section.
pub const HINTS: &str = "brief-hints";
/// The id of the Show hint button.
pub const SHOW_HINT: &str = "brief-show-hint";
/// The id of the Reveal solution button.
pub const REVEAL: &str = "brief-reveal";
/// The id of the revealed solution.
pub const SOLUTION: &str = "brief-solution";

/// The size of a hint's dot.
const DOT: f32 = 6.0;
/// The opacity of a dot whose hint isn't open.
const CLOSED: f32 = 0.3;

/// The dots, the open hints and the next step.
pub(super) fn section(hints: &Hints, cx: &Context<Workspace>) -> AnyElement {
    let colors = Aurora::colors(cx);
    let cards = hints
        .open
        .iter()
        .enumerate()
        .map(|(index, hint)| card(hint, is_code(index), &colors));
    div()
        .id(HINTS)
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(caption(hints.caption.clone(), &colors))
        .child(dots(hints.open.len(), &colors))
        .children(cards)
        .children(hints.next.as_ref().map(|next| step(next, cx)))
        .children(hints.can_reveal.then(|| reveal(cx)))
        .children(hints.solution.as_ref().map(|sql| solution(sql, &colors)))
        .test_support()
        .into_any_element()
}

/// Whether hint `index` is the skeleton, the last one.
fn is_code(index: usize) -> bool {
    index + 1 == HINT_COUNT
}

/// One dot per hint, amber for the open ones.
fn dots(open: usize, colors: &Colors) -> AnyElement {
    let dot = |index: usize| {
        let color = if index < open {
            colors.get(Role::Warning)
        } else {
            colors.get(Role::TextMuted).opacity(CLOSED)
        };
        div().size(px(DOT)).rounded(px(radius::PILL)).bg(color)
    };
    div()
        .flex()
        .gap(px(space::XS))
        .children((0..HINT_COUNT).map(dot))
        .into_any_element()
}

/// `content` on a quiet card, in the code font when it is code.
fn card(content: &str, code: bool, colors: &Colors) -> AnyElement {
    let card = div()
        .p(px(space::SM))
        .rounded(px(radius::SM))
        .border_1()
        .border_color(colors.get(Role::Border))
        .text_color(colors.get(Role::TextSecondary))
        .child(content.to_owned());
    if code {
        return card
            .font_family(MONO_FONT)
            .text_size(px(text::SMALL))
            .into_any_element();
    }
    card.into_any_element()
}

/// The Show hint button, or why the next hint is locked.
fn step(next: &Next, cx: &Context<Workspace>) -> AnyElement {
    match next {
        Next::Show(label) => div()
            .flex()
            .child(
                Button::new(SHOW_HINT, label.clone())
                    .on_click(cx.listener(Workspace::click_next_hint)),
            )
            .into_any_element(),
        Next::Blocked(reason) => div()
            .text_size(px(text::SMALL))
            .text_color(Aurora::colors(cx).get(Role::TextMuted))
            .child(reason.clone())
            .into_any_element(),
    }
}

/// The Reveal solution button.
fn reveal(cx: &Context<Workspace>) -> AnyElement {
    div()
        .flex()
        .child(
            Button::new(REVEAL, "Reveal solution…").on_click(cx.listener(Workspace::click_reveal)),
        )
        .into_any_element()
}

/// The revealed solution.
fn solution(sql: &str, colors: &Colors) -> AnyElement {
    div()
        .id(SOLUTION)
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(caption("Solution".to_owned(), colors))
        .child(card(sql, true, colors))
        .test_support()
        .into_any_element()
}
