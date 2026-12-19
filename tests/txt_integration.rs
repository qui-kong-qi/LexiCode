//! Integration tests for the TXT import/export API (`Wordbook::export_txt`,
//! `import_txt`, `import_txt_str`). Offline only; every file lives in the OS
//! temp directory and is removed afterwards.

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
        "lexicode-it-{}-{tag}-{serial}-{nanos}.{extension}",
        std::process::id()
    ))
}

/// Sample in the same shape as the user's desktop `wordbook.txt`:
/// `term<TAB><TAB>explanation` (the second tab column is empty).
const DESKTOP_STYLE: &str = "remove\t\t移除  动词: 删除; 去掉\n\
lambda query wrapper\t\tlambda 查询包装器\n\
getUserById\t根据 ID 查询用户\n\
word\t\t\tmeaning\n\
#define\t宏定义\n\
plain_term\n";

#[test]
fn desktop_style_tsv_file_imports_all_rows() {
    let path = temp_path("desktop-tsv", "txt");
    std::fs::write(&path, DESKTOP_STYLE).unwrap();

    let wb = Wordbook::open_in_memory().unwrap();
    assert_eq!(wb.import_txt(&path).unwrap(), 6);
    assert_eq!(wb.count().unwrap(), 6);
    assert_eq!(
        wb.find("remove").unwrap().unwrap().explanation,
        "移除  动词: 删除; 去掉"
    );
    assert_eq!(
        wb.find("lambda query wrapper")
            .unwrap()
            .unwrap()
            .explanation,
        "lambda 查询包装器"
    );
    assert_eq!(
        wb.find("getUserById").unwrap().unwrap().explanation,
        "根据 ID 查询用户"
    );
    assert_eq!(wb.find("word").unwrap().unwrap().explanation, "meaning");
    assert_eq!(wb.find("#define").unwrap().unwrap().explanation, "宏定义");
    assert_eq!(wb.find("plain_term").unwrap().unwrap().explanation, "");
    let _ = std::fs::remove_file(path);
}

#[test]
fn block_format_roundtrip_preserves_markdown_and_marker_like_lines() {
    let wb = Wordbook::open_in_memory().unwrap();
    let tricky = "借用\n### 一句话\n\n=== 注意 ===\n\\=== 原样\n- 列表项";
    wb.upsert("borrow", tricky).unwrap();
    wb.upsert("crate", "箱子，Rust 的编译单元").unwrap();
    wb.upsert("empty", "").unwrap();

    let path = temp_path("roundtrip", "txt");
    assert_eq!(wb.export_txt(&path).unwrap(), 3);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# LexiCode 生词本 TXT v1\n"), "{text}");
    assert!(text.contains("=== borrow ===\n"), "{text}");
    assert!(text.contains("\\=== 注意 ===\n"), "{text}");

    let other = Wordbook::open_in_memory().unwrap();
    assert_eq!(other.import_txt(&path).unwrap(), 3);
    assert_eq!(other.count().unwrap(), 3);
    assert_eq!(other.find("borrow").unwrap().unwrap().explanation, tricky);
    assert_eq!(
        other.find("crate").unwrap().unwrap().explanation,
        "箱子，Rust 的编译单元"
    );
    assert_eq!(other.find("empty").unwrap().unwrap().explanation, "");
    let _ = std::fs::remove_file(path);
}

#[test]
fn plain_term_list_gets_empty_explanations() {
    let path = temp_path("plain", "txt");
    std::fs::write(&path, "# 单词表\nalpha\n\nbeta\n# comment\ngamma\n").unwrap();

    let wb = Wordbook::open_in_memory().unwrap();
    assert_eq!(wb.import_txt(&path).unwrap(), 3);
    assert_eq!(wb.find("alpha").unwrap().unwrap().explanation, "");
    assert_eq!(wb.find("beta").unwrap().unwrap().explanation, "");
    assert_eq!(wb.find("gamma").unwrap().unwrap().explanation, "");
    let _ = std::fs::remove_file(path);
}

#[test]
fn reimport_updates_existing_entries_instead_of_duplicating() {
    let wb = Wordbook::open_in_memory().unwrap();
    wb.upsert("alpha", "旧解释").unwrap();
    wb.upsert("beta", "旧解释").unwrap();

    let path = temp_path("reimport", "txt");
    std::fs::write(&path, "alpha\t新解释\nbeta\t新解释 2\n").unwrap();
    assert_eq!(wb.import_txt(&path).unwrap(), 2);
    assert_eq!(wb.count().unwrap(), 2);
    assert_eq!(wb.find("alpha").unwrap().unwrap().explanation, "新解释");
    assert_eq!(wb.find("beta").unwrap().unwrap().explanation, "新解释 2");
    let _ = std::fs::remove_file(path);
}

#[test]
fn export_escapes_tabs_and_newlines_in_terms() {
    let wb = Wordbook::open_in_memory().unwrap();
    wb.upsert("weird\tterm", "解释\t带制表符").unwrap();

    let path = temp_path("escape-term", "txt");
    assert_eq!(wb.export_txt(&path).unwrap(), 1);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("=== weird term ===\n"), "{text}");

    let other = Wordbook::open_in_memory().unwrap();
    assert_eq!(other.import_txt(&path).unwrap(), 1);
    let back = other
        .find("weird term")
        .unwrap()
        .expect("转义后的词条应可找到");
    assert_eq!(back.explanation, "解释\t带制表符");
    let _ = std::fs::remove_file(path);
}

#[test]
fn txt_import_reports_missing_file_as_error() {
    let wb = Wordbook::open_in_memory().unwrap();
    let path = temp_path("missing", "txt");
    let err = wb.import_txt(&path).expect_err("不存在的文件应返回错误");
    assert!(
        err.to_string().contains("无法读取"),
        "错误信息应说明无法读取：{err}"
    );
}
