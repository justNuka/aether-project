//! Recreate the settings WebView only when requested. All potentially
//! blocking window creation and widget cancellation runs off the GUI thread.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use tauri::{AppHandle, Manager, WebviewWindowBuilder};

pub const LABEL: &str = "settings";

static OPENING: AtomicBool = AtomicBool::new(false);
static CLOSING: AtomicBool = AtomicBool::new(false);

struct ResetFlag(&'static AtomicBool);

impl Drop for ResetFlag {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn is_closing() -> bool {
    CLOSING.load(Ordering::Acquire)
}

fn open_settings(app: &AppHandle) -> Result<(), String> {
    // An open requested during close waits for the previous instance to be
    // removed, rather than racing a duplicate window label or edit cancellation.
    let deadline = Instant::now() + Duration::from_secs(10);
    while is_closing() && !crate::desktop::is_shutting_down() {
        if Instant::now() >= deadline {
            return Err("settings close still in progress; try again".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if crate::desktop::is_shutting_down() {
        return Ok(());
    }
    let window = if let Some(window) = app.get_webview_window(LABEL) {
        window
    } else {
        let config = app
            .config()
            .app
            .windows
            .iter()
            .find(|config| config.label == LABEL)
            .ok_or("settings window configuration missing")?;
        WebviewWindowBuilder::from_config(app, config)
            .and_then(|builder| builder.build())
            .map_err(|error| error.to_string())?
    };
    if crate::desktop::is_shutting_down() {
        let _ = window.destroy();
        return Ok(());
    }
    if is_closing() {
        return Ok(());
    }
    window
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus())
        .map_err(|error| error.to_string())
}

pub fn show(app: &AppHandle) {
    if crate::desktop::is_shutting_down() || OPENING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _opening = ResetFlag(&OPENING);
        if let Err(error) = open_settings(&app) {
            eprintln!("could not show settings: {error}");
        }
    });
}

// Called only for settings CloseRequested, which is intercepted in main.
pub fn close(window: &tauri::Window) {
    if CLOSING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = window.app_handle().clone();
    let settings = app.get_webview_window(LABEL);
    if let Err(error) = window.hide() {
        eprintln!("could not hide settings before close: {error}");
    }
    std::thread::spawn(move || {
        let _closing = ResetFlag(&CLOSING);
        crate::widgets::cancel_edit_on_close(&app);
        if crate::desktop::is_shutting_down() {
            return;
        }
        if let Some(settings) = settings {
            if let Err(error) = settings.destroy() {
                eprintln!("could not release settings WebView: {error}");
                return;
            }
            // Destruction can be dispatched asynchronously. Do not clear the
            // closing flag until the manager no longer holds the old label.
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.get_webview_window(LABEL).is_some()
                && !crate::desktop::is_shutting_down()
            {
                if Instant::now() >= deadline {
                    eprintln!("settings WebView destruction not yet confirmed");
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            eprintln!("settings WebView released");
        }
    });
}
