//! Local persistence: settings, connections, history, and progress.
//!
//! It stores the query tabs' drafts, the recently closed tabs, and progress
//! through the challenges. Each kind of data gets a trait
//! ([`drafts::DraftStore`], [`progress::ProgressStore`]) so the app can swap
//! in a fake or a fallback.

pub mod clock;
pub mod drafts;
pub mod error;
mod migrations;
pub mod progress;
pub mod sqlite;
