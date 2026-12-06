//! Long-lived app state, built once in `setup` and shared with commands.

use std::path::Path;
use std::sync::Arc;

use time::OffsetDateTime;

use crate::db::Database;
use crate::error::AppError;
use crate::services::{Refresher, seed_catalog};
use crate::sources::{
    OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// The production stats source: OverFast, throttled and retried.
pub type LiveSource = ThrottledSource<OverFastSource>;

/// `refresh_stats` state.
pub type StatsRefresher = Refresher<LiveSource>;

/// What commands work with. `Unavailable` keeps the app running when the DB cannot be opened
/// (newer app version, no access to the data dir), so the window opens and every command
/// rejects with a `storage` error the UI shows, instead of the process exiting with no window.
pub enum AppState {
    Ready {
        db: Arc<Database>,
        /// Boxed: the refresher (HTTP client, throttle, retry state) is far larger than the
        /// `Unavailable` variant. The state is built once, so the allocation costs nothing.
        refresher: Box<StatsRefresher>,
    },
    /// Holds the reason, for the error message.
    Unavailable(String),
}

impl AppState {
    /// Opens the DB in `data_dir` (a damaged file is moved aside) and seeds the catalog.
    /// Storage failures give `Unavailable`; only failing to build the HTTP client is an error.
    pub fn open(data_dir: &Path, now: OffsetDateTime) -> Result<Self, AppError> {
        let db = match open_seeded(data_dir, now) {
            Ok(db) => Arc::new(db),
            Err(error) => {
                log::error!("starting without storage: {error}");
                return Ok(Self::Unavailable(error.to_string()));
            }
        };
        let refresher = Box::new(stats_refresher(Arc::clone(&db))?);
        Ok(Self::Ready { db, refresher })
    }

    /// The DB, or the `storage` error a command rejects with.
    pub fn db(&self) -> Result<&Arc<Database>, AppError> {
        match self {
            Self::Ready { db, .. } => Ok(db),
            Self::Unavailable(reason) => Err(unavailable(reason)),
        }
    }

    /// The refresher, or the `storage` error a command rejects with.
    pub fn refresher(&self) -> Result<&StatsRefresher, AppError> {
        match self {
            Self::Ready { refresher, .. } => Ok(refresher),
            Self::Unavailable(reason) => Err(unavailable(reason)),
        }
    }
}

fn unavailable(reason: &str) -> AppError {
    AppError::Storage(format!("the local DB is unavailable: {reason}"))
}

fn open_seeded(data_dir: &Path, now: OffsetDateTime) -> Result<Database, AppError> {
    let db = Database::open_or_recover(data_dir, now)?;
    db.with(seed_catalog)?;
    Ok(db)
}

/// Builds the refresher on the shared DB.
fn stats_refresher(db: Arc<Database>) -> Result<StatsRefresher, AppError> {
    let client = build_client()?;
    let source = ThrottledSource::new(
        OverFastSource::new(client, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    Ok(Refresher::new(db, source))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;
    use crate::error::ErrorKind;

    const NOW: OffsetDateTime = datetime!(2026-12-06 14:25:01 UTC);

    fn io_error(error: std::io::Error) -> AppError {
        AppError::Storage(error.to_string())
    }

    #[test]
    fn starts_without_storage_when_the_db_cannot_be_opened() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("ow-meta-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(io_error)?;
        let not_a_dir = dir.join("a-file");
        std::fs::write(&not_a_dir, "").map_err(io_error)?;

        let state = AppState::open(&not_a_dir, NOW)?;

        assert!(matches!(state.db(), Err(error) if error.kind() == ErrorKind::Storage));
        assert!(matches!(state.refresher(), Err(error) if error.kind() == ErrorKind::Storage));
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn opens_and_seeds_a_usable_db() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("ow-meta-state-ok-{}", std::process::id()));

        let state = AppState::open(&dir, NOW)?;

        let heroes = state
            .db()?
            .with(|connection| crate::db::all_heroes(connection))?;
        assert!(!heroes.is_empty());
        assert!(state.refresher().is_ok());
        drop(state);
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }
}
