//! Revealing the solution, after a confirmation, and starting over clean.

use std::sync::Arc;

use gpui_kit::{
    Action, Entity, TestAppContext, VisualTestContext, component::WindowExt, test::TestWindowExt,
};
use quarry::{
    model::{
        hints::{ALREADY_REVEALED, OFF, OPEN_ALL_FIRST},
        verdict::CheckState,
    },
    shell::actions::{
        CheckAnswer, HintsAlways, HintsOff, RevealSolution, ShowNextHint, StartOverClean,
    },
    tracks::Tracks,
    views::{
        inspector,
        workspace::{
            HINTS_NEED_A_CHALLENGE, NOTHING_TO_START_OVER, REVEAL_CANCEL, REVEAL_CONFIRM, Saved,
            SavedTabs, Workspace,
        },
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
    support::{TODAY, drawn, install, open, open_saved, progress_in, settle, write},
};

const SOLUTION: &str = "SELECT title, year FROM albums;";
const SKELETON: &str = "SELECT ___, ___\nFROM ___;";

fn first_spin() -> ChallengeId {
    ChallengeId::new("vinyl-vault", "first-spin")
}

fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
}

fn note(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| workspace.read(cx).note().map(str::to_owned))
}

fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| workspace.read(cx).editor(cx).read(cx).value().to_string())
}

