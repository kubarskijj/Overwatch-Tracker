//! Stats commands (docs/api.md).

use tauri::State;

use crate::error::ApiError;
use crate::services::{RefreshClock, RefreshRequest, RefreshResult};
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
