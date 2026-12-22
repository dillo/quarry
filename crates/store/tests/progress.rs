//! The progress store round-trips progress through memory and a file.

use std::collections::BTreeSet;

use quarry_store::{
    drafts::{DraftStore, Drafts},
    error::StoreError,
    progress::{Mark, Progress, ProgressRow, ProgressStore},
    sqlite::SqliteStore,
};
use rusqlite::Connection;

fn row(challenge: &str, mark: Mark) -> ProgressRow {
    ProgressRow {
        challenge: challenge.to_owned(),
        checks: 7,
        wrong: 4,
        hints: 3,
        revealed: true,
        mark,
    }
}

#[test]
fn a_fresh_store_has_no_progress() {
    let store = SqliteStore::in_memory().unwrap();
    assert_eq!(store.load_progress(), Ok(Progress::default()));
}

#[test]
fn rows_days_and_the_policy_round_trip_through_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    let store = SqliteStore::open(&path).unwrap();
    let solved = row("t/b", Mark::Hinted);
    let fresh = ProgressRow {
        challenge: "t/a".to_owned(),
        checks: 1,
        ..ProgressRow::default()
    };
    store.save_progress(&solved, Some(20_785)).unwrap();
    store.save_progress(&fresh, None).unwrap();
    store.save_hint_policy(2).unwrap();
    drop(store);
    let loaded = SqliteStore::open(&path).unwrap().load_progress();
    let expected = Progress {
        rows: vec![fresh, solved],
        days: BTreeSet::from([20_785]),
        hint_policy: Some(2),
    };
    assert_eq!(loaded, Ok(expected));
}

#[test]
fn every_mark_round_trips() {
    let store = SqliteStore::in_memory().unwrap();
    for mark in [Mark::Unsolved, Mark::Revealed, Mark::Hinted, Mark::Clean] {
        store.save_progress(&row("t/a", mark), None).unwrap();
        let loaded = store.load_progress().unwrap();
        assert_eq!(loaded.rows, [row("t/a", mark)]);
    }
}

#[test]
fn a_day_counts_once_and_days_add_up() {
    let store = SqliteStore::in_memory().unwrap();
    for day in [5, 5, 6] {
        store
            .save_progress(&row("t/a", Mark::Clean), Some(day))
            .unwrap();
    }
    let loaded = store.load_progress().unwrap();
    assert_eq!(loaded.days, BTreeSet::from([5, 6]));
    assert_eq!(loaded.rows.len(), 1);
}

#[test]
fn saving_drafts_leaves_progress_and_the_policy_alone() {
    let store = SqliteStore::in_memory().unwrap();
    store.save_progress(&row("t/a", Mark::Clean), None).unwrap();
    store.save_hint_policy(1).unwrap();
    store.save(&Drafts::default()).unwrap();
    let loaded = store.load_progress().unwrap();
    assert_eq!(loaded.hint_policy, Some(1));
    assert_eq!(loaded.rows, [row("t/a", Mark::Clean)]);
}

#[test]
fn a_save_that_fails_changes_neither_the_row_nor_the_days() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    let store = SqliteStore::open(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_days BEFORE INSERT ON solve_days
             BEGIN SELECT RAISE(ABORT, 'no days'); END;",
        )
        .unwrap();
    let saved = store.save_progress(&row("t/a", Mark::Clean), Some(5));
    assert!(matches!(saved, Err(StoreError::Sql(_))), "{saved:?}");
    assert_eq!(store.load_progress(), Ok(Progress::default()));
}

#[test]
fn values_out_of_range_are_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    let store = SqliteStore::open(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "INSERT INTO progress VALUES ('t/a', -1, 99999999999, 12, 5, 12),
                                         ('t/b', 1, 2, -3, 0, -3);",
        )
        .unwrap();
    let high = ProgressRow {
        challenge: "t/a".to_owned(),
        checks: 0,
        wrong: u32::MAX,
        hints: 3,
        revealed: true,
        mark: Mark::Clean,
    };
    let low = ProgressRow {
        challenge: "t/b".to_owned(),
        checks: 1,
        wrong: 2,
        ..ProgressRow::default()
    };
    assert_eq!(store.load_progress().unwrap().rows, [high, low]);
}

#[test]
fn a_version_three_file_is_upgraded_with_no_progress() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE drafts (id INTEGER PRIMARY KEY, position INTEGER NOT NULL,
                 title TEXT NOT NULL, text TEXT NOT NULL, challenge TEXT);
             CREATE TABLE state (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
             CREATE TABLE closed_tabs (position INTEGER NOT NULL, title TEXT NOT NULL,
                 text TEXT NOT NULL, challenge TEXT);
             INSERT INTO drafts VALUES (5, 0, 'First spin', 'SELECT 1;', 'vinyl-vault/first-spin');
             PRAGMA user_version = 3;",
        )
        .unwrap();
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(store.load_progress(), Ok(Progress::default()));
    assert_eq!(store.load().unwrap().tabs.len(), 1);
}

#[test]
fn a_save_never_lowers_the_stored_mark() {
    let store = SqliteStore::in_memory().unwrap();
    store.save_progress(&row("t/a", Mark::Clean), None).unwrap();
    let later = ProgressRow {
        checks: 9,
        ..row("t/a", Mark::Hinted)
    };
    store.save_progress(&later, None).unwrap();
    let kept = ProgressRow {
        mark: Mark::Clean,
        ..later
    };
    assert_eq!(store.load_progress().unwrap().rows, [kept]);
}

#[test]
fn a_save_raises_the_stored_mark() {
    let store = SqliteStore::in_memory().unwrap();
    store
        .save_progress(&row("t/a", Mark::Revealed), None)
        .unwrap();
    store.save_progress(&row("t/a", Mark::Clean), None).unwrap();
    assert_eq!(
        store.load_progress().unwrap().rows,
        [row("t/a", Mark::Clean)]
    );
}

#[test]
fn values_that_are_not_integers_read_as_zero() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    let store = SqliteStore::open(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "INSERT INTO progress VALUES ('t/a', 'x', 2.5, X'01', 'yes', 'clean'),
                                         ('t/b', 1, 2, 1, 1, 3);
             INSERT INTO state VALUES ('hint_policy', 'two');",
        )
        .unwrap();
    let damaged = ProgressRow {
        challenge: "t/a".to_owned(),
        ..ProgressRow::default()
    };
    let loaded = store.load_progress().unwrap();
    assert_eq!(loaded.rows, [damaged, row_b()]);
    assert_eq!(loaded.hint_policy, None);
}

#[test]
fn a_row_whose_challenge_is_not_text_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quarry.db");
    let store = SqliteStore::open(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "INSERT INTO progress VALUES (X'07', 1, 0, 0, 0, 3), (NULL, 1, 0, 0, 0, 3),
                                         ('t/b', 1, 2, 1, 1, 3);",
        )
        .unwrap();
    assert_eq!(store.load_progress().unwrap().rows, [row_b()]);
}

fn row_b() -> ProgressRow {
    ProgressRow {
        challenge: "t/b".to_owned(),
        checks: 1,
        wrong: 2,
        hints: 1,
        revealed: true,
        mark: Mark::Clean,
    }
}
