//! Integration tests for `lexicode::settings` and related public constants.
//!
//! These tests never read or write the real `%APPDATA%\LexiCode` directory;
//! they only exercise pure functions, constants, and JSON (de)serialization.

use lexicode::settings::{
    app_data_dir, settings_path, wordbook_path, AnswerStyle, Settings, APP_DIR_NAME,
    DEFAULT_BASE_URL, DEFAULT_MODEL,
};

#[test]
fn defaults_match_the_documented_configuration() {
    let settings = Settings::default();
    assert!(settings.api_key.is_empty());
    assert_eq!(settings.base_url, "https://api.deepseek.com");
    assert_eq!(settings.model, "deepseek-flash");
    assert_eq!(settings.max_tokens, 800);
    assert!((settings.temperature - 0.2).abs() < f32::EPSILON);
    assert!(!settings.auto_save);
    assert_eq!(settings.answer_style, AnswerStyle::Compact);
    assert_eq!(settings.explain_language, "zh-CN");
    assert!(settings.data_dir.is_empty());
    assert!(settings.tts_cache);
    assert_eq!(settings.tts_engine, "auto");
    assert!(settings.conflict_processes.is_empty());
    assert_eq!(settings.theme, "auto");
    assert_eq!(settings.ui_language, "zh-CN");
    assert!(!settings.pinned);
    assert!(!settings.fixed_size);
    assert_eq!(settings.hotkey, "Ctrl+Alt+D");
    assert!(!settings.has_api_key());
    assert_eq!(settings.base_url, DEFAULT_BASE_URL);
    assert_eq!(settings.model, DEFAULT_MODEL);
    assert_eq!(APP_DIR_NAME, "LexiCode");
}

#[test]
fn has_api_key_ignores_whitespace_only_keys() {
    assert!(!Settings::default().has_api_key());

    let blank = Settings {
        api_key: "   \t\n ".to_string(),
        ..Settings::default()
    };
    assert!(!blank.has_api_key());

    let key = Settings {
        api_key: "sk-test".to_string(),
        ..Settings::default()
    };
    assert!(key.has_api_key());

    let padded = Settings {
        api_key: "  sk-test  ".to_string(),
        ..Settings::default()
    };
    assert!(padded.has_api_key());
}

#[test]
fn endpoint_handles_base_url_variants() {
    let endpoint_for = |base_url: &str| {
        let settings = Settings {
            base_url: base_url.to_string(),
            ..Settings::default()
        };
        settings.endpoint()
    };

    assert_eq!(
        endpoint_for("https://api.deepseek.com"),
        "https://api.deepseek.com/chat/completions"
    );
    assert_eq!(
        endpoint_for("https://api.deepseek.com/"),
        "https://api.deepseek.com/chat/completions"
    );
    assert_eq!(
        endpoint_for("https://api.deepseek.com///"),
        "https://api.deepseek.com/chat/completions"
    );
    assert_eq!(
        endpoint_for("https://api.deepseek.com/v1"),
        "https://api.deepseek.com/v1/chat/completions"
    );
    assert_eq!(
        endpoint_for("  https://example.test/v1/  "),
        "https://example.test/v1/chat/completions"
    );
    assert_eq!(
        endpoint_for("https://api.deepseek.com/chat/completions"),
        "https://api.deepseek.com/chat/completions"
    );
    assert_eq!(
        endpoint_for("https://api.deepseek.com/chat/completions/"),
        "https://api.deepseek.com/chat/completions"
    );
}

#[test]
fn settings_json_roundtrips_and_tolerates_missing_or_unknown_fields() {
    let original = Settings {
        api_key: "sk-test".to_string(),
        base_url: "https://example.test/v1/".to_string(),
        model: "custom-model".to_string(),
        max_tokens: 2048,
        temperature: 0.7,
        auto_save: true,
        thinking: false,
        pinned: true,
        fixed_size: true,
        hotkey: "Ctrl+Alt+D".to_string(),
        start_with_windows: true,
        answer_style: AnswerStyle::Detailed,
        explain_language: "en-US".to_string(),
        data_dir: "C:\\LexiCodeData".to_string(),
        tts_cache: false,
        tts_engine: "baidu".to_string(),
        conflict_processes: vec!["YoudaoDict.exe".to_string()],
        theme: "dark".to_string(),
        ui_language: "en-US".to_string(),
    };
    let text = serde_json::to_string_pretty(&original).expect("serialize settings");
    let parsed: Settings = serde_json::from_str(&text).expect("deserialize settings");
    assert_eq!(
        serde_json::to_string_pretty(&parsed).expect("serialize settings"),
        text
    );

    // Missing fields fall back to defaults; unknown fields are ignored instead of failing.
    let partial: Settings = serde_json::from_str(
        r#"{"api_key":"sk-test","base_url":"https://example.test/v1","future_field":true}"#,
    )
    .expect("partial settings should deserialize");
    assert_eq!(partial.api_key, "sk-test");
    assert_eq!(partial.base_url, "https://example.test/v1");
    assert_eq!(partial.model, DEFAULT_MODEL);
    assert_eq!(partial.max_tokens, 800);
    assert!(!partial.auto_save);
    assert_eq!(partial.answer_style, AnswerStyle::Compact);
    assert_eq!(partial.explain_language, "zh-CN");
    assert!(partial.data_dir.is_empty());
    assert!(partial.tts_cache);
    assert_eq!(partial.tts_engine, "auto");
    assert!(partial.conflict_processes.is_empty());
    assert_eq!(partial.theme, "auto");
    assert_eq!(partial.ui_language, "zh-CN");
    // 老版本 settings.json 没有 pinned / fixed_size，反序列化后应为 false。
    assert!(!partial.pinned);
    assert!(!partial.fixed_size);
    assert!(!partial.start_with_windows);

    // Garbage input must not panic the caller; `load` falls back to defaults.
    assert!(serde_json::from_str::<Settings>("{not json").is_err());
}

#[test]
fn data_paths_are_anchored_under_the_app_directory() {
    let dir = app_data_dir();
    assert!(dir.ends_with(APP_DIR_NAME) || dir.ends_with(".lexicode"));
    assert_eq!(settings_path().parent(), Some(dir.as_path()));
    assert_eq!(wordbook_path().parent(), Some(dir.as_path()));
    assert_eq!(
        settings_path().file_name().and_then(|name| name.to_str()),
        Some("settings.json")
    );
    assert_eq!(
        wordbook_path().file_name().and_then(|name| name.to_str()),
        Some("wordbook.db")
    );
}

#[test]
fn hotkey_label_matches_the_registered_shortcut() {
    assert_eq!(lexicode::app::HOTKEY_LABEL, "Ctrl+Alt+D");
}
