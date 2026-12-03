//! Stats commands (docs/api.md).

use std::sync::Arc;

use tauri::State;
use time::OffsetDateTime;

use crate::db::Database;
use crate::error::ApiError;
use crate::services::{self, MapMeta, MetaQuery, RefreshClock, RefreshRequest, RefreshResult};
use crate::state::StatsRefresher;

/// Fetches the current patch's stats for one map and filters and saves them.
/// Async, so the network wait never blocks the UI thread.
#[tauri::command]
pub async fn refresh_stats(
    request: RefreshRequest,
    refresher: State<'_, StatsRefresher>,
) -> Result<RefreshResult, ApiError> {
    Ok(refresher.refresh(request, RefreshClock::now()).await?)
}

/// The board for one patch, map and filters, from the local DB only.
#[tauri::command]
pub async fn get_map_meta(
    query: MetaQuery,
    db: State<'_, Arc<Database>>,
) -> Result<MapMeta, ApiError> {
    Ok(services::get_map_meta(&db, query, OffsetDateTime::now_utc()).await?)
}
