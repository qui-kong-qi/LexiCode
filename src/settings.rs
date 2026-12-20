use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const APP_DIR_NAME: &str = "LexiCode";
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com";
pub const DEFAULT_MODEL: &str = "deepseek-flash";

/// 回答档位：简洁（省 token、更快）或详解（完整六段结构）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnswerStyle {
    #[default]
    Compact,
    Detailed,
}

impl AnswerStyle {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "detailed" => Self::Detailed,
            _ => Self::Compact,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Detailed => "detailed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "简洁",
            Self::Detailed => "详解",
        }
    }
}

/// 解释语言（D-续2）：代码 → 界面显示名。第一项是默认值。
pub const EXPLAIN_LANGUAGES: &[(&str, &str)] = &[
    ("zh-CN", "简体中文"),
    ("en-US", "English"),
    ("ja-JP", "日本語"),
    ("ko-KR", "한국어"),
    ("fr-FR", "Français"),
    ("de-DE", "Deutsch"),
    ("es-ES", "Español"),
    ("ru-RU", "Русский"),
];

pub const DEFAULT_EXPLAIN_LANGUAGE: &str = "zh-CN";

fn is_supported_explain_language(code: &str) -> bool {
    EXPLAIN_LANGUAGES.iter().any(|(c, _)| *c == code)
}

