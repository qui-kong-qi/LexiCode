//! Integration tests for the public `lexicode::wordbook` API.
//!
//! Every test is offline and only touches in-memory databases or unique files
//! under the OS temporary directory. Files created here are removed afterwards.

use lexicode::wordbook::Wordbook;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

fn wait_until_next_second() {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the Unix epoch")
        .as_secs();
    let deadline = Instant::now() + Duration::from_secs(3);
    while SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the Unix epoch")
        .as_secs()
        == started
    {
        assert!(Instant::now() < deadline, "system clock did not advance");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn in_memory_wordbook_upserts_finds_and_counts() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert_eq!(wb.count().expect("count"), 0);
    assert!(wb.find("nothing").expect("find").is_none());

    let id = wb.upsert("getUserById", "解释 v1").expect("upsert");
    assert_eq!(wb.count().expect("count"), 1);

    let found = wb
        .find("getuserbyid")
        .expect("find")
        .expect("case-insensitive lookup should hit");
    assert_eq!(found.id, id);
    assert_eq!(found.term, "getUserById");
    assert_eq!(found.explanation, "解释 v1");
    assert!(!found.created_at.is_empty());
    assert!(!found.updated_at.is_empty());
}

#[test]
fn upsert_trims_term_and_updates_explanation_in_place() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let id = wb.upsert("  borrow  ", "v1").expect("upsert");
    let before = wb.find("borrow").expect("find").expect("entry");

    let id2 = wb.upsert("BORROW", "v2").expect("upsert again");
    assert_eq!(id, id2, "same term must update instead of inserting");
    assert_eq!(wb.count().expect("count"), 1);

    let after = wb.find("borrow").expect("find").expect("entry");
    assert_eq!(after.term, "borrow", "original casing is kept on update");
    assert_eq!(after.explanation, "v2");
    assert_eq!(after.created_at, before.created_at);
}

#[test]
fn upsert_rejects_blank_terms() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert!(wb.upsert("", "x").is_err());
    assert!(wb.upsert("   ", "x").is_err());
    assert_eq!(wb.count().expect("count"), 0);
}

#[test]
fn list_orders_by_most_recent_update() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    wb.upsert("alpha", "a").expect("upsert alpha");
    wb.upsert("beta", "b").expect("upsert beta");

    // Same-second writes tie-break on id DESC, so the newest row comes first.
    let first = wb.list().expect("list");
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].term, "beta");
    assert_eq!(first[1].term, "alpha");

    wait_until_next_second();
    wb.upsert("alpha", "a2").expect("update alpha");

    let reordered = wb.list().expect("list");
    assert_eq!(reordered.len(), 2);
    assert_eq!(reordered[0].term, "alpha");
    assert_eq!(reordered[0].explanation, "a2");
    assert_eq!(reordered[1].term, "beta");
}

#[test]
fn delete_by_id_and_by_term_remove_entries() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    wb.upsert("alpha", "a").expect("upsert alpha");
    wb.upsert("beta", "b").expect("upsert beta");
    wb.upsert("gamma", "g").expect("upsert gamma");

    let alpha = wb.find("alpha").expect("find").expect("entry");
    wb.delete(alpha.id).expect("delete by id");
    assert!(wb.find("alpha").expect("find").is_none());
    wb.delete(404)
        .expect("deleting a missing id should be a no-op");

    assert_eq!(wb.delete_by_term("BETA").expect("delete by term"), 1);
    assert_eq!(wb.delete_by_term("BETA").expect("delete by term"), 0);
    assert_eq!(wb.delete_by_term("   ").expect("delete blank term"), 0);
    assert_eq!(wb.count().expect("count"), 1);
}

