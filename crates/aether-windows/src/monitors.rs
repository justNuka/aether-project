use std::{mem::size_of, ptr};

use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
};

use crate::{Bounds, MonitorError, MonitorInfo};

#[derive(Default)]
struct Enumeration {
    monitors: Vec<MonitorInfo>,
    failed: bool,
}

fn bounds(rect: RECT) -> Bounds {
    Bounds::from_edges(rect.left, rect.top, rect.right, rect.bottom)
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> i32 {
    // SAFETY: EnumDisplayMonitors invokes this callback synchronously with the
    // exclusive pointer supplied by enumerate_monitors; it never escapes.
    let output = unsafe { &mut *(data as *mut Enumeration) };
    // SAFETY: MONITORINFOEXW is a C structure with only integer/array fields.
    let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: The header is the first field of the extended structure and
    // cbSize describes the full writable buffer expected by GetMonitorInfoW.
    if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) } == 0 {
        output.failed = true;
        return 0;
    }

    let mut dpi_x = 0;
    let mut dpi_y = 0;
    // SAFETY: the monitor is valid for this callback and both outputs are
    // writable u32 values. DPI is diagnostic only; failure is not fatal.
    let dpi_ok =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } >= 0;
    let device_end = info
        .szDevice
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(info.szDevice.len());
    output.monitors.push(MonitorInfo {
        device: String::from_utf16_lossy(&info.szDevice[..device_end]),
        primary: info.monitorInfo.dwFlags & 1 != 0,
        bounds: bounds(info.monitorInfo.rcMonitor),
        work_area: bounds(info.monitorInfo.rcWork),
        dpi_x: (dpi_ok && dpi_x > 0).then_some(dpi_x),
        dpi_y: (dpi_ok && dpi_y > 0).then_some(dpi_y),
    });
    1
}

pub fn enumerate_monitors() -> Result<Vec<MonitorInfo>, MonitorError> {
    let mut output = Enumeration::default();
    // SAFETY: null DC/clip select all monitors. The stack context remains
    // valid and uniquely borrowed throughout the synchronous enumeration.
    let success = unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(collect_monitor),
            (&mut output as *mut Enumeration) as LPARAM,
        )
    };
    if output.failed {
        return Err(MonitorError::MonitorInfoFailed);
    }
    if success == 0 {
        return Err(MonitorError::EnumerationFailed);
    }
    output.monitors.sort_by(|a, b| {
        b.primary
            .cmp(&a.primary)
            .then(a.bounds.x.cmp(&b.bounds.x))
            .then(a.bounds.y.cmp(&b.bounds.y))
            .then(a.device.cmp(&b.device))
    });
    Ok(output.monitors)
}
