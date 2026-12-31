use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use cpui::{IconName, Ui, Waker};
use wotool::{
    config::{Config, Engine, OcrOptions, TranslationOptions, Translator},
    services::{self, Progress},
};

use super::{Event, Wotool, controls};
use crate::desktop::Image;

// A result window may close and reopen while old requests are still in flight.
fn next_job() -> u64 {
    static JOB: AtomicU64 = AtomicU64::new(1);
    JOB.fetch_add(1, Ordering::Relaxed)
}

pub(super) struct ResultPage {
    image: Option<Arc<Image>>,
    pub source: String,
    ocr_error: Option<String>,
    output: String,
    ocr: OcrOptions,
    translation: TranslationOptions,
    ocr_job: Option<u64>,
    translation_job: Option<u64>,
    thinking: bool,
    follow_stream: bool,
}

impl ResultPage {
    pub fn new(config: &Config) -> Self {
        Self {
            image: None,
            source: String::new(),
            ocr_error: None,
            output: String::new(),
            ocr: config.ocr.options.clone(),
            translation: config.translate.options.clone(),
            ocr_job: None,
            translation_job: None,
            thinking: false,
            follow_stream: false,
        }
    }

    pub fn set_screenshot(&mut self, image: Image, defaults: &OcrOptions) {
        self.image = Some(Arc::new(image));
        self.ocr.clone_from(defaults);
    }

    pub fn cancel_ocr(&mut self) {
        self.ocr_job = None;
        self.ocr_error = None;
    }

    pub fn receive(&mut self, event: Event) {
        match event {
            Event::Recognized(id, result) if self.ocr_job == Some(id) => {
                self.ocr_job = None;
                match result {
                    Ok(text) => self.source = text,
                    Err(error) => self.ocr_error = Some(format!("{error:#}")),
                }
            }
            Event::Progress(id, progress) if self.translation_job == Some(id) => match progress {
                Progress::Thinking => self.thinking = true,
                Progress::Delta(delta) => {
                    self.output.push_str(&delta);
                    self.follow_stream = true;
                }
            },
            Event::Translated(id, result) if self.translation_job == Some(id) => {
                self.translation_job = None;
                self.output = result.unwrap_or_else(|e| format!("{e:#}"));
                self.thinking = false;
            }
            _ => {}
        }
    }
}

impl Wotool {
    pub(super) fn recognize(&mut self, waker: Waker) {
        let lang = self.locale();
        let Some(image) = self.result.image.clone() else {
            crate::desktop::message(lang.s("No screenshot found.", "未发现截图。"));
            return;
        };
        let config = self.config.ocr.clone();
        let options = self.result.ocr.clone();
        let ready = match options.engine {
            Engine::TencentCloud => {
                !config.tencent_cloud.secret_id.is_empty()
                    && !config.tencent_cloud.secret_key.is_empty()
            }
            Engine::BaiduCloud => {
                !config.baidu_cloud.client_id.is_empty()
                    && !config.baidu_cloud.client_secret.is_empty()
            }
            Engine::SpaceOcr => !config.space.api_key.is_empty(),
        };
        self.result.cancel_ocr();
        self.result.translation_job = None;
        self.result.output.clear();
        self.result.thinking = false;
        self.result.source.clear();
        if !ready {
            self.result.ocr_error = Some(lang.missing_key().into());
            return;
        }
        let id = next_job();
        self.result.ocr_job = Some(id);
        let client = self.client.clone();
        let events = self.events(waker);
        thread::spawn(move || {
            let result = image.jpeg().and_then(|jpeg| {
                services::recognize(&client, &config, &options, &jpeg, |token| {
                    events.send(Event::Token(token))
                })
            });
            events.send(Event::Recognized(id, result));
        });
    }

