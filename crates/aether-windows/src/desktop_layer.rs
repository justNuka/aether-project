//! Experimental desktop hosting. No private Explorer messages or mutations
//! of Explorer-owned windows. Only the Aether preview HWND is modified.

use std::ptr::{null, null_mut};

use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, POINT, RECT, SetLastError},
    Graphics::Gdi::ScreenToClient,
    UI::{
        HiDpi::{AreDpiAwarenessContextsEqual, GetWindowDpiAwarenessContext},
        WindowsAndMessaging::{
            EnumWindows, FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetClientRect,
            GetParent, GetShellWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
            HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible,
            SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_CHILD,
            WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
        },
    },
};

const PROGMAN: &[u16] = &[80, 114, 111, 103, 109, 97, 110, 0];
const WORKERW: &[u16] = &[87, 111, 114, 107, 101, 114, 87, 0];
const DEFVIEW: &[u16] = &[
    83, 72, 69, 76, 76, 68, 76, 76, 95, 68, 101, 102, 86, 105, 101, 119, 0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopHost {
    parent: isize,
    after: isize,
    process: u32,
}

fn process_id(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: writable PID output, no dereference of the HWND.
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    pid
}

fn child(parent: HWND, class: &[u16]) -> HWND {
    // SAFETY: class is one of our NUL-terminated constants.
    unsafe { FindWindowExW(parent, null_mut(), class.as_ptr(), null()) }
}

fn is_shell_window(window: HWND, pid: u32) -> bool {
    !window.is_null() && pid != 0 && process_id(window) == pid
}

#[derive(Default)]
struct Search {
    pid: u32,
    host: Option<DesktopHost>,
}

unsafe extern "system" fn legacy_host(window: HWND, data: LPARAM) -> i32 {
    // SAFETY: synchronous EnumWindows callback with our exclusive stack pointer.
    let search = unsafe { &mut *(data as *mut Search) };
    if !is_shell_window(window, search.pid) || child(window, DEFVIEW).is_null() {
        return 1;
    }
    // SAFETY: only query an existing top-level WorkerW.
    let worker = unsafe { FindWindowExW(null_mut(), window, WORKERW.as_ptr(), null()) };
    if is_shell_window(worker, search.pid)
        && child(worker, DEFVIEW).is_null()
        && unsafe { IsWindowVisible(worker) } != 0
    {
        search.host = Some(DesktopHost {
            parent: worker as isize,
            after: 0,
            process: search.pid,
        });
        return 0;
    }
    1
}

pub fn find_desktop_host() -> Option<DesktopHost> {
    // SAFETY: query existing desktop hierarchy only.
    let pid = process_id(unsafe { GetShellWindow() });
    if pid == 0 {
        return None;
    }
    let progman = unsafe { FindWindowW(PROGMAN.as_ptr(), null()) };
    if is_shell_window(progman, pid) {
        let icons = child(progman, DEFVIEW);
        let worker = child(progman, WORKERW);
        // Raised desktop: add a child behind the icon view without moving
        // the shell's own wallpaper or icon windows.
        if is_shell_window(icons, pid) && is_shell_window(worker, pid) {
            return Some(DesktopHost {
                parent: progman as isize,
                after: icons as isize,
                process: pid,
            });
        }
    }
    let mut search = Search { pid, host: None };
    // SAFETY: EnumWindows does not retain the stack pointer after returning.
    unsafe { EnumWindows(Some(legacy_host), (&mut search as *mut Search) as LPARAM) };
    search.host
}

pub fn is_owned_window(handle: isize) -> bool {
    let window = handle as HWND;
    // SAFETY: query validity and ownership.
    (unsafe { IsWindow(window) != 0 }) && process_id(window) == std::process::id()
}

pub fn is_attached(handle: isize, host: DesktopHost) -> bool {
    is_owned_window(handle)
        && is_shell_window(host.parent as HWND, host.process)
        // SAFETY: query only.
        && unsafe { GetParent(handle as HWND) } == host.parent as HWND
}

/// Attach a hidden Aether-owned preview on its GUI thread. On failure, the
/// caller must destroy the partly modified HWND and create an independent one.
pub fn attach_preview(handle: isize, host: DesktopHost) -> Result<(), &'static str> {
    if !is_owned_window(handle) {
        return Err("invalidWindow");
    }
    if find_desktop_host() != Some(host) {
        return Err("hostUnavailable");
    }
    let window = handle as HWND;
    let parent = host.parent as HWND;
    // SAFETY: HWND ownership and parent identity checked above. All writable
    // pointers are to local initialized C structures. Mutations affect only
    // the preview. Cross-process DPI mismatch is rejected before parenting.
    unsafe {
        let window_dpi = GetWindowDpiAwarenessContext(window);
        let parent_dpi = GetWindowDpiAwarenessContext(parent);
        if window_dpi.is_null()
            || parent_dpi.is_null()
            || AreDpiAwarenessContextsEqual(window_dpi, parent_dpi) == 0
        {
            return Err("dpiMismatch");
        }
        let mut rect: RECT = std::mem::zeroed();
        let mut client: RECT = std::mem::zeroed();
        if GetWindowRect(window, &mut rect) == 0 || GetClientRect(parent, &mut client) == 0 {
            return Err("outsideHost");
        }
        let width = rect.right.saturating_sub(rect.left);
        let height = rect.bottom.saturating_sub(rect.top);
        let mut origin = POINT {
            x: rect.left,
            y: rect.top,
        };
        if ScreenToClient(parent, &mut origin) == 0
            || width <= 0
            || height <= 0
            || origin.x < client.left
            || origin.y < client.top
            || origin.x.saturating_add(width) > client.right
            || origin.y.saturating_add(height) > client.bottom
        {
            return Err("outsideHost");
        }
        let style = GetWindowLongPtrW(window, GWL_STYLE);
        SetLastError(0);
        if SetWindowLongPtrW(
            window,
            GWL_STYLE,
            (style | WS_CHILD as isize) & !(WS_POPUP as isize),
        ) == 0
            && GetLastError() != 0
        {
            return Err("styleFailed");
        }
        SetLastError(0);
        if SetParent(window, parent).is_null() && GetLastError() != 0 {
            return Err("parentingFailed");
        }
        if GetParent(window) != parent {
            return Err("parentingFailed");
        }
        if SetWindowPos(
            window,
            host.after as HWND,
            origin.x,
            origin.y,
            width,
            height,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        ) == 0
        {
            return Err("positionFailed");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePreviewState {
    pub visible: bool,
    pub minimized: bool,
    pub click_through: bool,
    pub attached: bool,
    pub shown: bool,
}

pub fn inspect_preview(handle: isize, host: Option<DesktopHost>) -> Option<NativePreviewState> {
    if !is_owned_window(handle) {
        return None;
    }
    let hwnd = handle as HWND;
    // SAFETY: read-only queries of the validated Aether-owned window.
    unsafe {
        Some(NativePreviewState {
            visible: IsWindowVisible(hwnd) != 0,
            minimized: IsIconic(hwnd) != 0,
            click_through: GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TRANSPARENT as isize
                != 0,
            attached: host.is_some_and(|host| is_attached(handle, host)),
            shown: GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_VISIBLE as isize != 0,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PreviewOrder {
    Attached,
    Bottom,
    Normal,
    Top,
}

/// Restore only the owned preview, without taking focus. For child windows,
/// preserve the sibling order chosen during desktop attachment.
pub fn present_preview(handle: isize, order: PreviewOrder) -> Result<(), &'static str> {
    if !is_owned_window(handle) {
        return Err("invalidWindow");
    }
    let hwnd = handle as HWND;
    let (after, extra_flags) = match order {
        PreviewOrder::Attached => (null_mut(), SWP_NOZORDER),
        PreviewOrder::Bottom => (HWND_BOTTOM, 0),
        PreviewOrder::Normal => (HWND_NOTOPMOST, 0),
        PreviewOrder::Top => (HWND_TOPMOST, 0),
    };
    // SAFETY: only the validated Aether preview is shown/reordered; no move,
    // resize, activation or change to any Explorer-owned window.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if SetWindowPos(
            hwnd,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | extra_flags,
        ) == 0
        {
            return Err("positionFailed");
        }
    }
    Ok(())
}
