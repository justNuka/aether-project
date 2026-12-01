use std::collections::HashSet;

use aether_windows::{
    MonitorInfo,
    io_metrics::{valid_interface_id, valid_volume},
    media::valid_source,
    sensors::valid_sensor_id,
};
use serde::{Deserialize, Serialize};

use crate::desktop::PreviewMode;

pub const MAX_WIDGETS: usize = 20;
const MAX_SURFACE_EDGE: i64 = 4096;
const MAX_SURFACE_PIXELS: i64 = 4_194_304;
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetKind {
    Clock,
    Cpu,
    Ram,
    Gpu,
    Temperature,
    Network,
    Storage,
    Media,
    Sensor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetColor {
    Violet,
    Blue,
    Green,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetLocale {
    En,
    Fr,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetricStyle {
    #[default]
    Graph,
    Ring,
    Bar,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TemperatureSource {
    #[default]
    Gpu,
    ThermalZone,
}

impl TemperatureSource {
    fn is_default(&self) -> bool {
        *self == Self::Gpu
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageView {
    #[default]
    Capacity,
    Activity,
    Combined,
}

impl StorageView {
    fn is_default(&self) -> bool {
        *self == Self::Capacity
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageDensity {
    Compact,
    #[default]
    Expanded,
}

impl StorageDensity {
    fn is_default(&self) -> bool {
        *self == Self::Expanded
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn default_refresh() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetConfig {
    pub id: u32,
    pub kind: WidgetKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub enabled: bool,
    pub monitor: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub mode: PreviewMode,
    pub opacity: u8,
    pub color: WidgetColor,
    pub locale: WidgetLocale,
    pub hour24: bool,
    pub seconds: bool,
    pub date: bool,
    #[serde(default = "default_refresh")]
    pub refresh_seconds: u8,
    #[serde(default)]
    pub metric_style: MetricStyle,
    #[serde(default, skip_serializing_if = "TemperatureSource::is_default")]
    pub temperature_source: TemperatureSource,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub network_interface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_volume: Option<String>,
    #[serde(default, skip_serializing_if = "StorageView::is_default")]
    pub storage_view: StorageView,
    #[serde(default, skip_serializing_if = "StorageDensity::is_default")]
    pub storage_density: StorageDensity,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub media_source: String,
    #[serde(default, skip_serializing_if = "StorageDensity::is_default")]
    pub media_density: StorageDensity,
    #[serde(default, skip_serializing_if = "is_false")]
    pub media_controls: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sensor_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor_max: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetLayout {
    pub schema_version: u32,
    pub widgets: Vec<WidgetConfig>,
}

impl Default for WidgetLayout {
    fn default() -> Self {
        Self {
            schema_version: 1,
            widgets: Vec::new(),
        }
    }
}

impl WidgetLayout {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 || self.widgets.len() > MAX_WIDGETS {
            return Err("invalid widget schema or count".into());
        }
        let mut ids = HashSet::new();
        for widget in &self.widgets {
            if widget.id == 0
                || !ids.insert(widget.id)
                || widget.name.encode_utf16().count() > 64
                || widget.name.trim() != widget.name
                || widget.name.chars().any(char::is_control)
                || widget.monitor.is_empty()
                || widget.monitor.len() > 128
                || widget.monitor.chars().any(char::is_control)
                || widget.x > 32768
                || widget.y > 32768
                || !(160..=1600).contains(&widget.width)
                || !(80..=900).contains(&widget.height)
                || !(20..=100).contains(&widget.opacity)
                || !matches!(widget.refresh_seconds, 1 | 2 | 5)
                || !valid_interface_id(&widget.network_interface)
                || !valid_source(&widget.media_source)
                || !valid_sensor_id(&widget.sensor_id)
                || widget.sensor_max.is_some_and(|max| !(1..=100_000).contains(&max))
                || (widget.media_controls && widget.kind != WidgetKind::Media)
                || widget
                    .storage_volume
                    .as_deref()
                    .is_some_and(|volume| !valid_volume(volume))
            {
                return Err(format!("invalid widget configuration: {}", widget.id));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn place(widget: &WidgetConfig, monitors: &[MonitorInfo]) -> Option<Placement> {
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.device == widget.monitor)
        .or_else(|| monitors.iter().find(|monitor| monitor.primary))
        .or_else(|| monitors.first())?;
    let area = monitor.work_area;
    if area.width == 0 || area.height == 0 {
        return None;
    }
    let width = widget.width.min(area.width);
    let height = widget.height.min(area.height);
    let x = i64::from(area.x) + i64::from(widget.x.min(area.width - width));
    let y = i64::from(area.y) + i64::from(widget.y.min(area.height - height));
    Some(Placement {
        monitor: monitor.device.clone(),
        x: x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y: y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        width,
        height,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceMember {
    pub config: WidgetConfig,
    pub placement: Placement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfacePlan {
    pub mode: PreviewMode,
    pub bounds: Placement,
    pub members: Vec<SurfaceMember>,
    pub editing: bool,
}

impl SurfacePlan {
    pub fn single(member: SurfaceMember, editing: bool) -> Self {
        Self {
            mode: member.config.mode,
            bounds: member.placement.clone(),
            members: vec![member],
            editing,
        }
    }

    pub fn key(&self) -> u32 {
        self.members[0].config.id
    }

    pub fn interactive_media(&self) -> bool {
        !self.editing
            && self.members.len() == 1
            && self.members[0].config.kind == WidgetKind::Media
            && self.members[0].config.media_controls
    }

    pub fn contains(&self, id: u32) -> bool {
        self.members.iter().any(|member| member.config.id == id)
    }

    fn try_add(&mut self, member: &SurfaceMember) -> bool {
        let bounds = &self.bounds;
        let placement = &member.placement;
        if self.interactive_media()
            || (member.config.kind == WidgetKind::Media && member.config.media_controls)
            || bounds.monitor != placement.monitor
            || self.mode != member.config.mode
        {
            return false;
        }
        let left = i64::from(bounds.x.min(placement.x));
        let top = i64::from(bounds.y.min(placement.y));
        let right = (i64::from(bounds.x) + i64::from(bounds.width))
            .max(i64::from(placement.x) + i64::from(placement.width));
        let bottom = (i64::from(bounds.y) + i64::from(bounds.height))
            .max(i64::from(placement.y) + i64::from(placement.height));
        let width = right - left;
        let height = bottom - top;
        // Avoid turning sparse widgets into an enormous transparent texture.
        if width > MAX_SURFACE_EDGE
            || height > MAX_SURFACE_EDGE
            || width * height > MAX_SURFACE_PIXELS
        {
            return false;
        }
        self.bounds.x = left as i32;
        self.bounds.y = top as i32;
        self.bounds.width = width as u32;
        self.bounds.height = height as u32;
        self.members.push(member.clone());
        true
    }
}

/// Deterministic, bounded greedy packing. Normal windows intentionally remain
/// independent: their relative stacking with ordinary applications can differ.
pub fn plan_surfaces(
    members: Vec<SurfaceMember>,
    editing: bool,
    individual: bool,
) -> Vec<SurfacePlan> {
    let mut members = members;
    members.sort_by_key(|member| member.config.id);
    let mut plans: Vec<SurfacePlan> = Vec::new();
    for member in members {
        if !editing
            && !individual
            && member.config.mode != PreviewMode::Normal
            && !(member.config.kind == WidgetKind::Media && member.config.media_controls)
            && plans.iter_mut().any(|plan| plan.try_add(&member))
        {
            continue;
        }
        plans.push(SurfacePlan::single(member, editing));
    }
    plans
}

// Capture physical window geometry on the screen with greatest overlap;
// if entirely outside the work areas, choose the nearest work-area center.
pub fn capture_placement(
    widget: &WidgetConfig,
    monitors: &[MonitorInfo],
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    snap: bool,
) -> Option<WidgetConfig> {
    let left = i64::from(x);
    let top = i64::from(y);
    let right = left + i64::from(width);
    let bottom = top + i64::from(height);
    let monitor = monitors
        .iter()
        .filter(|monitor| monitor.work_area.width > 0 && monitor.work_area.height > 0)
        .max_by_key(|monitor| {
            let area = monitor.work_area;
            let ax = i64::from(area.x);
            let ay = i64::from(area.y);
            let ar = ax + i64::from(area.width);
            let ab = ay + i64::from(area.height);
            let overlap_x = (right.min(ar) - left.max(ax)).max(0);
            let overlap_y = (bottom.min(ab) - top.max(ay)).max(0);
            let distance = (left + right - ax - ar).abs() + (top + bottom - ay - ab).abs();
            (i128::from(overlap_x) * i128::from(overlap_y), -distance)
        })?;
    let area = monitor.work_area;
    let grid = |value: u32| {
        if snap {
            value.saturating_add(8) / 16 * 16
        } else {
            value
        }
    };
    let mut next = widget.clone();
    next.monitor = monitor.device.clone();
    next.width = grid(width.clamp(160, 1600)).clamp(160, 1600);
    next.height = grid(height.clamp(80, 900)).clamp(80, 900);
    next.x = grid((left - i64::from(area.x)).clamp(0, 32768) as u32)
        .min(area.width.saturating_sub(next.width));
    next.y = grid((top - i64::from(area.y)).clamp(0, 32768) as u32)
        .min(area.height.saturating_sub(next.height));
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_windows::Bounds;

    fn clock() -> WidgetConfig {
        WidgetConfig {
            id: 1,
            kind: WidgetKind::Clock,
            name: String::new(),
            enabled: true,
            monitor: "missing".into(),
            x: 900,
            y: 900,
            width: 300,
            height: 150,
            mode: PreviewMode::Desktop,
            opacity: 85,
            color: WidgetColor::Violet,
            locale: WidgetLocale::Fr,
            hour24: true,
            seconds: false,
            date: true,
            refresh_seconds: 1,
            metric_style: MetricStyle::Graph,
            temperature_source: TemperatureSource::Gpu,
            network_interface: String::new(),
            storage_volume: None,
            storage_view: StorageView::Capacity,
            storage_density: StorageDensity::Expanded,
            media_source: String::new(),
            media_density: StorageDensity::Expanded,
            media_controls: false,
            sensor_id: String::new(),
            sensor_max: None,
        }
    }

    #[test]
    fn sensor_selection_is_optional_and_validated() {
        let mut widget = clock();
        let old = serde_json::to_value(&widget).unwrap();
        assert!(old.get("sensorId").is_none());
        assert!(old.get("sensorMax").is_none());
        widget.kind = WidgetKind::Sensor;
        widget.sensor_id = "/amdcpu/0/temperature/2".into();
        widget.sensor_max = Some(120);
        let mut layout = WidgetLayout {
            widgets: vec![widget],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_ok());
        let json = serde_json::to_vec(&layout).unwrap();
        assert_eq!(
            serde_json::from_slice::<WidgetLayout>(&json).unwrap(),
            layout
        );
        layout.widgets[0].sensor_max = Some(0);
        assert!(layout.validate().is_err());
        layout.widgets[0].sensor_max = None;
        layout.widgets[0].sensor_id = "remote".into();
        assert!(layout.validate().is_err());
    }

    #[test]
    fn rejects_duplicate_ids_and_invalid_opacity() {
        let mut layout = WidgetLayout {
            widgets: vec![clock(), clock()],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_err());
        layout.widgets.pop();
        assert!(layout.validate().is_ok());
        layout.widgets[0].opacity = 0;
        assert!(layout.validate().is_err());
    }

    #[test]
    fn missing_monitor_falls_back_and_clamps_negative_coordinates() {
        let area = Bounds {
            x: -1920,
            y: -100,
            width: 1000,
            height: 600,
        };
        let monitor = MonitorInfo {
            device: "primary".into(),
            primary: true,
            bounds: area,
            work_area: area,
            dpi_x: Some(96),
            dpi_y: Some(96),
        };
        let result = place(&clock(), &[monitor]).unwrap();
        assert_eq!((result.x, result.y), (-1220, 350));
        assert_eq!(result.monitor, "primary");
    }

    #[test]
    fn legacy_clock_defaults_and_metric_validation() {
        let mut value = serde_json::to_value(clock()).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("refreshSeconds");
        object.remove("metricStyle");
        let mut widget: WidgetConfig = serde_json::from_value(value).unwrap();
        assert_eq!(widget.refresh_seconds, 1);
        assert_eq!(widget.metric_style, MetricStyle::Graph);
        widget.kind = WidgetKind::Cpu;
        widget.refresh_seconds = 3;
        let layout = WidgetLayout {
            widgets: vec![widget],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_err());
    }

    #[test]
    fn desktop_edit_captures_negative_monitor_coordinates() {
        let area = Bounds {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let monitor = MonitorInfo {
            device: "secondary".into(),
            primary: false,
            bounds: area,
            work_area: area,
            dpi_x: Some(96),
            dpi_y: Some(96),
        };
        let next = capture_placement(&clock(), &[monitor], -1819, 101, 301, 149, true).unwrap();
        assert_eq!(next.monitor, "secondary");
        assert_eq!(
            (next.x, next.y, next.width, next.height),
            (96, 96, 304, 144)
        );
    }

    fn member(id: u32, monitor: &str, x: i32, y: i32, mode: PreviewMode) -> SurfaceMember {
        let mut config = clock();
        config.id = id;
        config.mode = mode;
        SurfaceMember {
            config,
            placement: Placement {
                monitor: monitor.into(),
                x,
                y,
                width: 300,
                height: 150,
            },
        }
    }

    #[test]
    fn grouping_keeps_monitor_mode_and_edit_boundaries() {
        let members = vec![
            member(2, "left", -1500, 100, PreviewMode::Desktop),
            member(1, "left", -1900, 50, PreviewMode::Desktop),
            member(3, "right", 0, 0, PreviewMode::Desktop),
            member(4, "left", -1200, 0, PreviewMode::Bottom),
            member(5, "left", -1000, 0, PreviewMode::Normal),
            member(6, "left", -900, 0, PreviewMode::Normal),
        ];
        let plans = plan_surfaces(members.clone(), false, false);
        assert_eq!(plans.len(), 5);
        assert_eq!(plans[0].key(), 1);
        assert_eq!(plans[0].members.len(), 2);
        assert_eq!(plans[0].bounds.x, -1900);
        assert_eq!(plans[0].bounds.y, 50);
        assert_eq!(plans[0].bounds.width, 700);
        assert_eq!(plans[0].bounds.height, 200);
        assert_eq!(plan_surfaces(members.clone(), true, false).len(), 6);
        assert_eq!(plan_surfaces(members, false, true).len(), 6);
    }

    #[test]
    fn sparse_surfaces_respect_texture_budget() {
        let members = vec![
            member(1, "wide", 0, 0, PreviewMode::Desktop),
            member(2, "wide", 3700, 2000, PreviewMode::Desktop),
        ];
        assert_eq!(plan_surfaces(members, false, false).len(), 2);
    }

    #[test]
    fn accepts_twenty_widgets_and_rejects_twenty_one() {
        let mut layout = WidgetLayout {
            widgets: (1..=20)
                .map(|id| {
                    let mut widget = clock();
                    widget.id = id;
                    widget
                })
                .collect(),
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_ok());
        let encoded = serde_json::to_vec(&layout).unwrap();
        assert!((encoded.len() as u64) < MAX_FILE_BYTES);
        assert_eq!(
            serde_json::from_slice::<WidgetLayout>(&encoded).unwrap(),
            layout
        );
        let mut extra = clock();
        extra.id = 21;
        extra.enabled = false;
        layout.widgets.push(extra);
        assert!(layout.validate().is_err());
    }

    #[test]
    fn twenty_compact_widgets_share_one_surface_and_edit_individually() {
        let members: Vec<_> = (0..20)
            .map(|i| {
                member(
                    i + 1,
                    "left",
                    -1800 + (i % 5) as i32 * 310,
                    (i / 5) as i32 * 160,
                    PreviewMode::Desktop,
                )
            })
            .collect();
        let plans = plan_surfaces(members.clone(), false, false);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].members.len(), 20);
        assert_eq!(plans[0].bounds.width, 1540);
        assert_eq!(plans[0].bounds.height, 630);
        assert_eq!(plan_surfaces(members.clone(), true, false).len(), 20);
        assert_eq!(plan_surfaces(members, false, true).len(), 20);
    }

    #[test]
    fn twenty_sparse_widgets_stay_within_surface_budget() {
        let members: Vec<_> = (0..20)
            .map(|i| {
                member(
                    i + 1,
                    "wide",
                    (i % 5) as i32 * 1800,
                    (i / 5) as i32 * 1500,
                    PreviewMode::Desktop,
                )
            })
            .collect();
        let plans = plan_surfaces(members, false, false);
        assert!(plans.len() > 1);
        assert_eq!(
            plans.iter().map(|plan| plan.members.len()).sum::<usize>(),
            20
        );
        for plan in plans {
            let width = i64::from(plan.bounds.width);
            let height = i64::from(plan.bounds.height);
            assert!(width <= MAX_SURFACE_EDGE);
            assert!(height <= MAX_SURFACE_EDGE);
            assert!(width * height <= MAX_SURFACE_PIXELS);
        }
    }

    #[test]
    fn custom_name_is_optional_validated_and_preserves_kind() {
        let mut widget = clock();
        let legacy = serde_json::to_value(&widget).unwrap();
        assert!(legacy.get("name").is_none());
        assert_eq!(
            serde_json::from_value::<WidgetConfig>(legacy).unwrap().name,
            ""
        );
        widget.name = "Horloge du salon".into();
        let mut layout = WidgetLayout {
            widgets: vec![widget],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_ok());
        let bytes = serde_json::to_vec(&layout).unwrap();
        let restored: WidgetLayout = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored, layout);
        assert_eq!(restored.widgets[0].kind, WidgetKind::Clock);
        for invalid in ["a".repeat(65), " leading".into(), "a\nb".into()] {
            layout.widgets[0].name = invalid;
            assert!(layout.validate().is_err());
        }
    }

    #[test]
    fn hardware_widget_kinds_and_sources_round_trip() {
        let mut widget = clock();
        widget.kind = WidgetKind::Gpu;
        let gpu = serde_json::to_value(&widget).unwrap();
        assert_eq!(gpu["kind"], "gpu");
        assert!(gpu.get("temperatureSource").is_none());
        widget.kind = WidgetKind::Temperature;
        widget.temperature_source = TemperatureSource::ThermalZone;
        let thermal = serde_json::to_value(&widget).unwrap();
        assert_eq!(thermal["temperatureSource"], "thermalZone");
        assert_eq!(
            serde_json::from_value::<WidgetConfig>(thermal).unwrap(),
            widget
        );
    }

    #[test]
    fn interactive_media_has_an_independent_surface_in_both_id_orders() {
        let mut media = clock();
        media.kind = WidgetKind::Media;
        media.media_controls = true;
        let mut passive = clock();
        passive.id = 2;
        let placement = Placement {
            monitor: "display".into(),
            x: 0,
            y: 0,
            width: 300,
            height: 150,
        };
        let build = |first: WidgetConfig, second: WidgetConfig| {
            plan_surfaces(
                vec![
                    SurfaceMember {
                        config: first,
                        placement: placement.clone(),
                    },
                    SurfaceMember {
                        config: second,
                        placement: placement.clone(),
                    },
                ],
                false,
                false,
            )
        };
        let plans = build(media.clone(), passive.clone());
        assert_eq!(plans.len(), 2);
        assert!(plans[0].interactive_media());
        media.id = 3;
        let plans = build(passive.clone(), media.clone());
        assert_eq!(plans.len(), 2);
        assert!(plans[1].interactive_media());
        media.media_controls = false;
        assert_eq!(build(passive, media).len(), 1);
    }

    #[test]
    fn media_configuration_is_opt_in_and_validated() {
        let mut widget = clock();
        let legacy = serde_json::to_value(&widget).unwrap();
        assert!(legacy.get("mediaControls").is_none());
        assert!(
            !serde_json::from_value::<WidgetConfig>(legacy)
                .unwrap()
                .media_controls
        );
        widget.kind = WidgetKind::Media;
        widget.media_controls = true;
        widget.media_source = "Spotify.exe".into();
        widget.media_density = StorageDensity::Compact;
        let mut layout = WidgetLayout {
            widgets: vec![widget],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_ok());
        let json = serde_json::to_vec(&layout).unwrap();
        assert_eq!(
            serde_json::from_slice::<WidgetLayout>(&json).unwrap(),
            layout
        );
        layout.widgets[0].kind = WidgetKind::Clock;
        assert!(layout.validate().is_err());
    }

    #[test]
    fn legacy_storage_keeps_capacity_and_expanded_density() {
        let mut old = clock();
        old.kind = WidgetKind::Storage;
        let json = serde_json::to_value(&old).unwrap();
        assert!(json.get("storageDensity").is_none());
        assert!(json.get("storageView").is_none());
        let restored: WidgetConfig = serde_json::from_value(json).unwrap();
        assert_eq!(restored.storage_density, StorageDensity::Expanded);
        assert_eq!(restored.storage_view, StorageView::Capacity);
    }

    #[test]
    fn io_widget_selection_is_validated_and_round_trips() {
        let mut network = clock();
        network.kind = WidgetKind::Network;
        network.network_interface = "0123456789abcdef0123456789abcdef".into();
        let mut storage = clock();
        storage.id = 2;
        storage.kind = WidgetKind::Storage;
        storage.storage_volume = Some("D:".into());
        storage.storage_view = StorageView::Combined;
        storage.storage_density = StorageDensity::Compact;
        let mut layout = WidgetLayout {
            widgets: vec![network, storage],
            ..WidgetLayout::default()
        };
        assert!(layout.validate().is_ok());
        let json = serde_json::to_vec(&layout).unwrap();
        assert_eq!(
            serde_json::from_slice::<WidgetLayout>(&json).unwrap(),
            layout
        );
        layout.widgets[1].storage_volume = Some("C:/Windows".into());
        assert!(layout.validate().is_err());
        layout.widgets[1].storage_volume = None;
        layout.widgets[0].network_interface = "not-an-interface".into();
        assert!(layout.validate().is_err());
    }

    #[test]
    fn layout_round_trips() {
        let layout = WidgetLayout {
            widgets: vec![clock()],
            ..WidgetLayout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<WidgetLayout>(&json).unwrap(), layout);
    }
}
