//! 全局热键的解析、格式化与注册错误文案。
//!
//! `Settings.hotkey` 里存的是给人看的字符串（如 `Ctrl+Alt+D`），真正的
//! `global_hotkey::hotkey::HotKey` 由 [`normalize_hotkey`] 解析出来。
//! 解析错误一律是中文，可以直接贴到状态栏上。

use global_hotkey::hotkey::{Code, HotKey, Modifiers};

/// 默认热键。`app::HOTKEY_LABEL` 与 `Settings::default().hotkey` 都指向它。
pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+D";

/// 允许的主键：A–Z、0–9、F1–F12。
const KEYS: &[(Code, &str)] = &[
    (Code::KeyA, "A"),
    (Code::KeyB, "B"),
    (Code::KeyC, "C"),
    (Code::KeyD, "D"),
    (Code::KeyE, "E"),
    (Code::KeyF, "F"),
    (Code::KeyG, "G"),
    (Code::KeyH, "H"),
    (Code::KeyI, "I"),
    (Code::KeyJ, "J"),
    (Code::KeyK, "K"),
    (Code::KeyL, "L"),
    (Code::KeyM, "M"),
    (Code::KeyN, "N"),
    (Code::KeyO, "O"),
    (Code::KeyP, "P"),
    (Code::KeyQ, "Q"),
    (Code::KeyR, "R"),
    (Code::KeyS, "S"),
    (Code::KeyT, "T"),
    (Code::KeyU, "U"),
    (Code::KeyV, "V"),
    (Code::KeyW, "W"),
    (Code::KeyX, "X"),
    (Code::KeyY, "Y"),
    (Code::KeyZ, "Z"),
    (Code::Digit0, "0"),
    (Code::Digit1, "1"),
    (Code::Digit2, "2"),
    (Code::Digit3, "3"),
    (Code::Digit4, "4"),
    (Code::Digit5, "5"),
    (Code::Digit6, "6"),
    (Code::Digit7, "7"),
    (Code::Digit8, "8"),
    (Code::Digit9, "9"),
    (Code::F1, "F1"),
    (Code::F2, "F2"),
    (Code::F3, "F3"),
    (Code::F4, "F4"),
    (Code::F5, "F5"),
    (Code::F6, "F6"),
    (Code::F7, "F7"),
    (Code::F8, "F8"),
    (Code::F9, "F9"),
    (Code::F10, "F10"),
    (Code::F11, "F11"),
    (Code::F12, "F12"),
];

/// 解析后的热键：一组修饰键 + 一个主键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeySpec {
    pub mods: Modifiers,
    pub code: Code,
}

impl HotkeySpec {
    pub fn new(mods: Modifiers, code: Code) -> Self {
        Self { mods, code }
    }

    /// 转成 `global_hotkey` 的 `HotKey`（`id` 由 crate 按 mods + code 算出来）。
    pub fn to_hotkey(self) -> HotKey {
        HotKey::new(Some(self.mods), self.code)
    }

    /// 规范显示：修饰键固定按 Ctrl → Alt → Shift → Win 排，如 `Ctrl+Alt+D`。
    pub fn display(self) -> String {
        format_hotkey(self.mods, self.code)
    }
}

impl Default for HotkeySpec {
    fn default() -> Self {
        normalize_hotkey(DEFAULT_HOTKEY).expect("默认热键必须能解析")
    }
}

/// 把修饰键 + 主键拼成规范显示文本。
pub fn format_hotkey(mods: Modifiers, code: Code) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(5);
    if mods.contains(Modifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if mods.contains(Modifiers::ALT) {
        parts.push("Alt");
    }
    if mods.contains(Modifiers::SHIFT) {
        parts.push("Shift");
    }
    if mods.contains(Modifiers::META) {
        parts.push("Win");
    }
    parts.push(key_name(code).unwrap_or("Key"));
    parts.join("+")
}

/// 把 `HotKey` 转成规范显示文本。
pub fn format_hotkey_of(hotkey: &HotKey) -> String {
    format_hotkey(hotkey.mods, hotkey.key)
}

fn key_name(code: Code) -> Option<&'static str> {
    KEYS.iter()
        .find(|(candidate, _)| *candidate == code)
        .map(|(_, name)| *name)
}

