#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod tray;

use aether_core::FoundationStatus;
use tauri::{Manager, WindowEvent};

#[tauri::command]
fn get_foundation_status() -> FoundationStatus {
    aether_core::foundation_status()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_settings(app);
        }))
        .manage(desktop::PreviewGate::default())
        .setup(|app| {
            tray::setup(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == tray::SETTINGS_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // The tray remains available to reopen the settings window.
                    match window.hide() {
                        Ok(()) => api.prevent_close(),
                        Err(error) => {
                            eprintln!("could not hide settings: {error}");
                            window.app_handle().exit(0);
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_foundation_status,
            desktop::get_desktop_diagnostics,
            desktop::set_preview_surface
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Aether Desktop");
}
