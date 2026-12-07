//! SQLite storage: one connection, versioned migrations, and repositories per table group.
//! All SQL lives in this module. Callers run DB work off the async runtime (`spawn_blocking`).

mod catalog;
mod migrations;
mod open;
mod stats;
mod text;

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use time::OffsetDateTime;

use crate::error::AppError;

pub use catalog::{
    all_heroes, all_maps, all_patches, find_hero, upsert_heroes, upsert_maps, upsert_patches,
};
pub use open::OpenError;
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
    pub fn open(data_dir: &Path) -> Result<Self, OpenError> {
        std::fs::create_dir_all(data_dir)
            .map_err(|error| OpenError::Io(format!("cannot create {data_dir:?}: {error}")))?;
        let connection = Connection::open(data_dir.join(DB_FILE_NAME))?;
        // Before WAL: switching the journal mode rewrites the header of a newer app's DB.
        migrations::check_supported(&connection)?;
        // WAL: a commit appends to the log instead of rewriting pages, which is faster and
        // safer on a crash. It does not make reads concurrent with writes here: there is one
        // connection behind a `Mutex`, so DB calls run one at a time. A second, read-only
        // connection would allow that if a long write ever blocks the UI.
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::with_migrations(connection)
    }

    /// Like `open`, but a damaged file is moved aside to `*.broken-<time>` and replaced by a
    /// fresh DB. The catalog is seeded again and stats are refetched through the TTL; only the
    /// history of past patches stays in the moved file. No `PRAGMA quick_check`: on a large DB
    /// it would cost a noticeable part of the cold-start budget, and open errors are enough.
    pub fn open_or_recover(data_dir: &Path, now: OffsetDateTime) -> Result<Self, OpenError> {
        match Self::open(data_dir) {
            Err(OpenError::Corrupt(cause)) => {
                let moved = open::move_aside(&data_dir.join(DB_FILE_NAME), now)?;
                log::warn!("the DB was damaged ({cause}); moved it to {moved:?}, starting fresh");
                Self::open(data_dir)
            }
            opened => opened,
        }
    }

    /// An in-memory DB with the current schema, for tests.
    pub fn open_in_memory() -> Result<Self, AppError> {
        Ok(Self::with_migrations(Connection::open_in_memory()?)?)
    }

    fn with_migrations(mut connection: Connection) -> Result<Self, OpenError> {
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
    use std::path::PathBuf;

    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-06 14:25:01 UTC);

    /// A fresh, empty directory per test, so tests running in parallel never share files.
    fn scratch_dir(test: &str) -> Result<PathBuf, AppError> {
        let dir = std::env::temp_dir().join(format!("ow-meta-{test}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(io_error)?;
        }
        std::fs::create_dir_all(&dir).map_err(io_error)?;
        Ok(dir)
    }

    fn io_error(error: std::io::Error) -> AppError {
        AppError::Storage(error.to_string())
    }

    fn file_names(dir: &Path) -> Result<Vec<String>, AppError> {
        let mut names = std::fs::read_dir(dir)
            .map_err(io_error)?
            .map(|entry| {
                Ok(entry
                    .map_err(io_error)?
                    .file_name()
                    .to_string_lossy()
                    .into())
            })
            .collect::<Result<Vec<String>, AppError>>()?;
        names.sort();
        Ok(names)
    }

    #[test]
    fn opens_a_file_db_and_reopens_it() -> Result<(), AppError> {
        let dir = scratch_dir("reopen")?;
        Database::open(&dir)?;
        let reopened = Database::open(&dir)?;
        let heroes = reopened.with(|connection| all_heroes(connection))?;
        assert!(heroes.is_empty());
        drop(reopened);
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn moves_a_damaged_file_aside_and_starts_fresh() -> Result<(), AppError> {
        let dir = scratch_dir("corrupt")?;
        let garbage = "not a SQLite database ".repeat(64);
        std::fs::write(dir.join(DB_FILE_NAME), &garbage).map_err(io_error)?;

        assert!(matches!(Database::open(&dir), Err(OpenError::Corrupt(_))));
        let db = Database::open_or_recover(&dir, NOW)?;

        assert!(db.with(|connection| all_heroes(connection))?.is_empty());
        let broken = format!("{DB_FILE_NAME}.broken-20261206T142501Z");
        let kept = std::fs::read_to_string(dir.join(&broken)).map_err(io_error)?;
        assert_eq!(kept, garbage);
        drop(db);
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn leaves_a_db_from_a_newer_app_untouched() -> Result<(), AppError> {
        let dir = scratch_dir("too-new")?;
        let path = dir.join(DB_FILE_NAME);
        Connection::open(&path)?.pragma_update(None, "user_version", 999)?;
        let before = std::fs::read(&path).map_err(io_error)?;

        let opened = Database::open_or_recover(&dir, NOW);

        assert!(matches!(opened, Err(OpenError::TooNew { found: 999, .. })));
        assert_eq!(std::fs::read(&path).map_err(io_error)?, before);
        assert_eq!(file_names(&dir)?, vec![DB_FILE_NAME.to_owned()]);
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn reports_an_unusable_data_dir_as_io() -> Result<(), AppError> {
        let dir = scratch_dir("io")?;
        let not_a_dir = dir.join("a-file");
        std::fs::write(&not_a_dir, "").map_err(io_error)?;

        let opened = Database::open_or_recover(&not_a_dir, NOW);

        assert!(matches!(opened, Err(OpenError::Io(_))));
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }
}
