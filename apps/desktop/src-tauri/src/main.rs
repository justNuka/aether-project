#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod benchmark;
mod desktop;
mod dock;
mod settings;
mod tray;
mod widget_model;
mod widgets;

use aether_core::FoundationStatus;
use tauri::{RunEvent, WindowEvent};

#[tauri::command]
fn get_foundation_status() -> FoundationStatus {
    aether_core::foundation_status()
}

fn main() {
    benchmark::mark_start();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            settings::show(app);
        }))
        .manage(desktop::PreviewGate::default())
        .manage(widgets::WidgetGate::default())
        .manage(dock::DockGate::default())
        .setup(|app| {
            tray::setup(app.handle())?;
            widgets::restore_at_startup(app.handle().clone());
            dock::restore_at_startup(app.handle().clone());
            benchmark::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if !desktop::is_shutting_down()
                && window.label() == settings::LABEL
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                // Release the settings WebView, but keep the tray and host alive.
                api.prevent_close();
                settings::close(window);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_foundation_status,
            desktop::get_desktop_diagnostics,
            desktop::set_preview_surface,
            widgets::get_widgets,
            widgets::get_io_sources,
            widgets::get_media_sources,
            widgets::control_media,
            widgets::save_widgets,
            widgets::edit_widgets,
            widgets::drag_widget,
            dock::get_dock,
            dock::save_dock,
            dock::launch_dock_item
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Aether Desktop")
        .run(|_app, event| {
            if let RunEvent::ExitRequested { code, api, .. } = event
                && (!desktop::is_shutting_down() || code.is_none())
            {
                // Tauri may request exit when the last window is destroyed.
                // Even during shutdown, ignore implicit last-window exits;
                // the shutdown worker calls app.exit(0) after cleanup.
                api.prevent_exit();
            }
        });
}
