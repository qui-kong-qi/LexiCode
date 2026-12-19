//! Regression integration tests for the fixes landed after the first review round.
//!
//! These tests exercise the public `lexicode::wordbook` and `lexicode::settings`
//! APIs only. They are offline, never start the GUI, and never read or write the
//! real `%APPDATA%\LexiCode` directory; temporary files live under the OS temp
//! directory and are removed at the end of each test.

use lexicode::settings::{Settings, DEFAULT_BASE_URL, DEFAULT_MODEL};
use lexicode::wordbook::Wordbook;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(tag: &str, extension: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "lexicode-regression-{}-{tag}-{serial}-{nanos}.{extension}",
        std::process::id()
    ))
}

#[test]
fn csv_export_import_preserves_explanation_exactly() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let tricky = "借用,\"引用\"\n第二行";
    wb.upsert("borrow", tricky).expect("upsert borrow");
    wb.upsert("getUserById", "按 id 获取用户")
        .expect("upsert identifier");
    wb.upsert("a,b", "含逗号的词条").expect("upsert comma term");
    wb.upsert("empty", "").expect("upsert empty explanation");

    let path = temp_path("roundtrip", "csv");
    assert_eq!(wb.export_csv(&path).expect("export csv"), 4);

    let other = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert_eq!(other.import_csv(&path).expect("import csv"), 4);
    assert_eq!(other.count().expect("count"), 4);

    for (term, expected) in [
        ("borrow", tricky),
        ("getUserById", "按 id 获取用户"),
        ("a,b", "含逗号的词条"),
        ("empty", ""),
    ] {
        let entry = other
            .find(term)
            .expect("find")
            .unwrap_or_else(|| panic!("{term} should be imported"));
        assert_eq!(
            entry.explanation, expected,
            "explanation for {term} must survive the CSV roundtrip verbatim"
        );
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn csv_export_import_roundtrip_is_stable_across_repeated_passes() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let original = "第一行\n第二行, 带逗号\n\"带引号\" 和 \t 制表符";
    wb.upsert("stable", original).expect("upsert stable");

    let path = temp_path("repeat", "csv");
    assert_eq!(wb.export_csv(&path).expect("first export"), 1);

    let latest = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    for pass in 0..3 {
        assert_eq!(
            latest.import_csv(&path).expect("import csv"),
            1,
            "pass {pass} should import one row"
        );
        // Re-export from the freshly imported database and import again: the
        // explanation must never grow timestamps or duplicate lines.
        assert_eq!(latest.export_csv(&path).expect("re-export"), 1);
    }
    assert_eq!(
        latest
            .find("stable")
            .expect("find")
            .expect("entry")
            .explanation,
        original
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn csv_data_rows_named_word_or_term_are_kept() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let path = temp_path("header-words", "csv");
    std::fs::write(
        &path,
        "term,explanation\nword,一个英文词\nterm,一个术语\nnormal,普通词条\n",
    )
    .expect("write fixture");

    assert_eq!(wb.import_csv(&path).expect("import csv"), 3);
    assert_eq!(wb.count().expect("count"), 3);
    assert_eq!(
        wb.find("word").expect("find").expect("entry").explanation,
        "一个英文词"
    );
    assert_eq!(
        wb.find("term").expect("find").expect("entry").explanation,
        "一个术语"
    );
    assert_eq!(
        wb.find("normal").expect("find").expect("entry").explanation,
        "普通词条"
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn anki_import_skips_metadata_headers_and_keeps_hash_terms() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let notes = "\
#separator:tab
#html:true
#columns:Word\tExplanation
#notetype:Basic
#deck:Programming
#tags:default
#define\tC 预处理宏<br>定义一个常量
#include\t引入头文件
serde\t序列化库
";
    assert_eq!(wb.import_anki_str(notes).expect("import anki"), 3);
    assert_eq!(wb.count().expect("count"), 3);
    assert_eq!(
        wb.find("#define")
            .expect("find")
            .expect("entry")
            .explanation,
        "C 预处理宏\n定义一个常量"
    );
    assert_eq!(
        wb.find("#include")
            .expect("find")
            .expect("entry")
            .explanation,
        "引入头文件"
    );
    assert_eq!(
        wb.find("serde").expect("find").expect("entry").explanation,
        "序列化库"
    );

    // The six metadata prefixes must not become wordbook entries.
    for metadata in [
        "#separator:tab",
        "#html:true",
        "#columns:Word",
        "#notetype:Basic",
        "#deck:Programming",
        "#tags:default",
    ] {
        assert!(
            wb.find(metadata).expect("find").is_none(),
            "{metadata} is a metadata header and must not be imported"
        );
    }
}

#[test]
fn settings_serialize_thinking_and_default_to_false() {
    let defaults = Settings::default();
    assert!(!defaults.thinking, "thinking mode must be off by default");

    let value = serde_json::to_value(&defaults).expect("serialize settings");
    let object = value
        .as_object()
        .expect("settings should serialize as an object");
    assert_eq!(
        object.get("thinking"),
        Some(&serde_json::Value::Bool(false)),
        "serialized settings must contain an explicit thinking flag"
    );
    assert_eq!(
        object.get("auto_save"),
        Some(&serde_json::Value::Bool(false))
    );
    assert_eq!(object.get("max_tokens"), Some(&serde_json::json!(1200)));
    assert_eq!(
        object.get("base_url"),
        Some(&serde_json::json!(DEFAULT_BASE_URL))
    );
    assert_eq!(object.get("model"), Some(&serde_json::json!(DEFAULT_MODEL)));

    let mut enabled = defaults.clone();
    enabled.thinking = true;
    let text = serde_json::to_string(&enabled).expect("serialize enabled settings");
    let parsed: Settings = serde_json::from_str(&text).expect("deserialize enabled settings");
    assert!(
        parsed.thinking,
        "thinking=true must survive the JSON roundtrip"
    );
}

#[test]
fn legacy_settings_without_thinking_field_deserialize_with_thinking_off() {
    // Exactly the shape written by 0.1.0 builds before the thinking flag existed.
    let legacy = r#"{
        "api_key": "sk-test",
        "base_url": "https://api.deepseek.com/v1",
        "model": "deepseek-flash",
        "max_tokens": 800,
        "temperature": 0.5,
        "auto_save": true
    }"#;

    let parsed: Settings =
        serde_json::from_str(legacy).expect("legacy settings should deserialize");
    assert!(!parsed.thinking, "missing thinking must default to false");
    assert_eq!(parsed.api_key, "sk-test");
    assert_eq!(parsed.base_url, "https://api.deepseek.com/v1");
    assert_eq!(parsed.model, "deepseek-flash");
    assert_eq!(parsed.max_tokens, 800);
    assert!((parsed.temperature - 0.5).abs() < 1e-6);
    assert!(parsed.auto_save);

    // An almost-empty file (only the API key) falls back to the documented defaults.
    let minimal: Settings = serde_json::from_str(r#"{"api_key":"sk-minimal"}"#)
        .expect("minimal settings should deserialize");
    assert_eq!(minimal.base_url, DEFAULT_BASE_URL);
    assert_eq!(minimal.model, DEFAULT_MODEL);
    assert_eq!(minimal.max_tokens, 1200);
    assert!(!minimal.thinking);
    assert_eq!(minimal.api_key, "sk-minimal");
}
