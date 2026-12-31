//! The same provider controls edit stored defaults and per-result overrides.
use cpui::{IconName, Ui};
use wotool::{
    config::{Engine, OcrOptions, Provider, TranslationOptions, Translator},
    languages::Choice,
};

use super::Locale;

pub fn choice(ui: &mut Ui<'_>, value: &mut String, options: &[(&str, &str)]) -> bool {
    let mut selected = value.as_str();
    if ui
        .select(&mut selected, options)
        .w_fill()
        .disabled(options.len() < 2)
        .changed()
    {
        *value = selected.to_owned();
        return true;
    }
    false
}

fn localized(
    ui: &mut Ui<'_>,
    lang: Locale,
    value: &mut String,
    items: impl Iterator<Item = &'static Choice>,
) {
    let labels: Vec<_> = items
        .map(|(code, en, zh)| (*code, lang.s(en, zh)))
        .collect();
    choice(ui, value, &labels);
}

pub fn ocr(ui: &mut Ui<'_>, lang: Locale, options: &mut OcrOptions) {
    let engines = [
        (Engine::BaiduCloud, lang.s("Baidu Cloud", "百度云")),
        (Engine::TencentCloud, lang.s("Tencent Cloud", "腾讯云")),
        (Engine::SpaceOcr, "SpaceOCR"),
    ];
    ui.row().gap(8).w_fill().children(|ui| {
        if ui.select(&mut options.engine, &engines).w_fill().changed() {
            options.normalize();
        }
        localized(ui, lang, &mut options.mode, options.engine.modes().iter());
        localized(
            ui,
            lang,
            &mut options.language,
            options.engine.languages().iter(),
        );
    });
}

pub fn translate(
    ui: &mut Ui<'_>,
    lang: Locale,
    options: &mut TranslationOptions,
    providers: &[Provider],
) {
    let engines = [
        (Translator::BaiduAi, lang.s("Baidu Translate", "百度翻译")),
        (
            Translator::GoogleCloud,
            lang.s("Google Translate", "谷歌翻译"),
        ),
        (Translator::Deeplx, "DeepLX"),
        (Translator::Ai, lang.s("AI translation", "AI 翻译")),
    ];
    ui.row().gap(8).w_fill().children(|ui| {
        if ui.select(&mut options.engine, &engines).w_fill().changed() {
            options.normalize_languages();
        }
        if options.engine == Translator::Ai {
            let mut names: Vec<_> = providers
                .iter()
                .map(|p| (p.id.as_str(), label(&p.name, lang.s("Provider", "服务商"))))
                .collect();
            if names.is_empty() {
                names.push(("", lang.s("No providers", "未添加服务商")));
            }
            if choice(ui, &mut options.provider, &names) {
                options.normalize_ai(providers);
            }
            let mut models: Vec<_> = providers
                .iter()
                .find(|p| p.id == options.provider)
                .into_iter()
                .flat_map(|p| &p.models)
                .map(|m| (m.id.as_str(), label(&m.name, lang.s("Model", "模型"))))
                .collect();
            if models.is_empty() {
                models.push(("", lang.s("No models", "未添加模型")));
            }
            choice(ui, &mut options.model, &models);
            ui.checkbox(&mut options.streaming, lang.s("Stream", "流式输出"));
        }
    });
    ui.row().gap(8).w_fill().children(|ui| {
        localized(
            ui,
            lang,
            &mut options.source,
            options.engine.languages(true),
        );
        ui.icon(IconName::ArrowRight);
        localized(
            ui,
            lang,
            &mut options.target,
            options.engine.languages(false),
        );
    });
}

pub fn label<'a>(name: &'a str, fallback: &'a str) -> &'a str {
    if name.trim().is_empty() {
        fallback
    } else {
        name
    }
}