fn parse_key(token: &str) -> Option<Code> {
    KEYS.iter()
        .find(|(_, name)| name.eq_ignore_ascii_case(token))
        .map(|(code, _)| *code)
}

/// 解析 `Settings.hotkey` 里的显示字符串。
///
/// 规则：至少一个修饰键（`Ctrl` / `Alt` / `Shift` / `Win`）+ 恰好一个主键
/// （A–Z、0–9、F1–F12）；大小写和空格无所谓，修饰键写在前后面都行；
/// `Control`、`Super`、`Meta`、`Cmd`、`Windows` 都认。
pub fn normalize_hotkey(input: &str) -> Result<HotkeySpec, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("热键不能为空，例如 Ctrl+Alt+D".to_string());
    }

    let tokens: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if tokens.iter().any(|token| token.is_empty()) {
        return Err(format!(
            "热键「{trimmed}」里有空的部分，正确写法例如 Ctrl+Alt+D"
        ));
    }

    let mut mods = Modifiers::empty();
    let mut key: Option<Code> = None;

    for token in tokens {
        let modifier = match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(Modifiers::CONTROL),
            "alt" | "option" => Some(Modifiers::ALT),
            "shift" => Some(Modifiers::SHIFT),
            "win" | "windows" | "super" | "meta" | "cmd" | "command" => Some(Modifiers::META),
            _ => None,
        };
        if let Some(modifier) = modifier {
            if mods.contains(modifier) {
                return Err(format!("热键「{trimmed}」里修饰键「{token}」重复了"));
            }
            mods |= modifier;
            continue;
        }
        if let Some(code) = parse_key(token) {
            if key.is_some() {
                return Err(format!(
                    "热键「{trimmed}」里只能有一个主键（A–Z、0–9、F1–F12）"
                ));
            }
            key = Some(code);
            continue;
        }
        return Err(format!(
            "无法识别的热键部分「{token}」：修饰键支持 Ctrl / Alt / Shift / Win，主键支持 A–Z、0–9、F1–F12"
        ));
    }

    let Some(code) = key else {
        return Err(format!("热键「{trimmed}」缺少主键，例如 Ctrl+Alt+D"));
    };
    if mods.is_empty() {
        return Err(format!(
            "热键「{trimmed}」至少需要一个修饰键（Ctrl / Alt / Shift / Win）"
        ));
    }
    Ok(HotkeySpec { mods, code })
}

