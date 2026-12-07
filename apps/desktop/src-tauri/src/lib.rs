//! OW Meta desktop app: Tauri entry point and command registration.

mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod services;
pub mod sources;
mod state;

use std::sync::Arc;

use tauri::Manager;

/// Builds and runs the Tauri application until the last window is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            // Migrations and seeding run here, before any command can touch the DB.
            let database = Arc::new(db::Database::open(&app.path().app_data_dir()?)?);
            database.with(services::seed_catalog)?;
            // Seed data is optional: without it the app starts with an empty cache. The import
            // is one transaction, so a failure leaves the DB as it was.
            match database.with(services::import_seed_snapshots) {
                Ok(seeded) => log::info!("imported {seeded} seed map snapshots"),
                Err(error) => log::warn!("seed snapshots not imported: {error}"),
            }
            let client = state::http_client()?;
            let portrait_dir = app.path().app_cache_dir()?.join("portraits");
            app.manage(state::LivePortraits::new(
                Arc::clone(&database),
                sources::HttpImageSource::new(client.clone()),
                portrait_dir,
            ));
            app.manage(state::stats_refresher(Arc::clone(&database), client));
            app.manage(database);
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
