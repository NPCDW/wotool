mod controls;
mod result;
mod settings;
mod update;

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

use anyhow::Result;
#[cfg(windows)]
use cpui::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use cpui::{App, AppControl, Appearance, Bitmap, Color, Options, Theme, Ui, Waker, Window};
use reqwest::blocking::Client;
use wotool::{
    config::{BaiduCloud, Config},
    services::{self, Progress},
};

use crate::desktop::{self, Action, Instance, Store, Tray};
use result::ResultPage;
use settings::Settings;

#[derive(Clone, Copy)]
pub enum Locale {
    English,
    Chinese,
}

impl Locale {
    fn from_config(config: &Config) -> Self {
        if config.common.language == "zh_CN" {
            Self::Chinese
        } else {
            Self::English
        }
    }
    pub fn s<'a>(self, english: &'a str, chinese: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::Chinese => chinese,
        }
    }
    pub fn title(self) -> &'static str {
        self.s("OCR & Translation", "文字识别 / 机器翻译")
    }
    pub fn settings(self) -> &'static str {
        self.s("Settings", "设置")
    }
    fn missing_key(self) -> &'static str {
        self.s(
            "Complete the provider credentials in Settings.",
            "请在设置中补全服务商的接口地址和密钥信息。",
        )
    }
}

fn appearance(config: &Config) -> Appearance {
    match config.common.theme.as_str() {
        "Light" => Appearance::Light,
        "Dark" => Appearance::Dark,
        _ => Appearance::System,
    }
}

fn settings_window() -> Window {
    Window::named("settings")
}
fn result_window() -> Window {
    Window::named("result")
}

enum Event {
    Native(Action),
    Update(update::State),
    Install(Box<cargo_packager_updater::Update>, Vec<u8>),
    Selection(u64, String),
    Recognized(u64, Result<String>),
    Progress(u64, Progress),
    Translated(u64, Result<String>),
    Token(BaiduCloud),
}

#[derive(Clone)]
struct Events {
    sender: Sender<Event>,
    waker: Waker,
}
impl Events {
    fn send(&self, event: Event) {
        if self.sender.send(event).is_ok() {
            self.waker.wake();
        }
    }
}

struct Wotool {
    config: Config,
    store: Store,
    client: Client,
    icon: Bitmap,
    tray: Option<Tray>,
    sender: Sender<Event>,
    receiver: Receiver<Event>,
    settings: Settings,
    result: ResultPage,
    selection_id: u64,
    #[cfg(target_os = "linux")]
    instance: Instance,
    #[cfg(target_os = "linux")]
    error: String,
    #[cfg(windows)]
    raise: Option<Window>,
    #[cfg(windows)]
    trim_on_idle: bool,
}

pub fn run() -> Result<()> {
    let Some(_instance) = Instance::acquire()? else {
        #[cfg(windows)]
        desktop::message("wotool is already running.\n程序已经在运行了。");
        return Ok(());
    };
    let (store, config) = Store::load()?;
    let icon = Bitmap::from_png(include_bytes!("../../assets/icon.png"))?;
    let options = Options::new("wotool")
        .app_id("NPCDW.wotool")
        .icon(icon.clone())
        .appearance(appearance(&config))
        .themes(
            Theme::light()
                .with_accent(Color::hex(0x1468b8))
                .with_radius(8),
            Theme::dark()
                .with_accent(Color::hex(0x78befd))
                .with_radius(8),
        );
    let (sender, receiver) = mpsc::channel();
    let app = Wotool {
        result: ResultPage::new(&config),
        settings: Settings::default(),
        store,
        config,
        client: services::client()?,
        icon,
        tray: None,
        sender,
        receiver,
        selection_id: 0,
        #[cfg(target_os = "linux")]
        instance: _instance,
        #[cfg(target_os = "linux")]
        error: String::new(),
        #[cfg(windows)]
        raise: None,
        #[cfg(windows)]
        trim_on_idle: true,
    };
    cpui::run_in_background(options, app)?;
    Ok(())
}

impl Wotool {
    fn locale(&self) -> Locale {
        Locale::from_config(&self.config)
    }

    fn events(&self, waker: Waker) -> Events {
        Events {
            sender: self.sender.clone(),
            waker,
        }
    }

    fn start(&mut self, app: &mut AppControl<'_>) -> Result<()> {
        let events = self.events(app.waker());
        let on_action = move |action| events.send(Event::Native(action));
        #[cfg(windows)]
        let tray = Tray::new(self.locale(), on_action)?;
        #[cfg(target_os = "linux")]
        let tray = Tray::new(
            self.locale(),
            &self.icon,
            &self.instance,
            app.waker(),
            on_action,
        );
        self.settings.conflicts = tray.register(&self.config.hot_keys);
        #[cfg(windows)]
        if self.settings.conflicts.contains(&true) {
            desktop::message(self.locale().s(
                "Hotkey conflict. Choose another shortcut in Settings.",
                "全局快捷键有冲突，请到设置中重新设置。",
            ));
        }
        self.tray = Some(tray);
        Ok(())
    }

