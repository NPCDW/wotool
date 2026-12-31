use std::{cell::Cell, thread, time::Duration};

use arboard::{Clipboard, GetExtLinux, LinuxClipboardKind};
use cpui::{Key, KeyCode, Mods, Shortcut, Ui, Waker};
use cpui_desktop::{Event, GlobalShortcuts};
use wl_clipboard_rs::paste::{ClipboardType, MimeType, Seat, get_contents};
use wotool::config::{Hotkey, Hotkeys};

use super::{APP_ID, Action, Locale, dispatch};

fn primary_selection() -> anyhow::Result<String> {
    // Falling back to X11 on Wayland can send an unrelated selection to the provider.
    if super::wayland() {
        let (pipe, _) = get_contents(ClipboardType::Primary, Seat::Unspecified, MimeType::Text)?;
        return Ok(std::io::read_to_string(pipe)?);
    }
    Ok(Clipboard::new()?
        .get()
        .clipboard(LinuxClipboardKind::Primary)
        .text()?)
}

pub fn selection_reader() -> anyhow::Result<impl FnOnce(u32) -> String> {
    Ok(|interval: u32| {
        thread::sleep(Duration::from_millis(interval.into()));
        primary_selection().unwrap_or_default().trim().to_owned()
    })
}

// Use the same virtual key numbers as the original settings on Windows.
const NAMED: &[(u32, Key)] = &[
    (8, Key::Backspace),
    (9, Key::Tab),
    (13, Key::Enter),
    (32, Key::Space),
    (33, Key::PageUp),
    (34, Key::PageDown),
    (35, Key::End),
    (36, Key::Home),
    (37, Key::Left),
    (38, Key::Up),
    (39, Key::Right),
    (40, Key::Down),
    (45, Key::Insert),
    (46, Key::Delete),
    (112, Key::F1),
    (113, Key::F2),
    (114, Key::F3),
    (115, Key::F4),
    (116, Key::F5),
    (117, Key::F6),
    (118, Key::F7),
    (119, Key::F8),
    (120, Key::F9),
    (121, Key::F10),
    (122, Key::F11),
    (123, Key::F12),
];
const SYMBOLS: &[(u32, char)] = &[
    (186, ';'),
    (187, '='),
    (188, ','),
    (189, '-'),
    (190, '.'),
    (191, '/'),
    (192, '\x60'),
    (219, '['),
    (220, '\\'),
    (221, ']'),
    (222, '\''),
];

fn shortcut(key: &Hotkey) -> Option<Shortcut> {
    let modifiers = key.modifiers;
    if modifiers & !7 != 0 || (modifiers == 0 && !(112..=123).contains(&key.key)) {
        return None;
    }
    let code = match key.key {
        48..=57 | 65..=90 => KeyCode::from(char::from_u32(key.key)?),
        vk => NAMED
            .iter()
            .find(|(n, _)| *n == vk)
            .map(|(_, k)| KeyCode::Named(*k))
            .or_else(|| {
                SYMBOLS
                    .iter()
                    .find(|(n, _)| *n == vk)
                    .map(|(_, c)| KeyCode::Char(*c))
            })?,
    };
    Some(Shortcut {
        mods: Mods {
            ctrl: modifiers & 2 != 0,
            alt: modifiers & 1 != 0,
            shift: modifiers & 4 != 0,
            cmd: false,
        },
        key: code,
    })
}

fn hotkey(shortcut: Shortcut) -> Option<Hotkey> {
    let key = match shortcut.key {
        KeyCode::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32,
        KeyCode::Char(c) => SYMBOLS.iter().find(|(_, ch)| *ch == c)?.0,
        KeyCode::Named(k) => NAMED.iter().find(|(_, named)| *named == k)?.0,
    };
    let mods = shortcut.mods;
    let modifiers =
        u32::from(mods.alt) | (u32::from(mods.ctrl) << 1) | (u32::from(mods.shift) << 2);
    if modifiers == 0 && !(112..=123).contains(&key) {
        return None;
    }
    Some(Hotkey {
        key,
        modifiers,
        text: shortcut.to_string(),
    })
}

pub struct Recorder;
impl Recorder {
    pub fn start() -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub fn poll(&self, ui: &Ui<'_>) {
        for &pressed in &ui.input().shortcuts {
            if pressed.key == KeyCode::Named(Key::Escape) {
                dispatch(Action::Recorded(None));
                break;
            }
            if let Some(key) = hotkey(pressed) {
                dispatch(Action::Recorded(Some(key)));
                break;
            }
        }
    }
}

pub(super) struct Keys {
    backend: Option<GlobalShortcuts>,
    bound: Cell<[Option<Shortcut>; 2]>,
}

impl Keys {
    pub fn new(waker: Waker) -> Self {
        let backend = GlobalShortcuts::new(APP_ID)
            .inspect_err(|e| eprintln!("Global shortcuts: {e}"))
            .ok();
        if let Some(keys) = &backend {
            keys.wake_with(waker);
        }
        Self {
            backend,
            bound: Cell::default(),
        }
    }

    pub fn unregister(&self) {
        if let Some(keys) = &self.backend {
            for shortcut in self.bound.take().into_iter().flatten() {
                keys.unregister(shortcut);
            }
        }
    }

    pub fn register(&self, config: &Hotkeys, lang: Locale) -> [bool; 2] {
        self.unregister();
        let Some(keys) = &self.backend else {
            return [true; 2];
        };
        let bindings = [
            (&config.ocr, lang.s("Screenshot OCR", "截图识别")),
            (
                &config.get_words_translate,
                lang.s("Translate selection", "划词翻译"),
            ),
        ]
        .map(|(key, label)| {
            let binding = shortcut(key)?;
            keys.register(binding, label)
                .inspect_err(|e| eprintln!("{binding}: {e}"))
                .ok()?;
            Some(binding)
        });
        self.bound.set(bindings);
        bindings.map(|key| key.is_none())
    }

    pub fn poll(&self, conflicts: &mut [bool; 2]) {
        let Some(keys) = &self.backend else { return };
        for event in keys.events() {
            let binding = match event {
                Event::Pressed(key) | Event::Rejected(key) => key,
                _ => continue,
            };
            let mut bound = self.bound.get();
            let Some(index) = bound.iter().position(|key| *key == Some(binding)) else {
                continue;
            };
            if matches!(event, Event::Rejected(_)) {
                conflicts[index] = true;
                bound[index] = None;
                self.bound.set(bound);
            } else {
                dispatch(if index == 0 {
                    Action::Screenshot
                } else {
                    Action::Translate
                });
            }
        }
    }
}

#[test]
fn windows_keys_round_trip_without_losing_modifiers() {
    let config = wotool::config::Config::parse(wotool::config::TEMPLATE).unwrap();
    assert_eq!(shortcut(&config.hot_keys.ocr), Some(Shortcut::new(Key::F4)));
    assert_eq!(
        shortcut(&config.hot_keys.get_words_translate),
        Some(Shortcut::new(Key::F2))
    );
    for name in ["ctrl-shift-s", "alt-left", "ctrl-3", "ctrl-.", "f12"] {
        let pressed = Shortcut::parse(name).unwrap();
        assert_eq!(shortcut(&hotkey(pressed).unwrap()), Some(pressed));
    }
    assert!(hotkey(Shortcut::new('q')).is_none());
    let mut key = config.hot_keys.ocr;
    key.modifiers = 8;
    assert!(shortcut(&key).is_none());
}
