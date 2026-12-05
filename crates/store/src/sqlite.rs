//! The `SQLite` file behind every store trait.

use std::{
    collections::BTreeSet,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    drafts::{Draft, DraftStore, Drafts},
    error::StoreError,
    migrations,
    progress::{MAX_HINTS, Mark, Progress, ProgressRow, ProgressStore},
};

/// Quarry's local database: one file, migrated on open.
pub struct SqliteStore {
    connection: Mutex<Connection>,
}

impl SqliteStore {
    /// Opens (or creates) the store at `path`, creating its directory.
    ///
    /// # Errors
    /// Returns [`StoreError::Open`] when the file cannot be opened, or a
    /// migration error when the file is from a newer Quarry or is damaged.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let open_error = |message: String| StoreError::Open {
            path: path.display().to_string(),
            message,
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| open_error(error.to_string()))?;
        }
        let connection = Connection::open(path).map_err(|error| open_error(error.to_string()))?;
        Self::migrated(connection)
    }

    /// Opens a fresh store that lives only in memory.
    ///
    /// # Errors
    /// Returns [`StoreError::Sql`] if `SQLite` cannot allocate it.
    pub fn in_memory() -> Result<Self, StoreError> {
        Self::migrated(Connection::open_in_memory()?)
    }

    fn migrated(mut connection: Connection) -> Result<Self, StoreError> {
        migrations::migrate(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// A position as `SQLite` stores it; no real tab list comes near `i64::MAX`.
fn index(position: usize) -> i64 {
    i64::try_from(position).unwrap_or(i64::MAX)
}

/// The open tabs, left to right.
fn load_tabs(connection: &Connection) -> Result<Vec<Draft>, StoreError> {
    let mut statement =
        connection.prepare("SELECT id, title, text, challenge FROM drafts ORDER BY position")?;
    let tabs = statement.query_map([], |row| {
        Ok(Draft {
            id: row.get(0)?,
            title: row.get(1)?,
            text: row.get(2)?,
            challenge: row.get(3)?,
        })
    })?;
    Ok(tabs.collect::<Result<Vec<_>, _>>()?)
}

/// The recently closed tabs, newest first, each with id 0.
fn load_closed(connection: &Connection) -> Result<Vec<Draft>, StoreError> {
    let mut statement =
        connection.prepare("SELECT title, text, challenge FROM closed_tabs ORDER BY position")?;
    let closed = statement.query_map([], |row| {
        Ok(Draft {
            id: 0,
            title: row.get(0)?,
            text: row.get(1)?,
            challenge: row.get(2)?,
        })
    })?;
    Ok(closed.collect::<Result<Vec<_>, _>>()?)
}

/// The saved active index, or 0 when none was saved.
fn load_active(connection: &Connection) -> Result<usize, StoreError> {
    let active = load_state(connection, "active")?;
    Ok(usize::try_from(active.unwrap_or(0)).unwrap_or(0))
}

/// The value saved under `key` in `state`, if one was.
fn load_state(connection: &Connection, key: &str) -> Result<Option<i64>, StoreError> {
    let value = connection
        .query_row("SELECT value FROM state WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(value)
}

/// Saves `value` under `key` in `state`.
fn save_state(connection: &Connection, key: &str, value: i64) -> Result<(), StoreError> {
    connection.execute(
        "INSERT OR REPLACE INTO state (key, value) VALUES (?1, ?2)",
        params![key, value],
    )?;
    Ok(())
}

/// Replaces the open tabs.
fn save_tabs(connection: &Connection, tabs: &[Draft]) -> Result<(), StoreError> {
    connection.execute("DELETE FROM drafts", [])?;
    for (position, draft) in tabs.iter().enumerate() {
        connection.execute(
            "INSERT INTO drafts (id, position, title, text, challenge)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                draft.id,
                index(position),
                draft.title,
                draft.text,
                draft.challenge
            ],
        )?;
    }
    Ok(())
}

/// Replaces the recently closed tabs.
fn save_closed(connection: &Connection, closed: &[Draft]) -> Result<(), StoreError> {
    connection.execute("DELETE FROM closed_tabs", [])?;
    for (position, draft) in closed.iter().enumerate() {
        connection.execute(
            "INSERT INTO closed_tabs (position, title, text, challenge)
             VALUES (?1, ?2, ?3, ?4)",
            params![index(position), draft.title, draft.text, draft.challenge],
        )?;
    }
    Ok(())
}

impl DraftStore for SqliteStore {
    fn load(&self) -> Result<Drafts, StoreError> {
        let connection = self.connection();
        let tabs = load_tabs(&connection)?;
        let active = load_active(&connection)?;
        Ok(Drafts {
            active: active.min(tabs.len().saturating_sub(1)),
            tabs,
            closed: load_closed(&connection)?,
            inspector_hidden: load_state(&connection, "inspector_hidden")? == Some(1),
        })
    }

    fn save(&self, drafts: &Drafts) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        save_tabs(&transaction, &drafts.tabs)?;
        save_closed(&transaction, &drafts.closed)?;
        save_state(&transaction, "active", index(drafts.active))?;
        save_state(
            &transaction,
            "inspector_hidden",
            i64::from(drafts.inspector_hidden),
        )?;
        transaction.commit()?;
        Ok(())
    }
}

/// Every challenge's progress, by id.
fn load_rows(connection: &Connection) -> Result<Vec<ProgressRow>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT challenge, checks, wrong, hints, revealed, mark FROM progress ORDER BY challenge",
    )?;
    let rows = statement.query_map([], progress_row)?;
    let rows = rows.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().flatten().collect())
}

