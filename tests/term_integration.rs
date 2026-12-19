//! Integration tests for the public `lexicode::term` API.

use lexicode::term::{has_cjk, normalize_term, split_identifier, spoken_form};

#[test]
fn normalize_trims_whitespace_and_wrapping_punctuation() {
    assert_eq!(normalize_term(""), "");
    assert_eq!(normalize_term("   \t\n "), "");
    assert_eq!(normalize_term("  getUserById  "), "getUserById");
    assert_eq!(normalize_term("`getUserById`, "), "getUserById");
    assert_eq!(normalize_term("\"hello\""), "hello");
    assert_eq!(normalize_term("'x'"), "x");
    assert_eq!(normalize_term("getUserById."), "getUserById");
    assert_eq!(normalize_term("<value>"), "value");
}

#[test]
fn normalize_strips_full_width_chinese_punctuation() {
    assert_eq!(normalize_term("，你好。"), "你好");
    assert_eq!(normalize_term("。get_value："), "get_value");
    assert_eq!(normalize_term("（选项）"), "（选项）");
    assert_eq!(normalize_term("\u{3000}全角\u{3000}"), "全角");
}

#[test]
fn normalize_leaves_inner_text_and_non_stripped_symbols_alone() {
    assert_eq!(normalize_term("  hello world  "), "hello world");
    assert_eq!(normalize_term("a,b;c"), "a,b;c");
    assert_eq!(normalize_term("foo_bar_"), "foo_bar_");
    assert_eq!(normalize_term("a-b"), "a-b");
    assert_eq!(normalize_term("(a, b)"), "a, b");
    // Curly quotes are intentionally not in the trim set.
    assert_eq!(normalize_term("“config_loader”"), "“config_loader”");
}

#[test]
fn split_empty_and_separator_only_inputs_yield_no_words() {
    assert!(split_identifier("").is_empty());
    assert!(split_identifier("   ").is_empty());
    assert!(split_identifier("___").is_empty());
    assert!(split_identifier("!@#$%^&*()").is_empty());
}

#[test]
fn split_handles_camel_pascal_and_snake_kebab_names() {
    assert_eq!(
        split_identifier("getUserById"),
        vec!["get", "User", "By", "Id"]
    );
    assert_eq!(split_identifier("PascalCase"), vec!["Pascal", "Case"]);
    assert_eq!(
        split_identifier("snake_case_name"),
        vec!["snake", "case", "name"]
    );
    assert_eq!(
        split_identifier("kebab-case-name"),
        vec!["kebab", "case", "name"]
    );
    assert_eq!(
        split_identifier("SCREAMING_SNAKE_CASE"),
        vec!["SCREAMING", "SNAKE", "CASE"]
    );
    assert_eq!(
        split_identifier("get_user__name"),
        vec!["get", "user", "name"]
    );
}

#[test]
fn split_keeps_acronyms_together_across_boundaries() {
    assert_eq!(
        split_identifier("XMLHttpRequest"),
        vec!["XML", "Http", "Request"]
    );
    assert_eq!(split_identifier("HTTPServer"), vec!["HTTP", "Server"]);
    assert_eq!(
        split_identifier("getURLForUser"),
        vec!["get", "URL", "For", "User"]
    );
    assert_eq!(split_identifier("userID"), vec!["user", "ID"]);
    assert_eq!(split_identifier("ALLCAPS"), vec!["ALLCAPS"]);
}

#[test]
fn split_handles_digits_and_mixed_separators() {
    assert_eq!(split_identifier("get2DArray"), vec!["get2", "D", "Array"]);
    assert_eq!(
        split_identifier("parseHTTP2Response"),
        vec!["parse", "HTTP2", "Response"]
    );
    assert_eq!(split_identifier("v2"), vec!["v2"]);
    assert_eq!(split_identifier("2fast2furious"), vec!["2fast2furious"]);
    assert_eq!(
        split_identifier("already spaced words"),
        vec!["already", "spaced", "words"]
    );
    assert_eq!(
        split_identifier("a.b:c/d-e_f"),
        vec!["a", "b", "c", "d", "e", "f"]
    );
    assert_eq!(
        split_identifier("getUserById!!"),
        vec!["get", "User", "By", "Id"]
    );
    assert_eq!(
        split_identifier("getUserById()"),
        vec!["get", "User", "By", "Id"]
    );
}

#[test]
fn split_handles_unicode_words() {
    assert_eq!(split_identifier("café_au_lait"), vec!["café", "au", "lait"]);
    assert_eq!(split_identifier("ÜberCool"), vec!["Über", "Cool"]);
    assert_eq!(split_identifier("中文变量"), vec!["中文变量"]);
}

#[test]
fn spoken_form_joins_split_words_and_passes_single_words_through() {
    assert_eq!(spoken_form("getUserById"), "get User By Id");
    assert_eq!(spoken_form("XMLHttpRequest"), "XML Http Request");
    assert_eq!(spoken_form("snake_case"), "snake case");
    assert_eq!(spoken_form("userID"), "user ID");
    assert_eq!(spoken_form("hello"), "hello");
    assert_eq!(spoken_form("  hello  "), "hello");
    assert_eq!(spoken_form(""), "");
    assert_eq!(spoken_form("中文变量"), "中文变量");
    assert_eq!(spoken_form("2fast2furious"), "2fast2furious");
}

#[test]
fn has_cjk_detects_cjk_ranges() {
    assert!(!has_cjk(""));
    assert!(!has_cjk("hello world"));
    assert!(!has_cjk("café"));
    assert!(!has_cjk("123"));
    assert!(!has_cjk("，。"));
    assert!(has_cjk("中文"));
    assert!(has_cjk("abc 中文 def"));
    assert!(has_cjk("日本語"));
    assert!(has_cjk("\u{20000}"));
}
