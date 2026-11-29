#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod tray;
mod widget_model;
mod widgets;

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
        .manage(widgets::WidgetGate::default())
        .setup(|app| {
            tray::setup(app.handle())?;
            widgets::restore_at_startup(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if !desktop::is_shutting_down()
                && window.label() == tray::SETTINGS_LABEL
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                // The tray remains available to reopen the settings window.
                match window.hide() {
                    Ok(()) => {
                        api.prevent_close();
                        widgets::cancel_edit_on_hide(window.app_handle().clone());
                    }
                    Err(error) => {
                        eprintln!("could not hide settings: {error}");
                        desktop::request_shutdown(window.app_handle().clone());
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_foundation_status,
            desktop::get_desktop_diagnostics,
            desktop::set_preview_surface,
            widgets::get_widgets,
            widgets::save_widgets,
            widgets::edit_widgets,
            widgets::drag_widget
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Aether Desktop");
}
