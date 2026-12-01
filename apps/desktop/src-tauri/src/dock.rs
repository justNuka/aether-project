//! Independent, opt-in launcher. No shell mutations or persistent workers.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use aether_windows::{Bounds, MonitorInfo, launcher::LaunchTarget};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window,
};

use crate::desktop;

const MAX_CONFIG_BYTES: u64 = 8192;
static NEXT_LABEL: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum DockLocale {
    En,
    Fr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockConfig {
    schema_version: u32,
    enabled: bool,
    monitor: String,
    items: Vec<LaunchTarget>,
    locale: DockLocale,
    opacity: u8,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            enabled: false,
            monitor: String::new(),
            items: vec![LaunchTarget::Explorer, LaunchTarget::Settings],
            locale: DockLocale::En,
            opacity: 95,
        }
    }
}

impl DockConfig {
    fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1
            || self.monitor.len() > 128
            || self.monitor.chars().any(char::is_control)
            || !(50..=100).contains(&self.opacity)
            || self.items.len() > 2
            || (self.enabled && self.items.is_empty())
            || self
                .items
                .iter()
                .enumerate()
                .any(|(i, item)| self.items[..i].contains(item))
        {
            return Err("invalid dock configuration".into());
        }
        Ok(())
    }
}

#[derive(Default)]
struct DockState {
    config: Option<DockConfig>,
    window: Option<WebviewWindow>,
    error: Option<String>,
    effective_monitor: Option<String>,
}

#[derive(Default)]
pub struct DockGate(Mutex<DockState>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSnapshot {
    config: DockConfig,
    monitors: Vec<MonitorInfo>,
    active: bool,
    effective_monitor: Option<String>,
    error: Option<String>,
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join("dock.json"))
        .map_err(|error| error.to_string())
}

fn read_config(path: &std::path::Path) -> Result<DockConfig, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(DockConfig::default());
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("dock configuration is too large".into());
    }
    let config: DockConfig = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    config.validate()?;
    Ok(config)
}

fn write_config(path: &std::path::Path, config: &DockConfig) -> Result<(), String> {
    fs::create_dir_all(path.parent().ok_or("invalid dock configuration path")?)
        .map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(config).map_err(|error| error.to_string())?;
    let temp = path.with_extension("json.tmp");
    let result = (|| -> std::io::Result<()> {
        let mut file = File::create(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|error| error.to_string())
}

fn selected_monitor<'a>(
    config: &DockConfig,
    monitors: &'a [MonitorInfo],
) -> Option<&'a MonitorInfo> {
    monitors
        .iter()
        .find(|monitor| monitor.device == config.monitor)
        .or_else(|| monitors.iter().find(|monitor| monitor.primary))
        .or_else(|| monitors.first())
}

fn placement(monitor: &MonitorInfo, count: usize) -> Option<Bounds> {
    let area = monitor.work_area;
    let scale = |logical: u32, dpi: Option<u32>| {
        ((u64::from(logical) * u64::from(dpi.unwrap_or(96).clamp(48, 768)) + 48) / 96) as u32
    };
    let width = scale(24 + 84 * count as u32, monitor.dpi_x).min(area.width);
    let height = scale(80, monitor.dpi_y).min(area.height);
    if width == 0 || height == 0 {
        return None;
    }
    let gap = scale(12, monitor.dpi_y).min(area.height - height);
    Some(Bounds {
        x: area.x.saturating_add(((area.width - width) / 2) as i32),
        y: area.y.saturating_add((area.height - height - gap) as i32),
        width,
        height,
    })
}

fn remove_window(state: &mut DockState) -> Result<(), String> {
    state.effective_monitor = None;
    if let Some(window) = state.window.as_ref() {
        if desktop::raw_handle(window).is_some_and(aether_windows::desktop_layer::is_owned_window) {
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.hide();
            window.destroy().map_err(|error| error.to_string())?;
        }
        state.window = None;
    }
    Ok(())
}

