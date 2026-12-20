//! 界面语言（v0.2 D-续3 的轻量方案）。
//!
//! 不建大 key 表：调用处直接把两种文案写在一起，`lang.pick("查词", "Lookup")`
//! 按当前语言取一个；`Lang` 只负责规范化设置文件里的值（`"zh-CN"` / `"en-US"`）。

/// 界面语言（`Settings.ui_language` 序列化为 `"zh-CN"` / `"en-US"`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum Lang {
    /// 简体中文（默认）。
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    /// English (US).
    #[serde(rename = "en-US")]
    EnUs,
}

impl Lang {
    /// 解析设置里的语言字符串：trim + 忽略大小写。
    ///
    /// 接受 `zh-CN` / `zh` / `zh_cn` 与 `en-US` / `en` / `en_us`。
    pub fn parse(s: &str) -> Result<Lang, String> {
        let trimmed = s.trim();
        let normalized = trimmed.to_ascii_lowercase();
        match normalized.as_str() {
            "zh-cn" | "zh_cn" | "zh" => Ok(Lang::ZhCn),
            "en-us" | "en_us" | "en" => Ok(Lang::EnUs),
            "" => Err("界面语言不能为空，可选值：zh-CN / en-US".to_string()),
            _ => Err(format!(
                "无法识别的界面语言「{trimmed}」，可选值：zh-CN / en-US"
            )),
        }
    }

    /// 写回设置 / 序列化用的字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::EnUs => "en-US",
        }
    }

    /// 设置页显示用的标签（各语言用自己的写法）。
    pub fn label(self) -> &'static str {
        match self {
            Lang::ZhCn => "简体中文",
            Lang::EnUs => "English",
        }
    }

    /// 是否英文界面。
    pub fn is_en(self) -> bool {
        matches!(self, Lang::EnUs)
    }

    /// 按当前界面语言二选一：`ZhCn` 返回 `zh`，`EnUs` 返回 `en`。
    pub fn pick<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        if self.is_en() {
            en
        } else {
            zh
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_simplified_chinese() {
        assert_eq!(Lang::default(), Lang::ZhCn);
        assert_eq!(Lang::default().as_str(), "zh-CN");
        assert!(!Lang::default().is_en());
    }

    #[test]
    fn as_str_and_label() {
        assert_eq!(Lang::ZhCn.as_str(), "zh-CN");
        assert_eq!(Lang::EnUs.as_str(), "en-US");
        assert_eq!(Lang::ZhCn.label(), "简体中文");
        assert_eq!(Lang::EnUs.label(), "English");
        assert!(!Lang::ZhCn.is_en());
        assert!(Lang::EnUs.is_en());
    }

    #[test]
    fn parse_accepts_canonical_and_aliases() {
        // 简体中文：规范写法、语言码、下划线写法，大小写不敏感，允许首尾空白。
        for s in [
            "zh-CN", "zh-cn", "ZH-CN", " zh-CN ", "zh", "ZH", "zh_cn", "zh_CN",
        ] {
            assert_eq!(Lang::parse(s), Ok(Lang::ZhCn), "应解析为简体中文：{s:?}");
        }
        // English：同上。
        for s in [
            "en-US", "en-us", "EN-US", " en-US ", "en", "EN", "en_us", "en_US",
        ] {
            assert_eq!(Lang::parse(s), Ok(Lang::EnUs), "应解析为 English：{s:?}");
        }
    }

    #[test]
    fn parse_rejects_unknown_and_empty_with_chinese_hint() {
        let err = Lang::parse("ja-JP").unwrap_err();
        assert!(err.contains("ja-JP"), "错误信息应带上输入值：{err}");
        assert!(err.contains("zh-CN") && err.contains("en-US"));

        let empty = Lang::parse("   ").unwrap_err();
        assert!(empty.contains("不能为空"), "空输入应单独提示：{empty}");

        // 中文标签不是合法输入值。
        assert!(Lang::parse("简体中文").is_err());
    }

    #[test]
    fn pick_returns_text_for_current_language() {
        let zh = Lang::ZhCn;
        let en = Lang::EnUs;
        assert_eq!(zh.pick("查词", "Lookup"), "查词");
        assert_eq!(en.pick("查词", "Lookup"), "Lookup");
        assert_eq!(zh.pick("", "Only English"), "");
        assert_eq!(en.pick("只有中文", ""), "");
        // 借用的 &'a str 原样返回（含非 'static 字符串）。
        let owned_zh = String::from("设置");
        let owned_en = String::from("Settings");
        assert_eq!(zh.pick(&owned_zh, &owned_en), "设置");
        assert_eq!(en.pick(&owned_zh, &owned_en), "Settings");
    }

    #[test]
    fn serde_uses_canonical_bcp47_tags() {
        assert_eq!(serde_json::to_string(&Lang::ZhCn).unwrap(), "\"zh-CN\"");
        assert_eq!(serde_json::to_string(&Lang::EnUs).unwrap(), "\"en-US\"");
        assert_eq!(
            serde_json::from_str::<Lang>("\"zh-CN\"").unwrap(),
            Lang::ZhCn
        );
        assert_eq!(
            serde_json::from_str::<Lang>("\"en-US\"").unwrap(),
            Lang::EnUs
        );
        // serde 只认规范写法；别名只走 `parse`。
        assert!(serde_json::from_str::<Lang>("\"zh\"").is_err());
        assert!(serde_json::from_str::<Lang>("\"en\"").is_err());
    }
}
