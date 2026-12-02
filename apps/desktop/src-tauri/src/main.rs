// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = ow_meta_lib::run() {
        eprintln!("failed to start application: {error}");
        std::process::exit(1);
    }
}