fn deserialize_answer_style<'de, D>(deserializer: D) -> std::result::Result<AnswerStyle, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = String::deserialize(deserializer).unwrap_or_default();
    Ok(AnswerStyle::parse(&raw))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDataDir {
    pub dir: PathBuf,
    /// `env`（`LEXICODE_DATA_DIR`）/ `setting`（`Settings.data_dir`）/ `default`。
    pub source: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f32,
    /// Automatically store every successful explanation in the word book.
    pub auto_save: bool,
    /// Ask DeepSeek's official API to run in thinking mode (slow and costly; off by default).
    pub thinking: bool,
    /// Keep the main window always on top of other windows.
    pub pinned: bool,
    /// Disallow resizing the main window (fixed size).
    pub fixed_size: bool,
    /// 全局热键的显示文本，例如 `Ctrl+Alt+D`（由 `hotkey::normalize_hotkey` 解析与规范化）。
    pub hotkey: String,
    /// 开机自动启动（写当前用户注册表 Run 项，带 `--minimized` 静默驻留托盘）。
    pub start_with_windows: bool,
    /// 回答档位默认值（简洁 / 详解，C-续5）。
    #[serde(deserialize_with = "deserialize_answer_style")]
    pub answer_style: AnswerStyle,
    /// 解释语言（D-续2），取值见 `EXPLAIN_LANGUAGES`。
    pub explain_language: String,
    /// 数据目录（D-续1）：空 = 用默认 `%APPDATA%\LexiCode`；非空必须是绝对路径。
    pub data_dir: String,
    /// TTS 音频缓存开关（C-续7 P1）；关闭后每次都用 PowerShell 即时朗读。
    pub tts_cache: bool,
    /// TTS 引擎：`auto`（默认）/ `baidu` / `youdao` / `sapi`；非法值回退 `auto`。
    pub tts_engine: String,
    /// 热键被占用时可关闭的进程白名单（C-续4，默认空 = 绝不结束任何进程）。
    pub conflict_processes: Vec<String>,
    /// 界面主题（C-续1）：`auto` / `light` / `dark`；非法值回退 `auto`。
    pub theme: String,
    /// 界面语言（D-续3）：`zh-CN` / `en-US`；非法值回退 `zh-CN`。
    pub ui_language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: DEFAULT_MODEL.to_string(),
            max_tokens: 800,
            temperature: 0.2,
            auto_save: false,
            thinking: false,
            pinned: false,
            fixed_size: false,
            hotkey: crate::hotkey::DEFAULT_HOTKEY.to_string(),
            start_with_windows: false,
            answer_style: AnswerStyle::Compact,
            explain_language: DEFAULT_EXPLAIN_LANGUAGE.to_string(),
            data_dir: String::new(),
            tts_cache: true,
            tts_engine: "auto".to_string(),
            conflict_processes: Vec::new(),
            theme: "auto".to_string(),
            ui_language: "zh-CN".to_string(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = settings_path();
        let mut settings = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();

        // 手改配置文件时常见的情况：字段写成空串或者干脆删掉，这里补回默认值，
        // 否则 endpoint() 会拼出相对地址。
        if settings.base_url.trim().is_empty() {
            settings.base_url = DEFAULT_BASE_URL.to_string();
        }
        if settings.model.trim().is_empty() {
            settings.model = DEFAULT_MODEL.to_string();
        }

        // 解释语言：手改配置写了不支持的值时回退到默认中文。
        let language = settings.explain_language.trim().to_string();
        settings.explain_language = if is_supported_explain_language(&language) {
            language
        } else {
            DEFAULT_EXPLAIN_LANGUAGE.to_string()
        };

        // 数据目录：去掉两侧空白；相对路径在使用时会被拒绝并提示，不在这里静默改写。
        settings.data_dir = settings.data_dir.trim().to_string();
        settings.conflict_processes = settings
            .conflict_processes
            .iter()
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();

        // 界面主题 / 界面语言：非法值回退默认（auto / zh-CN），旧配置缺字段走 serde default。
        settings.theme = crate::theme::Theme::parse(settings.theme.trim())
            .unwrap_or(crate::theme::Theme::Auto)
            .as_str()
            .to_string();
        settings.ui_language = crate::i18n::Lang::parse(settings.ui_language.trim())
            .unwrap_or(crate::i18n::Lang::ZhCn)
            .as_str()
            .to_string();

        // TTS 引擎：非法值回退自动（在线优先、失败回退 SAPI）。
        settings.tts_engine = crate::tts::TtsEngine::parse(settings.tts_engine.trim())
            .as_str()
            .to_string();

        // 手改配置时热键可能写成空串、少了修饰键或者干脆不认识：回退默认值；
        // 能解析的顺手规范成 `Ctrl+Alt+D` 这种显示形式。
        match crate::hotkey::normalize_hotkey(&settings.hotkey) {
            Ok(spec) => settings.hotkey = spec.display(),
            Err(_) => settings.hotkey = crate::hotkey::DEFAULT_HOTKEY.to_string(),
        }

        if settings.api_key.trim().is_empty() {
            if let Some(key) = env_api_key() {
                settings.api_key = key;
            }
        }
        settings
    }

    pub fn save(&self) -> Result<()> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let on_disk = self.for_disk(env_api_key().as_deref());
        fs::write(&path, serde_json::to_string_pretty(&on_disk)?)?;
        Ok(())
    }

    /// 准备写入 `settings.json` 的一份副本：环境变量兜底来的 Key 会被抹掉。
    ///
    /// `DEEPSEEK_API_KEY` 只是本机临时兜底（CI、临时会话），不该顺手写进 `settings.json`
    /// 变成一份长期明文；下次启动照样能从环境变量取到。用户自己填在设置页的 Key 不受影响。
    pub fn for_disk(&self, env_key: Option<&str>) -> Settings {
        let mut on_disk = self.clone();
        if let Some(env_key) = env_key {
            let env_key = env_key.trim();
            if !env_key.is_empty() && on_disk.api_key.trim() == env_key {
                on_disk.api_key.clear();
            }
        }
        on_disk
    }

    pub fn has_api_key(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    pub fn endpoint(&self) -> String {
        let base = self.base_url.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        }
    }
}

/// 环境变量给的兜底 Key（`DEEPSEEK_API_KEY`）：只在本次运行用，不写进 `settings.json`。
pub fn env_api_key() -> Option<String> {
    std::env::var("DEEPSEEK_API_KEY")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn app_data_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join(APP_DIR_NAME);
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home).join(".lexicode");
    }
    PathBuf::from(".").join(".lexicode")
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

