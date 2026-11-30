//! Hints in challenge tabs: which policy unlocks them, and opening the next
//! one.

use gpui_kit::{ClickEvent, Context, Window};
use quarry_challenges::hints::HintPolicy;

use super::{Workspace, progress::Save};
use crate::{
    model::hints::{self, Next},
    shell::actions::{self, FocusEditor, HintsAlways, HintsOff, HintsProgressive, ShowNextHint},
};

/// What a hint command says in a tab that isn't a challenge tab.
pub const HINTS_NEED_A_CHALLENGE: &str = "Hints work in challenge tabs";

impl Workspace {
    /// The policy that unlocks hints.
    pub fn hint_policy(&self) -> &dyn HintPolicy {
        self.challenges.policies.get(self.challenges.policy)
    }

    /// Opens the active challenge's next hint and clears the status bar's
    /// note, or says there why it can't.
    pub fn open_next_hint(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_challenge().cloned() else {
            self.show_note(HINTS_NEED_A_CHALLENGE.to_owned(), cx);
            return;
        };
        let row = self.challenges.progress.of(&id);
        if let Next::Blocked(reason) = hints::next(self.hint_policy(), &row) {
            self.show_note(reason, cx);
            return;
        }
        if let Some(change) = self.challenges.progress.open_hint(&id) {
            self.keep(change, cx);
            self.clear_note(cx);
        }
        cx.notify();
    }

    /// Chooses the hint policy with id `id`, saves it and checks its menu
    /// item.
    fn choose_hint_policy(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.challenges.policy = id;
        if let Some(number) = hints::policy_number(id) {
            self.save_progress(Save::Policy(number), cx);
        }
        cx.set_menus(actions::menus(id));
        cx.notify();
    }

    /// Opens the next hint, for the brief's button. A click takes the focus
    /// from the editor, so it goes back there.
    pub fn click_next_hint(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.open_next_hint(cx);
        self.focus_editor(&FocusEditor, window, cx);
    }

    pub(super) fn show_next_hint(
        &mut self,
        _: &ShowNextHint,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_next_hint(cx);
    }

    pub(super) fn hints_progressive(
        &mut self,
        _: &HintsProgressive,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choose_hint_policy("progressive", cx);
    }

    pub(super) fn hints_always(&mut self, _: &HintsAlways, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_hint_policy("always", cx);
    }

    pub(super) fn hints_off(&mut self, _: &HintsOff, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_hint_policy("off", cx);
    }
}
