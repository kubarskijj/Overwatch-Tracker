//! OW Meta desktop app: Tauri entry point and command registration.

mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod services;
pub mod sources;
mod state;

use std::sync::Arc;

use log::LevelFilter;
use tauri::Manager;

/// Dev builds log more to help debugging; release keeps the log file small and quiet.
const LOG_LEVEL: LevelFilter = if cfg!(debug_assertions) {
    LevelFilter::Info
} else {
    LevelFilter::Warn
};

/// Builds and runs the Tauri application until the last window is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        // Registered before `setup`, so warnings logged in `setup` reach the log file
        // (in the app log dir) and stdout.
        .plugin(tauri_plugin_log::Builder::new().level(LOG_LEVEL).build())
        .setup(|app| {
            // Migrations and seeding run here, before any command can touch the DB.
            let database = Arc::new(db::Database::open(&app.path().app_data_dir()?)?);
            database.with(services::seed_catalog)?;
            app.manage(state::stats_refresher(Arc::clone(&database))?);
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_info,
            commands::catalog::get_catalog,
            commands::stats::get_map_meta,
            commands::stats::refresh_stats
        ])
        .run(tauri::generate_context!())
}
