use wotool::config::{Config, Engine, TEMPLATE, Translator};

#[test]
fn winui_template_selects_valid_ocr_and_translation_defaults() {
    let config = Config::parse(TEMPLATE).unwrap();
    assert!(config.ocr.options.engine == Engine::TencentCloud);
    assert_eq!(config.ocr.options.mode, "GeneralBasicOcr");
    assert_eq!(config.translate.options.source, "auto");
    assert_eq!(config.translate.options.target, "Chinese");
    assert!(config.translate.options.streaming);
    assert_eq!(config.hot_keys.ocr.key, 115);
    assert_eq!(config.hot_keys.get_words_translate.key, 113);
}

#[test]
fn legacy_settings_migrate_once_and_survive_replacement() -> anyhow::Result<()> {
    let legacy = r#"{
        "Common": {"language":"zh_CN", "WordSelectionInterval":"550"},
        "Ocr": {"defaultOcrProvide":"SpaceOcr", "defaultOcrType":"Engine5",
                "defaultOcrLanguage":"chs", "SpaceOCR":{"apiKey":"ocr-key"}},
        "Translate": {"defaultTranslateProvide":"OpenAi",
            "OpenAi": {"Url":"https://example.com/chat/completions", "ApiKey":"key", "Model":"demo"}},
        "HotKeys": {"Ocr":{"Key":"81", "Modifiers":6, "Text":"Ctrl + Shift + Q"}}
    }"#;
    let mut config = Config::parse(&format!("\u{feff}{legacy}"))?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("配置/Setting.json");
    config.save(&path)?;
    config.common.theme = "Dark".into();
    config.save(&path)?;
    let loaded = Config::load(&path)?;
    assert_eq!(loaded.common.language, "zh_CN");
    assert_eq!(loaded.common.theme, "Dark");
    assert_eq!(loaded.common.interval, 550);
    assert_eq!(loaded.ocr.options.language, "chs");
    assert_eq!(loaded.ocr.options.mode, "Engine5");
    assert_eq!(loaded.ocr.space.api_key, "ocr-key");
    assert_eq!(loaded.hot_keys.ocr.modifiers, 6);
    assert_eq!(loaded.hot_keys.ocr.key, 81);
    let t = loaded.translate;
    assert!(t.options.engine == Translator::Ai);
    assert_eq!(t.providers.len(), 1);
    let provider = &t.providers[0];
    assert_eq!(provider.url, "https://example.com/chat/completions");
    assert_eq!(provider.api_key, "key");
    assert_eq!(provider.models[0].name, "demo");
    assert_eq!(provider.id, config.translate.options.provider);
    assert_eq!(provider.models[0].id, config.translate.options.model);
    assert!(t.options == config.translate.options);
    Ok(())
}

#[test]
fn deleting_a_selected_model_or_provider_picks_a_valid_default() {
    let mut t = Config::parse(
        r#"{"Translate": {
        "AiProviders": [{"Id":"a", "Models":[{"Id":"m1"}]},
                        {"Id":"b", "Models":[{"Id":"m2"},{"Id":"m3"}]}],
        "defaultAiProvider":"b", "defaultAiModel":"m3", "defaultAiStreaming":false
    }}"#,
    )
    .unwrap()
    .translate;
    assert_eq!(t.options.model, "m3");
    assert!(!t.options.streaming);
    t.providers[1].models.pop();
    t.options.normalize_ai(&t.providers);
    assert_eq!(t.options.model, "m2");
    t.providers.pop();
    t.options.normalize_ai(&t.providers);
    assert_eq!(t.options.provider, "a");
    assert_eq!(t.options.model, "m1");
    t.options.normalize_ai(&[]);
    assert!(t.options.provider.is_empty() && t.options.model.is_empty());
}

#[test]
fn translation_languages_respect_provider_direction() {
    for code in ["EN-GB", "EN-US", "PT-BR", "PT-PT"] {
        assert!(!Translator::Deeplx.languages(true).any(|c| c.0 == code));
        assert!(Translator::Deeplx.languages(false).any(|c| c.0 == code));
    }
    for engine in [Translator::Ai, Translator::GoogleCloud, Translator::BaiduAi] {
        assert!(engine.languages(true).any(|c| c.0 == "auto"));
        assert!(!engine.languages(false).any(|c| c.0 == "auto"));
    }
}
