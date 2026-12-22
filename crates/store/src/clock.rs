//! What day it is, for the streak.

use rusqlite::Connection;

use crate::error::StoreError;

/// Tells the local calendar day.
pub trait Clock: Send + Sync {
    /// Today, as days since 1970-01-01.
    ///
    /// # Errors
    /// Returns a [`StoreError`] when the day can't be told.
    fn today(&self) -> Result<i64, StoreError>;
}

/// The Mac's clock and time zone, read through `SQLite`, so it needs no
/// date library and works when the store's file doesn't.
pub struct LocalClock;

impl Clock for LocalClock {
    fn today(&self) -> Result<i64, StoreError> {
        let connection = Connection::open_in_memory()?;
        Ok(day(&connection, "now")?)
    }
}

/// The local calendar day of `moment`, a `SQLite` time string in UTC.
fn day(connection: &Connection, moment: &str) -> Result<i64, rusqlite::Error> {
    connection.query_row(
        "SELECT unixepoch(date(?1, 'localtime')) / 86400",
        [moment],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use rusqlite::Connection;

    use super::{Clock, LocalClock, day};

    #[test]
    fn consecutive_days_are_one_apart_across_a_month_end() {
        let connection = Connection::open_in_memory().unwrap();
        let before = day(&connection, "2026-02-28 12:00:00").unwrap();
        let after = day(&connection, "2026-03-01 12:00:00").unwrap();
        assert_eq!(after - before, 1);
    }

    #[test]
    fn the_whole_local_day_is_one_day() {
        let connection = Connection::open_in_memory().unwrap();
        let start: String = connection
            .query_row("SELECT datetime('2026-11-28 00:00:00', 'utc')", [], |row| {
                row.get(0)
            })
            .unwrap();
        let end: String = connection
            .query_row("SELECT datetime('2026-11-28 23:59:59', 'utc')", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(day(&connection, &start), Ok(20_785));
        assert_eq!(day(&connection, &end), Ok(20_785));
    }

    #[test]
    fn today_is_within_a_day_of_utc() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let utc = i64::try_from(now.as_secs() / 86_400).unwrap();
        let today = LocalClock.today().unwrap();
        assert!((today - utc).abs() <= 1, "{today} is far from {utc}");
    }
}