fn reconcile(
    app: &AppHandle,
    state: &mut DockState,
    monitors: &[MonitorInfo],
) -> Result<(), String> {
    remove_window(state)?;
    let config = state
        .config
        .as_ref()
        .ok_or("dock configuration not loaded")?;
    if !config.enabled || desktop::is_shutting_down() {
        return Ok(());
    }
    let monitor = selected_monitor(config, monitors).ok_or("no monitor available")?;
    let bounds = placement(monitor, config.items.len()).ok_or("empty monitor work area")?;
    let label = format!("dock-{}", NEXT_LABEL.fetch_add(1, Ordering::Relaxed));
    // Only bounded enums, numeric appearance and locale reach the renderer.
    let render = serde_json::json!({
        "items": config.items,
        "locale": config.locale,
        "opacity": config.opacity,
    });
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("dock.html".into()))
        .initialization_script(format!("window.__AETHER_DOCK__ = {render};"))
        .title("Aether Dock")
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;
    state.window = Some(window.clone());
    let result = window
        .set_position(PhysicalPosition::new(bounds.x, bounds.y))
        .and_then(|()| window.set_size(PhysicalSize::new(bounds.width, bounds.height)))
        .and_then(|()| window.show())
        .map_err(|error| error.to_string());
    if let Err(error) = result {
        let _ = remove_window(state);
        return Err(error);
    }
    state.effective_monitor = Some(monitor.device.clone());
    Ok(())
}

fn ensure_loaded(
    app: &AppHandle,
    state: &mut DockState,
    monitors: &[MonitorInfo],
) -> Result<(), String> {
    if state.config.is_none() {
        state.config = Some(read_config(&config_path(app)?)?);
        state.error = reconcile(app, state, monitors).err();
    }
    Ok(())
}

fn snapshot(state: &DockState, monitors: Vec<MonitorInfo>) -> Result<DockSnapshot, String> {
    let active = state.effective_monitor.is_some()
        && state.window.as_ref().is_some_and(|window| {
            desktop::raw_handle(window).is_some_and(aether_windows::desktop_layer::is_owned_window)
        });
    Ok(DockSnapshot {
        config: state
            .config
            .clone()
            .ok_or("dock configuration not loaded")?,
        monitors,
        active,
        effective_monitor: if active {
            state.effective_monitor.clone()
        } else {
            None
        },
        error: state.error.clone(),
    })
}

