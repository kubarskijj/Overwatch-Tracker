//! Catalog command (docs/api.md).

use tauri::State;

use crate::error::ApiError;
use crate::services::{self, Catalog};
use crate::state::AppState;

/// Heroes, maps and patches from the local DB; never the network.
#[tauri::command]
pub async fn get_catalog(state: State<'_, AppState>) -> Result<Catalog, ApiError> {
    Ok(services::get_catalog(state.db()?).await?)
}
