//! Local widget lifecycle, persistence and bounded native presentation.
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use aether_windows::{MonitorInfo, desktop_layer, metrics::SystemSampler};
use serde::Serialize;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{
    desktop::{self, PreviewMode},
    widget_model::{MAX_FILE_BYTES, Placement, WidgetConfig, WidgetKind, WidgetLayout, place},
};

static NEXT_LABEL: AtomicU64 = AtomicU64::new(1);

struct RunningWidget {
    config: WidgetConfig,
    placement: Placement,
    window: WebviewWindow,
    attempts: u8,
    last_foreground: Option<bool>,
    last_metric: Option<Instant>,
}

#[derive(Default)]
struct WidgetState {
    loaded: bool,
    layout: WidgetLayout,
    running: BTreeMap<u32, RunningWidget>,
    errors: BTreeMap<u32, String>,
    generation: u64,
}

#[derive(Default)]
pub struct WidgetGate(Mutex<WidgetState>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRuntime {
    id: u32,
    placement: Option<Placement>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSnapshot {
    layout: WidgetLayout,
    monitors: Vec<MonitorInfo>,
    runtime: Vec<WidgetRuntime>,
}

fn layout_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join("widgets.json"))
        .map_err(|error| error.to_string())
}

fn read_layout(path: &Path) -> Result<WidgetLayout, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(WidgetLayout::default());
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("widget layout file is too large".into());
    }
    let layout: WidgetLayout = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    layout.validate()?;
    Ok(layout)
}

fn write_layout(path: &Path, layout: &WidgetLayout) -> Result<(), String> {
    let parent = path.parent().ok_or("invalid widget layout path")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(layout).map_err(|error| error.to_string())?;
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

fn build_widget(
    app: &AppHandle,
    config: &WidgetConfig,
    placement: &Placement,
) -> Result<WebviewWindow, String> {
    let label = format!("widget-{}", NEXT_LABEL.fetch_add(1, Ordering::Relaxed));
    // Serialize trusted, validated built-in configuration only. No arbitrary
    // executable code or external URL is accepted from settings.
    let json = serde_json::json!({
        "kind": config.kind,
        "locale": config.locale,
        "opacity": config.opacity,
        "color": config.color,
        "hour24": config.hour24,
        "seconds": config.seconds,
        "date": config.date,
        "metricStyle": config.metric_style,
    });
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("widget.html".into()))
        .initialization_script(format!("window.__AETHER_WIDGET__ = {json};"))
        .title("Aether Widget")
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false);
    let builder = match config.mode {
        PreviewMode::Bottom => builder.always_on_bottom(true),
        PreviewMode::AlwaysOnTop => builder.always_on_top(true),
        _ => builder,
    };
    let window = builder.build().map_err(|error| error.to_string())?;
    let result = window
        .set_size(PhysicalSize::new(placement.width, placement.height))
        .and_then(|()| window.set_position(PhysicalPosition::new(placement.x, placement.y)))
        .and_then(|()| window.set_ignore_cursor_events(true))
        .and_then(|()| window.show())
        .map_err(|error| error.to_string())
        .and_then(|()| desktop::present_on_gui(app, &window, config.mode));
    if let Err(error) = result {
        let _ = window.destroy();
        return Err(error);
    }
    Ok(window)
}

