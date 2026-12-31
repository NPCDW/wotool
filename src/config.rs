use std::{fs, io::Write, path::Path};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::languages::{AUTO, Choice, SPACE};

pub const TEMPLATE: &str = include_str!("../assets/Setting.json");

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Config {
    pub common: Common,
    pub ocr: Ocr,
    pub translate: Translate,
    pub hot_keys: Hotkeys,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Common {
    #[serde(rename = "WordSelectionInterval")]
    pub interval: u32,
    pub language: String,
    pub theme: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    BaiduCloud,
    TencentCloud,
    #[serde(alias = "SpaceOCR")]
    SpaceOcr,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrOptions {
    #[serde(rename = "defaultOcrProvide")]
    pub engine: Engine,
    #[serde(rename = "defaultOcrType")]
    pub mode: String,
    #[serde(rename = "defaultOcrLanguage")]
    pub language: String,
}

impl Engine {
    pub fn modes(self) -> &'static [Choice] {
        match self {
            Self::BaiduCloud => &[
                ("GeneralBasic", "General", "通用"),
                ("AccurateBasic", "Accurate", "高精度"),
                ("Handwriting", "Handwriting", "手写体"),
            ],
            Self::TencentCloud => &[
                ("GeneralBasicOcr", "General", "通用"),
                ("GeneralAccurateOcr", "Accurate", "高精度"),
                ("GeneralHandwritingOcr", "Handwriting", "手写体"),
            ],
            Self::SpaceOcr => &[
                ("Engine1", "Engine 1", "引擎 1"),
                ("Engine2", "Engine 2", "引擎 2"),
                ("Engine3", "Engine 3", "引擎 3"),
                ("Engine5", "Engine 5", "引擎 5"),
            ],
        }
    }

    pub fn languages(self) -> &'static [Choice] {
        if self == Self::SpaceOcr { SPACE } else { AUTO }
    }
}

impl OcrOptions {
    pub fn normalize(&mut self) {
        normalize_code(&mut self.mode, self.engine.modes().iter());
        normalize_code(&mut self.language, self.engine.languages().iter());
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Ocr {
    #[serde(flatten)]
    pub options: OcrOptions,
    pub baidu_cloud: BaiduCloud,
    pub tencent_cloud: TencentCloud,
    #[serde(rename = "SpaceOCR")]
    pub space: SpaceOcr,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BaiduCloud {
    pub client_id: String,
    pub client_secret: String,
    pub access_token: String,
    pub access_token_expires_time: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TencentCloud {
    pub secret_id: String,
    pub secret_key: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SpaceOcr {
    #[serde(rename = "apiKey")]
    pub api_key: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Translator {
    BaiduAi,
    GoogleCloud,
    Deeplx,
    #[serde(other)]
    Ai,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationOptions {
    #[serde(rename = "defaultTranslateProvide")]
    pub engine: Translator,
    #[serde(rename = "defaultTranslateSourceLanguage")]
    pub source: String,
    #[serde(rename = "defaultTranslateTargetLanguage")]
    pub target: String,
    #[serde(rename = "defaultAiProvider")]
    pub provider: String,
    #[serde(rename = "defaultAiModel")]
    pub model: String,
    #[serde(rename = "defaultAiStreaming")]
    pub streaming: bool,
}

fn normalize_code(value: &mut String, mut options: impl Iterator<Item = &'static Choice> + Clone) {
    // The WinUI template uses GeneralBasicOCR and the older zh target for AI.
    if let Some(choice) = options.clone().find(|c| c.0.eq_ignore_ascii_case(value)) {
        *value = choice.0.into();
    } else if let Some(first) = options.next() {
        *value = first.0.into();
    }
}

impl TranslationOptions {
    pub fn normalize_languages(&mut self) {
        normalize_code(&mut self.source, self.engine.languages(true));
        normalize_code(&mut self.target, self.engine.languages(false));
    }

    pub fn normalize_ai(&mut self, providers: &[Provider]) {
        let current = providers
            .iter()
            .find(|p| p.id == self.provider)
            .or(providers.first());
        let Some(provider) = current else {
            self.provider.clear();
            self.model.clear();
            return;
        };
        self.provider.clone_from(&provider.id);
        if !provider.models.iter().any(|m| m.id == self.model) {
            self.model = provider
                .models
                .first()
                .map(|m| m.id.clone())
                .unwrap_or_default();
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Translate {
    #[serde(flatten)]
    pub options: TranslationOptions,
    #[serde(rename = "BaiduAI")]
    pub baidu: BaiduAi,
    pub deeplx: Deeplx,
    #[serde(rename = "AiProviders")]
    pub providers: Vec<Provider>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BaiduAi {
    pub app_id: String,
    pub app_secret: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Deeplx {
    pub url: String,
    pub authorization: String,
}

pub fn new_id() -> String {
    Uuid::new_v4().simple().to_string()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub url: String,
    pub api_key: String,
    pub models: Vec<Model>,
}

impl Default for Provider {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: String::new(),
            url: String::new(),
            api_key: String::new(),
            models: Vec::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Model {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(default)]
    pub name: String,
}

impl Model {
    pub fn new(name: &str) -> Self {
        Self {
            id: new_id(),
            name: name.to_owned(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Hotkeys {
    pub ocr: Hotkey,
    pub get_words_translate: Hotkey,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Hotkey {
    pub modifiers: u32,
    pub key: u32,
    pub text: String,
}

// Fill only missing fields. Several generations of Setting.json predate AI, SpaceOCR and themes.
fn fill_defaults(data: &mut Value, template: Value) {
    if data.is_null() {
        *data = template;
    } else if let (Some(map), Some(defaults)) = (data.as_object_mut(), template.as_object()) {
        for (key, value) in defaults {
            fill_defaults(map.entry(key).or_insert(Value::Null), value.clone());
        }
    } else if template.is_number()
        && let Some(n) = data.as_str().and_then(|s| s.parse::<u32>().ok())
    {
        *data = n.into();
    }
}

impl Config {
    pub fn parse(json: &str) -> Result<Self> {
        let mut data: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
        anyhow::ensure!(data.is_object(), "Invalid Setting.json");
        fill_defaults(&mut data, serde_json::from_str(TEMPLATE)?);
        let legacy = data
            .pointer_mut("/Translate/OpenAi")
            .map(Value::take)
            .unwrap_or_default();
        let mut config: Config = serde_json::from_value(data)?;
        let t = &mut config.translate;
        if t.providers.is_empty() && legacy.is_object() {
            let url = legacy["Url"].as_str().unwrap_or_default();
            let key = legacy["ApiKey"].as_str().unwrap_or_default();
            if !url.trim().is_empty() || !key.trim().is_empty() {
                let mut provider = Provider {
                    name: "OpenAI".into(),
                    url: url.into(),
                    api_key: key.into(),
                    ..Provider::default()
                };
                if let Some(name) = legacy["Model"].as_str().filter(|s| !s.trim().is_empty()) {
                    provider.models.push(Model::new(name));
                }
                t.providers.push(provider);
            }
        }
        t.options.normalize_ai(&t.providers);
        t.options.normalize_languages();
        config.ocr.options.normalize();
        config.common.interval = config.common.interval.clamp(100, 1000);
        config.common.language = if config.common.language.starts_with("zh") {
            "zh_CN"
        } else {
            "en_US"
        }
        .into();
        Ok(config)
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| path.display().to_string())?;
        Self::parse(&text).with_context(|| path.display().to_string())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().context("Invalid settings path")?;
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}
