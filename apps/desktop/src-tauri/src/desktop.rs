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
    desktop_layer::{self, NativePreviewState, PreviewOrder},
    focus::FocusWake,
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
    desktop_foreground: Option<bool>,
}

#[derive(Default)]
struct PreviewState {
    window: Option<WebviewWindow>,
    status: PreviewStatus,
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

pub(crate) fn raw_handle(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|handle| handle.0 as isize)
}

fn snapshot(state: &PreviewState) -> PreviewStatus {
    let mut status = state.status.clone();
    status.native = state
        .window
        .as_ref()
        .and_then(raw_handle)
        .and_then(desktop_layer::inspect_preview);
    status.desktop_foreground =
        (status.requested == Some(PreviewMode::Desktop)).then(desktop_layer::desktop_is_foreground);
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
    // Desktop Z-order is exclusively managed by the native controller.
    // Do not latch Tao's ALWAYS_ON_BOTTOM flag on an adaptive window.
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

// Native presentation runs on the preview HWND's owning GUI thread.
pub(crate) fn present_on_gui(
    app: &AppHandle,
    window: &WebviewWindow,
    mode: PreviewMode,
) -> Result<(), String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let window = window.clone();
    app.run_on_main_thread(move || {
        // Recheck on the GUI thread, not from a stale worker observation.
        let order = match mode {
            PreviewMode::Desktop if desktop_layer::desktop_is_foreground() => PreviewOrder::Top,
            PreviewMode::Desktop | PreviewMode::Bottom => PreviewOrder::Bottom,
            PreviewMode::Normal => PreviewOrder::Normal,
            PreviewMode::AlwaysOnTop => PreviewOrder::Top,
        };
        let result = raw_handle(&window)
            .ok_or_else(|| "invalidWindow".to_owned())
            .and_then(|handle| {
                desktop_layer::present_preview(handle, order).map_err(str::to_owned)?;
                if mode == PreviewMode::Desktop {
                    let observed = desktop_layer::inspect_preview(handle);
                    eprintln!(
                        "desktop order applied: window={}, requested={order:?}, observed={observed:?}",
                        window.label()
                    );
                }
                Ok(())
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

fn activate(app: &AppHandle, state: &mut PreviewState, mode: PreviewMode) -> Result<(), String> {
    remove_window(state)?;
    state.status.requested = Some(mode);
    state.status.fallback_reason = None;
    // The tested independent background renderer is also used for Desktop.
    // Do not reparent a WebView into Explorer: structural attachment did not
    // produce a visible surface during the Windows acceptance tests.
    show_independent(app, state, mode)?;
    eprintln!("preview activated: requested={mode:?}, backend=independent");
    Ok(())
}

pub(crate) fn should_restore(native: NativePreviewState, desktop_foreground: Option<bool>) -> bool {
    native.minimized
        || !native.shown
        || desktop_foreground.is_some_and(|foreground| native.topmost != foreground)
}

// Desktop is temporarily topmost only while the shell desktop has focus.
// A short, bounded polling interval limits overlap with newly focused apps.
// Other modes retain their existing recovery cadence.
fn watch_preview(app: AppHandle, generation: u64, requested: PreviewMode) {
    std::thread::spawn(move || {
        let focus = FocusWake::new(requested == PreviewMode::Desktop);
        if requested == PreviewMode::Desktop {
            eprintln!("preview foreground events active: {}", focus.active());
        }
        let mut interval = if requested == PreviewMode::Desktop && !focus.active() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        };
        let mut last_observation = None;
        let mut last_foreground = None;
        let mut order_attempts = 0;
        loop {
            focus.wait(interval);
            if is_shutting_down() {
                break;
            }
            let gate = app.state::<PreviewGate>();
            let Ok(mut state) = gate.0.try_lock() else {
                interval = Duration::from_millis(250);
                continue;
            };
            if is_shutting_down() || state.generation != generation {
                break;
            }
            let Some(mode) = state.status.requested else {
                break;
            };
            interval = if requested == PreviewMode::Desktop && !focus.active() {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            };
            let status = snapshot(&state);
            let desktop_foreground = status.desktop_foreground;
            if desktop_foreground != last_foreground {
                last_foreground = desktop_foreground;
                order_attempts = 0;
                if state.status.fallback_reason.as_deref() == Some("zOrderRejected") {
                    state.status.fallback_reason = None;
                }
            }
            let Some(native) = status.native else {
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
            };

            if mode == PreviewMode::Desktop {
                let observation = (
                    desktop_foreground,
                    native.visible,
                    native.minimized,
                    native.shown,
                    native.topmost,
                );
                if last_observation != Some(observation) {
                    eprintln!(
                        "desktop state (foreground, visible, minimized, shown, topmost): {observation:?}"
                    );
                    last_observation = Some(observation);
                }
            }

            if !should_restore(native, desktop_foreground) {
                continue;
            }
            if let Some(foreground) = desktop_foreground
                && native.topmost != foreground
            {
                if order_attempts >= 3 {
                    if state.status.fallback_reason.as_deref() != Some("zOrderRejected") {
                        eprintln!("desktop order rejected: foreground={foreground}");
                        state.status.fallback_reason = Some("zOrderRejected".to_owned());
                    }
                    // Never intentionally leave a topmost Desktop overlay
                    // above an application if lowering has been rejected.
                    if !foreground {
                        let _ = remove_window(&mut state);
                        break;
                    }
                    continue;
                }
                order_attempts += 1;
                interval = Duration::from_millis(250);
            }
            if let (Some(window), Some(effective)) = (&state.window, status.effective)
                && let Err(error) = present_on_gui(&app, window, effective)
            {
                eprintln!("preview restore failed: {error}");
                if mode == PreviewMode::Desktop {
                    let _ = remove_window(&mut state);
                }
                state.status.fallback_reason = Some("recoveryFailed".to_owned());
                break;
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
        }
        crate::dock::shutdown(&app);
        crate::widgets::shutdown(&app);
        crate::benchmark::cleanup(&app);
        eprintln!("Aether shutdown: previews, dock and widgets stopped");
        // Explicitly remove the one registered tray icon, then destroy settings.
        // Queue exit after destruction requests instead of exiting from the menu.
        if let Err(error) = app.run_on_main_thread({
            let app = app.clone();
            move || {
                drop(app.remove_tray_by_id("aether-tray"));
                if let Some(window) = app.get_webview_window(crate::settings::LABEL)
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
        return Ok(snapshot(&state));
    }
    state.recovery_attempted = false;
    activate(&app, &mut state, mode)?;
    watch_preview(app, state.generation, mode);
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
    fn desktop_topmost_is_scoped_to_shell_focus() {
        let native = NativePreviewState {
            visible: true,
            minimized: false,
            click_through: true,
            attached: false,
            shown: true,
            topmost: false,
        };
        assert!(!should_restore(native, None));
        assert!(!should_restore(native, Some(false)));
        assert!(should_restore(native, Some(true)));
        let raised = NativePreviewState {
            topmost: true,
            ..native
        };
        assert!(!should_restore(raised, Some(true)));
        assert!(should_restore(raised, Some(false)));
        assert!(!should_restore(raised, None));
        assert!(should_restore(
            NativePreviewState {
                minimized: true,
                ..native
            },
            None
        ));
        assert!(should_restore(
            NativePreviewState {
                shown: false,
                ..native
            },
            None
        ));
    }

    #[test]
    fn preview_is_disabled_by_default() {
        let state = PreviewState::default();
        assert!(!state.status.visible);
        assert!(state.status.requested.is_none());
        assert!(state.status.effective.is_none());
    }
}