fn destroy_widget(widget: &RunningWidget) -> Result<(), String> {
    if desktop::raw_handle(&widget.window).is_some_and(desktop_layer::is_owned_window) {
        // Hide first so a failed destroy cannot leave an interactive overlay.
        let _ = widget.window.hide();
        widget.window.destroy().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn reconcile(app: &AppHandle, state: &mut WidgetState, monitors: &[MonitorInfo]) {
    state.errors.clear();
    let desired: BTreeMap<_, _> = state
        .layout
        .widgets
        .iter()
        .filter(|config| config.enabled)
        .map(|config| (config.id, config.clone()))
        .collect();

    let errors = &mut state.errors;
    state.running.retain(|id, running| {
        let unchanged = desired.get(id).is_some_and(|config| {
            config == &running.config
                && place(config, monitors).as_ref() == Some(&running.placement)
                && desktop::raw_handle(&running.window).is_some_and(desktop_layer::is_owned_window)
        });
        if unchanged {
            running.attempts = 0;
            return true;
        }
        if let Err(error) = destroy_widget(running) {
            errors.insert(*id, error);
            return true;
        }
        false
    });
    for (id, config) in desired {
        if state.running.contains_key(&id) {
            continue;
        }
        let Some(placement) = place(&config, monitors) else {
            state.errors.insert(id, "no monitor available".into());
            continue;
        };
        match build_widget(app, &config, &placement) {
            Ok(window) => {
                state.running.insert(
                    id,
                    RunningWidget {
                        config,
                        placement,
                        window,
                        attempts: 0,
                        last_foreground: None,
                        last_metric: None,
                    },
                );
            }
            Err(error) => {
                state.errors.insert(id, error);
            }
        }
    }
}

fn snapshot(state: &WidgetState, monitors: Vec<MonitorInfo>) -> WidgetSnapshot {
    // Include failed removals even if the saved layout no longer contains
    // that ID, so the settings UI never silently hides a cleanup failure.
    let ids: std::collections::BTreeSet<_> = state
        .layout
        .widgets
        .iter()
        .map(|config| config.id)
        .chain(state.errors.keys().copied())
        .collect();
    let runtime = ids
        .into_iter()
        .map(|id| WidgetRuntime {
            id,
            placement: state.running.get(&id).map(|item| item.placement.clone()),
            error: state.errors.get(&id).cloned(),
        })
        .collect();
    WidgetSnapshot {
        layout: state.layout.clone(),
        monitors,
        runtime,
    }
}

fn start_watch(app: &AppHandle, state: &mut WidgetState) {
    state.generation = state.generation.wrapping_add(1);
    if state.running.is_empty() {
        return;
    }
    let generation = state.generation;
    let app = app.clone();
    std::thread::spawn(move || {
        let mut sampler = SystemSampler::default();
        let mut last_sample: Option<Instant> = None;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            if desktop::is_shutting_down() {
                break;
            }
            let gate = app.state::<WidgetGate>();
            let Ok(mut state) = gate.0.try_lock() else {
                continue;
            };
            if state.generation != generation || desktop::is_shutting_down() {
                break;
            }
            let foreground = desktop_layer::desktop_is_foreground();
            let mut failed = Vec::new();
            let state = &mut *state;
            let errors = &state.errors;
            let now = Instant::now();
            let wants_metrics = state.running.iter().any(|(id, running)| {
                running.config.kind != WidgetKind::Clock && !errors.contains_key(id)
            });
            let sample = if wants_metrics
                && last_sample.is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1))
            {
                last_sample = Some(now);
                Some(sampler.sample())
            } else {
                None
            };
            for (id, running) in &mut state.running {
                if errors.contains_key(id) {
                    continue;
                }
                let Some(native) =
                    desktop::raw_handle(&running.window).and_then(desktop_layer::inspect_preview)
                else {
                    failed.push((*id, "widget window lost".to_owned()));
                    continue;
                };
                let desktop_foreground =
                    (running.config.mode == PreviewMode::Desktop).then_some(foreground);
                if running.last_foreground != desktop_foreground {
                    running.last_foreground = desktop_foreground;
                    running.attempts = 0;
                }
                if let Some(sample) = sample
                    && running.config.kind != WidgetKind::Clock
                    && running.last_metric.is_none_or(|last| {
                        now.duration_since(last)
                            >= Duration::from_secs(u64::from(running.config.refresh_seconds))
                    })
                {
                    running.last_metric = Some(now);
                    if let Ok(json) = serde_json::to_string(&sample) {
                        // Numeric-only payload into the local bundled renderer.
                        let _ = running.window.eval(format!(
                            "window.__AETHER_METRICS__?.({json});"
                        ));
                    }
                }
                if !desktop::should_restore(native, desktop_foreground) {
                    running.attempts = 0;
                    continue;
                }
                if running.attempts >= 3 {
                    failed.push((*id, "widget recovery rejected".to_owned()));
                    continue;
                }
                running.attempts += 1;
                if let Err(error) =
                    desktop::present_on_gui(&app, &running.window, running.config.mode)
                {
                    failed.push((*id, error));
                }
            }
            for (id, error) in failed {
                if let Some(running) = state.running.get(&id)
                    && let Err(cleanup) = destroy_widget(running)
                {
                    eprintln!("widget cleanup failed: {cleanup}");
                    // Retain the handle for explicit retry/shutdown.
                    state.errors.insert(id, cleanup);
                    continue;
                }
                state.running.remove(&id);
                state.errors.insert(id, error);
            }
            if state.running.is_empty()
                || state.running.keys().all(|id| state.errors.contains_key(id))
            {
                break;
            }
        }
    });
}

