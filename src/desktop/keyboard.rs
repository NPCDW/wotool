use std::{
    io,
    mem::{size_of, zeroed},
    ptr::null_mut,
    thread,
    time::Duration,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{
        DataExchange::*,
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
use wotool::config::Hotkey;

use super::{Action, dispatch};

pub fn selection_reader() -> io::Result<impl FnOnce(u32) -> String> {
    // Keep focus on the source application until it has handled Ctrl+Insert.
    let keys = [
        (VK_CONTROL, true),
        (VK_MENU, true),
        (VK_LWIN, true),
        (VK_RWIN, true),
        (VK_SHIFT, true),
        (VK_CONTROL, false),
        (VK_INSERT, false),
        (VK_INSERT, true),
        (VK_CONTROL, true),
    ];
    let inputs = keys.map(|(key, release)| {
        // SAFETY: all unset KEYBDINPUT fields are zero and the union tag is keyboard.
        let mut input: INPUT = unsafe { zeroed() };
        input.r#type = INPUT_KEYBOARD;
        input.Anonymous.ki.wVk = key;
        let mut flags = if release { KEYEVENTF_KEYUP } else { 0 };
        if key == VK_INSERT {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        input.Anonymous.ki.dwFlags = flags;
        input
    });
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != inputs.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(move |interval| read_selection(sequence, interval))
}

fn read_selection(sequence: u32, interval: u32) -> String {
    thread::sleep(Duration::from_millis(interval.into()));
    // Do not submit stale clipboard contents if the foreground application ignored the copy.
    for _ in 0..6 {
        // SAFETY: bound the read by the allocation, even for malformed clipboard text.
        unsafe {
            if GetClipboardSequenceNumber() != sequence && OpenClipboard(null_mut()) != 0 {
                let data = GetClipboardData(13); // CF_UNICODETEXT
                let mut result = String::new();
                if !data.is_null() {
                    let size = GlobalSize(data);
                    let ptr = GlobalLock(data).cast::<u16>();
                    if !ptr.is_null() {
                        let units = std::slice::from_raw_parts(ptr, size / 2);
                        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                        result = String::from_utf16_lossy(&units[..end]).trim().into();
                        GlobalUnlock(data);
                    }
                }
                CloseClipboard();
                return result;
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    String::new()
}

// Only the focused settings window receives key events during recording. Keep the original
// virtual key code (including OEM and keypad keys) in Setting.json.
pub struct Recorder(HWND);
impl Recorder {
    pub fn start() -> io::Result<Self> {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_null() || unsafe { SetWindowSubclass(hwnd, Some(record), 1, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(hwnd))
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.0, Some(record), 1);
        }
    }
}

unsafe extern "system" fn record(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg != WM_KEYDOWN && msg != WM_SYSKEYDOWN {
        return unsafe { DefSubclassProc(hwnd, msg, wp, lp) };
    }
    let key = wp as u16;
    if key == VK_ESCAPE {
        dispatch(Action::Recorded(None));
        return 0;
    }
    if matches!(key, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
        return 0;
    }
    let mut modifiers = 0;
    let mut text = String::new();
    for (vk, flag, label) in [
        (VK_CONTROL, MOD_CONTROL, "Ctrl"),
        (VK_SHIFT, MOD_SHIFT, "Shift"),
        (VK_MENU, MOD_ALT, "Alt"),
        (VK_LWIN, MOD_WIN, "Win"),
        (VK_RWIN, MOD_WIN, "Win"),
    ] {
        if modifiers & flag == 0 && unsafe { GetKeyState(vk.into()) } < 0 {
            modifiers |= flag;
            text.push_str(label);
            text.push_str(" + ");
        }
    }
    if modifiers == 0 && !(VK_F1..=VK_F12).contains(&key) {
        return 0;
    }
    let mut buf = [0; 80];
    let len = unsafe { GetKeyNameTextW(lp as i32, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        text.push_str(&String::from_utf16_lossy(&buf[..len as usize]));
    } else {
        text.push_str(&format!("VK {key}"));
    }
    dispatch(Action::Recorded(Some(Hotkey {
        modifiers,
        key: key.into(),
        text,
    })));
    0
}