    fn save(&self) -> bool {
        match self.config.save(&self.store.path) {
            Ok(()) => true,
            Err(e) => {
                desktop::message(&format!("{}\n{e:#}", self.store.path.display()));
                false
            }
        }
    }

    fn show_result(&mut self, app: &mut AppControl<'_>) {
        if app.windows().contains(&result_window()) {
            #[cfg(windows)]
            {
                self.raise = Some(result_window());
            }
        } else {
            self.result = ResultPage::new(&self.config);
        }
        app.open_window(
            result_window(),
            Options::new(self.locale().title())
                .icon(self.icon.clone())
                .size(820, 730)
                .min_size(690, 480)
                .centered(),
        );
    }

    fn action(&mut self, action: Action, app: &mut AppControl<'_>) -> Result<()> {
        let tray = self.tray.as_ref().unwrap();
        match action {
            Action::Settings => {
                #[cfg(windows)]
                if app.windows().contains(&settings_window()) {
                    self.raise = Some(settings_window());
                }
                app.open_window(
                    settings_window(),
                    Options::new(self.locale().settings())
                        .icon(self.icon.clone())
                        .size(920, 660)
                        .min_size(770, 500)
                        .centered(),
                );
            }
            Action::Translate => {
                let read_selection = desktop::selection_reader()?;
                self.selection_id += 1;
                let id = self.selection_id;
                let interval = self.config.common.interval;
                let events = self.events(app.waker());
                thread::spawn(move || events.send(Event::Selection(id, read_selection(interval))));
            }
            Action::Screenshot => {
                self.selection_id += 1;
                tray.capture()?;
            }
            Action::Captured(image) => {
                self.show_result(app);
                self.result.set_screenshot(image, &self.config.ocr.options);
                self.recognize(app.waker());
            }
            Action::Recorded(key) => self.end_recording(key),
            #[cfg(target_os = "linux")]
            Action::Error(text) => {
                self.error = text;
                app.open_window(
                    Window::named("error"),
                    Options::new("wotool").size(470, 200).centered(),
                );
            }
            Action::Quit => {
                if !app.windows().contains(&settings_window()) || self.save() {
                    app.quit();
                }
            }
        }
        Ok(())
    }
}

impl App for Wotool {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.tray.is_none()
            && let Err(e) = self.start(app)
        {
            desktop::message(&format!("{e:#}"));
            app.quit();
            return;
        }
        #[cfg(target_os = "linux")]
        self.tray
            .as_ref()
            .unwrap()
            .poll(&self.instance, &mut self.settings.conflicts);
        // CPUI calls update after dropping a closed window's rendering resources.
        #[cfg(windows)]
        if self.trim_on_idle && app.windows().is_empty() {
            desktop::trim_working_set();
            self.trim_on_idle = false;
        }
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                Event::Update(state) => self.settings.update = state,
                Event::Install(update, bytes) => self.install_update(update, bytes),
                Event::Native(action) => {
                    if let Err(e) = self.action(action, app) {
                        desktop::message(&format!("{e:#}"));
                    }
                }
                Event::Selection(id, text) if id == self.selection_id => {
                    self.show_result(app);
                    self.result.cancel_ocr();
                    self.result.source = text;
                    self.translate(app.waker());
                }
                Event::Token(auth) => {
                    let current = &mut self.config.ocr.baidu_cloud;
                    if auth.client_id == current.client_id
                        && auth.client_secret == current.client_secret
                    {
                        *current = auth;
                        self.save();
                    }
                }
                event => self.result.receive(event),
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        #[cfg(target_os = "linux")]
        if ui.window() == Window::named("error") {
            ui.column().fill().p(16).gap(12).children(|ui| {
                ui.scroll().fill().children(|ui| {
                    ui.text(&self.error);
                });
                if ui.button(self.locale().s("OK", "确定")).primary().clicked() {
                    ui.close_window();
                }
            });
            return;
        }
        #[cfg(windows)]
        if self.raise == Some(ui.window()) {
            self.raise = None;
            if let Ok(handle) = ui.window_handle()
                && let RawWindowHandle::Win32(window) = handle.as_raw()
            {
                desktop::bring_to_front(window.hwnd.get() as _);
            }
        }
        if ui.window() == settings_window() {
            self.settings_ui(ui);
        } else {
            self.result_ui(ui);
        }
    }

    fn close_requested(&mut self, window: Window) -> bool {
        if window == settings_window() {
            self.end_recording(None);
            if !self.save() {
                return false;
            }
            self.settings.page = settings::Page::General;
        } else if window == result_window() {
            self.result = ResultPage::new(&self.config);
        }
        #[cfg(windows)]
        {
            self.trim_on_idle = true;
        }
        true
    }
}
