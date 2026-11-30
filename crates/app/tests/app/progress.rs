//! Progress survives a restart, is saved in order, and is never overwritten
//! after a failed load.

use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use gpui_kit::{Action, Entity, TestAppContext, VisualTestContext};
use quarry::{
    shell::actions::{HintsAlways, ShowNextHint},
    tracks::Tracks,
    views::workspace::{Save, SaveQueue, Saved, SavedProgress, SavedTabs, Workspace},
};
use quarry_challenges::catalog::ChallengeId;
use quarry_engine::error::EngineError;
use quarry_store::{
    drafts::Forgetful,
    error::StoreError,
    progress::{Mark, Progress, ProgressRow, ProgressStore},
    sqlite::SqliteStore,
};

use super::{
    challenges::open_challenge,
    check::check_first_spin,
    support::{FixedDay, TODAY, drawn, install, open, open_saved, progress_in, settle, write},
};

const SOLUTION: &str = "SELECT title, year FROM albums";
const WRONG: &str = "SELECT title FROM albums";

fn first_spin() -> ChallengeId {
    ChallengeId::new("vinyl-vault", "first-spin")
}

fn with_progress(
    cx: &mut TestAppContext,
    progress: SavedProgress,
) -> Result<(Entity<Workspace>, &mut VisualTestContext), EngineError> {
    install(cx);
    let tabs = SavedTabs {
        store: Arc::new(Forgetful),
        problem: None,
    };
    open_saved(cx, Saved { tabs, progress }, Tracks::embedded())
}

fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> ProgressRow {
    cx.update(|_, cx| workspace.read(cx).progress().of(&first_spin()))
}

/// A store whose loads or saves can fail, remembering every save.
#[derive(Default)]
struct Flaky {
    failing_load: bool,
    failing_save: AtomicBool,
    failures: AtomicUsize,
    saves: Mutex<Vec<(ProgressRow, Option<i64>)>>,
}

impl Flaky {
    fn saved(&self) -> Vec<(ProgressRow, Option<i64>)> {
        let saves = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
        saves.clone()
    }
}

impl ProgressStore for Flaky {
    fn load_progress(&self) -> Result<Progress, StoreError> {
        if self.failing_load {
            return Err(StoreError::Sql("unreadable".to_owned()));
        }
        Ok(Progress::default())
    }

    fn save_progress(&self, row: &ProgressRow, day: Option<i64>) -> Result<(), StoreError> {
        if self.failing_save.load(Ordering::SeqCst) {
            self.failures.fetch_add(1, Ordering::SeqCst);
            return Err(StoreError::Sql("disk full".to_owned()));
        }
        let mut saves = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
        saves.push((row.clone(), day));
        Ok(())
    }

    fn save_hint_policy(&self, _: i64) -> Result<(), StoreError> {
        Ok(())
    }
}

#[gpui_kit::test]
fn attempts_and_the_mark_survive_a_restart(cx: &mut TestAppContext) {
    let store = Arc::new(SqliteStore::in_memory().expect("a store"));
    let saved = progress_in(store.clone(), TODAY);
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    check_first_spin(&workspace, cx, WRONG);
    check_first_spin(&workspace, cx, SOLUTION);
    let expected = row(&workspace, cx);
    assert_eq!((expected.checks, expected.mark), (2, Mark::Clean));
    assert!(settle(cx, |_, _| {
        store
            .load_progress()
            .is_ok_and(|saved| saved.days.contains(&TODAY))
    }));
    let saved = progress_in(store, TODAY);
    let (reopened, cx) = with_progress(cx, saved).expect("the sample database opens");
    assert_eq!(row(&reopened, cx), expected);
    let days = cx.update(|_, cx| reopened.read(cx).progress().days().clone());
    assert!(days.contains(&TODAY));
}

#[gpui_kit::test]
fn a_failed_load_starts_empty_and_writes_nothing(cx: &mut TestAppContext) {
    let store = Arc::new(Flaky {
        failing_load: true,
        ..Flaky::default()
    });
    let saved = progress_in(store.clone(), TODAY);
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    assert!(drawn(cx, "drafts-warning"));
    check_first_spin(&workspace, cx, SOLUTION);
    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
    assert!(settle(cx, |_, _| true));
    assert_eq!(store.saved(), []);
    let problem = cx.update(|_, cx| workspace.read(cx).progress_problem().map(str::to_owned));
    assert_eq!(problem.as_deref(), Some("unreadable"));
}

#[gpui_kit::test]
fn a_failed_save_warns_and_is_made_up_for_by_the_next(cx: &mut TestAppContext) {
    let store = Arc::new(Flaky::default());
    store.failing_save.store(true, Ordering::SeqCst);
    let saved = progress_in(store.clone(), TODAY);
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    check_first_spin(&workspace, cx, SOLUTION);
    assert!(settle(cx, |_, cx| workspace
        .read(cx)
        .progress_problem()
        .is_some()));
    assert!(drawn(cx, "drafts-warning"));
    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
    store.failing_save.store(false, Ordering::SeqCst);
    check_first_spin(&workspace, cx, WRONG);
    assert!(settle(cx, |_, cx| workspace
        .read(cx)
        .progress_problem()
        .is_none()));
    let written: Vec<(u32, Option<i64>)> = store
        .saved()
        .iter()
        .map(|(row, day)| (row.checks, *day))
        .collect();
    assert_eq!(written, [(1, Some(TODAY)), (2, None)]);
}