fn authorize_settings(window: &Window) -> Result<(), String> {
    if window.label() != crate::settings::LABEL || desktop::is_shutting_down() {
        return Err("dock settings unavailable".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn get_dock(
    app: AppHandle,
    window: Window,
    gate: State<'_, DockGate>,
) -> Result<DockSnapshot, String> {
    authorize_settings(&window)?;
    let mut state = gate.0.try_lock().map_err(|_| "dock busy")?;
    authorize_settings(&window)?;
    let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
    ensure_loaded(&app, &mut state, &monitors)?;
    snapshot(&state, monitors)
}

#[tauri::command]
pub async fn save_dock(
    app: AppHandle,
    window: Window,
    gate: State<'_, DockGate>,
    config: DockConfig,
) -> Result<DockSnapshot, String> {
    authorize_settings(&window)?;
    config.validate()?;
    let mut state = gate.0.try_lock().map_err(|_| "dock busy")?;
    authorize_settings(&window)?;
    let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
    // Never silently replace a corrupt or unsupported configuration.
    ensure_loaded(&app, &mut state, &monitors)?;
    write_config(&config_path(&app)?, &config)?;
    state.config = Some(config);
    state.error = reconcile(&app, &mut state, &monitors).err();
    snapshot(&state, monitors)
}

#[tauri::command]
pub async fn launch_dock_item(
    window: Window,
    gate: State<'_, DockGate>,
    item_id: LaunchTarget,
) -> Result<(), String> {
    let state = gate.0.try_lock().map_err(|_| "dock busy")?;
    if desktop::is_shutting_down()
        || state.effective_monitor.is_none()
        || !state
            .config
            .as_ref()
            .is_some_and(|config| config.enabled && config.items.contains(&item_id))
        || !state.window.as_ref().is_some_and(|active| {
            active.label() == window.label()
                && desktop::raw_handle(active)
                    .is_some_and(aether_windows::desktop_layer::is_owned_window)
        })
    {
        return Err("inactive or unauthorized dock item".into());
    }
    // Fixed native targets only, no renderer-controlled command/path/URI.
    aether_windows::launcher::launch(item_id)
}

pub fn restore_at_startup(app: AppHandle) {
    std::thread::spawn(move || {
        let gate = app.state::<DockGate>();
        let Ok(mut state) = gate.0.lock() else {
            return;
        };
        if desktop::is_shutting_down() {
            return;
        }
        let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
        if let Err(error) = ensure_loaded(&app, &mut state, &monitors) {
            eprintln!("dock configuration could not be loaded: {error}");
        }
    });
}

pub fn shutdown(app: &AppHandle) {
    let gate = app.state::<DockGate>();
    let mut state = gate.0.lock().unwrap_or_else(|error| error.into_inner());
    if let Err(error) = remove_window(&mut state) {
        eprintln!("dock shutdown failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_disabled_and_valid() {
        let config = DockConfig::default();
        assert!(!config.enabled);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_schema_duplicate_targets_and_enabled_empty_list() {
        let mut config = DockConfig {
            schema_version: 2,
            ..DockConfig::default()
        };
        assert!(config.validate().is_err());
        config.schema_version = 1;
        config.items = vec![LaunchTarget::Explorer, LaunchTarget::Explorer];
        assert!(config.validate().is_err());
        config.items.clear();
        config.enabled = true;
        assert!(config.validate().is_err());
        config.enabled = false;
        assert!(config.validate().is_ok());
        config.opacity = 0;
        assert!(config.validate().is_err());
        assert!(serde_json::from_str::<LaunchTarget>("\"cmd.exe\"").is_err());
    }

    #[test]
    fn bounds_respect_negative_coordinates_dpi_and_work_area() {
        let area = Bounds {
            x: -1920,
            y: -100,
            width: 1920,
            height: 1040,
        };
        let mut monitor = MonitorInfo {
            device: "test".into(),
            primary: true,
            bounds: area,
            work_area: area,
            dpi_x: Some(144),
            dpi_y: Some(144),
        };
        let bounds = placement(&monitor, 2).unwrap();
        assert_eq!(bounds.width, 288);
        assert_eq!(bounds.height, 120);
        assert_eq!(bounds.x, -1104);
        assert_eq!(bounds.y, 802);
        monitor.work_area.width = 100;
        monitor.work_area.height = 40;
        let bounds = placement(&monitor, 2).unwrap();
        assert_eq!(bounds.width, 100);
        assert_eq!(bounds.height, 40);
        assert_eq!(bounds.x, -1920);
        assert_eq!(bounds.y, -100);
    }

    #[test]
    fn config_roundtrip_and_invalid_input_preservation() {
        let root = std::env::temp_dir().join(format!(
            "aether-dock-test-{}-{}",
            std::process::id(),
            NEXT_LABEL.fetch_add(1, Ordering::Relaxed)
        ));
        let path = root.join("dock.json");
        let mut config = DockConfig::default();
        assert_eq!(read_config(&path).unwrap(), config);
        config.enabled = true;
        config.items.reverse();
        write_config(&path, &config).unwrap();
        write_config(&path, &config).unwrap();
        assert_eq!(read_config(&path).unwrap(), config);
        fs::write(&path, b"invalid").unwrap();
        assert!(read_config(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_monitor_falls_back_to_primary() {
        let area = Bounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let monitors = vec![MonitorInfo {
            device: "primary".into(),
            primary: true,
            bounds: area,
            work_area: area,
            dpi_x: None,
            dpi_y: None,
        }];
        let config = DockConfig {
            monitor: "missing".into(),
            ..DockConfig::default()
        };
        assert_eq!(
            selected_monitor(&config, &monitors).unwrap().device,
            "primary"
        );
        assert!(selected_monitor(&config, &[]).is_none());
    }
}
