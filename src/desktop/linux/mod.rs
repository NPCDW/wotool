mod capture;
mod keyboard;
pub(super) mod storage;

use std::{cell::Cell, env, ffi::OsStr, process::Command, thread};

use anyhow::Result;
use cpui::{Bitmap, Waker};
use cpui_desktop::{Acquired, SingleInstance, TrayEvent, TrayItem, TrayMenu};
use wotool::config::Hotkeys;

use super::{ACTIONS, Action, dispatch};
use crate::Locale;
pub use keyboard::{Recorder, selection_reader};

const APP_ID: &str = "NPCDW.wotool";

fn wayland() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()))
}

pub fn message(text: &str) {
    eprintln!("wotool: {text}");
    dispatch(Action::Error(text.to_owned()));
}

fn open(target: &OsStr) -> Result<()> {
    let mut child = Command::new("xdg-open").arg(target).spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn open_link(url: &str) {
    if let Err(e) = open(url.as_ref()) {
        message(&format!("{url}\n{e}"));
    }
}

pub struct Instance(SingleInstance);

impl Instance {
    pub fn acquire() -> Result<Option<Self>> {
        let Acquired::Held(instance) = SingleInstance::acquire(APP_ID)? else {
            return Ok(None);
        };
        if env::args_os().nth(1).as_deref() == Some(OsStr::new("--quit")) {
            return Ok(None);
        }
        anyhow::ensure!(
            wayland() || env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()),
            "Start wotool in a Wayland or X11 desktop session.\n请在 Wayland 或 X11 图形桌面中启动 wotool。"
        );
        Ok(Some(Self(instance)))
    }
}

fn launch(argument: Option<&OsStr>, show_settings: bool) {
    match argument.and_then(OsStr::to_str) {
        Some("--ocr") => dispatch(Action::Screenshot),
        Some("--translate") => dispatch(Action::Translate),
        Some("--quit") => dispatch(Action::Quit),
        Some("--background") => (),
        _ if show_settings => dispatch(Action::Settings),
        _ => (),
    }
}

pub struct Tray {
    icon: Option<cpui_desktop::Tray>,
    keys: keyboard::Keys,
    locale: Cell<Locale>,
}

impl Tray {
    pub fn new(
        locale: Locale,
        icon: &Bitmap,
        instance: &Instance,
        waker: Waker,
        on_action: impl Fn(Action) + Send + Sync + 'static,
    ) -> Self {
        let _ = ACTIONS.set(Box::new(on_action));
        instance.0.wake_with(waker.clone());
        let icon = cpui_desktop::Tray::new(APP_ID, icon)
            .inspect_err(|e| eprintln!("Tray: {e}"))
            .ok();
        if let Some(tray) = &icon {
            tray.wake_with(waker.clone());
            tray.set_tooltip("wotool");
        }
        let tray = Self {
            icon,
            keys: keyboard::Keys::new(waker),
            locale: Cell::new(locale),
        };
        tray.set_locale(locale);
        // GNOME without an indicator extension has no notification area.
        launch(env::args_os().nth(1).as_deref(), tray.icon.is_none());
        tray
    }

    pub fn set_locale(&self, locale: Locale) {
        self.locale.set(locale);
        if let Some(tray) = &self.icon {
            tray.set_menu(
                &TrayMenu::new()
                    .item(TrayItem::new("ocr", locale.s("Screenshot OCR", "截图识别")))
                    .item(TrayItem::new(
                        "translate",
                        locale.s("Translate selection", "划词翻译"),
                    ))
                    .separator()
                    .item(TrayItem::new("settings", locale.settings()))
                    .item(TrayItem::new("quit", locale.s("Quit", "退出"))),
            );
        }
    }

    pub fn register(&self, hotkeys: &Hotkeys) -> [bool; 2] {
        self.keys.register(hotkeys, self.locale.get())
    }

    pub fn unregister(&self) {
        self.keys.unregister();
    }

    pub fn poll(&self, instance: &Instance, conflicts: &mut [bool; 2]) {
        for activation in instance.0.activations() {
            launch(activation.args().first().map(|a| a.as_os_str()), true);
        }
        self.keys.poll(conflicts);
        if let Some(tray) = &self.icon {
            for event in tray.events() {
                match event {
                    TrayEvent::Clicked => dispatch(Action::Settings),
                    TrayEvent::Menu(id) => match id.as_str() {
                        "ocr" => dispatch(Action::Screenshot),
                        "translate" => dispatch(Action::Translate),
                        "settings" => dispatch(Action::Settings),
                        "quit" => dispatch(Action::Quit),
                        _ => (),
                    },
                    _ => (),
                }
            }
        }
    }

    pub fn capture(&self) -> Result<()> {
        capture::start()
    }
}