    pub(super) fn translate(&mut self, waker: Waker) {
        let lang = self.locale();
        self.result.translation_job = None;
        self.result.output.clear();
        self.result.thinking = false;
        let text = self.result.source.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let config = self.config.translate.clone();
        self.result.translation.normalize_ai(&config.providers);
        let options = self.result.translation.clone();
        let ready = match options.engine {
            Translator::GoogleCloud => true,
            Translator::Deeplx => !config.deeplx.url.is_empty(),
            Translator::BaiduAi => {
                !config.baidu.app_id.is_empty() && !config.baidu.app_secret.is_empty()
            }
            Translator::Ai if config.providers.is_empty() => {
                self.result.output = lang
                    .s(
                        "Add an AI provider and model in Settings.",
                        "请先到设置中添加 AI 翻译服务商与模型。",
                    )
                    .into();
                return;
            }
            Translator::Ai => config.providers.iter().any(|p| {
                p.id == options.provider
                    && !p.url.is_empty()
                    && !p.api_key.is_empty()
                    && p.models
                        .iter()
                        .any(|m| m.id == options.model && !m.name.is_empty())
            }),
        };
        if !ready {
            self.result.output = lang.missing_key().into();
            return;
        }
        let id = next_job();
        self.result.translation_job = Some(id);
        let client = self.client.clone();
        let events = self.events(waker);
        thread::spawn(move || {
            let result = services::translate(&client, &config, &options, &text, |progress| {
                events.send(Event::Progress(id, progress))
            });
            events.send(Event::Translated(id, result));
        });
    }

    pub(super) fn result_ui(&mut self, ui: &mut Ui<'_>) {
        let lang = self.locale();
        ui.set_title(lang.title());
        let default = lang.s("Set as default", "设为默认");
        ui.column().fill().p(20).gap(12).children(|ui| {
            controls::ocr(ui, lang, &mut self.result.ocr);
            ui.row().w_fill().gap(12).children(|ui| {
                ui.heading(lang.s("Source text", "原文"));
                if self.result.ocr_job.is_some() {
                    ui.spinner();
                    ui.text(lang.s("Recognizing…", "识别中…")).muted();
                }
                ui.spacer();
                let mut same = self.config.ocr.options == self.result.ocr;
                let disabled = same;
                if ui.checkbox(&mut same, default).disabled(disabled).changed() {
                    self.config.ocr.options = self.result.ocr.clone();
                    self.save();
                }
                if ui
                    .button(lang.s("Recognize again", "重新识别"))
                    .icon(IconName::Refresh)
                    .outline()
                    .clicked()
                {
                    self.recognize(ui.waker());
                }
            });
            if let Some(error) = self.result.ocr_error.take() {
                ui.toast(error).warning();
            }
            if ui
                .textarea(&mut self.result.source)
                .h_fill()
                .placeholder(lang.s("Enter or paste text to translate", "输入或粘贴要翻译的文字"))
                .changed()
            {
                self.result.cancel_ocr();
            }
            self.result
                .translation
                .normalize_ai(&self.config.translate.providers);
            controls::translate(
                ui,
                lang,
                &mut self.result.translation,
                &self.config.translate.providers,
            );
            ui.row().w_fill().gap(12).children(|ui| {
                ui.heading(lang.s("Translation", "译文"));
                if self.result.translation_job.is_some() {
                    ui.spinner();
                    if self.result.output.is_empty() {
                        ui.text(if self.result.thinking {
                            lang.s("Thinking…", "思考中…")
                        } else {
                            lang.s("Translating…", "翻译中…")
                        })
                        .muted();
                    }
                }
                ui.spacer();
                let current = &self.result.translation;
                let saved = &mut self.config.translate.options;
                let mut same = if current.engine == Translator::Ai {
                    saved == current
                } else {
                    current.engine == saved.engine
                        && current.source == saved.source
                        && current.target == saved.target
                };
                let disabled = same;
                if ui.checkbox(&mut same, default).disabled(disabled).changed() {
                    if current.engine == Translator::Ai {
                        saved.clone_from(current);
                    } else {
                        saved.engine = current.engine;
                        saved.source.clone_from(&current.source);
                        saved.target.clone_from(&current.target);
                    }
                    self.save();
                }
                if ui
                    .button(lang.s("Translate", "翻译"))
                    .icon(IconName::Globe)
                    .primary()
                    .clicked()
                {
                    self.translate(ui.waker());
                }
            });
            let response = ui.textarea(&mut self.result.output).h_fill().response();
            if response.changed() {
                self.result.translation_job = None;
            }
            if std::mem::take(&mut self.result.follow_stream) {
                let end = self.result.output.len();
                ui.select_text(&response, end..end);
            }
        });
    }
}
