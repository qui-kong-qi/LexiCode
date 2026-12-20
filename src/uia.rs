//! Read the selected text of the focused control through Windows UI Automation.
//!
//! The UI Automation `TextPattern` (see `docs/uia-research.md`) exposes the current selection of
//! a text control without touching the clipboard or injecting Ctrl+C. It is best-effort: a
//! missing pattern, an empty selection, a permission boundary or a COM failure makes
//! [`selection_text`] return `None`, so the caller can fall back to the existing Ctrl+C capture.
//!
//! The public API is kept small on purpose:
//!
//! - [`selection_text`] queries the focused element and up to six ancestors (Windows only; the
//!   non-Windows stub always returns `None`).
//! - [`sanitize_selection`] turns a raw selection into a single word or short phrase, or rejects
//!   it. It is a pure function and is unit-tested on every platform.

/// Maximum number of ancestor levels walked after the focused element (the focused element plus
/// its six closest ancestors are checked).
#[cfg(windows)]
const MAX_ANCESTOR_DEPTH: usize = 6;

/// Maximum accepted length of a selection, in Unicode scalar values (`char`s).
const MAX_SELECTION_CHARS: usize = 2000;

/// Maximum accepted number of lines in a selection; three lines or more are rejected.
const MAX_SELECTION_LINES: usize = 2;

/// 清洗取到的原始选区，得到适合单个词条查询的文本。
///
/// 规则：
/// - 去掉首尾空白（空格、制表符、换行、全角空格等）；
/// - 空文本、超过 2000 个字符、超过 2 行（3 行及以上）返回 `None`；
/// - 除空白类控制字符（`\t`、`\n`、`\r` 等）外，含其他控制字符返回 `None`；
/// - 内部连续的空白和换行折叠成单个空格。
///
/// 返回 `None` 表示这不是一个适合查词的选区，调用方应回退到 Ctrl+C 取词或提示用户手动输入。
pub fn sanitize_selection(raw: &str) -> Option<String> {
    // Reject control characters early, but keep whitespace characters such as '\n', '\r' and
    // '\t': they are collapsed below and are what multi-line selections contain.
    if raw.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().count() > MAX_SELECTION_CHARS {
        return None;
    }
    // Normalize CRLF and lone CR so that line counting works for Windows text controls.
    let normalized = trimmed.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.split('\n').count() > MAX_SELECTION_LINES {
        return None;
    }
    let collapsed = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        None
    } else {
        Some(collapsed)
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
        SupportedTextSelection_None, UIA_TextPatternId,
    };

    use super::{sanitize_selection, MAX_ANCESTOR_DEPTH};

    /// Balances `CoInitializeEx` on every exit path of `selection_text`.
    struct ComGuard {
        should_uninitialize: bool,
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninitialize {
                // SAFETY: `should_uninitialize` is true only when `CoInitializeEx` succeeded on
                // this thread, and the guard drops after all COM objects created here.
                unsafe { CoUninitialize() };
            }
        }
    }

    /// Read the selection of one element via `TextPattern`. The result is raw (not cleaned);
    /// `None` when the element has no usable text pattern or no non-empty selection.
    fn selection_from_element(element: &IUIAutomationElement) -> Option<String> {
        // SAFETY: `element` is a live UIA element owned by the caller; the returned pattern and
        // ranges are released before this function returns. All calls happen on the thread that
        // initialized COM in `selection_text`.
        unsafe {
            // `GetCurrentPatternAs` fails with E_NOINTERFACE / UIA_E_NOTSUPPORTED for elements
            // that do not expose TextPattern; that is the common case on non-text ancestors.
            let pattern: IUIAutomationTextPattern =
                element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;

            // Some providers report "no selection support" and then fail `GetSelection`; treat
            // that as "no selection" and let the caller try the next ancestor.
            if let Ok(supported) = pattern.SupportedTextSelection() {
                if supported == SupportedTextSelection_None {
                    return None;
                }
            }

            let ranges = pattern.GetSelection().ok()?;
            if ranges.Length().ok()? <= 0 {
                return None;
            }
            // Discontiguous selections may return several ranges; for a dictionary lookup the
            // first range is the meaningful one.
            let range = ranges.GetElement(0).ok()?;

            // `-1` means "no length limit": return the whole selected range. The result is
            // cleaned and capped by `sanitize_selection` before it leaves this module.
            let text = range.GetText(-1).ok()?;
            // windows-strings 0.101's `BSTR` has no `Display` impl; `display()` is the lossy
            // UTF-16 adapter that yields a `String` through `to_string()`.
            let text = text.display().to_string();
            if text.trim().is_empty() {
                None
            } else {
                Some(text)
            }
        }
    }

    /// Query the focused element and up to six control-view ancestors; return the first clean
    /// selection.
    pub(super) fn selection_text() -> Option<String> {
        // SAFETY: COM is initialized on this thread before any UIA object is created, and
        // `ComGuard` calls `CoUninitialize` only for a successful initialization after every COM
        // object in this function has been dropped. `CoCreateInstance` and the UIA methods are
        // COM calls on objects created here; they are used on the same thread.
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let should_uninitialize = if hr.is_ok() {
                true
            } else if hr == RPC_E_CHANGED_MODE {
                // The calling thread already has a different apartment model (for example an STA
                // created by the hotkey thread). COM is initialized, so keep going, but do not
                // call `CoUninitialize` for this call.
                false
            } else {
                return None;
            };
            let _com = ComGuard {
                should_uninitialize,
            };

            let automation: IUIAutomation =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .ok()?;

            // `GetFocusedElement` can fail with UIA_E_ELEMENTNOTAVAILABLE when the focus moves
            // while the call is in flight; treat that as "no UIA text" and let the caller fall
            // back to Ctrl+C.
            let focused = automation.GetFocusedElement().ok()?;

            // If the walker cannot be created we still try the focused element itself.
            let walker = automation.ControlViewWalker().ok();

            let mut element = focused;
            for depth in 0..=MAX_ANCESTOR_DEPTH {
                if let Some(cleaned) =
                    selection_from_element(&element).and_then(|raw| sanitize_selection(&raw))
                {
                    return Some(cleaned);
                }
                if depth == MAX_ANCESTOR_DEPTH {
                    break;
                }
                let Some(walker) = walker.as_ref() else {
                    break;
                };
                // Stop at the desktop root or at elements without a control-view parent: the
                // provider reports an error there, and trying further ancestors is pointless.
                let Ok(parent) = walker.GetParentElement(&element) else {
                    break;
                };
                element = parent;
            }
            None
        }
    }
}

