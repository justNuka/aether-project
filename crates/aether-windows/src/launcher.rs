//! Fixed Windows launcher targets. No generic shell execution API.

use std::{ffi::OsString, os::windows::ffi::{OsStrExt, OsStringExt}, path::PathBuf, ptr};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    System::SystemInformation::GetWindowsDirectoryW,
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
    let length = unsafe { GetWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if length == 0 || length >= buffer.len() {
        return Err("Windows directory unavailable".into());
    }
    let path = PathBuf::from(OsString::from_wide(&buffer[..length])).join("explorer.exe");
    Ok(path.as_os_str().encode_wide().chain(Some(0)).collect())
}

pub fn launch(target: LaunchTarget) -> Result<(), String> {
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
