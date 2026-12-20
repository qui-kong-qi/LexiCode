//! Term normalization and identifier-aware word splitting.

/// Trim surrounding whitespace and common punctuation copied from editors or web pages.
///
/// Angle brackets are handled specially: a matched `<...>` pair is only removed when it
/// wraps the whole term (`<Vec<T>>` becomes `Vec<T>`), so generic type arguments such as
/// `Vec<T>` or `Option<Vec<T>>` survive untouched.
pub fn normalize_term(raw: &str) -> String {
    let mut text = raw.trim();
    loop {
        let next = strip_wrapping_angle_brackets(trim_outer_punctuation(text));
        if next.len() == text.len() {
            return next.to_string();
        }
        text = next;
    }
}

/// Strip whitespace and punctuation that editors or web pages leave around a copy.
///
/// Angle brackets are deliberately absent here: they are handled by
/// [`strip_wrapping_angle_brackets`] so that generic type arguments are preserved.
fn trim_outer_punctuation(text: &str) -> &str {
    text.trim_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\''
                    | '`'
                    | '.'
                    | ','
                    | ';'
                    | ':'
                    | '!'
                    | '?'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '\u{3000}'
                    | '\u{ff0c}'
                    | '\u{3002}'
                    | '\u{ff1a}'
                    | '\u{ff1b}'
                    | '\u{ff01}'
                    | '\u{ff1f}'
            )
    })
}

/// Strip one layer of `<` / `>` only when the pair wraps the whole text and is balanced.
///
/// - `<Vec<T>>` -> `Vec<T>`
/// - `<div>` -> `div`
/// - `Vec<T>`, `Option<Vec<T>>`, `a < b` and `x >= y` are returned unchanged.
fn strip_wrapping_angle_brackets(text: &str) -> &str {
    let Some(rest) = text.strip_prefix('<') else {
        return text;
    };
    let Some(inner) = rest.strip_suffix('>') else {
        return text;
    };

    let mut depth = 0usize;
    for ch in inner.chars() {
        match ch {
            '<' => depth += 1,
            '>' => match depth.checked_sub(1) {
                // A `>` closed the wrapper before the end: this is an expression, not a wrapper.
                None => return text,
                Some(next) => depth = next,
            },
            _ => {}
        }
    }

    if depth == 0 {
        inner.trim()
    } else {
        text
    }
}
/// Split a programming identifier into semantic words.
///
/// Examples:
/// - `getUserById` -> `["get", "User", "By", "Id"]`
/// - `XMLHttpRequest` -> `["XML", "Http", "Request"]`
/// - `snake_case_name` -> `["snake", "case", "name"]`
/// - `HTTPServer` -> `["HTTP", "Server"]`
pub fn split_identifier(term: &str) -> Vec<String> {
    let chars: Vec<char> = term.chars().collect();
    let mut words = Vec::new();
    let mut current = String::new();

    for (index, &ch) in chars.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }

        let prev = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index + 1).copied();
        let starts_new_word = !current.is_empty()
            && ch.is_uppercase()
            && (prev
                .map(|p| p.is_lowercase() || p.is_numeric())
                .unwrap_or(false)
                || (prev.map(|p| p.is_uppercase()).unwrap_or(false)
                    && next.map(|n| n.is_lowercase()).unwrap_or(false)));

        if starts_new_word {
            words.push(std::mem::take(&mut current));
        }
        current.push(ch);
    }

    if !current.is_empty() {
        words.push(current);
    }

    words
}

/// Return a form that sounds natural when passed to a TTS engine.
pub fn spoken_form(term: &str) -> String {
    let words = split_identifier(term);
    if words.len() > 1 {
        words.join(" ")
    } else {
        term.trim().to_string()
    }
}

pub fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2FA1F
        )
    })
}

/// 输入更像一段自然语言文本（句子/多词），而不是单个单词或代码标识符。
///
/// 含空白（多词）或中文句读标点即按文本处理；`getUserById`、`Vec<T>` 这类单个
/// 单词/标识符返回 `false`。
pub fn looks_like_text(input: &str) -> bool {
    let text = input.trim();
    if text.is_empty() {
        return false;
    }
    if text
        .chars()
        .any(|c| matches!(c, '。' | '！' | '？' | '；' | '，' | '、'))
    {
        return true;
    }
    text.split_whitespace().count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_camel_case() {
        assert_eq!(
            split_identifier("getUserById"),
            vec!["get", "User", "By", "Id"]
        );
    }

    #[test]
    fn splits_acronym_boundary() {
        assert_eq!(
            split_identifier("XMLHttpRequest"),
            vec!["XML", "Http", "Request"]
        );
        assert_eq!(split_identifier("HTTPServer"), vec!["HTTP", "Server"]);
    }

    #[test]
    fn splits_snake_and_kebab_case() {
        assert_eq!(
            split_identifier("snake_case_name"),
            vec!["snake", "case", "name"]
        );
        assert_eq!(
            split_identifier("kebab-case-name"),
            vec!["kebab", "case", "name"]
        );
    }

    #[test]
    fn normalizes_wrapped_text() {
        assert_eq!(normalize_term("  `getUserById`, "), "getUserById");
        assert_eq!(normalize_term("“config_loader”"), "“config_loader”");
    }

    #[test]
    fn keeps_generic_angle_brackets() {
        assert_eq!(normalize_term("Vec<T>"), "Vec<T>");
        assert_eq!(normalize_term("Option<Vec<T>>"), "Option<Vec<T>>");
        assert_eq!(normalize_term("(Vec<T>)"), "Vec<T>");
        assert_eq!(normalize_term("<Vec<T>>"), "Vec<T>");
        assert_eq!(
            normalize_term("HashMap<String, Vec<u8>>"),
            "HashMap<String, Vec<u8>>"
        );
        assert_eq!(normalize_term("<div>"), "div");
        assert_eq!(normalize_term("<value>"), "value");
        assert_eq!(normalize_term("a < b"), "a < b");
        assert_eq!(normalize_term("x >= y"), "x >= y");
        assert_eq!(normalize_term("<a> <b>"), "<a> <b>");
        assert_eq!(normalize_term("< unclosed"), "< unclosed");
    }

    #[test]
    fn builds_spoken_form() {
        assert_eq!(spoken_form("getUserById"), "get User By Id");
        assert_eq!(spoken_form("hello"), "hello");
    }

    #[test]
    fn detects_sentences_as_text() {
        assert!(looks_like_text("We develop and open-source frontier LLMs"));
        assert!(looks_like_text("今天天气不错。"));
        assert!(looks_like_text("你好，世界"));
        assert!(looks_like_text("useState hook"));
    }

    #[test]
    fn keeps_single_identifiers_as_terms() {
        assert!(!looks_like_text("getUserById"));
        assert!(!looks_like_text("Vec<T>"));
        assert!(!looks_like_text("snake_case_name"));
        assert!(!looks_like_text("  borrow  "));
        assert!(!looks_like_text(""));
    }
}