#[test]
fn file_backed_wordbook_persists_across_reopen() {
    let dir = temp_path("db", "dir");
    let db_path = dir.join("wordbook.db");

    {
        let wb = Wordbook::open(&db_path).expect("open file wordbook");
        wb.upsert("serde", "序列化库").expect("upsert");
        wb.upsert("trait", "特征").expect("upsert");
    }

    let reopened = Wordbook::open(&db_path).expect("reopen file wordbook");
    assert_eq!(reopened.count().expect("count"), 2);
    assert_eq!(
        reopened
            .find("serde")
            .expect("find")
            .expect("entry")
            .explanation,
        "序列化库"
    );

    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn csv_export_import_roundtrip_with_special_characters() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let tricky = "借用,\"引用\"\n第二行";
    wb.upsert("borrow", tricky).expect("upsert borrow");
    wb.upsert("getUserById", "按 id 获取用户")
        .expect("upsert identifier");
    wb.upsert("a,b", "含逗号的词条").expect("upsert comma term");

    let path = temp_path("roundtrip", "csv");
    assert_eq!(wb.export_csv(&path).expect("export csv"), 3);
    let raw = std::fs::read_to_string(&path).expect("read exported csv");
    assert!(
        raw.lines()
            .next()
            .is_some_and(|line| line == "term,explanation,created_at,updated_at"),
        "csv header should be stable, got: {raw}"
    );

    let other = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert_eq!(other.import_csv(&path).expect("import csv"), 3);
    assert_eq!(other.count().expect("count"), 3);

    let borrow = other.find("BORROW").expect("find").expect("entry");
    assert!(borrow.explanation.contains("借用,\"引用\""));
    assert!(borrow.explanation.contains("第二行"));

    let comma = other.find("a,b").expect("find").expect("entry");
    assert!(comma.explanation.contains("含逗号的词条"));

    let identifier = other
        .find("getuserbyid")
        .expect("find")
        .expect("case-insensitive lookup should hit");
    assert!(identifier.explanation.contains("按 id 获取用户"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn reimporting_csv_updates_existing_rows_instead_of_duplicating() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    wb.upsert("alpha", "a").expect("upsert");
    wb.upsert("beta", "b").expect("upsert");

    let path = temp_path("reimport", "csv");
    assert_eq!(wb.export_csv(&path).expect("export csv"), 2);

    let other = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert_eq!(other.import_csv(&path).expect("first import"), 2);
    assert_eq!(other.import_csv(&path).expect("second import"), 2);
    assert_eq!(other.count().expect("count"), 2);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn csv_import_skips_headers_and_joins_extra_columns() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let path = temp_path("list", "csv");
    std::fs::write(
        &path,
        "word,meaning,note\nborrow,借用,所有权\nfoo,bar\n,\n,orphan\n",
    )
    .expect("write fixture");

    assert_eq!(wb.import_csv(&path).expect("import csv"), 2);
    let borrow = wb.find("borrow").expect("find").expect("entry");
    assert_eq!(borrow.explanation, "借用\n所有权");
    let foo = wb.find("foo").expect("find").expect("entry");
    assert_eq!(foo.explanation, "bar");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn anki_export_import_roundtrip() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    wb.upsert("serde", "序列化库\n带换行\t带制表符")
        .expect("upsert");

    let path = temp_path("anki", "txt");
    assert_eq!(wb.export_anki(&path).expect("export anki"), 1);
    let raw = std::fs::read_to_string(&path).expect("read exported anki");
    assert!(raw.contains("#separator:tab"));
    assert!(raw.contains("#html:true"));
    assert!(raw.contains("#columns:Word\tExplanation"));
    assert!(raw.contains("serde\t序列化库<br>带换行 带制表符"));

    let other = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    assert_eq!(other.import_anki(&path).expect("import anki"), 1);
    assert_eq!(
        other
            .find("serde")
            .expect("find")
            .expect("entry")
            .explanation,
        "序列化库\n带换行 带制表符"
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn anki_import_str_handles_comments_blank_lines_and_breaks() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let notes =
        "#separator:tab\n\nfoo\tone<br>two<br/>three<br />four\n\torphan\nbar\tplain\nbaz\n";

    assert_eq!(wb.import_anki_str(notes).expect("import notes"), 3);
    assert_eq!(wb.count().expect("count"), 3);
    assert_eq!(
        wb.find("foo").expect("find").expect("entry").explanation,
        "one\ntwo\nthree\nfour"
    );
    assert_eq!(
        wb.find("bar").expect("find").expect("entry").explanation,
        "plain"
    );
    assert_eq!(
        wb.find("baz").expect("find").expect("entry").explanation,
        ""
    );

    // Importing the same notes again updates rows in place.
    assert_eq!(wb.import_anki_str(notes).expect("re-import notes"), 3);
    assert_eq!(wb.count().expect("count"), 3);
}

#[test]
fn import_export_report_missing_paths_as_errors() {
    let wb = Wordbook::open_in_memory().expect("in-memory wordbook should open");
    let missing = temp_path("missing", "csv");
    assert!(wb.import_csv(&missing).is_err());
    assert!(wb.import_anki(&missing).is_err());

    let missing_dir = temp_path("missing-dir", "dir").join("nested.csv");
    assert!(wb.export_csv(&missing_dir).is_err());
    assert!(wb.export_anki(&missing_dir).is_err());
}
