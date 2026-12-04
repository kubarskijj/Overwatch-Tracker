//! OW Meta desktop app: Tauri entry point and command registration.

mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod sources;

use tauri::Manager;

/// Builds and runs the Tauri application until the last window is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            // Migrations run here, before any command can touch the DB.
            let database = db::Database::open(&app.path().app_data_dir()?)?;
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::app::get_app_info])
        .run(tauri::generate_context!())
}