fn check_state(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> CheckState {
    cx.update(|_, cx| {
        let tab = workspace.read(cx).active_tab().read(cx);
        tab.check_state().clone()
    })
}

/// The solution the brief shows.
fn shown(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    let brief = cx.update(|_, cx| workspace.read(cx).active_brief())?;
    brief.hints?.solution
}

fn act(cx: &mut VisualTestContext, action: impl Action) {
    cx.update(|window, cx| window.dispatch_action(Box::new(action), cx));
    cx.run_until_parked();
}

/// Waits until the dialog has closed and focus is back where it was.
fn closed(cx: &mut VisualTestContext) -> bool {
    settle(cx, |window, cx| {
        !window.has_active_dialog(cx) && window.focused(cx).is_some()
    })
}

/// Opens First spin, with every hint open.
fn open_hints(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    open_challenge(workspace, cx, &first_spin());
    act(cx, HintsAlways);
    for _ in 0..3 {
        act(cx, ShowNextHint);
    }
}

/// Opens every hint, then the dialog with the brief's button.
fn open_dialog(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    open_hints(workspace, cx);
    assert!(drawn(cx, inspector::REVEAL));
    cx.update(|window, cx| window.click(inspector::REVEAL, cx));
    cx.run_until_parked();
    assert!(cx.update(WindowExt::has_active_dialog));
    assert!(drawn(cx, REVEAL_CONFIRM));
}

#[gpui_kit::test]
fn reveal_asks_first_then_shows_the_solution(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_dialog(&workspace, cx);
    assert!(!row(&workspace, cx).revealed);
    assert_eq!(shown(&workspace, cx), None);
    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
    assert!(closed(cx));
    assert!(row(&workspace, cx).revealed);
    assert_eq!(shown(&workspace, cx).as_deref(), Some(SOLUTION));
    assert_eq!(text(&workspace, cx), SKELETON);
    assert!(!drawn(cx, inspector::REVEAL));
    assert!(drawn(cx, inspector::SOLUTION));
}

#[gpui_kit::test]
fn neither_return_escape_nor_cancel_reveals(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_dialog(&workspace, cx);
    cx.simulate_keystrokes("enter");
    assert!(closed(cx));
    for escape in [true, false] {
        act(cx, RevealSolution);
        assert!(cx.update(WindowExt::has_active_dialog));
        assert!(drawn(cx, REVEAL_CANCEL));
        if escape {
            cx.simulate_keystrokes("escape");
        } else {
            cx.update(|window, cx| window.click(REVEAL_CANCEL, cx));
        }
        assert!(closed(cx));
    }
    assert!(!row(&workspace, cx).revealed);
    assert_eq!(shown(&workspace, cx), None);
    assert_eq!(text(&workspace, cx), SKELETON);
}

#[gpui_kit::test]
fn typing_goes_to_the_editor_after_the_dialog_closes(cx: &mut TestAppContext) {
    for button in [REVEAL_CANCEL, REVEAL_CONFIRM] {
        let (workspace, cx) = open(cx).expect("the sample database opens");
        open_dialog(&workspace, cx);
        cx.update(|window, cx| window.click(button, cx));
        assert!(closed(cx));
        cx.simulate_input("x");
        assert_eq!(text(&workspace, cx), format!("x{SKELETON}"), "{button}");
    }
}

#[gpui_kit::test]
fn the_cancel_button_has_the_focus(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_dialog(&workspace, cx);
    let focused = cx.update(|window, _| {
        let find = |id| window.try_find(id).and_then(|found| found.focused());
        (find(REVEAL_CANCEL), find(REVEAL_CONFIRM))
    });
    assert_eq!(focused, (Some(true), Some(false)));
}

#[gpui_kit::test]
fn the_keyboard_can_reach_reveal(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_dialog(&workspace, cx);
    cx.simulate_keystrokes("tab");
    assert!(drawn(cx, REVEAL_CONFIRM));
    let focused = cx.update(|window, _| {
        let found = window.try_find(REVEAL_CONFIRM)?;
        found.focused()
    });
    assert_eq!(focused, Some(true));
    cx.simulate_keystrokes("enter");
    assert!(closed(cx));
    assert!(row(&workspace, cx).revealed);
}

#[gpui_kit::test]
fn the_reveal_command_says_why_it_cant(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    let refused = |cx: &mut VisualTestContext| {
        act(cx, RevealSolution);
        assert!(!cx.update(WindowExt::has_active_dialog));
        note(&workspace, cx)
    };
    assert_eq!(refused(cx).as_deref(), Some(HINTS_NEED_A_CHALLENGE));
    open_challenge(&workspace, cx, &first_spin());
    assert_eq!(refused(cx).as_deref(), Some(OPEN_ALL_FIRST));
    act(cx, HintsOff);
    assert_eq!(refused(cx).as_deref(), Some(OFF));
    open_dialog(&workspace, cx);
    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
    assert!(closed(cx));
    assert_eq!(refused(cx).as_deref(), Some(ALREADY_REVEALED));
}

/// Reveals First spin's solution, then solves it.
fn solve_revealed(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    open_dialog(workspace, cx);
    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
    assert!(closed(cx));
    check_first_spin(workspace, cx, SOLUTION);
}

#[gpui_kit::test]
fn starting_over_ends_the_round_but_keeps_the_mark(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    solve_revealed(&workspace, cx);
    assert_eq!(row(&workspace, cx).mark, Mark::Revealed);
    assert!(drawn(cx, inspector::START_OVER));
    cx.update(|window, cx| window.click(inspector::START_OVER, cx));
    let over = row(&workspace, cx);
    assert_eq!((over.hints, over.wrong, over.revealed), (0, 0, false));
    assert_eq!((over.checks, over.mark), (1, Mark::Revealed));
    assert_eq!(check_state(&workspace, cx), CheckState::Idle);
    assert_eq!(text(&workspace, cx), SKELETON);
}

#[gpui_kit::test]
fn a_solve_without_help_after_starting_over_is_clean(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    solve_revealed(&workspace, cx);
    act(cx, StartOverClean);
    check_first_spin(&workspace, cx, SOLUTION);
    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
    assert!(!drawn(cx, inspector::START_OVER));
}

/// Solves First spin with one hint open, so it can start over.
fn solve_hinted(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    open_challenge(workspace, cx, &first_spin());
    act(cx, HintsAlways);
    act(cx, ShowNextHint);
    check_first_spin(workspace, cx, SOLUTION);
}

#[gpui_kit::test]
fn undo_brings_back_the_text_start_over_replaced(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    solve_hinted(&workspace, cx);
    assert!(drawn(cx, inspector::START_OVER));
    cx.update(|window, cx| window.click(inspector::START_OVER, cx));
    assert_eq!(text(&workspace, cx), SKELETON);
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(text(&workspace, cx), SOLUTION);
    assert_eq!(row(&workspace, cx).hints, 0);
    assert_eq!(row(&workspace, cx).mark, Mark::Hinted);
}

#[gpui_kit::test]
fn start_over_stops_a_running_check_so_it_counts_nothing(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    solve_hinted(&workspace, cx);
    cx.update(|window, cx| window.dispatch_action(Box::new(CheckAnswer), cx));
    assert_eq!(check_state(&workspace, cx), CheckState::Checking);
    let stop = cx.update(|_, cx| {
        let tab = workspace.read(cx).active_tab().read(cx);
        tab.check_stop().clone()
    });
    assert!(!stop.is_stopped());
    cx.update(|window, cx| window.dispatch_action(Box::new(StartOverClean), cx));
    assert!(settle(cx, |_, _| true));
    assert!(stop.is_stopped());
    let after = row(&workspace, cx);
    assert_eq!((after.checks, after.mark), (1, Mark::Hinted));
    assert_eq!(check_state(&workspace, cx), CheckState::Idle);
}

#[gpui_kit::test]
fn start_over_needs_an_assisted_solve(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    let refused = |cx: &mut VisualTestContext| {
        let before = text(&workspace, cx);
        act(cx, StartOverClean);
        assert_eq!(text(&workspace, cx), before);
        note(&workspace, cx)
    };
    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
    open_challenge(&workspace, cx, &first_spin());
    write(&workspace, cx, "SELECT 1");
    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
    check_first_spin(&workspace, cx, SOLUTION);
    assert_eq!(refused(cx).as_deref(), Some(NOTHING_TO_START_OVER));
}

#[gpui_kit::test]
fn under_off_start_over_stays_and_the_solution_hides(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    solve_revealed(&workspace, cx);
    act(cx, HintsOff);
    assert!(!drawn(cx, inspector::SOLUTION));
    assert!(drawn(cx, inspector::START_OVER));
    act(cx, HintsAlways);
    assert!(drawn(cx, inspector::SOLUTION));
}

#[gpui_kit::test]
fn a_reveal_and_a_start_over_are_saved(cx: &mut TestAppContext) {
    install(cx);
    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
    let saved = Saved {
        tabs: SavedTabs {
            store: Arc::new(Forgetful),
            problem: None,
        },
        progress: progress_in(store.clone(), TODAY),
    };
    let (workspace, cx) =
        open_saved(cx, saved, Tracks::embedded()).expect("the sample database opens");
    let stored = |cx: &mut VisualTestContext, done: fn(&ProgressRow) -> bool| {
        settle(cx, |_, _| {
            let rows = store.load_progress().map(|saved| saved.rows);
            rows.is_ok_and(|rows| rows.iter().any(done))
        })
    };
    open_dialog(&workspace, cx);
    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
    assert!(closed(cx));
    assert!(stored(cx, |row| row.revealed));
    check_first_spin(&workspace, cx, SOLUTION);
    act(cx, StartOverClean);
    assert!(stored(cx, |row| {
        !row.revealed && row.hints == 0 && row.mark == Mark::Revealed
    }));
}

#[gpui_kit::test]
fn the_revealed_solution_cant_be_selected_or_copied(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_dialog(&workspace, cx);
    cx.update(|window, cx| window.click(REVEAL_CONFIRM, cx));
    assert!(closed(cx));
    assert!(drawn(cx, inspector::SOLUTION));
    cx.update(|window, cx| window.click(inspector::SOLUTION, cx));
    cx.simulate_keystrokes("cmd-a cmd-c");
    let copied = cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .unwrap_or_default();
    assert!(!copied.contains("title, year"), "copied {copied:?}");
    assert_eq!(text(&workspace, cx), SKELETON);
}
