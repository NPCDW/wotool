#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod keyboard;
#[cfg(target_os = "linux")]
mod linux;
mod store;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod windows;

use std::sync::OnceLock;
use wotool::config::Hotkey;

#[cfg(windows)]
pub use keyboard::{Recorder, selection_reader};
#[cfg(target_os = "linux")]
pub use linux::storage::appimage_path;
#[cfg(target_os = "linux")]
pub use linux::{Instance, Recorder, Tray, message, open_link, selection_reader};
pub use store::{Store, set_autostart};
#[cfg(windows)]
pub use tray::Tray;
#[cfg(windows)]
use windows::wide;
#[cfg(windows)]
pub use windows::{Instance, bring_to_front, message, open_link, trim_working_set};

pub struct Image {
    bgra: Vec<u8>,
    width: u16,
    height: u16,
}

impl Image {
    pub fn jpeg(&self) -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        jpeg_encoder::Encoder::new(&mut bytes, 90).encode(
            &self.bgra,
            self.width,
            self.height,
            jpeg_encoder::ColorType::Bgra,
        )?;
        Ok(bytes)
    }
}

pub enum Action {
    Settings,
    Translate,
    Screenshot,
    Captured(Image),
    Recorded(Option<Hotkey>),
    #[cfg(target_os = "linux")]
    Error(String),
    Quit,
}

// Native callbacks and capture workers queue work for the CPUI thread.
static ACTIONS: OnceLock<Box<dyn Fn(Action) + Send + Sync>> = OnceLock::new();
pub fn dispatch(action: Action) {
    if let Some(send) = ACTIONS.get() {
        send(action);
    }
}
