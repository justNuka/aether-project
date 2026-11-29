use std::collections::HashSet;

use aether_windows::MonitorInfo;
use serde::{Deserialize, Serialize};

use crate::desktop::PreviewMode;

pub const MAX_WIDGETS: usize = 6;
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetKind {
    Clock,
    Cpu,
    Ram,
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

fn default_refresh() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetConfig {
    pub id: u32,
    pub kind: WidgetKind,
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
                || widget.monitor.is_empty()
                || widget.monitor.len() > 128
                || widget.monitor.chars().any(char::is_control)
                || widget.x > 32768
                || widget.y > 32768
                || !(160..=1600).contains(&widget.width)
                || !(80..=900).contains(&widget.height)
                || !(20..=100).contains(&widget.opacity)
                || !matches!(widget.refresh_seconds, 1 | 2 | 5)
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

#[cfg(test)]
mod tests {
    use super::*;
    use aether_windows::Bounds;

    fn clock() -> WidgetConfig {
        WidgetConfig {
            id: 1,
            kind: WidgetKind::Clock,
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
        }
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
    fn layout_round_trips() {
        let layout = WidgetLayout {
            widgets: vec![clock()],
            ..WidgetLayout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<WidgetLayout>(&json).unwrap(), layout);
    }
}
