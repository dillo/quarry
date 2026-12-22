//! Where Quarry keeps its local database, and what happens when it can't.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use quarry_store::{
    clock::LocalClock,
    drafts::{DraftStore, Forgetful},
    progress::ProgressStore,
    sqlite::SqliteStore,
};

use crate::views::workspace::{Saved, SavedProgress, SavedTabs};

/// The store's folder under the home folder.
pub const FOLDER: &str = "Library/Application Support/Quarry";

/// The store's file name.
pub const FILE: &str = "quarry.db";

/// `~/Library/Application Support/Quarry/quarry.db`, or `None` without a
/// home folder.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(FOLDER).join(FILE))
}

/// Opens the store at `path`. When it can't be opened, drafts and progress
/// live only as long as Quarry runs, and the reason says why.
pub fn saved(path: Option<&Path>) -> Saved {
    let Some(path) = path else {
        return saved_in(
            Arc::new(Forgetful),
            Some("There is no home folder to save drafts in.".to_owned()),
        );
    };
    match SqliteStore::open(path) {
        Ok(store) => saved_in(Arc::new(store), None),
        Err(error) => saved_in(Arc::new(Forgetful), Some(error.to_string())),
    }
}

/// Everything kept in `store`, which keeps nothing when there is a
/// `problem`.
fn saved_in<S: DraftStore + ProgressStore + 'static>(
    store: Arc<S>,
    problem: Option<String>,
) -> Saved {
    Saved {
        tabs: SavedTabs {
            store: store.clone(),
            problem: problem.clone(),
        },
        progress: SavedProgress {
            store,
            clock: Arc::new(LocalClock),
            problem,
        },
    }
}
