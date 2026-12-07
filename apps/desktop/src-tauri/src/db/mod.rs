//! SQLite storage: one connection, versioned migrations, and repositories per table group.
//! All SQL lives in this module. Callers run DB work off the async runtime (`spawn_blocking`).

mod catalog;
mod migrations;
mod stats;
mod text;

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::error::AppError;

pub use catalog::{
    all_heroes, all_maps, all_patches, find_hero, upsert_heroes, upsert_maps, upsert_patches,
};
pub use stats::{read_snapshot, replace_snapshot, snapshot_fetched_at, write_snapshot};

/// File name inside the app data directory.
pub const DB_FILE_NAME: &str = "ow-meta.sqlite3";

/// The app's single connection. A `Mutex`, because SQLite connections are not `Sync`.
#[derive(Debug)]
pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    /// Opens (or creates) the DB file in `data_dir` and brings its schema up to date.
    pub fn open(data_dir: &Path) -> Result<Self, AppError> {
        std::fs::create_dir_all(data_dir)
            .map_err(|error| AppError::Storage(format!("cannot create {data_dir:?}: {error}")))?;
        let connection = Connection::open(data_dir.join(DB_FILE_NAME))?;
        // WAL: a commit appends to the log instead of rewriting pages, which is faster and
        // safer on a crash. It does not make reads concurrent with writes here: there is one
        // connection behind a `Mutex`, so DB calls run one at a time. A second, read-only
        // connection would allow that if a long write ever blocks the UI.
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::with_migrations(connection)
    }

    /// An in-memory DB with the current schema, for tests.
    pub fn open_in_memory() -> Result<Self, AppError> {
        Self::with_migrations(Connection::open_in_memory()?)
    }

    fn with_migrations(mut connection: Connection) -> Result<Self, AppError> {
        migrations::run(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Runs `work` with the connection. Blocks: call it from `spawn_blocking`.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::Internal("a previous DB call panicked".to_owned()))?;
        work(&mut connection)
    }

    /// Runs `work` with the connection on the blocking pool, off the async runtime
    /// (CLAUDE.md: no blocking IO on the runtime). For async services and commands.
    pub async fn with_blocking<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&mut Connection) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        let db = Arc::clone(self);
        tokio::task::spawn_blocking(move || db.with(work))
            .await
            .map_err(|error| AppError::Internal(format!("DB task failed: {error}")))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_a_file_db_and_reopens_it() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("ow-meta-db-test-{}", std::process::id()));
        Database::open(&dir)?;
        let reopened = Database::open(&dir)?;
        let heroes = reopened.with(|connection| all_heroes(connection))?;
        assert!(heroes.is_empty());
        drop(reopened);
        std::fs::remove_dir_all(&dir).map_err(|error| AppError::Storage(error.to_string()))
    }
}