fn ensure_loaded(
    app: &AppHandle,
    state: &mut WidgetState,
    monitors: &[MonitorInfo],
) -> Result<(), String> {
    if !state.loaded {
        state.layout = read_layout(&layout_path(app)?)?;
        state.loaded = true;
        reconcile(app, state, monitors);
        start_watch(app, state);
    }
    Ok(())
}

pub fn restore_at_startup(app: AppHandle) {
    std::thread::spawn(move || {
        let gate = app.state::<WidgetGate>();
        let Ok(mut state) = gate.0.lock() else {
            return;
        };
        if desktop::is_shutting_down() {
            return;
        }
        let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
        if let Err(error) = ensure_loaded(&app, &mut state, &monitors) {
            eprintln!("widget layout could not be loaded: {error}");
        }
    });
}

#[tauri::command]
pub async fn get_widgets(
    app: AppHandle,
    gate: State<'_, WidgetGate>,
) -> Result<WidgetSnapshot, String> {
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    let mut state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    let monitors = aether_windows::enumerate_monitors().map_err(|error| error.to_string())?;
    ensure_loaded(&app, &mut state, &monitors)?;
    Ok(snapshot(&state, monitors))
}

#[tauri::command]
pub async fn save_widgets(
    app: AppHandle,
    gate: State<'_, WidgetGate>,
    layout: WidgetLayout,
) -> Result<WidgetSnapshot, String> {
    layout.validate()?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    let mut state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    let monitors = aether_windows::enumerate_monitors().map_err(|error| error.to_string())?;
    // Do not overwrite a corrupt or unknown-version layout at startup.
    ensure_loaded(&app, &mut state, &monitors)?;
    write_layout(&layout_path(&app)?, &layout)?;
    state.layout = layout;
    reconcile(&app, &mut state, &monitors);
    start_watch(&app, &mut state);
    Ok(snapshot(&state, monitors))
}

pub fn shutdown(app: &AppHandle) {
    let gate = app.state::<WidgetGate>();
    let mut state = gate.0.lock().unwrap_or_else(|error| error.into_inner());
    state.generation = state.generation.wrapping_add(1);
    for widget in state.running.values() {
        if let Err(error) = destroy_widget(widget) {
            eprintln!("widget shutdown failed: {error}");
        }
    }
    state.running.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_persistence_replaces_and_preserves_invalid_data() {
        let root = std::env::temp_dir().join(format!(
            "aether-widget-test-{}-{}",
            std::process::id(),
            NEXT_LABEL.fetch_add(1, Ordering::Relaxed)
        ));
        let path = root.join("widgets.json");
        let layout = WidgetLayout::default();
        assert_eq!(read_layout(&path).unwrap(), layout);
        write_layout(&path, &layout).unwrap();
        write_layout(&path, &layout).unwrap();
        assert_eq!(read_layout(&path).unwrap(), layout);
        fs::write(&path, b"invalid").unwrap();
        assert!(read_layout(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_dir_all(root).unwrap();
    }
}
