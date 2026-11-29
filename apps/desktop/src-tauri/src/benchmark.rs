//! Explicitly opted-in, local-only benchmark status. No renderer IPC.
//! Publish aggregate native window observations, not user layout or HWNDs.

use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

static START: OnceLock<(Instant, u64)> = OnceLock::new();
static RESTORE_MS: OnceLock<u64> = OnceLock::new();
static FILE_GATE: Mutex<()> = Mutex::new(());

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn mark_start() {
    let _ = START.set((Instant::now(), unix_ms()));
}

pub fn mark_restore_attempt() {
    if let Some((start, _)) = START.get() {
        let _ = RESTORE_MS.set(start.elapsed().as_millis() as u64);
    }
}

fn enabled() -> bool {
    std::env::var("AETHER_BENCHMARK").is_ok_and(|value| value == "1")
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("benchmark-state.json"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    process_id: u32,
    started_unix_ms: u64,
    observed_unix_ms: u64,
    restore_attempt_ms: Option<u64>,
    settings_window: bool,
    settings_visible: bool,
    preview_windows: usize,
    widgets: crate::widgets::BenchmarkWidgets,
}

fn publish(app: &AppHandle) {
    let Some((_, started_unix_ms)) = START.get() else {
        return;
    };
    let Some(widgets) = crate::widgets::benchmark_snapshot(app) else {
        return;
    };
    let settings = app.get_webview_window(crate::settings::LABEL);
    let preview_windows = app
        .webview_windows()
        .keys()
        .filter(|label| label.starts_with("desktop-preview-"))
        .count();
    let report = Report {
        schema_version: 1,
        process_id: std::process::id(),
        started_unix_ms: *started_unix_ms,
        observed_unix_ms: unix_ms(),
        restore_attempt_ms: RESTORE_MS.get().copied(),
        settings_window: settings.is_some(),
        settings_visible: settings.is_some_and(|window| {
            window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(true)
        }),
        preview_windows,
        widgets,
    };
    let Ok(_guard) = FILE_GATE.lock() else {
        return;
    };
    if crate::desktop::is_shutting_down() {
        return;
    }
    if let Some(path) = path(app)
        && let Some(parent) = path.parent()
        && let Ok(bytes) = serde_json::to_vec(&report)
    {
        let temp = path.with_extension("json.tmp");
        let result = fs::create_dir_all(parent)
            .and_then(|()| fs::write(&temp, bytes))
            .and_then(|()| fs::rename(&temp, &path));
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
    }
}

pub fn start(app: AppHandle) {
    if !enabled() {
        return;
    }
    std::thread::spawn(move || {
        while !crate::desktop::is_shutting_down() {
            publish(&app);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

pub fn cleanup(app: &AppHandle) {
    if enabled()
        && let Ok(_guard) = FILE_GATE.lock()
        && let Some(path) = path(app)
    {
        let _ = fs::remove_file(path.with_extension("json.tmp"));
        let _ = fs::remove_file(path);
    }
}
