use std::{cell::Cell, thread, time::Duration};

use anyhow::Result;
use cargo_packager_updater::{Config, Update, UpdateFormat, UpdaterBuilder};
use cpui::Ui;

use super::{Event, Events, Locale, Wotool};

#[derive(Default)]
pub(super) enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Box<Update>),
    Manual(String),
    Downloading(Option<u64>),
    Installed,
    Failed(String),
}

fn check() -> Result<State> {
    let endpoint = option_env!("WOTOOL_UPDATE_ENDPOINT").unwrap_or(concat!(
        env!("CARGO_PKG_REPOSITORY"),
        "/releases/latest/download/updater.json"
    ));
    let config = Config {
        endpoints: vec![endpoint.parse()?],
        pubkey: option_env!("WOTOOL_UPDATE_PUBKEY")
            .unwrap_or_default()
            .trim()
            .to_owned(),
        ..Config::default()
    };
    let updater = UpdaterBuilder::new(env!("CARGO_PKG_VERSION").parse()?, config)
        .timeout(Duration::from_secs(20))
        .build()?;
    Ok(match updater.check()? {
        Some(update) if can_install(&update) => State::Available(Box::new(update)),
        Some(update) => State::Manual(update.version),
        None => State::Current,
    })
}

fn can_install(update: &Update) -> bool {
    if update.config.pubkey.is_empty() {
        return false;
    }
    #[cfg(windows)]
    return matches!(update.format, UpdateFormat::Nsis);
    // Never replace a distro-managed executable with an AppImage.
    #[cfg(target_os = "linux")]
    return matches!(update.format, UpdateFormat::AppImage)
        && crate::desktop::appimage_path().as_ref() == Some(&update.extract_path);
}

fn download(mut update: Box<Update>, events: Events) {
    update.timeout = Some(Duration::from_secs(600));
    let received = Cell::new(0_u64);
    let on_chunk = |size: usize, total: Option<u64>| {
        if let Some(total) = total.filter(|n| *n > 0) {
            let previous = received.get();
            let next = previous + size as u64;
            received.set(next);
            let percent = next * 100 / total;
            if percent != previous * 100 / total {
                events.send(Event::Update(State::Downloading(Some(percent))));
            }
        }
    };
    // The updater verifies the signature before returning the bytes.
    match update.download_extended(on_chunk, || {}) {
        Ok(bytes) => events.send(Event::Install(update, bytes)),
        Err(error) => events.send(Event::Update(State::Failed(error.to_string()))),
    }
}

impl Wotool {
    pub(super) fn install_update(&mut self, update: Box<Update>, bytes: Vec<u8>) {
        // The NSIS updater exits the process as soon as it launches the installer.
        #[cfg(windows)]
        if !self.save() {
            self.settings.update = State::Available(update);
            return;
        }
        self.settings.update = match update.install(bytes) {
            Ok(()) => State::Installed,
            Err(error) => State::Failed(error.to_string()),
        };
    }

    pub(super) fn update_controls(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        match &self.settings.update {
            State::Checking => {
                ui.spinner();
                ui.text(lang.s("Checking…", "正在检查更新…"));
            }
            State::Downloading(percent) => {
                ui.spinner();
                ui.text(lang.s("Downloading and installing…", "正在下载并安装…"));
                if let Some(percent) = percent {
                    ui.text(format!("{percent}%"));
                }
            }
            State::Installed => {
                ui.text(lang.s(
                    "Restart wotool to finish updating.",
                    "请重启 wotool 以完成更新。",
                ));
            }
            State::Available(update) => {
                ui.text(format!(
                    "{} {}",
                    lang.s("New version", "发现新版本"),
                    update.version
                ));
                if ui
                    .button(lang.s("Download and install", "下载并安装"))
                    .primary()
                    .clicked()
                {
                    let update = update.clone();
                    let events = self.events(ui.waker());
                    self.settings.update = State::Downloading(None);
                    thread::spawn(move || download(update, events));
                }
            }
            _ => {
                if matches!(self.settings.update, State::Current) {
                    ui.text(lang.s("Up to date", "已是最新版本")).muted();
                }
                if ui
                    .button(lang.s("Check for updates", "检查更新"))
                    .outline()
                    .clicked()
                {
                    let events = self.events(ui.waker());
                    self.settings.update = State::Checking;
                    thread::spawn(move || {
                        let state =
                            check().unwrap_or_else(|error| State::Failed(format!("{error:#}")));
                        events.send(Event::Update(state));
                    });
                }
            }
        }
    }

    pub(super) fn update_message(&self, ui: &mut Ui<'_>, lang: Locale) {
        match &self.settings.update {
            State::Manual(version) => {
                ui.text(format!(
                    "{} {version}{}",
                    lang.s("New version", "发现新版本"),
                    lang.s(". Download it from Releases.", "，请前往发布页下载。")
                ));
            }
            State::Failed(error) => {
                ui.text(format!(
                    "{} {error}",
                    lang.s("Update failed.", "更新失败。")
                ));
            }
            _ => {}
        }
    }
}