/// 生效的数据目录（D-续1）：`LEXICODE_DATA_DIR` > `Settings.data_dir` > 默认目录。
///
/// `settings.json` 本身永远留在 `%APPDATA%\LexiCode`（要先读到它才知道 `data_dir`）。
pub fn resolve_data_dir(settings: &Settings) -> std::result::Result<ResolvedDataDir, String> {
    if let Some(env_dir) = std::env::var_os("LEXICODE_DATA_DIR") {
        let env_dir = env_dir.to_string_lossy().trim().to_string();
        if !env_dir.is_empty() {
            let path = PathBuf::from(&env_dir);
            if !path.is_absolute() {
                return Err(format!(
                    "环境变量 LEXICODE_DATA_DIR 必须是绝对路径（当前为 `{env_dir}`）"
                ));
            }
            return Ok(ResolvedDataDir {
                dir: path,
                source: "env",
            });
        }
    }

    let configured = settings.data_dir.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if !path.is_absolute() {
            return Err(format!(
                "数据目录必须是绝对路径（当前为 `{configured}`），请到「设置」里改回默认或选择有效目录"
            ));
        }
        return Ok(ResolvedDataDir {
            dir: path,
            source: "setting",
        });
    }

    Ok(ResolvedDataDir {
        dir: app_data_dir(),
        source: "default",
    })
}

/// 生效的数据目录；配置非法时退回默认目录（`LEXICODE_DATA_DIR` 非法时也一样回退并在设置页提示）。
pub fn data_dir_or_default(settings: &Settings) -> PathBuf {
    resolve_data_dir(settings)
        .map(|resolved| resolved.dir)
        .unwrap_or_else(|_| app_data_dir())
}

/// 数据目录配置错误提示（合法或未配置时返回 `None`）。
pub fn data_dir_error(settings: &Settings) -> Option<String> {
    resolve_data_dir(settings).err()
}

/// 生词本 / 查询缓存 / 记账共用的 SQLite 路径（D-续1 后随数据目录走）。
pub fn wordbook_path_for(settings: &Settings) -> PathBuf {
    data_dir_or_default(settings).join("wordbook.db")
}

/// TTS 音频缓存目录（C-续7）：`<数据目录>\audio`。
pub fn audio_dir_for(settings: &Settings) -> PathBuf {
    data_dir_or_default(settings).join("audio")
}

