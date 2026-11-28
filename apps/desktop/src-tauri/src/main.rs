#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aether_core::FoundationStatus;

#[tauri::command]
fn get_foundation_status() -> FoundationStatus {
    aether_core::foundation_status()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_foundation_status])
        .run(tauri::generate_context!())
        .expect("failed to run Aether Desktop");
}
