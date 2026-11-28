use std::sync::Mutex;

use aether_windows::MonitorInfo;
use serde::Serialize;
use tauri::{AppHandle, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder};

const PREVIEW_LABEL: &str = "desktop-preview";
const PREVIEW_WIDTH: f64 = 300.0;
const PREVIEW_HEIGHT: f64 = 112.0;

#[derive(Default)]
pub struct PreviewGate(Mutex<()>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopDiagnostics {
    monitors: Vec<MonitorInfo>,
    monitor_error: Option<String>,
    preview_visible: bool,
}

#[tauri::command]
pub fn get_desktop_diagnostics(app: AppHandle) -> DesktopDiagnostics {
    let (monitors, monitor_error) = match aether_windows::enumerate_monitors() {
        Ok(monitors) => (monitors, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    DesktopDiagnostics {
        monitors,
        monitor_error,
        preview_visible: app.get_webview_window(PREVIEW_LABEL).is_some(),
    }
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

// Async commands run off the main thread: WebView2 window creation must not
// run in a synchronous IPC handler on Windows. Serialize preview operations.
#[tauri::command]
pub async fn set_preview_surface(
    app: AppHandle,
    gate: State<'_, PreviewGate>,
    enabled: bool,
) -> Result<bool, String> {
    let _guard = gate
        .0
        .try_lock()
        .map_err(|_| "preview operation already in progress".to_owned())?;
    if let Some(window) = app.get_webview_window(PREVIEW_LABEL) {
        if enabled {
            return Ok(true);
        }
        window.destroy().map_err(|error| error.to_string())?;
        return Ok(false);
    }
    if !enabled {
        return Ok(false);
    }

    let monitors = aether_windows::enumerate_monitors().map_err(|error| error.to_string())?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| monitors.first())
        .ok_or_else(|| "no monitor available".to_owned())?;

    let window =
        WebviewWindowBuilder::new(&app, PREVIEW_LABEL, WebviewUrl::App("surface.html".into()))
            .title("Aether Desktop Preview")
            .inner_size(PREVIEW_WIDTH, PREVIEW_HEIGHT)
            .resizable(false)
            .decorations(false)
            .shadow(false)
            .transparent(true)
            .always_on_bottom(true)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .visible(false)
            .build()
            .map_err(|error| error.to_string())?;

    // Never show the preview unless its click-through and placement succeeded.
    if let Err(error) = window
        .set_position(preview_position(monitor))
        .and_then(|()| window.set_ignore_cursor_events(true))
        .and_then(|()| window.show())
    {
        let _ = window.destroy();
        return Err(error.to_string());
    }
    Ok(true)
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
}
