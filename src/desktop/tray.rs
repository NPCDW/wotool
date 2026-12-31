use std::{
    cell::Cell,
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};
use wotool::config::Hotkeys;

use super::{ACTIONS, Action, capture, dispatch, wide};
use crate::Locale;

const CALLBACK: u32 = WM_APP + 1;
const TRANSLATE: usize = 1;
const SCREENSHOT: usize = 2;
const SETTINGS: usize = 3;
const QUIT: usize = 4;

thread_local! {
    static LANGUAGE: Cell<Locale> = const { Cell::new(Locale::English) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

pub struct Tray(HWND);

impl Tray {
    pub fn new(
        locale: Locale,
        on_action: impl Fn(Action) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        LANGUAGE.set(locale);
        let _ = ACTIONS.set(Box::new(on_action));
        // SAFETY: this hidden top-level window runs on the CPUI thread and receives Explorer's broadcasts.
        unsafe {
            TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let module = GetModuleHandleW(null());
            let mut class: WNDCLASSW = zeroed();
            class.hInstance = module;
            class.lpszClassName = w!("WotoolTray");
            class.lpfnWndProc = Some(window_proc);
            class.hCursor = LoadCursorW(module, 102usize as _);
            if class.hCursor.is_null() {
                class.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
            }
            if RegisterClassW(&class) == 0 {
                return Err(io::Error::last_os_error());
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.lpszClassName,
                w!("wotool"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            let tray = Self(hwnd);
            if !icon(hwnd, NIM_ADD, true) {
                return Err(io::Error::other("Shell_NotifyIconW failed"));
            }
            Ok(tray)
        }
    }

    pub fn set_locale(&self, locale: Locale) {
        LANGUAGE.set(locale);
        icon(self.0, NIM_MODIFY, false);
    }

    pub fn capture(&self) -> io::Result<()> {
        capture::start(self.0)
    }

    pub fn unregister(&self) {
        // SAFETY: both hotkeys belong to this window and this thread.
        unsafe {
            UnregisterHotKey(self.0, SCREENSHOT as i32);
            UnregisterHotKey(self.0, TRANSLATE as i32);
        }
    }

    pub fn register(&self, hotkeys: &Hotkeys) -> [bool; 2] {
        self.unregister();
        [
            (SCREENSHOT, &hotkeys.ocr),
            (TRANSLATE, &hotkeys.get_words_translate),
        ]
        .map(|(id, hotkey)| {
            // SAFETY: the registration is released on rebind or tray teardown.
            hotkey.key != 0
                && unsafe {
                    RegisterHotKey(
                        self.0,
                        id as i32,
                        hotkey.modifiers | MOD_NOREPEAT,
                        hotkey.key,
                    ) == 0
                }
        })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.unregister();
        icon(self.0, NIM_DELETE, false);
        // SAFETY: this object owns the hidden window.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

// On 32-bit Windows the tray structure is packed. Build each field in aligned memory.
fn icon_text<const N: usize>(text: &str) -> [u16; N] {
    let mut buffer = [0; N];
    for (slot, unit) in buffer[..N - 1].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
    buffer
}

fn icon(hwnd: HWND, operation: u32, notify: bool) -> bool {
    let lang = LANGUAGE.get();
    // SAFETY: Windows copies the data before returning. LoadIcon returns a shared resource.
    unsafe {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = CALLBACK;
        data.hIcon = LoadIconW(GetModuleHandleW(null()), 101usize as _);
        data.szTip = icon_text(lang.title());
        if notify {
            data.uFlags |= NIF_INFO;
            data.dwInfoFlags = NIIF_INFO;
            data.szInfoTitle = icon_text(lang.title());
            data.szInfo = icon_text(lang.s("wotool is running", "程序开始运行"));
        }
        Shell_NotifyIconW(operation, &data) != 0
    }
}

fn menu(hwnd: HWND) {
    let lang = LANGUAGE.get();
    // SAFETY: the popup and each label live until their respective Win32 call completes.
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return;
        }
        for (id, label) in [
            (TRANSLATE, lang.s("Translate selection", "划词翻译")),
            (SCREENSHOT, lang.s("Screenshot OCR", "文字识别")),
            (0, ""),
            (SETTINGS, lang.s("Settings", "设置")),
            (QUIT, lang.s("Exit", "退出")),
        ] {
            AppendMenuW(
                popup,
                if id == 0 { MF_SEPARATOR } else { MF_STRING },
                id,
                wide(label).as_ptr(),
            );
        }
        let mut point: POINT = zeroed();
        GetCursorPos(&mut point);
        let previous = GetForegroundWindow();
        SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        ) as usize;
        DestroyMenu(popup);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        if command == TRANSLATE && !previous.is_null() {
            SetForegroundWindow(previous);
        }
        route(command);
    }
}

fn route(command: usize) {
    match command {
        TRANSLATE => dispatch(Action::Translate),
        SCREENSHOT => dispatch(Action::Screenshot),
        SETTINGS => dispatch(Action::Settings),
        QUIT => dispatch(Action::Quit),
        _ => {}
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY if !capture::active() => route(wp),
        CALLBACK => match lp as u32 {
            WM_LBUTTONUP | NIN_BALLOONUSERCLICK => dispatch(Action::Settings),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        },
        m if m != 0 && m == TASKBAR_CREATED.get() => {
            icon(hwnd, NIM_ADD, false);
        }
        _ if capture::handle(hwnd, msg, wp, lp) => {}
        WM_CLOSE => {}
        // SAFETY: forward unchanged native arguments for all other messages.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}
