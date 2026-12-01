//! Local widget lifecycle, persistence and bounded native presentation.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use aether_windows::{
    MonitorInfo, desktop_layer,
    focus::FocusWake,
    hardware::HardwareReader,
    io_metrics::{IoReader, IoSources},
    media::{MediaAction, MediaReader, MediaSample, MediaSnapshot, MediaSources, MediaTarget},
    metrics::SystemSampler,
    sensors::{SensorReader, SensorSources},
};
use serde::Serialize;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{
    desktop::{self, PreviewMode},
    widget_model::{
        MAX_FILE_BYTES, MAX_WIDGETS, Placement, SurfaceMember, SurfacePlan, TemperatureSource,
        WidgetKind, WidgetLayout, place, plan_surfaces,
    },
};

static NEXT_LABEL: AtomicU64 = AtomicU64::new(1);

struct RunningWidget {
    plan: SurfacePlan,
    window: WebviewWindow,
    recovery: RecoveryBudget,
    last_foreground: Option<bool>,
    last_metrics: BTreeMap<u32, Instant>,
    last_media: BTreeMap<u32, Option<Arc<MediaSample>>>,
    last_media_art: BTreeMap<u32, Instant>,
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
    media: Option<MediaReader>,
    media_targets: Vec<MediaTarget>,
    sensors: Option<SensorReader>,
    sensor_seconds: Option<u8>,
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
    surface_label: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSnapshot {
    layout: WidgetLayout,
    editing: bool,
    individual_renderer: bool,
    surface_count: usize,
    active_count: usize,
    max_widgets: usize,
    monitors: Vec<MonitorInfo>,
    runtime: Vec<WidgetRuntime>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkWidgets {
    loaded: bool,
    editing: bool,
    individual_renderer: bool,
    enabled_widgets: usize,
    active_widgets: usize,
    shown_widgets: usize,
    click_through_widgets: usize,
    live_surfaces: usize,
    error_count: usize,
    layout_fingerprint: String,
}

pub fn benchmark_snapshot(app: &AppHandle) -> Option<BenchmarkWidgets> {
    let gate = app.state::<WidgetGate>();
    let state = gate.0.try_lock().ok()?;
    let mut report = BenchmarkWidgets {
        loaded: state.loaded,
        editing: state.editing,
        individual_renderer: individual_renderer(),
        enabled_widgets: state
            .layout
            .widgets
            .iter()
            .filter(|widget| widget.enabled)
            .count(),
        active_widgets: 0,
        shown_widgets: 0,
        click_through_widgets: 0,
        live_surfaces: 0,
        error_count: state.errors.len(),
        layout_fingerprint: String::new(),
    };
    // Stable, non-cryptographic comparison token, not an authorization check.
    // Do not export the layout, monitor names, or native handles.
    let bytes = serde_json::to_vec(&state.layout).ok()?;
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    report.layout_fingerprint = format!("{hash:016x}");
    for running in state.running.values() {
        let Some(native) =
            desktop::raw_handle(&running.window).and_then(desktop_layer::inspect_preview)
        else {
            continue;
        };
        report.live_surfaces += 1;
        let count = running
            .plan
            .members
            .iter()
            .filter(|member| !state.errors.contains_key(&member.config.id))
            .count();
        report.active_widgets += count;
        if native.shown && native.visible && !native.minimized {
            report.shown_widgets += count;
        }
        if native.click_through {
            report.click_through_widgets += count;
        }
    }
    Some(report)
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

fn individual_renderer() -> bool {
    std::env::var("AETHER_WIDGET_RENDERER").is_ok_and(|value| value == "individual")
}

fn build_widget(app: &AppHandle, plan: &SurfacePlan) -> Result<WebviewWindow, String> {
    let editing = plan.editing;
    let placement = &plan.bounds;
    let interactive = plan.interactive_media();
    let prefix = if editing {
        "widget-edit"
    } else if interactive {
        "widget-media"
    } else {
        "widget"
    };
    let label = format!("{prefix}-{}", NEXT_LABEL.fetch_add(1, Ordering::Relaxed));
    // Only local, validated render options and bounded relative geometry.
    let members: Vec<_> = plan
        .members
        .iter()
        .map(|member| {
            let config = &member.config;
            let member_bounds = &member.placement;
            serde_json::json!({
                "id": config.id,
                "kind": config.kind,
                "locale": config.locale,
                "opacity": config.opacity,
                "color": config.color,
                "hour24": config.hour24,
                "seconds": config.seconds,
                "date": config.date,
                "metricStyle": config.metric_style,
                "temperatureSource": config.temperature_source,
                "storageView": config.storage_view,
                "storageDensity": config.storage_density,
                "mediaDensity": config.media_density,
                "mediaControls": interactive,
                "sensorMax": config.sensor_max,
                "storageVolume": config.storage_volume.as_deref().unwrap_or("C:"),
                "x": i64::from(member_bounds.x) - i64::from(placement.x),
                "y": i64::from(member_bounds.y) - i64::from(placement.y),
                "width": member_bounds.width,
                "height": member_bounds.height,
            })
        })
        .collect();
    let json = serde_json::json!({
        "width": placement.width,
        "height": placement.height,
        "editing": editing,
        "members": members,
    });
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("widget.html".into()))
        .initialization_script(format!("window.__AETHER_SURFACE__ = {json};"))
        .title("Aether Widget")
        .decorations(false)
        .resizable(editing)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(editing)
        .visible(false);
    let builder = match (editing, plan.mode) {
        (true, _) | (false, PreviewMode::AlwaysOnTop) => builder.always_on_top(true),
        (false, PreviewMode::Bottom) => builder.always_on_bottom(true),
        _ => builder,
    };
    let window = builder.build().map_err(|error| error.to_string())?;
    let result = window
        .set_position(PhysicalPosition::new(placement.x, placement.y))
        .and_then(|()| window.set_size(PhysicalSize::new(placement.width, placement.height)))
        .and_then(|()| window.set_ignore_cursor_events(!editing && !interactive))
        .and_then(|()| window.show())
        .map_err(|error| error.to_string())
        .and_then(|()| {
            desktop::present_on_gui(
                app,
                &window,
                if editing {
                    PreviewMode::AlwaysOnTop
                } else {
                    plan.mode
                },
            )
        });
    if let Err(error) = result {
        let _ = window.set_ignore_cursor_events(true);
        let _ = window.hide();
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

fn mark_surface_error(errors: &mut BTreeMap<u32, String>, plan: &SurfacePlan, error: &str) {
    for member in &plan.members {
        errors.insert(member.config.id, error.to_owned());
    }
}

fn reconcile(app: &AppHandle, state: &mut WidgetState, monitors: &[MonitorInfo]) {
    // Invalidate queued commands before changing renderer authorization.
    state.media = None;
    state.media_targets.clear();
    state.sensors = None;
    state.sensor_seconds = None;
    let previous_errors = std::mem::take(&mut state.errors);
    let mut members = Vec::new();
    for config in state.layout.widgets.iter().filter(|config| config.enabled) {
        if let Some(placement) = place(config, monitors) {
            // Names are settings-only metadata. A rename must not rebuild
            // a healthy surface or discard its transient metric history.
            let mut render_config = config.clone();
            render_config.name.clear();
            members.push(SurfaceMember {
                config: render_config,
                placement,
            });
        } else {
            state
                .errors
                .insert(config.id, "no monitor available".into());
        }
    }
    let plans = plan_surfaces(members, state.editing, individual_renderer());
    let mut desired: BTreeMap<_, _> = plans.into_iter().map(|plan| (plan.key(), plan)).collect();
    let errors = &mut state.errors;
    state.running.retain(|id, running| {
        let unchanged = desired.get(id).is_some_and(|plan| {
            plan == &running.plan
                && !plan
                    .members
                    .iter()
                    .any(|member| previous_errors.contains_key(&member.config.id))
                && desktop::raw_handle(&running.window).is_some_and(desktop_layer::is_owned_window)
        });
        if unchanged {
            running.recovery = RecoveryBudget::default();
            desired.remove(id);
            return true;
        }
        if let Err(error) = destroy_widget(running) {
            mark_surface_error(errors, &running.plan, &error);
            return true;
        }
        false
    });

    for plan in desired.into_values() {
        // Never create duplicate surfaces if destruction of an old one failed.
        if state.running.values().any(|running| {
            plan.members
                .iter()
                .any(|member| running.plan.contains(member.config.id))
        }) {
            mark_surface_error(errors, &plan, "previous widget surface cleanup failed");
            continue;
        }
        match build_widget(app, &plan) {
            Ok(window) => {
                state.running.insert(
                    plan.key(),
                    RunningWidget {
                        plan,
                        window,
                        recovery: RecoveryBudget::default(),
                        last_foreground: None,
                        last_metrics: BTreeMap::new(),
                        last_media: BTreeMap::new(),
                        last_media_art: BTreeMap::new(),
                    },
                );
            }
            Err(error) => mark_surface_error(errors, &plan, &error),
        }
    }
    eprintln!(
        "widget surfaces reconciled: {} windows",
        state.running.len()
    );
}

fn snapshot(state: &WidgetState, monitors: Vec<MonitorInfo>) -> WidgetSnapshot {
    let ids: std::collections::BTreeSet<_> = state
        .layout
        .widgets
        .iter()
        .map(|config| config.id)
        .chain(state.errors.keys().copied())
        .collect();
    let runtime = ids
        .into_iter()
        .map(|id| {
            let surface = state.running.values().find(|item| item.plan.contains(id));
            WidgetRuntime {
                id,
                placement: surface.and_then(|item| {
                    item.plan
                        .members
                        .iter()
                        .find(|member| member.config.id == id)
                        .map(|member| member.placement.clone())
                }),
                error: state.errors.get(&id).cloned(),
                warning: surface.and_then(|item| {
                    item.recovery
                        .promotion_retry_at
                        .map(|_| "promotionDeferred")
                }),
                surface_label: surface.map(|item| item.window.label().to_owned()),
            }
        })
        .collect();
    WidgetSnapshot {
        layout: state.layout.clone(),
        editing: state.editing,
        individual_renderer: individual_renderer(),
        surface_count: state.running.len(),
        active_count: state
            .running
            .values()
            .filter(|surface| {
                desktop::raw_handle(&surface.window).is_some_and(desktop_layer::is_owned_window)
            })
            .flat_map(|surface| &surface.plan.members)
            .filter(|member| !state.errors.contains_key(&member.config.id))
            .count(),
        max_widgets: MAX_WIDGETS,
        monitors,
        runtime,
    }
}

// Used by the periodic recovery watcher and immediate media publication.
// Both callers serialize through WidgetGate; failed delivery can be retried
// by the existing watcher without increasing its polling rate.
fn deliver_media(
    running: &mut RunningWidget,
    media_snapshot: Option<&MediaSnapshot>,
    now: Instant,
) {
    let mut media_deliveries = BTreeMap::new();
    let mut changed_media = Vec::new();
    let mut sent_art = Vec::new();
    for member in &running.plan.members {
        let config = &member.config;
        if config.kind != WidgetKind::Media {
            continue;
        }
        let current = media_snapshot
            .and_then(|snapshot| snapshot.samples.get(&config.id))
            .cloned();
        let previous = running.last_media.get(&config.id);
        let unchanged = match (previous, &current) {
            (Some(Some(old)), Some(new)) => Arc::ptr_eq(old, new),
            (Some(None), None) => true,
            _ => false,
        };
        if unchanged {
            continue;
        }
        let payload = if let Some(current) = &current {
            let same_art = running
                .last_media_art
                .get(&config.id)
                .is_some_and(|at| now.duration_since(*at) < Duration::from_secs(30))
                && previous.and_then(Option::as_ref).is_some_and(|old| {
                    old.revision == current.revision && old.artwork == current.artwork
                });
            let mut data = (**current).clone();
            if same_art {
                data.artwork = None;
            } else {
                sent_art.push(config.id);
            }
            let mut payload = serde_json::to_value(data).unwrap_or_default();
            if let Some(object) = payload.as_object_mut() {
                object.insert(
                    "sampleAgeMs".into(),
                    serde_json::json!(current.measured_at.elapsed().as_millis() as u64),
                );
                if same_art {
                    object.remove("artwork");
                }
            }
            payload
        } else {
            serde_json::Value::Null
        };
        media_deliveries.insert(config.id, payload);
        changed_media.push((config.id, current));
    }
    if !media_deliveries.is_empty() {
        let json = serde_json::json!(media_deliveries);
        if running
            .window
            .eval(format!("window.__AETHER_MEDIA__?.({json});"))
            .is_ok()
        {
            running.last_media.extend(changed_media);
            for id in sent_art {
                running.last_media_art.insert(id, now);
            }
        }
    }
}

fn publish_media(app: &AppHandle, generation: u64, snapshot: &Arc<MediaSnapshot>) {
    let gate = app.state::<WidgetGate>();
    let Ok(mut state) = gate.0.try_lock() else {
        return;
    };
    if state.generation != generation
        || desktop::is_shutting_down()
        || !state
            .media
            .as_ref()
            .and_then(MediaReader::latest)
            .is_some_and(|current| Arc::ptr_eq(&current, snapshot))
    {
        return;
    }
    let state = &mut *state;
    for (id, running) in &mut state.running {
        if !state.errors.contains_key(id) {
            deliver_media(running, Some(snapshot.as_ref()), Instant::now());
        }
    }
}

fn start_watch(app: &AppHandle, state: &mut WidgetState) {
    state.generation = state.generation.wrapping_add(1);
    if state.running.is_empty() {
        return;
    }
    let generation = state.generation;
    let has_desktop = state
        .running
        .values()
        .any(|surface| !surface.plan.editing && surface.plan.mode == PreviewMode::Desktop);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut hardware: Option<HardwareReader> = None;
        let mut hardware_demand = None;
        let mut io: Option<IoReader> = None;
        let mut io_demand = None;
        let focus = FocusWake::new(has_desktop);
        if has_desktop {
            eprintln!("widget foreground events active: {}", focus.active());
        }
        let mut interval = if has_desktop && !focus.active() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        };
        let mut sampler = SystemSampler::default();
        let mut last_sample: Option<Instant> = None;
        loop {
            focus.wait(interval);
            if desktop::is_shutting_down() {
                break;
            }
            let gate = app.state::<WidgetGate>();
            let Ok(mut state) = gate.0.try_lock() else {
                interval = Duration::from_millis(250);
                continue;
            };
            if state.generation != generation || desktop::is_shutting_down() {
                break;
            }
            let foreground = has_desktop && desktop_layer::desktop_is_foreground();
            // Preserve fast bounded retries during native transitions.
            interval = if has_desktop && !focus.active() {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(1)
            };
            let mut failed = Vec::new();
            let state = &mut *state;
            let errors = &state.errors;
            let now = Instant::now();
            let targets: Vec<_> = state
                .running
                .iter()
                .filter(|(id, _)| !errors.contains_key(*id))
                .flat_map(|(_, running)| &running.plan.members)
                .filter(|member| member.config.kind == WidgetKind::Media)
                .map(|member| MediaTarget {
                    id: member.config.id,
                    source: member.config.media_source.clone(),
                })
                .collect();
            if targets != state.media_targets {
                state.media = None;
                state.media_targets = targets;
            }
            if state.media.is_none() && !state.media_targets.is_empty() {
                let media_app = app.clone();
                state.media = MediaReader::start(state.media_targets.clone(), move |snapshot| {
                    publish_media(&media_app, generation, &snapshot);
                });
            }
            let media_snapshot = state.media.as_ref().and_then(MediaReader::latest);
            let sensor_seconds = state
                .running
                .iter()
                .filter(|(id, _)| !errors.contains_key(*id))
                .flat_map(|(_, running)| &running.plan.members)
                .filter(|member| member.config.kind == WidgetKind::Sensor)
                .map(|member| member.config.refresh_seconds)
                .min();
            if state.sensor_seconds != sensor_seconds {
                state.sensors = None;
                state.sensor_seconds = sensor_seconds;
            }
            if state.sensors.is_none()
                && let Some(seconds) = sensor_seconds
            {
                state.sensors = SensorReader::start(Duration::from_secs(u64::from(seconds)));
            }
            let sensor_snapshot = state.sensors.as_ref().and_then(SensorReader::latest);
            let wants_metrics = state.running.iter().any(|(id, running)| {
                !errors.contains_key(id)
                    && running.plan.members.iter().any(|member| {
                        !matches!(member.config.kind, WidgetKind::Clock | WidgetKind::Media)
                    })
            });
            let hardware_members = state
                .running
                .iter()
                .filter(|(id, _)| !errors.contains_key(*id))
                .flat_map(|(_, running)| &running.plan.members)
                .map(|member| &member.config)
                .filter(|config| matches!(config.kind, WidgetKind::Gpu | WidgetKind::Temperature));
            let mut demand = (false, false, 5u8);
            for config in hardware_members {
                if config.kind == WidgetKind::Gpu
                    || config.temperature_source == TemperatureSource::Gpu
                {
                    demand.0 = true;
                } else {
                    demand.1 = true;
                }
                demand.2 = demand.2.min(config.refresh_seconds);
            }
            let next_demand = (demand.0 || demand.1).then_some(demand);
            if hardware_demand != next_demand {
                hardware = None;
                hardware_demand = next_demand;
            }
            if hardware.is_none()
                && let Some((gpu, zones, seconds)) = hardware_demand
            {
                hardware =
                    HardwareReader::start(gpu, zones, Duration::from_secs(u64::from(seconds)));
            }
            let mut network = false;
            let mut volumes = BTreeSet::new();
            let mut io_seconds = 5u8;
            for config in state
                .running
                .iter()
                .filter(|(id, _)| !errors.contains_key(*id))
                .flat_map(|(_, running)| &running.plan.members)
                .map(|member| &member.config)
            {
                match config.kind {
                    WidgetKind::Network => network = true,
                    WidgetKind::Storage => {
                        volumes.insert(config.storage_volume.as_deref().unwrap_or("C:").to_owned());
                    }
                    _ => continue,
                }
                io_seconds = io_seconds.min(config.refresh_seconds);
            }
            let next_io =
                (network || !volumes.is_empty()).then_some((network, volumes, io_seconds));
            if io_demand != next_io {
                io = None;
                io_demand = next_io;
            }
            if io.is_none()
                && let Some((network, volumes, seconds)) = &io_demand
            {
                io = IoReader::start(
                    *network,
                    volumes.clone(),
                    Duration::from_secs(u64::from(*seconds)),
                );
            }
            let sample = if wants_metrics
                && last_sample.is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1))
            {
                last_sample = Some(now);
                Some(sampler.sample())
            } else {
                None
            };
            let hardware_sample =
                sample.and_then(|_| hardware.as_ref().map(HardwareReader::latest));
            let io_sample = sample.and_then(|_| io.as_ref().and_then(IoReader::latest));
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
                    (running.plan.mode == PreviewMode::Desktop).then_some(foreground);
                if running.last_foreground != desktop_foreground {
                    running.last_foreground = desktop_foreground;
                    running.recovery = RecoveryBudget::default();
                }
                deliver_media(running, media_snapshot.as_deref(), now);
                if let Some(sample) = sample {
                    let due: Vec<_> = running
                        .plan
                        .members
                        .iter()
                        .filter(|member| {
                            let config = &member.config;
                            !matches!(config.kind, WidgetKind::Clock | WidgetKind::Media)
                                && running.last_metrics.get(&config.id).is_none_or(|last| {
                                    now.duration_since(*last)
                                        >= Duration::from_secs(u64::from(config.refresh_seconds))
                                })
                        })
                        .map(|member| member.config.id)
                        .collect();
                    if !due.is_empty() {
                        // Resolve private source IDs natively. Renderers receive
                        // only the numeric data for their own due members.
                        let mut io_values = BTreeMap::new();
                        for member in &running.plan.members {
                            let config = &member.config;
                            if !due.contains(&config.id) {
                                continue;
                            }
                            match config.kind {
                                WidgetKind::Sensor => {
                                    let reading = sensor_snapshot
                                        .as_ref()
                                        .and_then(|sample| sample.reading(&config.sensor_id));
                                    io_values.insert(
                                        config.id,
                                        serde_json::json!({ "sensor": reading }),
                                    );
                                }
                                WidgetKind::Network => {
                                    let reading = io_sample.as_ref().and_then(|sample| {
                                        sample.network(&config.network_interface)
                                    });
                                    io_values.insert(
                                        config.id,
                                        serde_json::json!({ "network": reading }),
                                    );
                                }
                                WidgetKind::Storage => {
                                    let reading = io_sample.as_ref().and_then(|sample| {
                                        sample.volume(
                                            config.storage_volume.as_deref().unwrap_or("C:"),
                                        )
                                    });
                                    io_values.insert(
                                        config.id,
                                        serde_json::json!({ "storage": reading }),
                                    );
                                }
                                _ => {}
                            }
                        }
                        let json = serde_json::json!({
                            "ids": &due,
                            "io": io_values,
                            "sample": {
                                "cpu": sample.cpu,
                                "memory": sample.memory,
                                "hardware": hardware_sample,
                            }
                        });
                        if running
                            .window
                            .eval(format!("window.__AETHER_METRICS__?.({json});"))
                            .is_ok()
                        {
                            for id in due {
                                running.last_metrics.insert(id, now);
                            }
                        }
                    }
                }
                if running.plan.editing || !desktop::should_restore(native, desktop_foreground) {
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
                    RecoveryAction::Present => {
                        if running.recovery.promotion_retry_at.is_none() {
                            interval = Duration::from_millis(250);
                        }
                    }
                }
                if let Err(error) =
                    desktop::present_on_gui(&app, &running.window, running.plan.mode)
                {
                    if promotion {
                        eprintln!("widget {id}: desktop promotion failed: {error}");
                    } else {
                        failed.push((*id, error));
                    }
                }
            }
            for (id, error) in failed {
                if let Some(running) = state.running.get(&id) {
                    if let Err(cleanup) = destroy_widget(running) {
                        eprintln!("widget cleanup failed: {cleanup}");
                        mark_surface_error(&mut state.errors, &running.plan, &cleanup);
                        continue;
                    }
                    mark_surface_error(&mut state.errors, &running.plan, &error);
                    state.running.remove(&id);
                }
            }
            if state.running.is_empty()
                || state.running.keys().all(|id| state.errors.contains_key(id))
            {
                state.media = None;
                state.media_targets.clear();
                state.sensors = None;
                state.sensor_seconds = None;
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
        crate::benchmark::mark_restore_attempt();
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
            crate::benchmark::mark_restore_attempt();
        }
    });
}

