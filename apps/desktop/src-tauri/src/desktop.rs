use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

use aether_windows::{
    MonitorInfo,
    desktop_layer::{self, DesktopHost, NativePreviewState, PreviewOrder},
};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const PREVIEW_WIDTH: f64 = 300.0;
const PREVIEW_HEIGHT: f64 = 112.0;
static NEXT_LABEL: AtomicU64 = AtomicU64::new(1);
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewMode {
    Desktop,
    Bottom,
    Normal,
    AlwaysOnTop,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewStatus {
    visible: bool,
    requested: Option<PreviewMode>,
    effective: Option<PreviewMode>,
    fallback_reason: Option<String>,
    native: Option<NativePreviewState>,
}

#[derive(Default)]
struct PreviewState {
    window: Option<WebviewWindow>,
    status: PreviewStatus,
    host: Option<DesktopHost>,
    generation: u64,
    recovery_attempted: bool,
}

#[derive(Default)]
pub struct PreviewGate(Mutex<PreviewState>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopDiagnostics {
    monitors: Vec<MonitorInfo>,
    monitor_error: Option<String>,
    preview: PreviewStatus,
}

#[tauri::command]
pub fn get_desktop_diagnostics(gate: State<'_, PreviewGate>) -> Result<DesktopDiagnostics, String> {
    let state = gate
        .0
        .try_lock()
        .map_err(|_| "preview operation in progress".to_owned())?;
    let preview = snapshot(&state);
    drop(state);
    let (monitors, monitor_error) = match aether_windows::enumerate_monitors() {
        Ok(monitors) => (monitors, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    Ok(DesktopDiagnostics {
        monitors,
        monitor_error,
        preview,
    })
}

fn preview_position(monitor: &MonitorInfo) -> PhysicalPosition<i32> {
    let scale = f64::from(monitor.dpi_x.unwrap_or(96)) / 96.0;
    let width = (PREVIEW_WIDTH * scale).round() as i64;
    let margin = (24.0 * scale).round() as i64;
    let area = monitor.work_area;
    let left = i64::from(area.x);
    let top = i64::from(area.y);
    let x = (left + i64::from(area.width) - width - margin).max(left);
    let y = top + margin.min(i64::from(area.height).saturating_sub(1));
    PhysicalPosition::new(
        x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

fn raw_handle(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|handle| handle.0 as isize)
}

fn snapshot(state: &PreviewState) -> PreviewStatus {
    let mut status = state.status.clone();
    status.native = state
        .window
        .as_ref()
        .and_then(raw_handle)
        .and_then(|handle| desktop_layer::inspect_preview(handle, state.host));
    // Effective Desktop must reflect the current HWND, not a stale successful
    // SetParent call. The worker will switch to a safe fallback if it is lost.
    if status.effective == Some(PreviewMode::Desktop)
        && !status.native.is_some_and(|native| native.attached)
    {
        status.effective = None;
        status.fallback_reason = Some("attachmentLost".to_owned());
    }
    status
}

fn live_window(window: &WebviewWindow) -> bool {
    raw_handle(window).is_some_and(desktop_layer::is_owned_window)
}

fn remove_window(state: &mut PreviewState) -> Result<(), String> {
    if let Some(window) = state.window.as_ref() {
        if live_window(window) {
            window.destroy().map_err(|error| error.to_string())?;
        }
        state.window = None;
    }
    state.status.visible = false;
    state.status.effective = None;
    Ok(())
}

fn build_preview(app: &AppHandle, mode: PreviewMode) -> Result<WebviewWindow, String> {
    let monitors = aether_windows::enumerate_monitors().map_err(|error| error.to_string())?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| monitors.first())
        .ok_or_else(|| "no monitor available".to_owned())?;
    let label = format!(
        "desktop-preview-{}",
        NEXT_LABEL.fetch_add(1, Ordering::Relaxed)
    );
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("surface.html".into()))
        .title("Aether Desktop Preview")
        .inner_size(PREVIEW_WIDTH, PREVIEW_HEIGHT)
        .resizable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false);
    // Do not send a false always-on-top setting after selecting bottom.
    let builder = match mode {
        PreviewMode::Bottom => builder.always_on_bottom(true),
        PreviewMode::AlwaysOnTop => builder.always_on_top(true),
        _ => builder,
    };
    let window = builder.build().map_err(|error| error.to_string())?;
    if let Err(error) = window
        .set_position(preview_position(monitor))
        .and_then(|()| window.set_ignore_cursor_events(true))
    {
        let _ = window.destroy();
        return Err(error.to_string());
    }
    Ok(window)
}

// Commands and recovery run off the GUI thread. Only the attachment runs
// on the HWND's owning thread; the gate is never acquired by that closure.
fn attach_on_gui(app: &AppHandle, window: &WebviewWindow, host: DesktopHost) -> Result<(), String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let window = window.clone();
    app.run_on_main_thread(move || {
        let result = raw_handle(&window)
            .ok_or_else(|| "invalidWindow".to_owned())
            .and_then(|handle| desktop_layer::attach_preview(handle, host).map_err(str::to_owned));
        let _ = sender.send(result);
    })
    .map_err(|error| error.to_string())?;
    receiver.recv().map_err(|error| error.to_string())?
}

fn present_on_gui(
    app: &AppHandle,
    window: &WebviewWindow,
    mode: PreviewMode,
) -> Result<(), String> {
    let order = match mode {
        PreviewMode::Desktop => PreviewOrder::Attached,
        PreviewMode::Bottom => PreviewOrder::Bottom,
        PreviewMode::Normal => PreviewOrder::Normal,
        PreviewMode::AlwaysOnTop => PreviewOrder::Top,
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    let window = window.clone();
    app.run_on_main_thread(move || {
        let result = raw_handle(&window)
            .ok_or_else(|| "invalidWindow".to_owned())
            .and_then(|handle| {
                desktop_layer::present_preview(handle, order).map_err(str::to_owned)
            });
        let _ = sender.send(result);
    })
    .map_err(|error| error.to_string())?;
    receiver.recv().map_err(|error| error.to_string())?
}

fn show_independent(
    app: &AppHandle,
    state: &mut PreviewState,
    mode: PreviewMode,
) -> Result<(), String> {
    state.window = Some(build_preview(app, mode)?);
    let window = state.window.as_ref().expect("preview exists");
    let result = window
        .show()
        .map_err(|error| error.to_string())
        .and_then(|()| present_on_gui(app, window, mode));
    if let Err(error) = result {
        remove_window(state)?;
        return Err(error);
    }
    state.status.visible = true;
    state.status.effective = Some(mode);
    Ok(())
}

fn fallback(app: &AppHandle, state: &mut PreviewState, reason: String) -> Result<(), String> {
    remove_window(state)?;
    state.status.fallback_reason = Some(reason);
    eprintln!("desktop preview fallback: {:?}", state.status.fallback_reason);
    show_independent(app, state, PreviewMode::Bottom)
}

fn activate(app: &AppHandle, state: &mut PreviewState, mode: PreviewMode) -> Result<(), String> {
    remove_window(state)?;
    state.status.requested = Some(mode);
    state.status.fallback_reason = None;
    state.host = None;

    if mode != PreviewMode::Desktop {
        show_independent(app, state, mode)?;
    } else {
        state.host = desktop_layer::find_desktop_host();
        if let Some(host) = state.host {
            let window = build_preview(app, mode)?;
            state.window = Some(window);
            let window = state.window.as_ref().expect("preview exists");
            // After reparenting, use only native presentation. Tauri's
            // top-level show path can change styles/activation or Z-order.
            let result = attach_on_gui(app, window, host)
                .and_then(|()| present_on_gui(app, window, mode))
                .and_then(|()| {
                    let native = raw_handle(window)
                        .and_then(|handle| desktop_layer::inspect_preview(handle, Some(host)));
                    match native {
                        Some(native)
                            if native.attached && native.visible && !native.minimized =>
                        {
                            Ok(())
                        }
                        Some(native) if !native.attached => Err("attachmentLost".to_owned()),
                        _ => Err("desktopNotVisible".to_owned()),
                    }
                });
            match result {
                Ok(()) => {
                    state.status.visible = true;
                    state.status.effective = Some(mode);
                }
                Err(reason) => fallback(app, state, reason)?,
            }
        } else {
            fallback(app, state, "hostUnavailable".to_owned())?;
        }
    }
    eprintln!(
        "preview activated: requested={mode:?}, effective={:?}, fallback={:?}",
        state.status.effective, state.status.fallback_reason
    );
    Ok(())
}

// Check only while a preview is enabled. Never activate or continuously
// reorder healthy windows. Detect Win+D minimization separately from HWND loss.
fn watch_preview(app: AppHandle, generation: u64) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if is_shutting_down() {
                break;
            }
            let gate = app.state::<PreviewGate>();
            let Ok(mut state) = gate.0.try_lock() else {
                continue;
            };
            if is_shutting_down() || state.generation != generation {
                break;
            }
            let Some(mode) = state.status.requested else {
                break;
            };
            let status = snapshot(&state);
            let host_changed =
                mode == PreviewMode::Desktop && desktop_layer::find_desktop_host() != state.host;
            let lost = status.native.is_none();
            let detached = state.status.effective == Some(PreviewMode::Desktop)
                && !status.native.is_some_and(|native| native.attached);

            // Do not recreate the WebView every second on a broken shell host.
            // A successful initial attachment gets at most one automatic retry
            // on host change; all further attempts require an explicit Apply.
            if mode == PreviewMode::Desktop && (detached || host_changed || lost) {
                let result = if host_changed
                    && !state.recovery_attempted
                    && state.status.effective == Some(PreviewMode::Desktop)
                {
                    state.recovery_attempted = true;
                    activate(&app, &mut state, mode)
                } else if state.status.effective == Some(PreviewMode::Bottom) && !lost {
                    state.host = desktop_layer::find_desktop_host();
                    continue;
                } else {
                    if state.status.effective == Some(PreviewMode::Bottom) {
                        state.status.fallback_reason = Some("recoveryFailed".to_owned());
                        break;
                    }
                    state.host = desktop_layer::find_desktop_host();
                    fallback(&app, &mut state, "attachmentLost".to_owned())
                };
                if let Err(error) = result {
                    state.status.fallback_reason = Some("recoveryFailed".to_owned());
                    eprintln!("desktop preview recovery failed: {error}");
                    break;
                }
                continue;
            }
            if lost {
                if state.recovery_attempted {
                    state.status.fallback_reason = Some("recoveryFailed".to_owned());
                    break;
                }
                state.recovery_attempted = true;
                if let Err(error) = activate(&app, &mut state, mode) {
                    state.status.fallback_reason = Some("recoveryFailed".to_owned());
                    eprintln!("preview recovery failed: {error}");
                    break;
                }
                continue;
            }
            // IsWindowVisible also reflects the parent. Do not fight Explorer
            // when it hides an attached parent, or show a cloaked virtual desktop.
            if status
                .native
                .is_some_and(|native| native.minimized || !native.shown)
                && let (Some(window), Some(effective)) = (&state.window, status.effective)
            {
                if effective == PreviewMode::Desktop {
                    // Never repeatedly show a hidden child in Explorer.
                    if let Err(error) = fallback(&app, &mut state, "desktopNotVisible".to_owned()) {
                        eprintln!("desktop fallback failed: {error}");
                        state.status.fallback_reason = Some("recoveryFailed".to_owned());
                        break;
                    }
                } else if let Err(error) = present_on_gui(&app, window, effective) {
                    eprintln!("preview restore failed: {error}");
                    state.status.fallback_reason = Some("recoveryFailed".to_owned());
                    break;
                }
            }
        }
    });
}

