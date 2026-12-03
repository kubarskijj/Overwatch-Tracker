//! Catalog command (docs/api.md).

use std::sync::Arc;

use tauri::State;

use crate::db::Database;
use crate::error::ApiError;
use crate::services::{self, Catalog};

/// Heroes, maps and patches from the local DB; never the network.
#[tauri::command]
pub async fn get_catalog(db: State<'_, Arc<Database>>) -> Result<Catalog, ApiError> {
    Ok(services::get_catalog(&db).await?)
}