// Settings-only, parameterless enumeration. Keep device queries out of
// the GUI and widget-state locks. Do not allow concurrent discovery jobs.
static DISCOVERING_IO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
pub async fn get_io_sources() -> Result<IoSources, String> {
    if desktop::is_shutting_down() || DISCOVERING_IO.swap(true, Ordering::AcqRel) {
        return Err("device discovery unavailable or busy".into());
    }
    struct ResetDiscovery;
    impl Drop for ResetDiscovery {
        fn drop(&mut self) {
            DISCOVERING_IO.store(false, Ordering::Release);
        }
    }
    let reset = ResetDiscovery;
    tauri::async_runtime::spawn_blocking(move || {
        let _reset = reset;
        aether_windows::io_metrics::sources()
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_sensor_sources(gate: State<'_, WidgetGate>) -> Result<SensorSources, String> {
    let state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    Ok(state
        .sensors
        .as_ref()
        .and_then(SensorReader::latest)
        .map_or_else(SensorSources::default, |snapshot| (*snapshot).clone()))
}

#[tauri::command]
pub fn get_media_sources(gate: State<'_, WidgetGate>) -> Result<MediaSources, String> {
    let state = gate.0.try_lock().map_err(|_| "widget engine busy")?;
    if desktop::is_shutting_down() {
        return Err("application is shutting down".into());
    }
    Ok(state
        .media
        .as_ref()
        .and_then(MediaReader::latest)
        .map_or_else(MediaSources::default, |snapshot| snapshot.sources.clone()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaCommand {
    Play,
    Pause,
    Previous,
    Next,
    Seek,
}

// Only a live, explicitly interactive, single-member media surface can
// address its own saved widget. The frontend cannot supply an app/session ID.
#[tauri::command]
pub async fn control_media(
    window: tauri::Window,
    gate: State<'_, WidgetGate>,
    revision: u32,
    action: MediaCommand,
    position_ms: Option<u64>,
) -> Result<(), String> {
    let action = match (action, position_ms) {
        (MediaCommand::Play, None) => MediaAction::Play,
        (MediaCommand::Pause, None) => MediaAction::Pause,
        (MediaCommand::Previous, None) => MediaAction::Previous,
        (MediaCommand::Next, None) => MediaAction::Next,
        (MediaCommand::Seek, Some(ms)) => MediaAction::Seek(ms),
        _ => return Err("invalidPosition".into()),
    };
    let response = {
        let state = gate.0.try_lock().map_err(|_| "busy")?;
        if desktop::is_shutting_down() || state.editing {
            return Err("unavailable".into());
        }
        let running = state
            .running
            .values()
            .find(|running| {
                running.plan.interactive_media()
                    && running.window.label() == window.label()
                    && !state.errors.contains_key(&running.plan.key())
                    && desktop::raw_handle(&running.window)
                        .and_then(desktop_layer::inspect_preview)
                        .is_some_and(|native| native.shown && !native.click_through)
            })
            .ok_or("unavailable")?;
        state
            .media
            .as_ref()
            .ok_or("unavailable")?
            .request(running.plan.key(), revision, action)
            .map_err(str::to_owned)?
    };
    // Never hold widget state while a WinRT action is pending.
    tauri::async_runtime::spawn_blocking(move || {
        response
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "unknownResult".to_owned())?
            .map_err(str::to_owned)
    })
    .await
    .map_err(|_| "unknownResult".to_owned())?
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
            .any(|running| running.plan.editing && running.window.label() == window.label())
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
        if !running.plan.editing || state.errors.contains_key(&config.id) {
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
        if position.x == running.plan.bounds.x
            && position.y == running.plan.bounds.y
            && size.width == running.plan.bounds.width
            && size.height == running.plan.bounds.height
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
        if !state.running.values().any(|running| running.plan.editing) {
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
    state.media = None;
    state.media_targets.clear();
    state.sensors = None;
    state.sensor_seconds = None;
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