pub fn is_shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::Acquire)
}

// Do not wait on the gate from a tray callback: the active worker may be
// waiting for the GUI thread. Serialize destruction off the GUI thread.
pub fn request_shutdown(app: AppHandle) {
    if SHUTTING_DOWN.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        {
            let gate = app.state::<PreviewGate>();
            let mut state = gate.0.lock().unwrap_or_else(|error| error.into_inner());
            state.generation = state.generation.wrapping_add(1);
            if let Err(error) = remove_window(&mut state) {
                eprintln!("preview shutdown failed: {error}");
            }
            state.status = PreviewStatus::default();
            state.host = None;
        }
        eprintln!("Aether shutdown: preview stopped");
        // Explicitly remove the one registered tray icon, then destroy settings.
        // Queue exit after destruction requests instead of exiting from the menu.
        if let Err(error) = app.run_on_main_thread({
            let app = app.clone();
            move || {
                drop(app.remove_tray_by_id("aether-tray"));
                if let Some(window) = app.get_webview_window(crate::tray::SETTINGS_LABEL)
                    && let Err(error) = window.destroy()
                {
                    eprintln!("settings shutdown failed: {error}");
                }
                app.exit(0);
            }
        }) {
            eprintln!("shutdown dispatch failed: {error}");
            app.exit(0);
        }
    });
}