/// 旧的无参入口，保持兼容（默认数据目录）。
pub fn wordbook_path() -> PathBuf {
    app_data_dir().join("wordbook.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_disk_drops_only_the_env_fallback_key() {
        let settings = Settings {
            api_key: "sk-from-env".to_string(),
            ..Settings::default()
        };

        // 兜底来的 Key 不落盘
        assert!(settings.for_disk(Some("sk-from-env")).api_key.is_empty());
        // 手填的 Key 与当前环境变量不一致时原样保留
        assert_eq!(settings.for_disk(Some("sk-other")).api_key, "sk-from-env");
        // 没有环境变量时原样保留
        assert_eq!(settings.for_disk(None).api_key, "sk-from-env");
        // 空/空白环境变量不算兜底
        assert_eq!(settings.for_disk(Some("   ")).api_key, "sk-from-env");
        assert_eq!(settings.for_disk(Some("")).api_key, "sk-from-env");

        // 两侧空白不影响判断
        let padded = Settings {
            api_key: "  sk-from-env  ".to_string(),
            ..Settings::default()
        };
        assert!(padded.for_disk(Some("sk-from-env")).api_key.is_empty());

        // 其余字段照抄
        let on_disk = settings.for_disk(Some("sk-from-env"));
        assert_eq!(on_disk.base_url, DEFAULT_BASE_URL);
        assert_eq!(on_disk.model, DEFAULT_MODEL);
        assert_eq!(on_disk.max_tokens, 800);
        assert!(!on_disk.thinking);
        assert!(!on_disk.start_with_windows);
        assert_eq!(on_disk.answer_style, AnswerStyle::Compact);
        assert_eq!(on_disk.explain_language, "zh-CN");
        assert!(on_disk.data_dir.is_empty());
        assert!(on_disk.tts_cache);
        assert_eq!(on_disk.tts_engine, "auto");
        assert!(on_disk.conflict_processes.is_empty());
    }

    #[test]
    fn hotkey_defaults_to_ctrl_alt_d_and_tolerates_old_config() {
        assert_eq!(Settings::default().hotkey, "Ctrl+Alt+D");

        // 老版本 settings.json 没有 hotkey 字段，也要能反序列化成默认值。
        let old: Settings =
            serde_json::from_str(r#"{"api_key":"sk-old","model":"deepseek-flash"}"#).unwrap();
        assert_eq!(old.hotkey, "Ctrl+Alt+D");

        let custom = Settings {
            hotkey: "Ctrl+Shift+F9".to_string(),
            ..Settings::default()
        };
        let json = serde_json::to_string(&custom).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.hotkey, "Ctrl+Shift+F9");
    }

    #[test]
    fn window_prefs_default_off_and_tolerate_old_config() {
        let defaults = Settings::default();
        assert!(!defaults.pinned);
        assert!(!defaults.fixed_size);
        assert!(!defaults.start_with_windows);

        // 老版本写盘的 settings.json 没有这两个字段，反序列化后应保持关闭。
        let old: Settings =
            serde_json::from_str(r#"{"api_key":"sk-old","model":"deepseek-flash"}"#).unwrap();
        assert!(!old.pinned);
        assert!(!old.fixed_size);
        assert!(!old.start_with_windows);
        assert_eq!(old.api_key, "sk-old");

        // 开启后可以往返。
        let on = Settings {
            pinned: true,
            fixed_size: true,
            start_with_windows: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&on).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert!(back.pinned);
        assert!(back.fixed_size);
        assert!(back.start_with_windows);
    }

    #[test]
    fn answer_style_and_language_tolerate_old_or_invalid_config() {
        assert_eq!(Settings::default().answer_style, AnswerStyle::Compact);
        assert_eq!(Settings::default().explain_language, "zh-CN");

        // 旧配置没有新字段：默认简洁 + 中文。
        let old: Settings =
            serde_json::from_str(r#"{"api_key":"sk-old","model":"deepseek-flash"}"#).unwrap();
        assert_eq!(old.answer_style, AnswerStyle::Compact);
        assert_eq!(old.explain_language, "zh-CN");
        assert!(old.tts_cache);
        assert_eq!(old.tts_engine, "auto");
        assert!(old.conflict_processes.is_empty());
        assert_eq!(old.theme, "auto");
        assert_eq!(old.ui_language, "zh-CN");

        // 手改配置写错档位/语言：不能把整份配置解析失败，回退默认。
        let bad: Settings = serde_json::from_str(
            r#"{"api_key":"sk-old","answer_style":"verbose","explain_language":"xx-YY"}"#,
        )
        .unwrap();
        assert_eq!(bad.answer_style, AnswerStyle::Compact);
        assert_eq!(bad.explain_language, "xx-YY");
        // load() 才做语言白名单回退；这里单独验证规范化函数会回退。
        assert_eq!(
            if is_supported_explain_language(bad.explain_language.trim()) {
                bad.explain_language.clone()
            } else {
                DEFAULT_EXPLAIN_LANGUAGE.to_string()
            },
            "zh-CN"
        );

        // 详解可以往返。
        let detailed = Settings {
            answer_style: AnswerStyle::Detailed,
            explain_language: "en-US".to_string(),
            ..Settings::default()
        };
        let json = serde_json::to_string(&detailed).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.answer_style, AnswerStyle::Detailed);
        assert_eq!(back.explain_language, "en-US");
    }

    #[test]
    fn data_dir_resolution_prefers_setting_and_rejects_relative_path() {
        let default = Settings::default();
        let resolved = resolve_data_dir(&default).unwrap();
        assert_eq!(resolved.source, "default");
        assert_eq!(resolved.dir, app_data_dir());

        let custom = Settings {
            data_dir: "C:\\LexiCodeData".to_string(),
            ..Settings::default()
        };
        let resolved = resolve_data_dir(&custom).unwrap();
        assert_eq!(resolved.source, "setting");
        assert_eq!(resolved.dir, PathBuf::from("C:\\LexiCodeData"));

        let relative = Settings {
            data_dir: "data".to_string(),
            ..Settings::default()
        };
        let err = resolve_data_dir(&relative).unwrap_err();
        assert!(err.contains("绝对路径"), "err = {err}");
        assert_eq!(data_dir_or_default(&relative), app_data_dir());
    }
}
