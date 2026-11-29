//! Independent desktop overlay. Explorer is queried, never modified.
//! Only Aether-owned preview HWNDs may be shown or reordered.

use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetParent, GetShellWindow,
        GetWindowLongPtrW, GetWindowThreadProcessId, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST,
        IsIconic, IsWindow, IsWindowVisible, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SetWindowPos, ShowWindow, WS_CHILD, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_VISIBLE,
    },
};

fn process_id(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: writable PID output; HWND is an opaque handle.
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    pid
}

pub fn is_owned_window(handle: isize) -> bool {
    let window = handle as HWND;
    // SAFETY: read-only validity and process ownership query.
    (unsafe { IsWindow(window) != 0 }) && process_id(window) == std::process::id()
}

/// Best-effort signal, not a guarantee that a particular monitor is uncovered.
/// Treat unknown foreground windows conservatively as ordinary applications.
pub fn desktop_is_foreground() -> bool {
    // SAFETY: read-only shell/window queries and a writable class name buffer.
    unsafe {
        let foreground = GetForegroundWindow();
        let shell = GetShellWindow();
        if foreground.is_null() || shell.is_null() {
            return false;
        }
        if foreground == shell {
            return true;
        }
        let shell_pid = process_id(shell);
        if shell_pid == 0 || process_id(foreground) != shell_pid {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(foreground, class.as_mut_ptr(), class.len() as i32);
        if len <= 0 {
            return false;
        }
        matches!(
            String::from_utf16_lossy(&class[..len as usize]).as_str(),
            "Progman" | "WorkerW" | "SHELLDLL_DefView"
        )
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePreviewState {
    pub visible: bool,
    pub minimized: bool,
    pub click_through: bool,
    pub attached: bool,
    pub shown: bool,
    pub topmost: bool,
}

pub fn inspect_preview(handle: isize) -> Option<NativePreviewState> {
    if !is_owned_window(handle) {
        return None;
    }
    let hwnd = handle as HWND;
    // SAFETY: read-only queries of the validated Aether-owned window.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let extended_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let parent = GetParent(hwnd);
        let shell_pid = process_id(GetShellWindow());
        Some(NativePreviewState {
            visible: IsWindowVisible(hwnd) != 0,
            minimized: IsIconic(hwnd) != 0,
            click_through: extended_style & WS_EX_TRANSPARENT as isize != 0,
            attached: style & WS_CHILD as isize != 0
                && !parent.is_null()
                && shell_pid != 0
                && process_id(parent) == shell_pid,
            shown: style & WS_VISIBLE as isize != 0,
            topmost: extended_style & WS_EX_TOPMOST as isize != 0,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PreviewOrder {
    Bottom,
    Normal,
    Top,
}

/// Restore the owned top-level preview without taking focus.
pub fn present_preview(handle: isize, order: PreviewOrder) -> Result<(), &'static str> {
    if !is_owned_window(handle) {
        return Err("invalidWindow");
    }
    let hwnd = handle as HWND;
    let after = match order {
        PreviewOrder::Bottom => HWND_BOTTOM,
        PreviewOrder::Normal => HWND_NOTOPMOST,
        PreviewOrder::Top => HWND_TOPMOST,
    };
    // SAFETY: only the validated Aether preview is shown/reordered.
    unsafe {
        // A healthy window only needs its Z-order adjusted.
        if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        if SetWindowPos(
            hwnd,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        ) == 0
        {
            return Err("positionFailed");
        }
    }
    Ok(())
}