/// One row of `progress`, with any number out of range clamped and any
/// value that isn't an integer read as 0; none if its challenge isn't text.
fn progress_row(row: &Row<'_>) -> Result<Option<ProgressRow>, rusqlite::Error> {
    let Ok(challenge) = row.get_ref(0)?.as_str() else {
        return Ok(None);
    };
    Ok(Some(ProgressRow {
        challenge: challenge.to_owned(),
        checks: counter(number(row, 1)?),
        wrong: counter(number(row, 2)?),
        hints: hints(number(row, 3)?),
        revealed: number(row, 4)? != 0,
        mark: Mark::from_code(number(row, 5)?),
    }))
}

/// Column `index` of `row`, or 0 if it isn't an integer.
fn number(row: &Row<'_>, index: usize) -> Result<i64, rusqlite::Error> {
    Ok(row.get_ref(index)?.as_i64().unwrap_or(0))
}

/// A stored count, clamped into range.
fn counter(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}

/// A stored number of open hints, clamped into range.
fn hints(value: i64) -> u8 {
    u8::try_from(value.max(0)).map_or(MAX_HINTS, |n| n.min(MAX_HINTS))
}

/// The chosen hint policy's number; one that isn't an integer reads as none.
fn load_hint_policy(connection: &Connection) -> Result<Option<i64>, StoreError> {
    let value = connection
        .query_row(
            "SELECT value FROM state WHERE key = 'hint_policy'",
            [],
            |row| Ok(row.get_ref(0)?.as_i64().ok()),
        )
        .optional()?;
    Ok(value.flatten())
}

/// The days that count towards the streak.
fn load_days(connection: &Connection) -> Result<BTreeSet<i64>, StoreError> {
    let mut statement = connection.prepare("SELECT day FROM solve_days")?;
    let days = statement.query_map([], |row| row.get(0))?;
    Ok(days.collect::<Result<BTreeSet<_>, _>>()?)
}

/// Replaces `row`'s challenge's progress, keeping the better of the stored
/// mark and `row`'s, so another process's save never lowers it.
fn save_row(connection: &Connection, row: &ProgressRow) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO progress (challenge, checks, wrong, hints, revealed, mark)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (challenge) DO UPDATE SET checks = excluded.checks,
             wrong = excluded.wrong, hints = excluded.hints,
             revealed = excluded.revealed, mark = max(mark, excluded.mark)",
        params![
            row.challenge,
            row.checks,
            row.wrong,
            row.hints,
            row.revealed,
            row.mark.code()
        ],
    )?;
    Ok(())
}

impl ProgressStore for SqliteStore {
    fn load_progress(&self) -> Result<Progress, StoreError> {
        let connection = self.connection();
        Ok(Progress {
            rows: load_rows(&connection)?,
            days: load_days(&connection)?,
            hint_policy: load_hint_policy(&connection)?,
        })
    }

    fn save_progress(&self, row: &ProgressRow, solved_on: Option<i64>) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        save_row(&transaction, row)?;
        if let Some(day) = solved_on {
            transaction.execute("INSERT OR IGNORE INTO solve_days (day) VALUES (?1)", [day])?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn save_hint_policy(&self, policy: i64) -> Result<(), StoreError> {
        save_state(&self.connection(), "hint_policy", policy)
    }
}
