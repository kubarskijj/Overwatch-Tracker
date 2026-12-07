//! Long-lived app state, built once in `setup` and shared with commands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use time::OffsetDateTime;

use crate::db::Database;
use crate::error::AppError;
use crate::services::{Portraits, Refresher, import_seed_snapshots, seed_catalog};
use crate::sources::{
    HttpImageSource, OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// The production stats source: OverFast, throttled and retried.
pub type LiveSource = ThrottledSource<OverFastSource>;

/// The portrait cache, downloading over HTTP.
pub type LivePortraits = Portraits<HttpImageSource>;

/// `refresh_stats` state.
pub type StatsRefresher = Refresher<LiveSource>;

/// What commands work with. `Unavailable` keeps the app running when the DB cannot be opened
/// (newer app version, no access to the data dir), so the window opens and every command
/// rejects with a `storage` error the UI shows, instead of the process exiting with no window.
pub enum AppState {
    Ready {
        db: Arc<Database>,
        /// Boxed: the refresher (HTTP client, throttle, retry state) and the portrait cache
        /// are far larger than the `Unavailable` variant. The state is built once, so the
        /// allocations cost nothing.
        refresher: Box<StatsRefresher>,
        portraits: Box<LivePortraits>,
    },
    /// Holds the reason, for the error message.
    Unavailable(String),
}

impl AppState {
    /// Opens the DB in `data_dir` (a damaged file is moved aside), seeds it and caches
    /// portraits in `portrait_dir`. Storage failures give `Unavailable`; only failing to
    /// build the HTTP client is an error.
    pub fn open(
        data_dir: &Path,
        portrait_dir: PathBuf,
        now: OffsetDateTime,
    ) -> Result<Self, AppError> {
        let db = match open_seeded(data_dir, now) {
            Ok(db) => Arc::new(db),
            Err(error) => {
                log::error!("starting without storage: {error}");
                return Ok(Self::Unavailable(error.to_string()));
            }
        };
        // One HTTP client (one connection pool, one User-Agent) for every download.
        let client = build_client()?;
        let portraits = Box::new(Portraits::new(
            Arc::clone(&db),
            HttpImageSource::new(client.clone()),
            portrait_dir,
        ));
        let refresher = Box::new(stats_refresher(Arc::clone(&db), client));
        Ok(Self::Ready {
            db,
            refresher,
            portraits,
        })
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

    /// The portrait cache (it reads portrait URLs from the DB), or the `storage` error.
    pub fn portraits(&self) -> Result<&LivePortraits, AppError> {
        match self {
            Self::Ready { portraits, .. } => Ok(portraits),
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
    // Seed data is optional: without it the app starts with an empty cache. The import is
    // one transaction, so a failure leaves the DB as it was.
    match db.with(import_seed_snapshots) {
        Ok(seeded) => log::info!("imported {seeded} seed map snapshots"),
        Err(error) => log::warn!("seed snapshots not imported: {error}"),
    }
    Ok(db)
}

/// Builds the refresher on the shared DB.
fn stats_refresher(db: Arc<Database>, client: reqwest::Client) -> StatsRefresher {
    let source = ThrottledSource::new(
        OverFastSource::new(client, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    Refresher::new(db, source)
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

        let state = AppState::open(&not_a_dir, dir.join("portraits"), NOW)?;

        assert!(matches!(state.db(), Err(error) if error.kind() == ErrorKind::Storage));
        assert!(matches!(state.refresher(), Err(error) if error.kind() == ErrorKind::Storage));
        assert!(matches!(state.portraits(), Err(error) if error.kind() == ErrorKind::Storage));
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn opens_and_seeds_a_usable_db() -> Result<(), AppError> {
        let dir = std::env::temp_dir().join(format!("ow-meta-state-ok-{}", std::process::id()));

        let state = AppState::open(&dir, dir.join("portraits"), NOW)?;

        let heroes = state
            .db()?
            .with(|connection| crate::db::all_heroes(connection))?;
        assert!(!heroes.is_empty());
        assert!(state.refresher().is_ok());
        assert!(state.portraits().is_ok());
        drop(state);
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }
}