#[gpui_kit::test]
fn closing_the_window_writes_what_is_still_pending(cx: &mut TestAppContext) {
    let store = Arc::new(Flaky::default());
    store.failing_save.store(true, Ordering::SeqCst);
    let saved = progress_in(store.clone(), TODAY);
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    check_first_spin(&workspace, cx, SOLUTION);
    assert!(settle(cx, |_, cx| workspace
        .read(cx)
        .progress_problem()
        .is_some()));
    store.failing_save.store(false, Ordering::SeqCst);
    assert_eq!(store.saved(), []);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(store.saved().len(), 1);
}

#[gpui_kit::test]
fn a_clock_that_fails_saves_the_solve_without_a_day(cx: &mut TestAppContext) {
    let store = Arc::new(Flaky::default());
    let saved = SavedProgress {
        clock: Arc::new(FixedDay(Err(StoreError::Sql("no clock".to_owned())))),
        ..progress_in(store.clone(), TODAY)
    };
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    check_first_spin(&workspace, cx, SOLUTION);
    assert!(settle(cx, |_, _| !store.saved().is_empty()));
    let days: Vec<Option<i64>> = store.saved().iter().map(|(_, day)| *day).collect();
    assert_eq!(days, [None]);
    assert_eq!(row(&workspace, cx).mark, Mark::Clean);
}

#[gpui_kit::test]
fn closing_a_tab_stops_its_check_and_counts_nothing(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    write(&workspace, cx, SOLUTION);
    cx.simulate_keystrokes("cmd-shift-enter");
    let stop = cx.update(|_, cx| {
        let tab = workspace.read(cx).active_tab().read(cx);
        tab.check_stop().clone()
    });
    cx.simulate_keystrokes("cmd-w");
    assert!(stop.is_stopped());
}

#[gpui_kit::test]
fn a_check_result_for_a_closed_tab_is_dropped(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    cx.update(|window, cx| {
        let editor = workspace.read(cx).editor(cx);
        editor.update(cx, |state, cx| state.set_value(SOLUTION, window, cx));
        window.dispatch_action(Box::new(quarry::shell::actions::CheckAnswer), cx);
        window.dispatch_action(Box::new(quarry::shell::actions::CloseTab), cx);
    });
    assert!(settle(cx, |_, _| true));
    assert_eq!(row(&workspace, cx).checks, 0);
}

#[gpui_kit::test]
fn a_finished_pulse_is_cleared(cx: &mut TestAppContext) {
    let (workspace, cx) = open(cx).expect("the sample database opens");
    check_first_spin(&workspace, cx, SOLUTION);
    assert!(settle(cx, |window, cx| {
        window.draw(cx).clear(cx);
        workspace.read(cx).pulse().is_none()
    }));
}

fn act(cx: &mut VisualTestContext, action: impl Action) {
    cx.update(|window, cx| window.dispatch_action(Box::new(action), cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_failure_reported_after_a_later_write_leaves_no_warning(cx: &mut TestAppContext) {
    let store = Arc::new(Flaky::default());
    let saved = progress_in(store.clone(), TODAY);
    let (workspace, cx) = with_progress(cx, saved).expect("the sample database opens");
    open_challenge(&workspace, cx, &first_spin());
    act(cx, HintsAlways);
    store.failing_save.store(true, Ordering::SeqCst);
    cx.update(|window, cx| window.dispatch_action(Box::new(ShowNextHint), cx));
    while store.failures.load(Ordering::SeqCst) == 0 {
        assert!(cx.executor().tick(), "the save never ran");
    }
    store.failing_save.store(false, Ordering::SeqCst);
    cx.update(|window, _| window.remove_window());
    assert_eq!(store.saved().len(), 1);
    cx.run_until_parked();
    let problem = workspace.read_with(cx, |it, _| it.progress_problem().map(str::to_owned));
    assert_eq!(problem, None);
}

/// The save of a row with `checks` attempts.
fn attempts(checks: u32) -> Save {
    let row = ProgressRow {
        checks,
        ..ProgressRow::default()
    };
    Save::Row(row, None)
}

#[test]
fn saves_are_written_in_order_and_a_failed_one_is_kept() {
    let store = Arc::new(Flaky::default());
    store.failing_save.store(true, Ordering::SeqCst);
    let queue = SaveQueue::new(store.clone());
    queue.push(attempts(1));
    let full = StoreError::Sql("disk full".to_owned());
    assert_eq!(queue.flush(), Err(full.clone()));
    assert_eq!(queue.problem(), Some(full));
    queue.push(attempts(2));
    queue.push(Save::Policy(1));
    store.failing_save.store(false, Ordering::SeqCst);
    assert_eq!((queue.flush(), queue.problem()), (Ok(()), None));
    let checks: Vec<u32> = store.saved().iter().map(|(row, _)| row.checks).collect();
    assert_eq!(checks, [1, 2]);
    assert_eq!((queue.flush(), store.saved().len()), (Ok(()), 2));
}
