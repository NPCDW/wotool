use cpui::{IconName, Ui};
use wotool::config::{Config, Hotkey, Model, Provider, TEMPLATE};

use super::{Locale, Wotool, appearance, controls};
use crate::desktop::{self, Recorder};

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Page {
    #[default]
    General,
    Ocr,
    Translation,
    Hotkeys,
    About,
}

impl Page {
    fn title(self, lang: Locale) -> &'static str {
        match self {
            Self::General => lang.s("General", "常规"),
            Self::Ocr => lang.s("Text recognition", "文字识别"),
            Self::Translation => lang.s("Translation", "机器翻译"),
            Self::Hotkeys => lang.s("Global hotkeys", "全局快捷键"),
            Self::About => lang.s("About", "关于"),
        }
    }
}

#[derive(Default)]
pub(super) struct Settings {
    pub page: Page,
    pub update: super::update::State,
    pub conflicts: [bool; 2],
    recording: Option<(usize, Recorder)>,
}

impl Wotool {
    pub(super) fn settings_ui(&mut self, ui: &mut Ui<'_>) {
        let lang = self.locale();
        ui.set_title(lang.settings());
        ui.row().fill().gap(0).children(|ui| {
            ui.column()
                .w(196)
                .h_fill()
                .px(12)
                .py(20)
                .gap(4)
                .children(|ui| {
                    ui.row().items_center().gap(12).px(8).pb(16).children(|ui| {
                        ui.image(&self.icon).size(32, 32);
                        ui.heading("wotool");
                    });
                    for (page, icon) in [
                        (Page::General, IconName::Settings),
                        (Page::Ocr, IconName::Camera),
                        (Page::Translation, IconName::Globe),
                        (Page::Hotkeys, IconName::Keyboard),
                        (Page::About, IconName::Info),
                    ] {
                        if page == Page::About {
                            ui.spacer();
                            #[cfg(target_os = "linux")]
                            {
                                use desktop::Action;
                                for (label, action) in [
                                    (lang.s("Screenshot OCR", "截图识别"), Action::Screenshot),
                                    (lang.s("Translate selection", "划词翻译"), Action::Translate),
                                    (lang.s("Quit", "退出"), Action::Quit),
                                ] {
                                    if ui.button(label).w_fill().outline().clicked() {
                                        desktop::dispatch(action);
                                    }
                                }
                            }
                        }
                        ui.sidebar_item(&mut self.settings.page, page, page.title(lang))
                            .icon(icon);
                    }
                });
            let page = self.settings.page;
            if page != Page::Hotkeys || !ui.window_focused() {
                self.end_recording(None);
            }
            ui.key(page, |ui| {
                ui.scroll().fill().p(24).gap(16).children(|ui| {
                    ui.title(page.title(lang));
                    match page {
                        Page::General => self.general(ui, lang),
                        Page::Ocr => self.ocr_settings(ui, lang),
                        Page::Translation => self.translation_settings(ui, lang),
                        Page::Hotkeys => self.hotkeys(ui, lang),
                        Page::About => self.about(ui, lang),
                    }
                });
            });
        });
    }

