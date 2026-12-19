use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const APP_DIR_NAME: &str = "LexiCode";
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com";
pub const DEFAULT_MODEL: &str = "deepseek-flash";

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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: DEFAULT_MODEL.to_string(),
            max_tokens: 1200,
            temperature: 0.2,
            auto_save: false,
            thinking: false,
            pinned: false,
            fixed_size: false,
            hotkey: crate::hotkey::DEFAULT_HOTKEY.to_string(),
            start_with_windows: false,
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
        assert_eq!(on_disk.max_tokens, 1200);
        assert!(!on_disk.thinking);
        assert!(!on_disk.start_with_windows);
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
}
