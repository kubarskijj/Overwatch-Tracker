//! Long-lived app state, built once in `setup` and shared with commands.

use std::sync::Arc;

use crate::db::Database;
use crate::error::AppError;
use crate::services::Refresher;
use crate::sources::{
    OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// The production stats source: OverFast, throttled and retried.
pub type LiveSource = ThrottledSource<OverFastSource>;

/// `refresh_stats` state.
pub type StatsRefresher = Refresher<LiveSource>;

/// Builds the refresher on the shared DB.
pub fn stats_refresher(db: Arc<Database>) -> Result<StatsRefresher, AppError> {
    let client = build_client()?;
    let source = ThrottledSource::new(
        OverFastSource::new(client, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    Ok(Refresher::new(db, source))
}