    fn general(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        ui.card().p(16).gap(12).children(|ui| {
            row(
                ui,
                IconName::Power,
                lang.s("Start at sign-in", "开机自启"),
                |ui| {
                    let mut enabled = self.store.autostart;
                    if ui.switch(&mut enabled, "").changed() {
                        match desktop::set_autostart(enabled) {
                            Ok(()) => self.store.autostart = enabled,
                            Err(e) => desktop::message(&e.to_string()),
                        }
                    }
                },
            );
            ui.separator();
            row(
                ui,
                IconName::Globe,
                lang.s("Language", "界面语言"),
                |ui| {
                    ui.column().w(180).children(|ui| {
                        if controls::choice(
                            ui,
                            &mut self.config.common.language,
                            &[("en_US", "English"), ("zh_CN", "简体中文")],
                        ) {
                            self.tray.as_ref().unwrap().set_locale(self.locale());
                            ui.waker().wake();
                        }
                    });
                },
            );
            ui.separator();
            row(ui, IconName::Palette, lang.s("Theme", "主题"), |ui| {
                let themes = [
                    ("Default", lang.s("System", "跟随系统")),
                    ("Light", lang.s("Light", "浅色")),
                    ("Dark", lang.s("Dark", "深色")),
                ];
                ui.column().w(180).children(|ui| {
                    if controls::choice(ui, &mut self.config.common.theme, &themes) {
                        ui.set_appearance(appearance(&self.config));
                    }
                });
            });
            ui.separator();
            row(
                ui,
                IconName::FolderOpen,
                lang.s("Settings file", "配置文件"),
                |ui| {
                    let paths = [
                        (true, lang.s("User folder", "用户目录")),
                        (false, lang.s("App folder", "程序目录")),
                    ];
                    let mut user = self.store.in_user_dir();
                    if ui.select(&mut user, &paths).w(180).changed()
                        && let Err(e) = self.store.relocate(user, &self.config)
                    {
                        desktop::message(&format!("{e:#}"));
                    }
                    if ui
                        .button(lang.s("Show file", "打开位置"))
                        .outline()
                        .clicked()
                        && let Err(e) = self.store.reveal()
                    {
                        desktop::message(&e.to_string());
                    }
                },
            );
            ui.separator();
            row(
                ui,
                IconName::Timer,
                lang.s("Selection delay (ms)", "划词取词延迟（毫秒）"),
                |ui| {
                    ui.number_input(&mut self.config.common.interval, 100..=1000)
                        .w(180)
                        .step(100);
                },
            );
        });
    }

    fn ocr_settings(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        let ocr = &mut self.config.ocr;
        ui.card().p(16).gap(12).children(|ui| {
            ui.heading(lang.s("Default recognition", "默认识别设置"));
            controls::ocr(ui, lang, &mut ocr.options);
        });
        ui.card().p(16).gap(12).children(|ui| {
            provider_title(
                ui,
                lang,
                lang.s("Tencent Cloud", "腾讯云"),
                "https://cloud.tencent.com/document/product/866/35945",
            );
            field(ui, "SecretId", &mut ocr.tencent_cloud.secret_id, false);
            field(ui, "SecretKey", &mut ocr.tencent_cloud.secret_key, true);
            ui.separator();
            provider_title(
                ui,
                lang,
                lang.s("Baidu Cloud", "百度云"),
                "https://cloud.baidu.com/doc/OCR/s/fk3h7xu7h",
            );
            let auth = &mut ocr.baidu_cloud;
            let id_changed = field(ui, "API Key", &mut auth.client_id, false);
            let secret_changed = field(ui, "Secret Key", &mut auth.client_secret, true);
            if id_changed || secret_changed {
                auth.access_token.clear();
            }
            ui.separator();
            provider_title(ui, lang, "SpaceOCR", "https://ocr.space/OCRAPI");
            field(ui, "API Key", &mut ocr.space.api_key, true);
        });
    }

