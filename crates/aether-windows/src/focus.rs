//! Foreground-change wakeups for existing worker threads.
//! No injection, foreground-window retention, or new polling thread.

use std::{
    cell::Cell,
    marker::PhantomData,
    rc::Rc,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, WAIT_FAILED, WAIT_TIMEOUT},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            DispatchMessageW, EVENT_SYSTEM_FOREGROUND, MSG, MWMO_INPUTAVAILABLE,
            MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
            WINEVENT_OUTOFCONTEXT,
        },
    },
};

thread_local! {
    static CHANGED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // Out-of-context notifications are delivered on the registering thread.
    // Coalesce to one bit; no OS queries, locks, logging or HWND storage.
    CHANGED.with(|changed| changed.set(true));
}

pub struct FocusWake {
    hook: HWINEVENTHOOK,
    // Registration and cleanup must remain on the same worker thread.
    _thread_bound: PhantomData<Rc<()>>,
}

impl FocusWake {
    pub fn new(enabled: bool) -> Self {
        CHANGED.with(|changed| changed.set(false));
        let hook = if enabled {
            // SAFETY: static callback with the WinEventProc ABI. No module is
            // required for an out-of-context callback; all processes/threads.
            unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    std::ptr::null_mut(),
                    Some(on_foreground),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            }
        } else {
            std::ptr::null_mut()
        };
        Self {
            hook,
            _thread_bound: PhantomData,
        }
    }

    pub fn active(&self) -> bool {
        !self.hook.is_null()
    }

    /// Pump the registering thread's message queue until a foreground event
    /// or deadline. A bounded timeout also covers missed events and shutdown.
    pub fn wait(&self, duration: Duration) {
        if !self.active() {
            std::thread::sleep(duration);
            return;
        }
        if CHANGED.with(|changed| changed.replace(false)) {
            return;
        }
        let deadline = Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return;
            }
            let millis = remaining.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32;
            // SAFETY: zero handles, null array; the callback runs on this
            // worker's message queue. MSG is initialized before use.
            unsafe {
                let result = MsgWaitForMultipleObjectsEx(
                    0,
                    std::ptr::null(),
                    millis,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
                if result == WAIT_TIMEOUT {
                    return;
                }
                if result == WAIT_FAILED {
                    std::thread::sleep(remaining);
                    return;
                }
                let mut message: MSG = std::mem::zeroed();
                // Bound each drain so noisy queues cannot starve recovery.
                for _ in 0..64 {
                    if PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) == 0 {
                        break;
                    }
                    DispatchMessageW(&message);
                }
            }
            if CHANGED.with(|changed| changed.replace(false)) {
                return;
            }
        }
    }
}

impl Drop for FocusWake {
    fn drop(&mut self) {
        if self.active() {
            // SAFETY: same thread that owns the successful registration.
            unsafe { UnhookWinEvent(self.hook) };
        }
    }
}
