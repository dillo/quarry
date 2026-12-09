//! Revealing the active challenge's solution, after a confirmation, and
//! starting a challenge over to solve it without help.

use std::rc::Rc;

use gpui_kit::{
    App, ClickEvent, Context, FocusHandle, ParentElement, Window,
    component::{WindowExt, button::Button, dialog::DialogFooter},
    px,
};
use quarry_challenges::catalog::ChallengeId;

use super::{HINTS_NEED_A_CHALLENGE, Workspace};
use crate::{
    model::hints,
    shell::actions::{FocusEditor, RevealSolution, StartOverClean},
};

/// What Start Over Clean says when the active challenge has no assisted
/// solve.
pub const NOTHING_TO_START_OVER: &str = "Nothing to start over";
/// The id of the dialog's Reveal button.
pub const REVEAL_CONFIRM: &str = "reveal-confirm";
/// The id of the dialog's Cancel button.
pub const REVEAL_CANCEL: &str = "reveal-cancel";

/// The dialog's title.
const TITLE: &str = "Reveal the solution?";
/// The dialog's width.
const WIDTH: f32 = 400.0;

impl Workspace {
    /// Asks whether to reveal the active challenge's solution, or says in
    /// the status bar why it can't be.
    pub fn ask_to_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_challenge().cloned() else {
            self.show_note(HINTS_NEED_A_CHALLENGE.to_owned(), cx);
            return;
        };
        let row = self.challenges.progress.of(&id);
        if let Some(reason) = hints::reveal_blocked(self.hint_policy(), &row) {
            self.show_note(reason.to_owned(), cx);
            return;
        }
        open_dialog(id, hints::reveal_body(row.mark), window, cx);
    }

    /// Reveals challenge `id`'s solution.
    fn reveal(&mut self, id: &ChallengeId, cx: &mut Context<Self>) {
        if let Some(change) = self.challenges.progress.reveal(id) {
            self.keep(change, cx);
        }
        cx.notify();
    }

    /// Starts the active challenge over and focuses its editor, so ⌘Z
    /// brings the text back, or says in the status bar that there is
    /// nothing to start over.
    pub fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.active_challenge().cloned();
        let playing = id.zip(self.active_challenge_details());
        let started = playing.and_then(|(id, (_, challenge))| {
            let change = self.challenges.progress.start_over(&id)?;
            Some((change, challenge))
        });
        let Some((change, challenge)) = started else {
            self.show_note(NOTHING_TO_START_OVER.to_owned(), cx);
            return;
        };
        self.keep(change, cx);
        let tab = self.active_tab().clone();
        tab.update(cx, |tab, cx| {
            tab.start_over(&challenge.skeleton, window, cx);
        });
        self.focus_editor(&FocusEditor, window, cx);
        cx.notify();
    }

    /// Asks to reveal, for the brief's button. A click takes the focus
    /// from the editor, which gets it back when the dialog closes.
    pub fn click_reveal(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_editor(&FocusEditor, window, cx);
        self.ask_to_reveal(window, cx);
    }

    /// Starts over, for the brief's button.
    pub fn click_start_over(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_over(window, cx);
    }

    pub(super) fn reveal_solution(
        &mut self,
        _: &RevealSolution,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_to_reveal(window, cx);
    }

    pub(super) fn start_over_clean(
        &mut self,
        _: &StartOverClean,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_over(window, cx);
    }
}

/// Opens the dialog that reveals challenge `id`'s solution, saying `body`.
/// Cancel has the focus. Return closes the dialog whichever button has it,
/// so it reveals only from Reveal.
fn open_dialog(
    id: ChallengeId,
    body: &'static str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let [confirm, cancel] = [cx.focus_handle(), cx.focus_handle()];
    let shown = cancel.clone();
    let workspace = cx.weak_entity();
    let reveal: Reveal = Rc::new(move |cx| {
        let _ = workspace.update(cx, |workspace, cx| workspace.reveal(&id, cx));
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let on_return = Rc::clone(&reveal);
        let focused = confirm.clone();
        dialog
            .w(px(WIDTH))
            .centered()
            .close_button(false)
            .title(TITLE)
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(confirm_button(Rc::clone(&reveal), &confirm))
                    .child(cancel_button(&cancel)),
            )
            .on_ok(move |_, window, cx| {
                if focused.is_focused(window) {
                    on_return(cx);
                }
                true
            })
    });
    window.focus(&shown, cx);
}

/// Reveals the solution the dialog asks about.
type Reveal = Rc<dyn Fn(&mut App)>;

/// The Reveal button: closes the dialog and reveals.
fn confirm_button(reveal: Reveal, focus: &FocusHandle) -> Button {
    Button::new(REVEAL_CONFIRM)
        .label("Reveal")
        .track_focus(focus)
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            reveal(cx);
        })
}

/// The Cancel button.
fn cancel_button(focus: &FocusHandle) -> Button {
    Button::new(REVEAL_CANCEL)
        .label("Cancel")
        .track_focus(focus)
        .on_click(|_, window, cx| window.close_dialog(cx))
}