    fn translation_settings(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        let config = &mut self.config.translate;
        ui.card().p(16).gap(12).children(|ui| {
            ui.heading(lang.s("Default translation", "默认翻译设置"));
            controls::translate(ui, lang, &mut config.options, &config.providers);
        });
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.heading(lang.s("AI providers", "AI 服务商"));
            link(
                ui,
                lang.s("Provider list", "服务商列表"),
                "https://github.com/for-the-zero/Free-LLM-Collection",
            );
            ui.spacer();
            if ui
                .button(lang.s("Add provider", "添加服务商"))
                .icon(IconName::Plus)
                .outline()
                .clicked()
            {
                config.providers.push(Provider {
                    models: vec![Model::new("")],
                    ..Provider::default()
                });
            }
        });
        if config.providers.is_empty() {
            ui.text(lang.s(
                "Use an OpenAI-compatible chat completions endpoint.",
                "请填写兼容 OpenAI 的对话补全接口地址。",
            ))
            .muted();
        }
        config
            .providers
            .retain_mut(|provider| provider_card(ui, lang, provider));
        config.options.normalize_ai(&config.providers);
        ui.card().p(16).gap(12).children(|ui| {
            provider_title(
                ui,
                lang,
                lang.s("Baidu Translate", "百度翻译"),
                "https://fanyi-api.baidu.com/product/113",
            );
            field(ui, "AppID", &mut config.baidu.app_id, false);
            field(ui, "SecretKey", &mut config.baidu.app_secret, true);
            ui.separator();
            provider_title(ui, lang, "DeepLX", "https://deeplx.owo.network/");
            field(ui, "URL", &mut config.deeplx.url, false);
            field(ui, "Authorization", &mut config.deeplx.authorization, true);
            ui.separator();
            ui.text(lang.s(
                "Google Translate is free and requires no API key.",
                "谷歌翻译免费使用，无需 API 密钥。",
            ))
            .muted();
        });
    }

    pub(super) fn end_recording(&mut self, key: Option<Hotkey>) {
        let Some((index, _)) = self.settings.recording.take() else {
            return;
        };
        let hotkeys = &mut self.config.hot_keys;
        if let Some(key) = key {
            if index == 0 {
                hotkeys.ocr = key;
            } else {
                hotkeys.get_words_translate = key;
            }
        }
        self.settings.conflicts = self.tray.as_ref().unwrap().register(hotkeys);
    }

    fn hotkeys(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        #[cfg(target_os = "linux")]
        if let Some((_, recorder)) = &self.settings.recording {
            recorder.poll(ui);
        }
        let actions = [
            lang.s("Screenshot OCR", "截图识别"),
            lang.s("Translate selection", "划词翻译"),
        ];
        ui.card().p(16).gap(12).children(|ui| {
            for (index, title) in actions.into_iter().enumerate() {
                let recording = self
                    .settings
                    .recording
                    .as_ref()
                    .is_some_and(|r| r.0 == index);
                row(ui, IconName::Keyboard, title, |ui| {
                    if self.settings.conflicts[index] && !recording {
                        #[cfg(windows)]
                        ui.text(lang.s("Hotkey in use", "快捷键冲突"));
                        #[cfg(target_os = "linux")]
                        ui.text(lang.s("Unavailable", "快捷键不可用"));
                    }
                    let keys = &self.config.hot_keys;
                    let label = if recording {
                        lang.s("Press keys…", "请按下快捷键…")
                    } else if index == 0 {
                        &keys.ocr.text
                    } else {
                        &keys.get_words_translate.text
                    };
                    if ui.button(label).outline().w(200).clicked() {
                        self.end_recording(None);
                        if !recording {
                            match Recorder::start() {
                                Ok(recorder) => {
                                    self.tray.as_ref().unwrap().unregister();
                                    self.settings.recording = Some((index, recorder));
                                }
                                Err(e) => desktop::message(&e.to_string()),
                            }
                        }
                    }
                });
                ui.separator();
            }
            #[cfg(target_os = "linux")]
            ui.text(lang.s(
                "Use F1–F12 or a combination with Ctrl, Alt or Shift. Esc cancels recording. If shortcuts are unavailable, bind wotool --ocr and wotool --translate in your desktop settings.",
                "可使用 F1–F12 或包含 Ctrl、Alt、Shift 的组合键。按 Esc 取消录制。若快捷键不可用，可在系统设置中绑定 wotool --ocr 和 wotool --translate。",
            )).muted();
            #[cfg(windows)]
            ui.text(lang.s(
                "Use F1–F12 or a combination with Ctrl, Alt, Shift or Win. Esc cancels recording.",
                "可使用 F1–F12 或包含 Ctrl、Alt、Shift、Win 的组合键。按 Esc 取消录制。",
            ))
            .muted();
            if ui
                .button(lang.s("Restore defaults", "恢复默认"))
                .icon(IconName::Refresh)
                .outline()
                .clicked()
            {
                self.end_recording(None);
                self.config.hot_keys = Config::parse(TEMPLATE).expect("bundled settings").hot_keys;
                self.settings.conflicts =
                    self.tray.as_ref().unwrap().register(&self.config.hot_keys);
            }
        });
    }

    fn about(&mut self, ui: &mut Ui<'_>, lang: Locale) {
        ui.card().p(20).gap(16).children(|ui| {
            ui.row().w_fill().gap(12).items_center().children(|ui| {
                ui.image(&self.icon).size(48, 48);
                ui.column().gap(4).children(|ui| {
                    ui.heading("wotool");
                    ui.text(env!("CARGO_PKG_VERSION")).muted();
                });
                ui.spacer();
                self.update_controls(ui, lang);
            });
            self.update_message(ui, lang);
            ui.separator();
            link(
                ui,
                lang.s("Releases", "发布页"),
                concat!(env!("CARGO_PKG_REPOSITORY"), "/releases"),
            );
            link(ui, "© NPCDW 2023", "https://github.com/NPCDW");
            link(
                ui,
                "MIT License",
                "https://en.wikipedia.org/wiki/MIT_License",
            );
            link(
                ui,
                env!("CARGO_PKG_REPOSITORY"),
                env!("CARGO_PKG_REPOSITORY"),
            );
            link(ui, "https://www.0520.site", "https://www.0520.site");
            let email = "chenyongli0520@gmail.com";
            if ui.button(email).icon(IconName::Copy).ghost().clicked() {
                ui.copy_text(email);
                ui.toast(lang.s("Email copied", "邮箱地址已复制"));
            }
        });
    }
}

