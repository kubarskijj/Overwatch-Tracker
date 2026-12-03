//! OW Meta desktop app: Tauri entry point and command registration.

mod commands;
pub mod domain;
pub mod error;
pub mod sources;

/// Builds and runs the Tauri application until the last window is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::app::get_app_info])
        .run(tauri::generate_context!())
}
