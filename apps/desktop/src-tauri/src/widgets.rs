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
    recovery: RecoveryBudget,
    last_foreground: Option<bool>,
    last_metric: Option<Instant>,
    editing: bool,
}

const PROMOTION_RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
struct RecoveryBudget {
    attempts: u8,
    promotion_retry_at: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
enum RecoveryAction {
    Present,
    Defer,
    Wait,
    Fail,
}

impl RecoveryBudget {
    fn next(&mut self, promotion: bool, now: Instant) -> RecoveryAction {
        if self.attempts < 3 {
            self.attempts += 1;
            return RecoveryAction::Present;
        }
        if !promotion {
            return RecoveryAction::Fail;
        }
        match self.promotion_retry_at {
            None => {
                self.promotion_retry_at = Some(now + PROMOTION_RETRY_DELAY);
                RecoveryAction::Defer
            }
            Some(retry_at) if now >= retry_at => {
                self.promotion_retry_at = Some(now + PROMOTION_RETRY_DELAY);
                RecoveryAction::Present
            }
            Some(_) => RecoveryAction::Wait,
        }
    }
}

#[derive(Default)]
struct WidgetState {
    loaded: bool,
    editing: bool,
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
    warning: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSnapshot {
    layout: WidgetLayout,
    editing: bool,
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
    editing: bool,
) -> Result<WebviewWindow, String> {
    let prefix = if editing { "widget-edit" } else { "widget" };
    let label = format!("{prefix}-{}", NEXT_LABEL.fetch_add(1, Ordering::Relaxed));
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
        "editing": editing,
    });
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("widget.html".into()))
        .initialization_script(format!("window.__AETHER_WIDGET__ = {json};"))
        .title("Aether Widget")
        .decorations(false)
        .resizable(editing)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(editing)
        .visible(false);
    let builder = match (editing, config.mode) {
        (true, _) | (false, PreviewMode::AlwaysOnTop) => builder.always_on_top(true),
        (false, PreviewMode::Bottom) => builder.always_on_bottom(true),
        _ => builder,
    };
    let window = builder.build().map_err(|error| error.to_string())?;
    let result = window
        .set_size(PhysicalSize::new(placement.width, placement.height))
        .and_then(|()| window.set_position(PhysicalPosition::new(placement.x, placement.y)))
        .and_then(|()| window.set_ignore_cursor_events(!editing))
        .and_then(|()| window.show())
        .map_err(|error| error.to_string())
        .and_then(|()| {
            desktop::present_on_gui(
                app,
                &window,
                if editing {
                    PreviewMode::AlwaysOnTop
                } else {
                    config.mode
                },
            )
        });
    if let Err(error) = result {
        let _ = window.destroy();
        return Err(error);
    }
    Ok(window)
}