fn row(ui: &mut Ui<'_>, icon: IconName, title: &str, control: impl FnOnce(&mut Ui<'_>)) {
    ui.row()
        .w_fill()
        .gap(12)
        .items_center()
        .h(40)
        .children(|ui| {
            ui.icon(icon);
            ui.text(title);
            ui.spacer();
            control(ui);
        });
}

fn link(ui: &mut Ui<'_>, title: &str, url: &str) {
    if ui
        .button(title)
        .link()
        .icon(IconName::ExternalLink)
        .clicked()
    {
        desktop::open_link(url);
    }
}

fn provider_title(ui: &mut Ui<'_>, lang: Locale, title: &str, url: &str) {
    ui.row().w_fill().items_center().children(|ui| {
        ui.heading(title);
        ui.spacer();
        link(ui, lang.s("Documentation", "接口文档"), url);
    });
}

fn field(ui: &mut Ui<'_>, title: &str, text: &mut String, secret: bool) -> bool {
    let mut changed = false;
    ui.row().w_fill().items_center().gap(12).children(|ui| {
        ui.text(title).w(112);
        let input = ui.text_input(text).w_fill();
        changed = if secret {
            input.password().changed()
        } else {
            input.changed()
        };
    });
    changed
}

fn provider_card(ui: &mut Ui<'_>, lang: Locale, provider: &mut Provider) -> bool {
    let mut keep = true;
    ui.key(&provider.id, |ui| {
        ui.card().p(16).gap(12).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.heading(controls::label(
                    &provider.name,
                    lang.s("New provider", "新服务商"),
                ))
                .truncate();
                ui.spacer();
                if ui
                    .button(lang.s("Remove provider", "删除服务商"))
                    .icon(IconName::Trash)
                    .ghost()
                    .clicked()
                {
                    keep = false;
                }
            });
            field(ui, lang.s("Name", "名称"), &mut provider.name, false);
            field(ui, "URL", &mut provider.url, false);
            field(ui, "API Key", &mut provider.api_key, true);
            provider.models.retain_mut(|model| {
                let mut keep = true;
                ui.key(&model.id, |ui| {
                    ui.row().w_fill().items_center().gap(12).children(|ui| {
                        ui.text(lang.s("Model", "模型")).w(112);
                        ui.text_input(&mut model.name).w_fill();
                        keep = !ui
                            .button(lang.s("Remove", "删除"))
                            .ghost()
                            .icon(IconName::Trash)
                            .clicked();
                    });
                });
                keep
            });
            if ui
                .button(lang.s("Add model", "添加模型"))
                .icon(IconName::Plus)
                .outline()
                .clicked()
            {
                provider.models.push(Model::new(""));
            }
        });
    });
    keep
}
