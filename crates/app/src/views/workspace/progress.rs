//! Keeping progress: loaded when the workspace opens, and saved after every
//! change, in order.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use gpui_kit::{AppContext, Context};
use quarry_store::{
    clock::Clock,
    drafts::Forgetful,
    error::StoreError,
    progress::{Progress as Saved, ProgressRow, ProgressStore},
};

use super::Workspace;
use crate::model::progress::Change;

/// Where progress is kept, and what tells the day.
pub struct SavedProgress {
    /// The store the workspace loads from and saves to.
    pub store: Arc<dyn ProgressStore>,
    /// Tells the day a challenge is solved on.
    pub clock: Arc<dyn Clock>,
    /// Why progress is not being kept across restarts, if it is not.
    pub problem: Option<String>,
}

/// One thing to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Save {
    /// A challenge's progress, and the day it was solved on when that
    /// counts towards the streak.
    Row(ProgressRow, Option<i64>),
    /// The chosen hint policy's number.
    Policy(i64),
}

impl Save {
    fn write(&self, store: &dyn ProgressStore) -> Result<(), StoreError> {
        match self {
            Self::Row(row, day) => store.save_progress(row, *day),
            Self::Policy(policy) => store.save_hint_policy(*policy),
        }
    }
}

/// The saves still to be written, oldest first. Only one thread writes at
/// a time, and a save that fails stays at the front to be tried again.
/// `writing` is always taken before the other locks.
pub struct SaveQueue {
    store: Arc<dyn ProgressStore>,
    pending: Mutex<VecDeque<Save>>,
    writing: Mutex<()>,
    problem: Mutex<Option<StoreError>>,
}

impl SaveQueue {
    /// An empty queue writing to `store`.
    pub fn new(store: Arc<dyn ProgressStore>) -> Self {
        Self {
            store,
            pending: Mutex::default(),
            writing: Mutex::default(),
            problem: Mutex::default(),
        }
    }

    /// Adds `save` after the ones still to be written.
    pub fn push(&self, save: Save) {
        lock(&self.pending).push_back(save);
    }

    /// Writes every pending save, after any other thread's writing.
    ///
    /// # Errors
    /// Returns the first save's [`StoreError`]; it and the ones after it
    /// stay pending.
    pub fn flush(&self) -> Result<(), StoreError> {
        let _writing = lock(&self.writing);
        let written = self.write_pending();
        *lock(&self.problem) = written.as_ref().err().cloned();
        written
    }

    /// Why the latest [`flush`](Self::flush) failed, if it did. Flushes can
    /// report out of order; this doesn't depend on which reports last.
    pub fn problem(&self) -> Option<StoreError> {
        lock(&self.problem).clone()
    }

    /// Writes every pending save, up to the first that fails.
    fn write_pending(&self) -> Result<(), StoreError> {
        while let Some(save) = self.first() {
            save.write(&*self.store)?;
            lock(&self.pending).pop_front();
        }
        Ok(())
    }

    fn first(&self) -> Option<Save> {
        lock(&self.pending).front().cloned()
    }
}

/// `mutex`'s value; a panic while it was held leaves nothing to undo.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Saves progress, and knows why it may not be kept.
pub(super) struct ProgressKeeper {
    queue: Arc<SaveQueue>,
    clock: Arc<dyn Clock>,
    open_problem: Option<String>,
    save_problem: Option<String>,
}

impl ProgressKeeper {
    /// The keeper, and the progress `saved` holds. A store that cannot be
    /// read is replaced by one that keeps nothing, so a later save never
    /// overwrites what it holds.
    pub(super) fn open(saved: SavedProgress) -> (Self, Saved) {
        let (store, progress, problem) = match saved.store.load_progress() {
            Ok(progress) => (saved.store, progress, saved.problem),
            Err(error) => {
                let problem = saved.problem.or(Some(error.to_string()));
                let forgetful: Arc<dyn ProgressStore> = Arc::new(Forgetful);
                (forgetful, Saved::default(), problem)
            }
        };
        let keeper = Self {
            queue: Arc::new(SaveQueue::new(store)),
            clock: saved.clock,
            open_problem: problem,
            save_problem: None,
        };
        (keeper, progress)
    }

    /// Today, unless the clock can't tell.
    pub(super) fn today(&self) -> Option<i64> {
        self.clock.today().ok()
    }

    /// Writes every pending save now, for when the window closes or Quarry
    /// quits.
    pub(super) fn flush(&self) {
        let _ = self.queue.flush();
    }
}

impl Workspace {
    /// Why progress isn't being saved, if it isn't.
    pub fn progress_problem(&self) -> Option<&str> {
        let keeper = &self.challenges.keeper;
        keeper
            .save_problem
            .as_deref()
            .or(keeper.open_problem.as_deref())
    }

    /// Saves `change`, counting today towards the streak when it counts.
    /// Returns today when that is new to the streak.
    pub(super) fn keep(&mut self, change: Change, cx: &mut Context<Self>) -> Option<i64> {
        let today = change
            .counts
            .then(|| self.challenges.keeper.today())
            .flatten();
        self.save_progress(Save::Row(change.row, today), cx);
        today.filter(|day| self.challenges.progress.add_day(*day))
    }

    /// Saves `save` on the background executor, after the saves before it.
    pub(super) fn save_progress(&mut self, save: Save, cx: &mut Context<Self>) {
        let queue = Arc::clone(&self.challenges.keeper.queue);
        queue.push(save);
        cx.spawn(async move |this, cx| {
            let flushing = Arc::clone(&queue);
            let _ = cx.background_spawn(async move { flushing.flush() }).await;
            let _ = this.update(cx, |workspace, cx| {
                workspace.challenges.keeper.save_problem =
                    queue.problem().map(|error| error.to_string());
                cx.notify();
            });
        })
        .detach();
    }
}
