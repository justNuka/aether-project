use std::{
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

use aether_windows::{
    MonitorInfo,
    desktop_layer::{self, DesktopHost},
};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const PREVIEW_WIDTH: f64 = 300.0;
const PREVIEW_HEIGHT: f64 = 112.0;
static NEXT_LABEL: AtomicU64 = AtomicU64::new(1);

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
}

#[derive(Default)]
struct PreviewState {
    window: Option<WebviewWindow>,
    status: PreviewStatus,
    host: Option<DesktopHost>,
    generation: u64,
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
    let preview = gate
        .0
        .try_lock()
        .map_err(|_| "preview operation in progress".to_owned())?
        .status
        .clone();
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
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("surface.html".into()))
        .title("Aether Desktop Preview")
        .inner_size(PREVIEW_WIDTH, PREVIEW_HEIGHT)
        .resizable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .always_on_bottom(mode == PreviewMode::Bottom)
        .always_on_top(mode == PreviewMode::AlwaysOnTop)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;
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

fn activate(app: &AppHandle, state: &mut PreviewState, mode: PreviewMode) -> Result<(), String> {
    remove_window(state)?;
    state.status.requested = Some(mode);
    state.status.fallback_reason = None;
    state.host = None;

    let mut effective = mode;
    let mut window = build_preview(app, mode)?;
    if mode == PreviewMode::Desktop {
        state.host = desktop_layer::find_desktop_host();
        let result = state
            .host
            .ok_or_else(|| "hostUnavailable".to_owned())
            .and_then(|host| attach_on_gui(app, &window, host));
        if let Err(reason) = result {
            // A partially attached HWND is never reused as a top-level window.
            state.window = Some(window);
            remove_window(state)?;
            state.status.fallback_reason = Some(reason);
            effective = PreviewMode::Bottom;
            window = build_preview(app, effective)?;
        }
    }
    state.window = Some(window);
    let show = state.window.as_ref().expect("preview exists").show();
    if let Err(error) = show {
        remove_window(state)?;
        return Err(error.to_string());
    }
    state.status.visible = true;
    state.status.effective = Some(effective);
    Ok(())
}

// The worker exists only while Desktop mode is requested. Retry after a
// lost HWND or changed Explorer host, not continuously on an unchanged
// incompatible host. Stop after a failed rebuild until the next manual retry.
fn watch_desktop(app: AppHandle, generation: u64) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let gate = app.state::<PreviewGate>();
            let Ok(mut state) = gate.0.try_lock() else {
                continue;
            };
            if state.generation != generation
                || state.status.requested != Some(PreviewMode::Desktop)
            {
                break;
            }
            let host = desktop_layer::find_desktop_host();
            let needs_recovery = state.window.as_ref().is_none_or(|window| {
                !live_window(window)
                    || (state.status.effective == Some(PreviewMode::Desktop)
                        && state.host.is_none_or(|previous| {
                            raw_handle(window)
                                .is_none_or(|handle| !desktop_layer::is_attached(handle, previous))
                        }))
            }) || host != state.host;
            if needs_recovery && let Err(error) = activate(&app, &mut state, PreviewMode::Desktop) {
                state.status.fallback_reason = Some("recoveryFailed".to_owned());
                eprintln!("desktop preview recovery failed: {error}");
                break;
            }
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
    let mut state = gate
        .0
        .try_lock()
        .map_err(|_| "preview operation already in progress".to_owned())?;
    state.generation = state.generation.wrapping_add(1);
    if !enabled {
        remove_window(&mut state)?;
        state.status = PreviewStatus::default();
        state.host = None;
        return Ok(state.status.clone());
    }
    activate(&app, &mut state, mode)?;
    if mode == PreviewMode::Desktop {
        watch_desktop(app, state.generation);
    }
    Ok(state.status.clone())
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
