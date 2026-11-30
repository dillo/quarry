//! Hints: wrong checks unlock them, only a click or a command opens them,
//! and the hint policy is chosen by commands.

use std::sync::Arc;

use gpui_kit::{Action, Entity, TestAppContext, VisualTestContext, test::TestWindowExt};
use quarry::{
    model::hints::{ALL_OPEN, Hints, Next, OFF},
    shell::actions::{HintsAlways, HintsOff, HintsProgressive, ShowNextHint},
    tracks::Tracks,
    views::{
        inspector,
        workspace::{HINTS_NEED_A_CHALLENGE, Saved, SavedTabs, Workspace},
    },
};
use quarry_challenges::catalog::ChallengeId;
use quarry_store::{
    drafts::Forgetful,
    progress::{Mark, ProgressRow, ProgressStore},
    sqlite::SqliteStore,
};

use super::{
    challenges::open_challenge,
    check::check_first_spin,
    support::{TODAY, drawn, install, open, open_saved, progress_in, settle},
};

const WRONG: &str = "SELECT title FROM albums";
const SOLUTION: &str = "SELECT title, year FROM albums";

fn first_spin() -> ChallengeId {
    ChallengeId::new("vinyl-vault", "first-spin")
}

fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
}

/// The brief's hints section.
fn section(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Hints> {
    cx.update(|_, cx| workspace.read(cx).active_brief())?.hints
}

fn note(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| workspace.read(cx).note().map(str::to_owned))
}

fn policy(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> &'static str {
    cx.update(|_, cx| workspace.read(cx).hint_policy().id())
}

fn act(cx: &mut VisualTestContext, action: impl Action) {
    cx.update(|window, cx| window.dispatch_action(Box::new(action), cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn wrong_checks_unlock_hints_but_nothing_opens_unasked(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    check_first_spin(&workspace, cx, WRONG);
    assert!(drawn(cx, inspector::HINTS));
    assert!(!drawn(cx, inspector::SHOW_HINT));
    for _ in 0..5 {
        check_first_spin(&workspace, cx, WRONG);
    }
    assert_eq!(row(&workspace, cx).hints, 0);
    let hints = section(&workspace, cx).expect("a section");
    assert_eq!(hints.open, Vec::<String>::new());
    assert!(drawn(cx, inspector::SHOW_HINT));
    cx.update(|window, cx| window.click(inspector::SHOW_HINT, cx));
    let hints = section(&workspace, cx).expect("a section");
    assert_eq!(hints.caption, "Hint 1 of 3");
    assert_eq!(hints.open.len(), 1);
}

fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string())
}

#[gpui_kit::test]
fn typing_goes_to_the_editor_after_show_hint_is_clicked(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    let before = text(&workspace, cx);
    assert!(drawn(cx, inspector::SHOW_HINT));
    cx.update(|window, cx| window.click(inspector::SHOW_HINT, cx));
    assert_eq!(row(&workspace, cx).hints, 1);
    cx.simulate_input("x");
    assert_eq!(text(&workspace, cx), format!("x{before}"));
}

#[gpui_kit::test]
fn opening_a_hint_clears_the_note_that_said_why_it_couldnt(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, ShowNextHint);
    assert!(note(&workspace, cx).is_some());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    assert_eq!(row(&workspace, cx).hints, 1);
    assert_eq!(note(&workspace, cx), None);
    assert!(!drawn(cx, "copy-note"));
}

#[gpui_kit::test]
fn the_command_opens_hints_in_turn_then_says_all_are_open(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    for opened in 1..=3 {
        act(cx, ShowNextHint);
        assert_eq!(row(&workspace, cx).hints, opened);
        assert_eq!(note(&workspace, cx), None);
    }
    act(cx, ShowNextHint);
    assert_eq!(row(&workspace, cx).hints, 3);
    assert_eq!(note(&workspace, cx).as_deref(), Some(ALL_OPEN));
    assert!(!drawn(cx, inspector::SHOW_HINT));
}

#[gpui_kit::test]
fn the_command_says_why_no_hint_opens(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    act(cx, ShowNextHint);
    assert_eq!(
        note(&workspace, cx).as_deref(),
        Some(HINTS_NEED_A_CHALLENGE)
    );
    open_challenge(&workspace, cx, &first_spin());
    act(cx, ShowNextHint);
    assert_eq!(
        note(&workspace, cx).as_deref(),
        Some("Hint 1 unlocks after 2 more wrong checks")
    );
    act(cx, HintsOff);
    act(cx, ShowNextHint);
    assert_eq!(note(&workspace, cx).as_deref(), Some(OFF));
    assert_eq!(row(&workspace, cx).hints, 0);
}

#[gpui_kit::test]
fn a_solve_with_a_hint_open_is_hinted(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    check_first_spin(&workspace, cx, SOLUTION);
    assert_eq!(row(&workspace, cx).mark, Mark::Hinted);
}

#[gpui_kit::test]
fn off_hides_open_hints_and_another_policy_brings_them_back(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    act(cx, HintsOff);
    assert_eq!(policy(&workspace, cx), "off");
    assert!(!drawn(cx, inspector::HINTS));
    act(cx, HintsProgressive);
    assert_eq!(policy(&workspace, cx), "progressive");
    let hints = section(&workspace, cx).expect("a section");
    assert_eq!(hints.open.len(), 1);
    let locked = "Hint 2 unlocks after 3 more wrong checks".to_owned();
    assert_eq!(hints.next, Some(Next::Blocked(locked)));
}

#[gpui_kit::test]
fn the_policy_and_open_hints_survive_a_restart(cx: &mut TestAppContext) {
    install(cx);
    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
    let saved = |store: &Arc<SqliteStore>| Saved {
        tabs: SavedTabs {
            store: Arc::new(Forgetful),
            problem: None,
        },
        progress: progress_in(store.clone(), TODAY),
    };
    let (workspace, cx) =
        open_saved(cx, saved(&store), Tracks::embedded()).expect("the sample database opens");
    assert_eq!(policy(&workspace, cx), "progressive");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    assert!(settle(cx, |_, _| {
        store
            .load_progress()
            .is_ok_and(|saved| saved.hint_policy == Some(1) && !saved.rows.is_empty())
    }));
    let (reopened, cx) =
        open_saved(cx, saved(&store), Tracks::embedded()).expect("the sample database opens");
    assert_eq!(policy(&reopened, cx), "always");
    assert_eq!(row(&reopened, cx).hints, 1);
}

#[gpui_kit::test]
fn hint_text_cant_be_selected_or_copied(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    let before = cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string());
    assert!(drawn(cx, inspector::HINTS));
    cx.update(|window, cx| window.click(inspector::HINTS, cx));
    cx.simulate_keystrokes("cmd-a cmd-c");
    let hint = section(&workspace, cx).expect("a section").open.remove(0);
    let copied = cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .unwrap_or_default();
    assert!(!copied.contains(&hint), "copied {copied:?}");
    let after = cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string());
    assert_eq!(after, before);
}