/// 通过 UI Automation `TextPattern` 读取当前焦点元素（或最多向上 6 层父元素）的选中文本。
///
/// 返回清洗后的文本（规则见 [`sanitize_selection`]）。没有选区、焦点元素不支持
/// `TextPattern`、权限不足（例如目标窗口以管理员身份运行）或 COM 调用失败时返回 `None`，
/// 调用方应回退到模拟 Ctrl+C 取词。本函数不读写剪贴板，也不发送键盘输入。
#[cfg(windows)]
pub fn selection_text() -> Option<String> {
    imp::selection_text()
}

/// 非 Windows 平台没有 UI Automation，始终返回 `None`。
#[cfg(not(windows))]
pub fn selection_text() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::sanitize_selection;

    #[test]
    fn keeps_single_word_and_camel_case() {
        assert_eq!(
            sanitize_selection("  getUserById \r\n"),
            Some("getUserById".to_string())
        );
        assert_eq!(
            sanitize_selection("XMLHttpRequest"),
            Some("XMLHttpRequest".to_string())
        );
    }

    #[test]
    fn keeps_chinese_terms() {
        assert_eq!(
            sanitize_selection("\u{3000}泛型 尖括号\u{3000}"),
            Some("泛型 尖括号".to_string())
        );
        assert_eq!(sanitize_selection("中文"), Some("中文".to_string()));
    }

    #[test]
    fn collapses_internal_whitespace() {
        assert_eq!(
            sanitize_selection("  hello   world  "),
            Some("hello world".to_string())
        );
        assert_eq!(sanitize_selection("a\tb\t\tc"), Some("a b c".to_string()));
        assert_eq!(sanitize_selection("a\u{3000}b"), Some("a b".to_string()));
    }

    #[test]
    fn allows_two_lines() {
        assert_eq!(
            sanitize_selection("alpha\nbeta"),
            Some("alpha beta".to_string())
        );
        assert_eq!(
            sanitize_selection("alpha\r\nbeta"),
            Some("alpha beta".to_string())
        );
        assert_eq!(
            sanitize_selection("alpha\rbeta"),
            Some("alpha beta".to_string())
        );
    }

    #[test]
    fn rejects_three_or_more_lines() {
        assert_eq!(sanitize_selection("alpha\nbeta\ngamma"), None);
        assert_eq!(sanitize_selection("alpha\n\nbeta"), None);
        assert_eq!(sanitize_selection("alpha\r\nbeta\r\ngamma"), None);
    }

    #[test]
    fn rejects_empty_and_whitespace_only() {
        assert_eq!(sanitize_selection(""), None);
        assert_eq!(sanitize_selection(" \t\r\n "), None);
        assert_eq!(sanitize_selection("\u{3000}\n\t"), None);
    }

    #[test]
    fn rejects_overlong_selection() {
        assert_eq!(sanitize_selection(&"a".repeat(2001)), None);
        assert_eq!(sanitize_selection(&"汉".repeat(2001)), None);
    }

    #[test]
    fn accepts_exactly_max_length() {
        let max_ascii = "a".repeat(2000);
        assert_eq!(sanitize_selection(&max_ascii), Some(max_ascii.clone()));
        let max_cjk = "汉".repeat(2000);
        assert_eq!(sanitize_selection(&max_cjk), Some(max_cjk.clone()));
    }

    #[test]
    fn rejects_control_characters() {
        assert_eq!(sanitize_selection("foo\u{0000}bar"), None);
        assert_eq!(sanitize_selection("foo\u{0007}bar"), None);
        assert_eq!(sanitize_selection("foo\u{007f}bar"), None);
        assert_eq!(sanitize_selection("foo\u{0008}"), None);
    }

    #[test]
    fn keeps_code_punctuation() {
        assert_eq!(sanitize_selection(" Vec<T> "), Some("Vec<T>".to_string()));
        assert_eq!(
            sanitize_selection("a < b && c > d"),
            Some("a < b && c > d".to_string())
        );
        assert_eq!(
            sanitize_selection("Option<Vec<u8>>"),
            Some("Option<Vec<u8>>".to_string())
        );
    }
}
