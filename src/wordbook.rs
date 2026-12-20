//! SQLite-backed word book with CSV / Anki import and export.

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::fs::File;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordEntry {
    pub id: i64,
    pub term: String,
    pub explanation: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 查询缓存命中内容（C-续6）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedAnswer {
    pub markdown: String,
    pub finish_reason: String,
}

/// 设置页「数据」区的查询/输出 token 统计（C-续5）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LookupStats {
    pub total_queries: i64,
    pub total_output_tokens: i64,
    pub today_queries: i64,
    pub today_output_tokens: i64,
}

pub struct Wordbook {
    conn: Connection,
}

impl Wordbook {
    /// Open (creating if needed) the SQLite database at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("无法创建目录 {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("无法打开生词本数据库 {}", path.display()))?;
        Self::from_conn(conn)
    }

    /// In-memory database, used by tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::from_conn(conn)
    }

    fn from_conn(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS words (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                term        TEXT NOT NULL UNIQUE COLLATE NOCASE,
                explanation TEXT NOT NULL DEFAULT '',
                created_at  TEXT NOT NULL,
                updated_at  TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_words_updated ON words(updated_at DESC);
            CREATE TABLE IF NOT EXISTS lookup_cache (
                term           TEXT NOT NULL,
                style          TEXT NOT NULL,
                model          TEXT NOT NULL,
                language       TEXT NOT NULL DEFAULT 'zh-CN',
                prompt_version TEXT NOT NULL,
                markdown       TEXT NOT NULL,
                finish_reason  TEXT NOT NULL DEFAULT '',
                created_at     TEXT NOT NULL,
                last_used_at   TEXT NOT NULL,
                hit_count      INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (term, style, model, language, prompt_version)
            );
            CREATE TABLE IF NOT EXISTS lookups (
                id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                term               TEXT NOT NULL,
                style              TEXT NOT NULL,
                model              TEXT NOT NULL,
                prompt_tokens      INTEGER NOT NULL DEFAULT 0,
                completion_tokens  INTEGER NOT NULL DEFAULT 0,
                cache_hit_tokens   INTEGER NOT NULL DEFAULT 0,
                created_at         TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_lookups_created ON lookups(created_at);",
        )
        .context("初始化生词本数据表失败")?;
        Ok(Self { conn })
    }

    /// Insert a new term or refresh the explanation of an existing one.
    /// Returns the row id.
    pub fn upsert(&self, term: &str, explanation: &str) -> Result<i64> {
        let term = term.trim();
        if term.is_empty() {
            bail!("词条不能为空");
        }
        let now = now_string();
        self.conn.execute(
            "INSERT INTO words (term, explanation, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(term) DO UPDATE SET
                 explanation = excluded.explanation,
                 updated_at  = excluded.updated_at",
            params![term, explanation, now],
        )?;
        self.conn
            .query_row(
                "SELECT id FROM words WHERE term = ?1",
                params![term],
                |row| row.get::<_, i64>(0),
            )
            .map_err(Into::into)
    }

    pub fn find(&self, term: &str) -> Result<Option<WordEntry>> {
        let entry = self
            .conn
            .query_row(
                "SELECT id, term, explanation, created_at, updated_at
                 FROM words WHERE term = ?1",
                params![term.trim()],
                row_to_entry,
            )
            .optional()?;
        Ok(entry)
    }

    /// All entries, most recently updated first.
    pub fn list(&self) -> Result<Vec<WordEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, term, explanation, created_at, updated_at
             FROM words ORDER BY updated_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], row_to_entry)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM words WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn delete_by_term(&self, term: &str) -> Result<usize> {
        let n = self
            .conn
            .execute("DELETE FROM words WHERE term = ?1", params![term.trim()])?;
        Ok(n)
    }

    pub fn count(&self) -> Result<i64> {
        let n = self
            .conn
            .query_row("SELECT COUNT(*) FROM words", [], |row| row.get(0))?;
        Ok(n)
    }

    // ---- 查询缓存（C-续6）与查询记账（C-续5） ----

    /// 读查询缓存；命中时 `hit_count + 1`、刷新 `last_used_at`。
    pub fn cache_get(
        &self,
        term: &str,
        style: &str,
        model: &str,
        language: &str,
        prompt_version: &str,
    ) -> Result<Option<CachedAnswer>> {
        let now = now_string();
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT markdown, finish_reason FROM lookup_cache
                 WHERE term = ?1 AND style = ?2 AND model = ?3 AND language = ?4
                   AND prompt_version = ?5",
                params![term, style, model, language, prompt_version],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((markdown, finish_reason)) = row {
            self.conn.execute(
                "UPDATE lookup_cache SET hit_count = hit_count + 1, last_used_at = ?1
                 WHERE term = ?2 AND style = ?3 AND model = ?4 AND language = ?5
                   AND prompt_version = ?6",
                params![now, term, style, model, language, prompt_version],
            )?;
            return Ok(Some(CachedAnswer {
                markdown,
                finish_reason,
            }));
        }
        Ok(None)
    }

    /// 写查询缓存（存在则覆盖并清零命中计数）。截断的结果不要写进来（`finish_reason == "length"`）。
    #[allow(clippy::too_many_arguments)]
    pub fn cache_put(
        &self,
        term: &str,
        style: &str,
        model: &str,
        language: &str,
        prompt_version: &str,
        markdown: &str,
        finish_reason: &str,
    ) -> Result<()> {
        let now = now_string();
        self.conn.execute(
            "INSERT INTO lookup_cache
                 (term, style, model, language, prompt_version, markdown, finish_reason,
                  created_at, last_used_at, hit_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, 0)
             ON CONFLICT(term, style, model, language, prompt_version) DO UPDATE SET
                 markdown      = excluded.markdown,
                 finish_reason = excluded.finish_reason,
                 created_at    = excluded.created_at,
                 last_used_at  = excluded.last_used_at,
                 hit_count     = 0",
            params![
                term,
                style,
                model,
                language,
                prompt_version,
                markdown,
                finish_reason,
                now
            ],
        )?;
        Ok(())
    }

    pub fn cache_count(&self) -> Result<i64> {
        let n = self
            .conn
            .query_row("SELECT COUNT(*) FROM lookup_cache", [], |row| row.get(0))?;
        Ok(n)
    }

    /// 清空查询缓存（不动生词本、不动记账表）；返回删除条数。
    pub fn cache_clear(&self) -> Result<usize> {
        let n = self.conn.execute("DELETE FROM lookup_cache", [])?;
        Ok(n)
    }

    /// 把 WAL 里的改动并回主库文件（D-续1 复制数据库前调用，保证副本完整）。
    pub fn checkpoint(&self) -> Result<()> {
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    /// 记一次成功查询（含缓存命中：token 记 0；不含失败）。
    #[allow(clippy::too_many_arguments)]
    pub fn record_lookup(
        &self,
        term: &str,
        style: &str,
        model: &str,
        prompt_tokens: u32,
        completion_tokens: u32,
        cache_hit_tokens: u32,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO lookups
                 (term, style, model, prompt_tokens, completion_tokens, cache_hit_tokens, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                term,
                style,
                model,
                prompt_tokens,
                completion_tokens,
                cache_hit_tokens,
                now_string()
            ],
        )?;
        Ok(())
    }

    /// 今日 / 累计查询次数与输出 token 合计（设置页「数据」区展示）。
    pub fn lookup_stats(&self) -> Result<LookupStats> {
        let today = now_string()[..10].to_string();
        let row = self.conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(completion_tokens), 0),
                COALESCE(SUM(CASE WHEN substr(created_at, 1, 10) = ?1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN substr(created_at, 1, 10) = ?1 THEN completion_tokens ELSE 0 END), 0)
             FROM lookups",
            params![today],
            |row| {
                Ok(LookupStats {
                    total_queries: row.get(0)?,
                    total_output_tokens: row.get(1)?,
                    today_queries: row.get(2)?,
                    today_output_tokens: row.get(3)?,
                })
            },
        )?;
        Ok(row)
    }

    /// Export as UTF-8 CSV with a header row: term, explanation, created_at, updated_at.
    pub fn export_csv(&self, path: &Path) -> Result<usize> {
        let mut writer =
            csv::Writer::from_path(path).with_context(|| format!("无法写入 {}", path.display()))?;
        writer.write_record(["term", "explanation", "created_at", "updated_at"])?;
        let entries = self.list()?;
        for entry in &entries {
            writer.write_record([
                entry.term.as_str(),
                entry.explanation.as_str(),
                entry.created_at.as_str(),
                entry.updated_at.as_str(),
            ])?;
        }
        writer.flush()?;
        Ok(entries.len())
    }

    /// Import CSV: first column is the term, remaining columns are joined into the explanation.
    /// Accepts files exported by this app as well as simple `word,meaning` lists.
    /// Returns the number of imported rows.
    pub fn import_csv(&self, path: &Path) -> Result<usize> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_path(path)
            .with_context(|| format!("无法读取 {}", path.display()))?;
        let mut imported = 0usize;
        for (line, record) in reader.records().enumerate() {
            let record = record.with_context(|| format!("第 {} 行解析失败", line + 1))?;
            let fields: Vec<&str> = record.iter().map(str::trim).collect();
            let Some(term) = fields.first().copied() else {
                continue;
            };
            if term.is_empty() || is_header_row(line, &fields) {
                continue;
            }
            // 本程序导出的 CSV 是 term, explanation, created_at, updated_at：
            // 后两列是时间戳，不能被拼进解释里，否则导出再导入解释会越来越长。
            let explanation = if is_own_export_row(&fields) {
                fields[1].to_string()
            } else {
                fields
                    .iter()
                    .skip(1)
                    .filter(|f| !f.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            self.upsert(term, &explanation)?;
            imported += 1;
        }
        Ok(imported)
    }

    /// Import an Anki "notes in plain text" file: tab separated, `term<TAB>explanation`.
    /// Lines starting with a known Anki header (`#separator:` 等) are skipped; `<br>` becomes a
    /// newline. 其它以 `#` 开头的行按词条处理，否则 `#define`、`#include` 这类 C/C++ 词条会丢失。
    pub fn import_anki(&self, path: &Path) -> Result<usize> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("无法读取 {}", path.display()))?;
        self.import_anki_str(&text)
    }

    pub fn import_anki_str(&self, text: &str) -> Result<usize> {
        let mut imported = 0usize;
        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches(['\r', '\n']);
            if line.trim().is_empty() || is_anki_header(line) {
                continue;
            }
            let mut parts = line.splitn(2, '\t');
            let term = parts.next().unwrap_or_default().trim();
            if term.is_empty() {
                continue;
            }
            let explanation = parts
                .next()
                .unwrap_or_default()
                .replace("<br>", "\n")
                .replace("<br/>", "\n")
                .replace("<br />", "\n");
            self.upsert(term, explanation.trim())?;
            imported += 1;
        }
        Ok(imported)
    }

    /// Export as an Anki-friendly TSV file (notes in plain text).
    pub fn export_anki(&self, path: &Path) -> Result<usize> {
        use std::io::Write;
        let entries = self.list()?;
        let mut file =
            File::create(path).with_context(|| format!("无法写入 {}", path.display()))?;
        writeln!(file, "#separator:tab")?;
        writeln!(file, "#html:true")?;
        writeln!(file, "#columns:Word\tExplanation")?;
        for entry in &entries {
            let explanation = entry.explanation.replace('\t', " ").replace('\n', "<br>");
            // term 也要转义：否则含制表符/换行的词条导出后会多出一列/多出一行，再导入就变形。
            let term = entry.term.replace(['\t', '\n', '\r'], " ");
            writeln!(file, "{term}\t{explanation}")?;
        }
        Ok(entries.len())
    }

    /// Export as a human-readable UTF-8 text file that can be imported again.
    ///
    /// Each entry starts with a `=== term ===` line followed by its explanation
    /// (Markdown, blank lines kept). Explanations containing a line that looks
    /// like a block marker are escaped with a leading backslash.
    pub fn export_txt(&self, path: &Path) -> Result<usize> {
        use std::io::Write;
        let entries = self.list()?;
        let mut file =
            File::create(path).with_context(|| format!("无法写入 {}", path.display()))?;
        writeln!(file, "# LexiCode 生词本 TXT v1")?;
        writeln!(
            file,
            "# 格式：每个词条以「=== 词条 ===」开头，其后到下一个标记之前是解释（Markdown），可直接编辑后再导入。"
        )?;
        for entry in &entries {
            let term = entry.term.replace(['\t', '\n', '\r'], " ");
            writeln!(file, "=== {term} ===")?;
            let explanation = entry.explanation.trim();
            if !explanation.is_empty() {
                for line in explanation.lines() {
                    // 块内以 `\` 开头的行统一加一个 `\`（同时覆盖 `=== 词条 ===` 标记行），
                    // 导入时去掉一个，保证任何 Markdown 解释都能无损往返。
                    if line.starts_with('\\') || txt_block_term(line).is_some() {
                        writeln!(file, "\\{line}")?;
                    } else {
                        writeln!(file, "{line}")?;
                    }
                }
            }
            writeln!(file)?;
        }
        Ok(entries.len())
    }

    /// Import a TXT word book. The format is detected from the content:
    /// block format (`=== term ===`), TSV lines (`term<TAB>explanation`), or a
    /// plain list of terms (one per line, empty explanation).
    pub fn import_txt(&self, path: &Path) -> Result<usize> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("无法读取 {}", path.display()))?;
        self.import_txt_str(&text)
    }

    pub fn import_txt_str(&self, text: &str) -> Result<usize> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut imported = 0usize;
        for (term, explanation) in parse_txt_rows(text) {
            self.upsert(&term, &explanation)?;
            imported += 1;
        }
        Ok(imported)
    }
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<WordEntry> {
    Ok(WordEntry {
        id: row.get(0)?,
        term: row.get(1)?,
        explanation: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

/// 只把**第一行**里的 `term` / `word` / `单词` / `词条` 当表头；
/// 后面的数据行里出现这些词（比如真的要查 `word`、`term`）照常导入。
fn is_header_row(line: usize, fields: &[&str]) -> bool {
    line == 0
        && matches!(
            fields.first().map(|f| f.to_ascii_lowercase()).as_deref(),
            Some("term" | "word" | "单词" | "词条")
        )
}

/// `term, explanation, created_at, updated_at` 且后两列确实是本程序导出的时间戳格式。
fn is_own_export_row(fields: &[&str]) -> bool {
    fields.len() >= 4 && is_timestamp(fields[2]) && is_timestamp(fields[3])
}

fn is_timestamp(text: &str) -> bool {
    chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").is_ok()
}

/// Anki 导出文件开头的元信息行，例如 `#separator:tab`、`#html:true`、`#columns:...`。
fn is_anki_header(line: &str) -> bool {
    const PREFIXES: [&str; 6] = [
        "#separator:",
        "#html:",
        "#columns:",
        "#notetype:",
        "#deck:",
        "#tags:",
    ];
    let lower = line.trim_start().to_ascii_lowercase();
    PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

/// 块格式标记行 `=== 词条 ===` → 词条（不允许空词条）。
fn txt_block_term(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.len() < 8 || !t.starts_with("=== ") || !t.ends_with(" ===") {
        return None;
    }
    let inner = t[4..t.len() - 4].trim();
    (!inner.is_empty()).then_some(inner)
}

/// `# ` 开头的行视为注释；`#define`、`#include` 这类词条（`#` 后没有空格）不受影响。
fn is_txt_comment(line: &str) -> bool {
    line.starts_with("# ")
}

fn parse_txt_rows(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .collect();
    if lines.iter().any(|line| txt_block_term(line).is_some()) {
        parse_txt_blocks(&lines)
    } else {
        parse_txt_lines(&lines)
    }
}

fn parse_txt_blocks(lines: &[&str]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in lines {
        if let Some(term) = txt_block_term(line) {
            if let Some((term, body)) = current.take() {
                rows.push((term, join_txt_block_body(&body)));
            }
            current = Some((term.to_string(), Vec::new()));
        } else if let Some((_, body)) = current.as_mut() {
            body.push((*line).to_string());
        }
        // 第一个块之前的行（文件头注释 / 空行）忽略。
    }
    if let Some((term, body)) = current.take() {
        rows.push((term, join_txt_block_body(&body)));
    }
    rows
}

fn join_txt_block_body(body: &[String]) -> String {
    let mut lines: Vec<String> = body
        .iter()
        .map(|line| line.strip_prefix('\\').unwrap_or(line).to_string())
        .collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn parse_txt_lines(lines: &[&str]) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || is_txt_comment(trimmed) {
            continue;
        }
        match line.split_once('\t') {
            Some((term, rest)) => {
                let term = term.trim();
                if term.is_empty() {
                    continue;
                }
                let explanation = rest.trim_start_matches('\t').trim();
                rows.push((term.to_string(), explanation.to_string()));
            }
            None => rows.push((trimmed.to_string(), String::new())),
        }
    }
    rows
}

fn now_string() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_find_is_case_insensitive() {
        let wb = Wordbook::open_in_memory().unwrap();
        let id = wb.upsert("getUserById", "解释 v1").unwrap();
        assert_eq!(wb.count().unwrap(), 1);

        let found = wb
            .find("getuserbyid")
            .unwrap()
            .expect("应能大小写不敏感命中");
        assert_eq!(found.term, "getUserById");

        let id2 = wb.upsert("GETUSERBYID", "解释 v2").unwrap();
        assert_eq!(id, id2, "同一词条应更新而不是新增");
        assert_eq!(wb.count().unwrap(), 1);
        assert_eq!(
            wb.find("getUserById").unwrap().unwrap().explanation,
            "解释 v2"
        );
    }

    #[test]
    fn delete_and_list_ordering() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("alpha", "a").unwrap();
        wb.upsert("beta", "b").unwrap();
        wb.conn
            .execute(
                "UPDATE words SET updated_at = '2000-01-01 00:00:00' WHERE term = 'alpha'",
                [],
            )
            .unwrap();
        let list = wb.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].term, "beta");

        let entry = wb.find("alpha").unwrap().unwrap();
        wb.delete(entry.id).unwrap();
        assert!(wb.find("alpha").unwrap().is_none());
        assert_eq!(wb.count().unwrap(), 1);
    }

    #[test]
    fn csv_roundtrip() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("borrow", "借用\n### 一句话\n所有权检查").unwrap();
        wb.upsert("crate", "箱子，Rust 的编译单元").unwrap();

        let path = std::env::temp_dir().join(format!("lexicode-test-{}.csv", std::process::id()));
        assert_eq!(wb.export_csv(&path).unwrap(), 2);

        let other = Wordbook::open_in_memory().unwrap();
        assert_eq!(other.import_csv(&path).unwrap(), 2);
        assert_eq!(other.count().unwrap(), 2);
        let borrow = other.find("borrow").unwrap().unwrap();
        assert!(borrow.explanation.contains("所有权检查"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn csv_import_skips_header_and_handles_simple_lists() {
        let wb = Wordbook::open_in_memory().unwrap();
        let path = std::env::temp_dir().join(format!("lexicode-test-{}-h.csv", std::process::id()));
        std::fs::write(&path, "term,explanation\nfoo,一种占位符\nbar,酒吧\n").unwrap();
        assert_eq!(wb.import_csv(&path).unwrap(), 2);
        assert_eq!(wb.find("foo").unwrap().unwrap().explanation, "一种占位符");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn anki_roundtrip() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("serde", "序列化库\n带换行").unwrap();

        let path = std::env::temp_dir().join(format!("lexicode-test-{}.txt", std::process::id()));
        assert_eq!(wb.export_anki(&path).unwrap(), 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("#separator:tab"));
        assert!(text.contains("serde\t序列化库<br>带换行"));

        let other = Wordbook::open_in_memory().unwrap();
        assert_eq!(other.import_anki(&path).unwrap(), 1);
        assert_eq!(
            other.find("serde").unwrap().unwrap().explanation,
            "序列化库\n带换行"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn csv_roundtrip_does_not_append_timestamps_to_explanation() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("borrow", "借用\n第二行").unwrap();

        let path =
            std::env::temp_dir().join(format!("lexicode-test-{}-ts.csv", std::process::id()));
        assert_eq!(wb.export_csv(&path).unwrap(), 1);

        let other = Wordbook::open_in_memory().unwrap();
        assert_eq!(other.import_csv(&path).unwrap(), 1);
        assert_eq!(
            other.find("borrow").unwrap().unwrap().explanation,
            "借用\n第二行",
            "导出再导入后解释应原样保留，不该把 created_at / updated_at 拼进去"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn csv_import_keeps_data_rows_that_look_like_header_words() {
        let wb = Wordbook::open_in_memory().unwrap();
        let path =
            std::env::temp_dir().join(format!("lexicode-test-{}-hdr.csv", std::process::id()));
        std::fs::write(&path, "term,explanation\nword,单词\nterm,期限\n").unwrap();
        assert_eq!(wb.import_csv(&path).unwrap(), 2);
        assert_eq!(wb.find("word").unwrap().unwrap().explanation, "单词");
        assert_eq!(wb.find("term").unwrap().unwrap().explanation, "期限");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn anki_import_keeps_hash_terms() {
        let wb = Wordbook::open_in_memory().unwrap();
        let notes = "#separator:tab\n#html:true\n#define\t宏定义\n#include\t包含头文件\n";
        assert_eq!(wb.import_anki_str(notes).unwrap(), 2);
        assert_eq!(wb.find("#define").unwrap().unwrap().explanation, "宏定义");
        assert_eq!(
            wb.find("#include").unwrap().unwrap().explanation,
            "包含头文件"
        );
    }

    #[test]
    fn anki_export_escapes_tabs_and_newlines_in_terms() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("weird\tterm", "带\t制表符的解释").unwrap();

        let path =
            std::env::temp_dir().join(format!("lexicode-test-{}-esc.txt", std::process::id()));
        assert_eq!(wb.export_anki(&path).unwrap(), 1);
        let text = std::fs::read_to_string(&path).unwrap();
        let data_line = text
            .lines()
            .find(|line| !line.starts_with('#'))
            .expect("应有一行数据");
        assert_eq!(
            data_line.matches('\t').count(),
            1,
            "term 里的制表符必须转义，否则会多出一列：{data_line}"
        );
        assert!(data_line.starts_with("weird term\t"));

        let other = Wordbook::open_in_memory().unwrap();
        assert_eq!(other.import_anki(&path).unwrap(), 1);
        let back = other
            .find("weird term")
            .unwrap()
            .expect("导入后应按转义后的词条找到");
        assert_eq!(back.explanation, "带 制表符的解释");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn txt_roundtrip_is_lossless() {
        let wb = Wordbook::open_in_memory().unwrap();
        let tricky = "借用\n### 一句话\n\n=== 注意 ===\n\\=== 原样\n- 列表项";
        wb.upsert("borrow", tricky).unwrap();
        wb.upsert("crate", "箱子").unwrap();
        wb.upsert("empty", "").unwrap();

        let path =
            std::env::temp_dir().join(format!("lexicode-test-{}-rt.txt", std::process::id()));
        assert_eq!(wb.export_txt(&path).unwrap(), 3);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# LexiCode 生词本 TXT v1\n# "), "{text}");
        assert!(text.contains("=== borrow ===\n"));
        assert!(text.contains("\\=== 注意 ===\n"), "{text}");
        assert!(text.contains("\\\\=== 原样\n"), "{text}");

        let other = Wordbook::open_in_memory().unwrap();
        assert_eq!(other.import_txt(&path).unwrap(), 3);
        assert_eq!(other.count().unwrap(), 3);
        assert_eq!(other.find("borrow").unwrap().unwrap().explanation, tricky);
        assert_eq!(other.find("crate").unwrap().unwrap().explanation, "箱子");
        assert_eq!(other.find("empty").unwrap().unwrap().explanation, "");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn txt_import_reads_tsv_with_double_tabs() {
        let wb = Wordbook::open_in_memory().unwrap();
        let text = "\u{feff}remove\t\t移除  动词: 删除; 去掉\n# 这一行是注释\n#define\t宏定义\ngetUserById\t根据 ID 查询用户\nword\t\t\tmeaning\nplain_term\n";
        assert_eq!(wb.import_txt_str(text).unwrap(), 5);
        assert_eq!(
            wb.find("remove").unwrap().unwrap().explanation,
            "移除  动词: 删除; 去掉"
        );
        assert_eq!(wb.find("#define").unwrap().unwrap().explanation, "宏定义");
        assert_eq!(
            wb.find("getUserById").unwrap().unwrap().explanation,
            "根据 ID 查询用户"
        );
        assert_eq!(wb.find("word").unwrap().unwrap().explanation, "meaning");
        assert_eq!(wb.find("plain_term").unwrap().unwrap().explanation, "");
        assert!(wb.find("# 这一行是注释").unwrap().is_none());
    }

    #[test]
    fn txt_import_plain_list_and_comments() {
        let wb = Wordbook::open_in_memory().unwrap();
        let text = "# 单词表\nalpha\n\n  beta  \n# comment\nlambda query wrapper\n";
        assert_eq!(wb.import_txt_str(text).unwrap(), 3);
        assert_eq!(wb.find("alpha").unwrap().unwrap().explanation, "");
        assert_eq!(wb.find("beta").unwrap().unwrap().explanation, "");
        assert!(wb.find("lambda query wrapper").unwrap().is_some());
        assert_eq!(wb.count().unwrap(), 3);
    }

    #[test]
    fn txt_import_block_skips_header_and_trims_outer_blank_lines() {
        let wb = Wordbook::open_in_memory().unwrap();
        let text = "# header line 1\n# header line 2\n\n=== alpha ===\n\n\n第一行\n\n第二行\n\n=== beta ===\n无空行版本\n";
        assert_eq!(wb.import_txt_str(text).unwrap(), 2);
        assert_eq!(
            wb.find("alpha").unwrap().unwrap().explanation,
            "第一行\n\n第二行"
        );
        assert_eq!(wb.find("beta").unwrap().unwrap().explanation, "无空行版本");
    }

    #[test]
    fn txt_import_updates_existing_terms_and_handles_crlf() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("alpha", "旧解释").unwrap();
        let text = "alpha\t新解释\r\nbeta\t第二行\r\n";
        assert_eq!(wb.import_txt_str(text).unwrap(), 2);
        assert_eq!(wb.count().unwrap(), 2);
        assert_eq!(wb.find("alpha").unwrap().unwrap().explanation, "新解释");
        assert_eq!(wb.find("beta").unwrap().unwrap().explanation, "第二行");
    }

    // ---- 查询缓存（C-续6）与记账（C-续5） ----

    #[test]
    fn cache_roundtrip_respects_key_and_counts_hits() {
        let wb = Wordbook::open_in_memory().unwrap();
        assert!(wb
            .cache_get("borrow", "compact", "deepseek-flash", "zh-CN", "v3")
            .unwrap()
            .is_none());

        wb.cache_put(
            "borrow",
            "compact",
            "deepseek-flash",
            "zh-CN",
            "v3",
            "### 词义\n借",
            "stop",
        )
        .unwrap();
        let hit = wb
            .cache_get("borrow", "compact", "deepseek-flash", "zh-CN", "v3")
            .unwrap()
            .unwrap();
        assert_eq!(hit.markdown, "### 词义\n借");
        assert_eq!(hit.finish_reason, "stop");
        assert_eq!(wb.cache_count().unwrap(), 1);

        // 风格 / 模型 / 语言 / 提示词版本不同都不算命中。
        assert!(wb
            .cache_get("borrow", "detailed", "deepseek-flash", "zh-CN", "v3")
            .unwrap()
            .is_none());
        assert!(wb
            .cache_get("borrow", "compact", "other-model", "zh-CN", "v3")
            .unwrap()
            .is_none());
        assert!(wb
            .cache_get("borrow", "compact", "deepseek-flash", "en-US", "v3")
            .unwrap()
            .is_none());
        assert!(wb
            .cache_get("borrow", "compact", "deepseek-flash", "zh-CN", "v4")
            .unwrap()
            .is_none());

        // 覆盖写回后命中计数清零。
        wb.cache_put(
            "borrow",
            "compact",
            "deepseek-flash",
            "zh-CN",
            "v3",
            "### 词义\n借入",
            "stop",
        )
        .unwrap();
        let hit = wb
            .cache_get("borrow", "compact", "deepseek-flash", "zh-CN", "v3")
            .unwrap()
            .unwrap();
        assert_eq!(hit.markdown, "### 词义\n借入");
        assert_eq!(wb.cache_count().unwrap(), 1);
    }

    #[test]
    fn cache_clear_leaves_wordbook_and_lookups_intact() {
        let wb = Wordbook::open_in_memory().unwrap();
        wb.upsert("borrow", "借").unwrap();
        wb.cache_put("borrow", "compact", "m", "zh-CN", "v3", "x", "stop")
            .unwrap();
        wb.record_lookup("borrow", "compact", "m", 10, 20, 0)
            .unwrap();

        assert_eq!(wb.cache_clear().unwrap(), 1);
        assert_eq!(wb.cache_count().unwrap(), 0);
        assert_eq!(wb.count().unwrap(), 1);
        assert_eq!(wb.lookup_stats().unwrap().total_queries, 1);
    }

    #[test]
    fn lookup_stats_sum_tokens_and_today() {
        let wb = Wordbook::open_in_memory().unwrap();
        assert_eq!(
            wb.lookup_stats().unwrap(),
            LookupStats {
                total_queries: 0,
                total_output_tokens: 0,
                today_queries: 0,
                today_output_tokens: 0,
            }
        );

        wb.record_lookup("a", "compact", "m", 100, 50, 20).unwrap();
        wb.record_lookup("b", "detailed", "m", 200, 300, 0).unwrap();
        // 缓存命中记 0 token，但查询次数 +1。
        wb.record_lookup("c", "compact", "m", 0, 0, 0).unwrap();

        let stats = wb.lookup_stats().unwrap();
        assert_eq!(stats.total_queries, 3);
        assert_eq!(stats.total_output_tokens, 350);
        assert_eq!(stats.today_queries, 3);
        assert_eq!(stats.today_output_tokens, 350);
    }
}
