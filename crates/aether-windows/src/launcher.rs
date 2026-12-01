//! Fixed Windows launcher targets. No generic shell execution API.

use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr,
};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    System::{
        Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
        SystemInformation::GetSystemWindowsDirectoryW,
    },
    UI::Shell::ShellExecuteW,
    UI::WindowsAndMessaging::SW_SHOWNORMAL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchTarget {
    Explorer,
    Settings,
}

fn explorer_path() -> Result<Vec<u16>, String> {
    let mut buffer = vec![0_u16; 32768];
    // SAFETY: the buffer is writable for exactly the declared length.
    let length = unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if length == 0 || length >= buffer.len() {
        return Err("Windows directory unavailable".into());
    }
    let path = PathBuf::from(OsString::from_wide(&buffer[..length])).join("explorer.exe");
    Ok(path.as_os_str().encode_wide().chain(Some(0)).collect())
}

pub fn launch(target: LaunchTarget) -> Result<(), String> {
    // A fresh short-lived STA avoids coupling shell extensions to Tauri's
    // GUI thread or to the apartment model of the async command executor.
    std::thread::Builder::new()
        .name("aether-dock-launch".into())
        .spawn(move || {
            // SAFETY: this is a fresh thread; the matching uninitialize runs
            // on this same thread only after a successful initialization.
            let result = unsafe {
                CoInitializeEx(
                    ptr::null(),
                    (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
                )
            };
            if result < 0 {
                return Err("Windows shell apartment unavailable".into());
            }
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    // SAFETY: balances the successful call on this thread.
                    unsafe { CoUninitialize() };
                }
            }
            let _apartment = Apartment;
            launch_in_apartment(target)
        })
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|_| "Windows launcher worker failed".to_owned())?
}

fn launch_in_apartment(target: LaunchTarget) -> Result<(), String> {
    let file = match target {
        LaunchTarget::Explorer => explorer_path()?,
        LaunchTarget::Settings => "ms-settings:".encode_utf16().chain(Some(0)).collect(),
    };
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    // SAFETY: both UTF-16 strings are NUL-terminated and live for the call.
    // No arguments, working directory, elevation verb or user-supplied path.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("Windows could not open the launcher target".into());
    }
    Ok(())
}