#[tauri::command]
pub async fn set_preview_surface(
    app: AppHandle,
    gate: State<'_, PreviewGate>,
    enabled: bool,
    mode: PreviewMode,
) -> Result<PreviewStatus, String> {
    if is_shutting_down() {
        return Err("application is shutting down".to_owned());
    }
    let mut state = gate
        .0
        .try_lock()
        .map_err(|_| "preview operation already in progress".to_owned())?;
    if is_shutting_down() {
        return Err("application is shutting down".to_owned());
    }
    state.generation = state.generation.wrapping_add(1);
    if !enabled {
        remove_window(&mut state)?;
        state.status = PreviewStatus::default();
        state.host = None;
        return Ok(snapshot(&state));
    }
    state.recovery_attempted = false;
    activate(&app, &mut state, mode)?;
    watch_preview(app, state.generation);
    Ok(snapshot(&state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_windows::Bounds;

    #[test]
    fn preview_is_positioned_inside_negative_coordinate_work_area() {
        let area = Bounds {
            x: -1920,
            y: -100,
            width: 1920,
            height: 1040,
        };
        let monitor = MonitorInfo {
            device: "test".into(),
            primary: false,
            bounds: area,
            work_area: area,
            dpi_x: Some(144),
            dpi_y: Some(144),
        };
        assert_eq!(preview_position(&monitor), PhysicalPosition::new(-486, -64));
    }

    #[test]
    fn preview_is_disabled_by_default() {
        let state = PreviewState::default();
        assert!(!state.status.visible);
        assert!(state.status.requested.is_none());
        assert!(state.status.effective.is_none());
    }
}
