use std::{
    env,
    ffi::OsString,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
};

use anyhow::{Context, Result};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND},
        System::{
            ProcessStatus::K32EmptyWorkingSet,
            Threading::{CreateEventW, GetCurrentProcess},
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                HWND_NOTOPMOST, HWND_TOPMOST, MB_OK, MessageBoxW, SW_SHOWNORMAL, SWP_NOMOVE,
                SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
            },
        },
    },
    core::w,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub(super) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

pub fn message(text: &str) {
    // SAFETY: both strings are terminated and live through the modal call.
    unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), w!("wotool"), MB_OK);
    }
}

pub fn trim_working_set() {
    // SAFETY: the pseudo-handle belongs to this process and needs no closing.
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

// CPUI restores minimized windows, but after a hotkey the previous app may still cover them.
pub fn bring_to_front(hwnd: HWND) {
    // SAFETY: the handle comes from the current CPUI frame. Raise it once, then
    // immediately return it to the normal window band without moving or resizing it.
    unsafe {
        for after in [HWND_TOPMOST, HWND_NOTOPMOST] {
            SetWindowPos(hwnd, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
        SetForegroundWindow(hwnd);
    }
}

pub fn open_link(url: &str) {
    // SAFETY: only the application's fixed links are passed here.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        message(url);
    }
}

pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> io::Result<Option<Self>> {
        // Use the original event name so older installations and this build share the guard.
        let handle = unsafe { CreateEventW(null(), 0, 0, w!("wotool")) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let owned = Self(handle);
        Ok((unsafe { GetLastError() } != ERROR_ALREADY_EXISTS).then_some(owned))
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: acquire returned an owned handle.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

const SETTINGS: &str = r"SOFTWARE\NPCDW\wotool";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

pub(super) fn user_path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context("Missing LOCALAPPDATA")?)
            .join(r"NPCDW\wotool\Config\Setting.json"),
    )
}

pub(super) fn saved_path() -> Result<Option<PathBuf>> {
    let (settings, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS)?;
    match settings.get_value::<OsString, _>("config_path") {
        Ok(path) if !path.is_empty() => Ok(Some(PathBuf::from(path))),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(None),
    }
}

pub(super) fn remember_path(path: &Path) -> Result<()> {
    let (settings, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS)?;
    settings.set_value("config_path", &path.as_os_str())?;
    Ok(())
}

pub(super) fn autostart_enabled() -> Result<bool> {
    Ok(RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|key| key.get_value::<OsString, _>("wotool"))
        .is_ok())
}

pub(super) fn reveal(path: &Path) -> Result<()> {
    Command::new("explorer.exe")
        .arg("/select,")
        .arg(path)
        .spawn()?;
    Ok(())
}

pub fn set_autostart(enabled: bool) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if enabled {
        let mut command = OsString::from("\"");
        command.push(env::current_exe()?);
        command.push("\"");
        key.set_value("wotool", &command)?;
    } else if let Err(e) = key.delete_value("wotool")
        && e.kind() != ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(())
}
