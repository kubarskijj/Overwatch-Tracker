//! Long-lived app state, built once in `setup` and shared with commands.

use std::sync::Arc;

use crate::db::Database;
use crate::error::AppError;
use crate::services::{Portraits, Refresher};
use crate::sources::{
    HttpImageSource, OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// The production stats source: OverFast, throttled and retried.
pub type LiveSource = ThrottledSource<OverFastSource>;

/// The portrait cache, downloading over HTTP.
pub type LivePortraits = Portraits<HttpImageSource>;

/// `refresh_stats` state.
pub type StatsRefresher = Refresher<LiveSource>;

/// One HTTP client (one connection pool, one User-Agent) for every download.
pub fn http_client() -> Result<reqwest::Client, AppError> {
    Ok(build_client()?)
}

/// Builds the refresher on the shared DB.
pub fn stats_refresher(db: Arc<Database>, client: reqwest::Client) -> StatsRefresher {
    let source = ThrottledSource::new(
        OverFastSource::new(client, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    Refresher::new(db, source)
}