fn destroy_widget(widget: &RunningWidget) -> Result<(), String> {
    if desktop::raw_handle(&widget.window).is_some_and(desktop_layer::is_owned_window) {
        // Hide first so a failed destroy cannot leave an interactive overlay.
        let _ = widget.window.set_ignore_cursor_events(true);
        let _ = widget.window.hide();
        widget.window.destroy().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn reconcile(app: &AppHandle, state: &mut WidgetState, monitors: &[MonitorInfo]) {
    let previous_errors = std::mem::take(&mut state.errors);
    let desired: BTreeMap<_, _> = state
        .layout
        .widgets
        .iter()
        .filter(|config| config.enabled)
        .map(|config| (config.id, config.clone()))
        .collect();

    let editing = state.editing;
    let errors = &mut state.errors;
    state.running.retain(|id, running| {
        let unchanged = desired.get(id).is_some_and(|config| {
            !previous_errors.contains_key(id)
                && editing == running.editing
                && config == &running.config
                && place(config, monitors).as_ref() == Some(&running.placement)
                && desktop::raw_handle(&running.window).is_some_and(desktop_layer::is_owned_window)
        });
        if unchanged {
            running.recovery = RecoveryBudget::default();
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
        match build_widget(app, &config, &placement, editing) {
            Ok(window) => {
                state.running.insert(
                    id,
                    RunningWidget {
                        config,
                        placement,
                        window,
                        recovery: RecoveryBudget::default(),
                        last_foreground: None,
                        last_metric: None,
                        editing,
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
            warning: state.running.get(&id).and_then(|item| {
                item.recovery
                    .promotion_retry_at
                    .map(|_| "promotionDeferred")
            }),
        })
        .collect();
    WidgetSnapshot {
        layout: state.layout.clone(),
        editing: state.editing,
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
                    running.recovery = RecoveryBudget::default();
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
                        let _ = running
                            .window
                            .eval(format!("window.__AETHER_METRICS__?.({json});"));
                    }
                }
                if running.editing || !desktop::should_restore(native, desktop_foreground) {
                    if running.recovery.promotion_retry_at.is_some() {
                        eprintln!("widget {id}: desktop promotion recovered");
                    }
                    running.recovery = RecoveryBudget::default();
                    continue;
                }
                // A refused promotion is not a lost window. Keep its renderer
                // and metrics alive; retry at a low rate while desktop is focused.
                // A refused demotion or failed visibility recovery stays fail-closed.
                let promotion = desktop_foreground == Some(true)
                    && native.visible
                    && native.shown
                    && !native.minimized
                    && !native.topmost;
                match running.recovery.next(promotion, now) {
                    RecoveryAction::Defer => {
                        eprintln!("widget {id}: desktop promotion deferred");
                        continue;
                    }
                    RecoveryAction::Wait => continue,
                    RecoveryAction::Fail => {
                        failed.push((*id, "widget recovery rejected".to_owned()));
                        continue;
                    }
                    RecoveryAction::Present => {}
                }
                if let Err(error) =
                    desktop::present_on_gui(&app, &running.window, running.config.mode)
                {
                    if promotion {
                        eprintln!("widget {id}: desktop promotion failed: {error}");
                    } else {
                        failed.push((*id, error));
                    }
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
    if state.editing {
        return Err("finish desktop editing first".into());
    }
    // Do not overwrite a corrupt or unknown-version layout at startup.
    ensure_loaded(&app, &mut state, &monitors)?;
    write_layout(&layout_path(&app)?, &layout)?;
    state.layout = layout;
    reconcile(&app, &mut state, &monitors);
    start_watch(&app, &mut state);
    Ok(snapshot(&state, monitors))
}

// The caller supplies no target label or coordinates. Only the temporary
// edit window that initiated the command can start its own native drag.
#[tauri::command]
pub fn drag_widget(
    window: tauri::Window,
    gate: State<'_, WidgetGate>,
    resize: bool,
) -> Result<(), String> {
    let state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down()
        || !state.editing
        || !state
            .running
            .values()
            .any(|running| running.editing && running.window.label() == window.label())
    {
        return Err("no active widget edit window".into());
    }
    drop(state);
    if resize {
        window.start_resize_dragging(tauri_runtime::ResizeDirection::SouthEast)
    } else {
        window.start_dragging()
    }
    .map_err(|error| error.to_string())
}

fn edited_layout(
    state: &WidgetState,
    monitors: &[MonitorInfo],
    snap: bool,
) -> Result<WidgetLayout, String> {
    let mut layout = state.layout.clone();
    for config in &mut layout.widgets {
        let Some(running) = state.running.get(&config.id) else {
            continue;
        };
        if !running.editing || state.errors.contains_key(&config.id) {
            continue;
        }
        let position = running
            .window
            .outer_position()
            .map_err(|error| error.to_string())?;
        let size = running
            .window
            .inner_size()
            .map_err(|error| error.to_string())?;
        if position.x == running.placement.x
            && position.y == running.placement.y
            && size.width == running.placement.width
            && size.height == running.placement.height
        {
            continue;
        }
        let next = crate::widget_model::capture_placement(
            config,
            monitors,
            position.x,
            position.y,
            size.width,
            size.height,
            snap,
        )
        .ok_or("no monitor available")?;
        *config = next;
    }
    layout.validate()?;
    Ok(layout)
}

fn finish_edit(
    app: &AppHandle,
    state: &mut WidgetState,
    monitors: &[MonitorInfo],
    commit: bool,
    snap: bool,
) -> Result<(), String> {
    if !state.editing {
        return Ok(());
    }
    let result = if commit {
        edited_layout(state, monitors, snap).and_then(|layout| {
            write_layout(&layout_path(app)?, &layout)?;
            state.layout = layout;
            Ok(())
        })
    } else {
        Ok(())
    };
    // Even a failed save must end the interactive session.
    state.editing = false;
    reconcile(app, state, monitors);
    start_watch(app, state);
    result
}

#[tauri::command]
pub async fn edit_widgets(
    app: AppHandle,
    gate: State<'_, WidgetGate>,
    editing: bool,
    commit: bool,
    snap: bool,
) -> Result<WidgetSnapshot, String> {
    let mut state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
    if !editing {
        finish_edit(&app, &mut state, &monitors, commit, snap)?;
    } else if !state.editing {
        if crate::settings::is_closing()
            || !app
                .get_webview_window(crate::settings::LABEL)
                .is_some_and(|window| window.is_visible().unwrap_or(false))
        {
            return Err("settings window is not visible".into());
        }
        if monitors.is_empty() {
            return Err("no monitor available".into());
        }
        ensure_loaded(&app, &mut state, &monitors)?;
        if !state.layout.widgets.iter().any(|widget| widget.enabled) {
            return Err("no enabled widgets".into());
        }
        state.editing = true;
        reconcile(&app, &mut state, &monitors);
        if !state.running.values().any(|running| running.editing) {
            finish_edit(&app, &mut state, &monitors, false, false)?;
            return Err("no editable widget could be created".into());
        }
        start_watch(&app, &mut state);
    }
    Ok(snapshot(&state, monitors))
}

// Called by the settings close worker before releasing the WebView.
pub fn cancel_edit_on_close(app: &AppHandle) {
    let gate = app.state::<WidgetGate>();
    let mut state = gate.0.lock().unwrap_or_else(|error| error.into_inner());
    if state.editing && !desktop::is_shutting_down() {
        let monitors = aether_windows::enumerate_monitors().unwrap_or_default();
        if let Err(error) = finish_edit(app, &mut state, &monitors, false, false) {
            eprintln!("could not cancel desktop edit on close: {error}");
        }
    }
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
    fn rejected_promotion_is_deferred_and_retried_without_destroying_widget() {
        let now = Instant::now();
        let mut budget = RecoveryBudget::default();
        for _ in 0..3 {
            assert_eq!(budget.next(true, now), RecoveryAction::Present);
        }
        assert_eq!(budget.next(true, now), RecoveryAction::Defer);
        assert_eq!(budget.next(true, now), RecoveryAction::Wait);
        assert_eq!(
            budget.next(true, now + PROMOTION_RETRY_DELAY),
            RecoveryAction::Present
        );
        assert_eq!(
            budget.next(true, now + PROMOTION_RETRY_DELAY),
            RecoveryAction::Wait
        );
        assert_eq!(budget.next(false, now), RecoveryAction::Fail);
    }

    #[test]
    fn rejected_demotion_remains_fail_closed() {
        let mut budget = RecoveryBudget::default();
        let now = Instant::now();
        for _ in 0..3 {
            assert_eq!(budget.next(false, now), RecoveryAction::Present);
        }
        assert_eq!(budget.next(false, now), RecoveryAction::Fail);
    }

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
