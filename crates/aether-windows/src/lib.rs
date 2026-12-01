//! Windows platform adapter. Only Aether-owned preview windows may be modified.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Bounds {
    pub fn from_edges(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            x: left,
            y: top,
            width: (i64::from(right) - i64::from(left)).max(0) as u32,
            height: (i64::from(bottom) - i64::from(top)).max(0) as u32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub device: String,
    pub primary: bool,
    pub bounds: Bounds,
    pub work_area: Bounds,
    pub dpi_x: Option<u32>,
    pub dpi_y: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorError {
    Unsupported,
    EnumerationFailed,
    MonitorInfoFailed,
}

impl std::fmt::Display for MonitorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "monitor enumeration is supported only on Windows",
            Self::EnumerationFailed => "Windows monitor enumeration failed",
            Self::MonitorInfoFailed => "Windows monitor information could not be read",
        })
    }
}

impl std::error::Error for MonitorError {}

#[cfg(windows)]
pub mod desktop_layer;

#[cfg(windows)]
pub mod metrics;

#[cfg(windows)]
pub mod hardware;

#[cfg(windows)]
pub mod io_metrics;

#[cfg(windows)]
pub mod media;

#[cfg(windows)]
pub mod launcher;

#[cfg(windows)]
pub mod focus;

#[cfg(windows)]
mod monitors;

#[cfg(windows)]
pub use monitors::enumerate_monitors;

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Result<Vec<MonitorInfo>, MonitorError> {
    Err(MonitorError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_negative_virtual_desktop_coordinates() {
        assert_eq!(
            Bounds::from_edges(-1920, -100, 0, 980),
            Bounds {
                x: -1920,
                y: -100,
                width: 1920,
                height: 1080,
            }
        );
    }

    #[test]
    fn invalid_extents_do_not_wrap() {
        assert_eq!(Bounds::from_edges(10, 10, 5, 3).width, 0);
        assert_eq!(Bounds::from_edges(10, 10, 5, 3).height, 0);
    }
}