/// 把 `global_hotkey` 的注册错误翻译成给用户看的中文。
///
/// 注意（核对 `global-hotkey` 0.11 的 Windows 实现）：`RegisterHotKey` 返回
/// `ERROR_HOTKEY_ALREADY_REGISTERED`(1409) 时 crate 一律给
/// `Error::AlreadyRegistered`——「本进程重复注册」和「被其他程序占用」都会落到这里；
/// `Error::FailedToRegister` 只在「未知 VK code」时出现；其余失败是 `Error::OsError`。
/// 所以三种都要提示「可能被其他程序占用」。
pub fn describe_register_error(err: &global_hotkey::Error, label: &str) -> String {
    use global_hotkey::Error;
    match err {
        Error::AlreadyRegistered(_) => format!(
            "热键 {label} 无法注册：已被其他程序占用（或本程序已经注册过同一组合）。请换一个组合，或关闭占用它的程序后重试"
        ),
        Error::FailedToRegister(msg) => format!(
            "热键 {label} 无法注册：{msg}。这个组合可能不受 Windows 支持，请换一个组合"
        ),
        Error::OsError(e) => format!(
            "热键 {label} 注册失败（系统错误：{e}）。可能被其他程序占用，请换一个组合试试"
        ),
        other => format!("热键 {label} 注册失败：{other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_parses_and_roundtrips() {
        let spec = HotkeySpec::default();
        assert_eq!(spec.mods, Modifiers::CONTROL | Modifiers::ALT);
        assert_eq!(spec.code, Code::KeyD);
        assert_eq!(spec.display(), DEFAULT_HOTKEY);
        assert_eq!(normalize_hotkey(DEFAULT_HOTKEY).unwrap(), spec);

        // 转出来的 HotKey 原样带着 mods 与 code。
        let hotkey = spec.to_hotkey();
        assert_eq!(hotkey.mods, spec.mods);
        assert_eq!(hotkey.key, spec.code);
        assert_eq!(format_hotkey_of(&hotkey), "Ctrl+Alt+D");
    }

    #[test]
    fn parsing_ignores_case_and_spaces_and_orders_modifiers() {
        assert_eq!(
            normalize_hotkey("  control + alt + d ").unwrap().display(),
            "Ctrl+Alt+D"
        );
        assert_eq!(
            normalize_hotkey("SHIFT+ctrl+f9").unwrap().display(),
            "Ctrl+Shift+F9"
        );
        assert_eq!(
            normalize_hotkey("alt+shift+ctrl+win+1").unwrap().display(),
            "Ctrl+Alt+Shift+Win+1"
        );
    }

    #[test]
    fn win_aliases_all_mean_the_windows_key() {
        for text in [
            "win+1",
            "windows+1",
            "super+1",
            "meta+1",
            "cmd+1",
            "command+1",
        ] {
            let spec = normalize_hotkey(text).unwrap();
            assert_eq!(spec.mods, Modifiers::META, "{text}");
            assert_eq!(spec.code, Code::Digit1, "{text}");
            assert_eq!(spec.display(), "Win+1", "{text}");
        }
    }

    #[test]
    fn supports_letters_digits_and_function_keys() {
        assert_eq!(normalize_hotkey("Ctrl+A").unwrap().code, Code::KeyA);
        assert_eq!(normalize_hotkey("Ctrl+z").unwrap().code, Code::KeyZ);
        assert_eq!(normalize_hotkey("Ctrl+0").unwrap().code, Code::Digit0);
        assert_eq!(normalize_hotkey("Ctrl+9").unwrap().code, Code::Digit9);
        assert_eq!(normalize_hotkey("Ctrl+F1").unwrap().code, Code::F1);
        assert_eq!(normalize_hotkey("Ctrl+f12").unwrap().code, Code::F12);
    }

    #[test]
    fn rejects_empty_input() {
        assert!(normalize_hotkey("").unwrap_err().contains("不能为空"));
        assert!(normalize_hotkey("   ").unwrap_err().contains("不能为空"));
    }

    #[test]
    fn requires_at_least_one_modifier() {
        let err = normalize_hotkey("D").unwrap_err();
        assert!(err.contains("至少需要一个修饰键"), "{err}");
        let err = normalize_hotkey("F9").unwrap_err();
        assert!(err.contains("至少需要一个修饰键"), "{err}");
    }

    #[test]
    fn requires_exactly_one_main_key() {
        let err = normalize_hotkey("Ctrl+Alt").unwrap_err();
        assert!(err.contains("缺少主键"), "{err}");
        let err = normalize_hotkey("Ctrl+Alt+D+F9").unwrap_err();
        assert!(err.contains("只能有一个主键"), "{err}");
    }

    #[test]
    fn rejects_duplicate_modifiers_and_unknown_parts() {
        let err = normalize_hotkey("Ctrl+ctrl+D").unwrap_err();
        assert!(err.contains("重复"), "{err}");
        let err = normalize_hotkey("Ctrl+Alt+Fn+D").unwrap_err();
        assert!(err.contains("无法识别"), "{err}");
        let err = normalize_hotkey("Ctrl+Alt+D+").unwrap_err();
        assert!(err.contains("空"), "{err}");
    }

    #[test]
    fn register_errors_are_translated_to_chinese() {
        let hotkey = HotkeySpec::default().to_hotkey();
        let already = global_hotkey::Error::AlreadyRegistered(hotkey);
        let text = describe_register_error(&already, "Ctrl+Alt+D");
        assert!(text.contains("Ctrl+Alt+D"), "{text}");
        assert!(text.contains("占用"), "{text}");

        let failed = global_hotkey::Error::FailedToRegister("Unknown VKCode".to_string());
        let text = describe_register_error(&failed, "Ctrl+Alt+D");
        assert!(text.contains("Ctrl+Alt+D"), "{text}");

        let os = global_hotkey::Error::OsError(std::io::Error::from_raw_os_error(5));
        let text = describe_register_error(&os, "Ctrl+Alt+D");
        assert!(text.contains("Ctrl+Alt+D"), "{text}");
    }
}
