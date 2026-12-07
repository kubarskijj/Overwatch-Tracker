//! OW Meta desktop app: Tauri entry point and command registration.

mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod services;
pub mod sources;
mod state;

use log::LevelFilter;
use tauri::Manager;
use time::OffsetDateTime;

/// Dev builds log more to help debugging; release keeps the log file small and quiet.
const LOG_LEVEL: LevelFilter = if cfg!(debug_assertions) {
    LevelFilter::Info
} else {
    LevelFilter::Warn
};

/// Builds and runs the Tauri application until the last window is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        // Registered before `setup`, so DB recovery warnings in `setup` reach the log file
        // (in the app log dir) and stdout.
        .plugin(tauri_plugin_log::Builder::new().level(LOG_LEVEL).build())
        .setup(|app| {
            // Migrations and seeding run here, before any command can touch the DB.
            let data_dir = app.path().app_data_dir()?;
            let portrait_dir = app.path().app_cache_dir()?.join("portraits");
            app.manage(state::AppState::open(
                &data_dir,
                portrait_dir,
                OffsetDateTime::now_utc(),
            )?);
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(
            services::PORTRAIT_SCHEME,
            commands::portraits::handle,
        )
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_info,
            commands::catalog::get_catalog,
            commands::stats::get_map_meta,
            commands::stats::refresh_stats
        ])
        .run(tauri::generate_context!())
}
