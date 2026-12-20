//! 主题与配色（v0.2 C-续1 的基础模块）。
//!
//! 界面颜色集中在这里定义，`app.rs` 只负责调用 [`apply_theme`] / [`card_frame`]
//! 等入口，不再散落十六进制常量。深色、浅色两套 [`Visuals`] 分别装进 egui 的
//! `dark_style` / `light_style`，因此 `Theme::Auto` 交给 egui 跟随系统明暗实时切换。
//!
//! 配色、圆角与字号取自 `docs/roadmap-v0.2.md` §2.1。

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals,
};

/// 用户选择的界面主题（`Settings.theme` 序列化为 `"auto" | "light" | "dark"`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// 跟随系统明暗；系统主题未知时按深色处理（保持原有深色观感）。
    #[default]
    Auto,
    /// 始终浅色。
    Light,
    /// 始终深色。
    Dark,
}

impl Theme {
    /// 解析设置里的主题字符串：trim + 忽略大小写，只接受 `auto` / `light` / `dark`。
    pub fn parse(s: &str) -> Result<Theme, String> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("auto") {
            Ok(Theme::Auto)
        } else if trimmed.eq_ignore_ascii_case("light") {
            Ok(Theme::Light)
        } else if trimmed.eq_ignore_ascii_case("dark") {
            Ok(Theme::Dark)
        } else if trimmed.is_empty() {
            Err("主题不能为空，可选值：auto / light / dark".to_string())
        } else {
            Err(format!(
                "无法识别的主题「{trimmed}」，可选值：auto / light / dark"
            ))
        }
    }

    /// 写回设置 / 序列化用的字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    /// 设置页显示用的简体中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Theme::Auto => "自动",
            Theme::Light => "浅色",
            Theme::Dark => "深色",
        }
    }
}

/// 一套主题的全部界面颜色（十六进制值见 `docs/roadmap-v0.2.md` §2.1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// 窗口 / 内容区底色。
    pub window: Color32,
    /// 顶栏、底栏等面板底色。
    pub panel: Color32,
    /// 卡片底色。
    pub card: Color32,
    /// 1px 描边。
    pub border: Color32,
    /// 正文文字。
    pub text: Color32,
    /// 次要文字（弱化文案、提示、占位符）。
    pub muted: Color32,
    /// 强调色（选中态、链接、焦点）。
    pub accent: Color32,
    /// 成功 / 正常状态。
    pub success: Color32,
    /// 错误状态。
    pub error: Color32,
}

/// 由 `0xRRGGBB` 构造不透明颜色（`Color32::from_rgb` 是 `const fn`，可直接用于常量）。
const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

/// 深色主题（roadmap §2.1）。
const DARK: Palette = Palette {
    window: rgb(0x14_16_1B),
    panel: rgb(0x1B_1F_27),
    card: rgb(0x23_28_33),
    border: rgb(0x2E_36_43),
    text: rgb(0xE6_EA_F0),
    muted: rgb(0x8A_93_A3),
    accent: rgb(0x5B_8C_FF),
    success: rgb(0x3D_D6_8C),
    error: rgb(0xFF_6B_6B),
};

/// 浅色主题（roadmap §2.1）。
const LIGHT: Palette = Palette {
    window: rgb(0xF5_F6_F8),
    panel: rgb(0xFF_FF_FF),
    card: rgb(0xFF_FF_FF),
    border: rgb(0xE2_E6_EC),
    text: rgb(0x1D_21_28),
    muted: rgb(0x6B_73_82),
    accent: rgb(0x3D_6D_FF),
    success: rgb(0x1F_9D_62),
    error: rgb(0xD6_45_45),
};

/// 返回深色或浅色调色板。
pub fn palette(dark: bool) -> Palette {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

/// 计算实际应该使用的明暗：`Auto` 跟随 `system_dark`，取不到系统主题（`None`）时
/// 默认深色，保持原有深色观感。
pub fn resolve(theme: Theme, system_dark: Option<bool>) -> bool {
    match theme {
        Theme::Auto => system_dark.unwrap_or(true),
        Theme::Light => false,
        Theme::Dark => true,
    }
}

/// 读取系统当前是否深色。
///
/// egui 0.38.1 的 `ViewportInfo` 没有 `system_theme` 字段：系统主题放在
/// `RawInput::system_theme`（`Option<egui::Theme>`），egui 在每帧开始时缓存它，
/// 也可以通过 `Context::system_theme()` 读到。拿不到时返回 `None`。
pub fn detect_system_dark(ctx: &egui::Context) -> Option<bool> {
    ctx.input(|i| i.raw.system_theme)
        .or_else(|| ctx.system_theme())
        .map(|theme| theme == egui::Theme::Dark)
}

/// 应用主题：装好深、浅两套配色与统一样式，再按 `theme` 选择或跟随系统。
///
/// - `Theme::Dark` / `Theme::Light`：明确指定深 / 浅色（原生标题栏也会跟着变）；
/// - `Theme::Auto`：交给 egui 的 `ThemePreference::System`，系统明暗变化时自动切换；
///   系统主题未知时 egui 回退到深色（与 [`resolve`] 的 `None → true` 一致）。
///
/// 可在启动时或设置变更时调用；重复调用是幂等的。
pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    // 系统主题未知时也保持原有深色观感。
    ctx.options_mut(|opt| opt.fallback_theme = egui::Theme::Dark);

    // 两套配色都装进 egui：Auto 跟随系统切换时不会丢掉自定义颜色。
    ctx.set_visuals_of(egui::Theme::Dark, build_visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, build_visuals(false));
    apply_style(ctx);

    ctx.set_theme(match theme {
        Theme::Auto => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    });
}

/// 由调色板生成 egui 的 [`Visuals`]（`dark` 为实际是否深色）。
///
/// 不依赖 `Context`，方便单测直接断言每个字段。
pub fn build_visuals(dark: bool) -> Visuals {
    let p = palette(dark);
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    // 背景层次：窗口底 = window，面板 = panel，卡片 = card；
    // 输入框用卡片色，表格斑马纹用面板色，代码用描边色当底。
    v.window_fill = p.window;
    v.panel_fill = p.panel;
    v.extreme_bg_color = p.card;
    v.text_edit_bg_color = Some(p.card);
    v.faint_bg_color = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);

    // 文字与状态色。
    v.override_text_color = None;
    v.weak_text_color = Some(p.muted);
    v.hyperlink_color = p.accent;
    v.error_fg_color = p.error;
    v.warn_fg_color = p.success;
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);

    // 选中态：背景为强调色。egui 0.38 同时把 `selection.stroke` 用作选中文字颜色和
    // 聚焦中 TextEdit 的描边，所以取正文色（深色主题浅字、浅色主题深字），保证
    // 聚焦输入框在两种主题下都有清晰描边，选中胶囊上的文字也保持可读。
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.text);

    // 行内代码 / 代码块：用描边色当底，在 window / panel / card 上都能分辨。
    v.code.bg_color = p.border;
    v.code.stroke = Stroke::NONE;
    v.code.text_color = Some(p.text);
    v.code.corner_radius = CornerRadius::same(6);
    v.code.margin = Margin {
        left: 5,
        right: 5,
        top: 1,
        bottom: 1,
    };

    // 控件五态：按钮 = card 底 + 1px border；悬停描边变强调色，按下 / 展开改为 border 底。
    let radius = CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.corner_radius = radius;
    v.widgets.noninteractive.expansion = 0.0;

    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.corner_radius = radius;
    v.widgets.inactive.expansion = 0.0;

    v.widgets.hovered.bg_fill = p.card;
    v.widgets.hovered.weak_bg_fill = p.card;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.corner_radius = radius;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = p.border;
    v.widgets.active.weak_bg_fill = p.border;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.corner_radius = radius;
    v.widgets.active.expansion = 0.0;

    v.widgets.open.bg_fill = p.border;
    v.widgets.open.weak_bg_fill = p.border;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.corner_radius = radius;
    v.widgets.open.expansion = 0.0;

    v
}

/// 统一字号、间距与控件圆角（深色、浅色两套样式一起改；可重复调用）。
///
/// egui 0.38 没有 `Context::style_mut`，这里用 `all_styles_mut` 把两套样式一起改，
/// 这样 `Theme::Auto` 在系统明暗间切换时版式保持一致。
pub fn apply_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        // 间距（roadmap §2.1 间距系统：4 / 6 / 8 / 12 / 16）。
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.menu_margin = Margin::same(8);

        // 字号：正文 / 按钮 14，小字 12，标题 17，等宽 13。
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(17.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );

        // 控件圆角统一 8（卡片由 `card_frame` 单独用 12）。
        let radius = CornerRadius::same(8);
        for widget in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = radius;
            widget.expansion = 0.0;
        }
    });
}

/// 卡片容器：圆角 12、1px 描边、内边距 16、卡片底色（roadmap §2.1）。
pub fn card_frame(palette: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    #[test]
    fn dark_palette_matches_roadmap_hex() {
        let p = palette(true);
        assert_eq!(p.window, hex(0x14, 0x16, 0x1B));
        assert_eq!(p.panel, hex(0x1B, 0x1F, 0x27));
        assert_eq!(p.card, hex(0x23, 0x28, 0x33));
        assert_eq!(p.border, hex(0x2E, 0x36, 0x43));
        assert_eq!(p.text, hex(0xE6, 0xEA, 0xF0));
        assert_eq!(p.muted, hex(0x8A, 0x93, 0xA3));
        assert_eq!(p.accent, hex(0x5B, 0x8C, 0xFF));
        assert_eq!(p.success, hex(0x3D, 0xD6, 0x8C));
        assert_eq!(p.error, hex(0xFF, 0x6B, 0x6B));
    }

    #[test]
    fn light_palette_matches_roadmap_hex() {
        let p = palette(false);
        assert_eq!(p.window, hex(0xF5, 0xF6, 0xF8));
        assert_eq!(p.panel, hex(0xFF, 0xFF, 0xFF));
        assert_eq!(p.card, hex(0xFF, 0xFF, 0xFF));
        assert_eq!(p.border, hex(0xE2, 0xE6, 0xEC));
        assert_eq!(p.text, hex(0x1D, 0x21, 0x28));
        assert_eq!(p.muted, hex(0x6B, 0x73, 0x82));
        assert_eq!(p.accent, hex(0x3D, 0x6D, 0xFF));
        assert_eq!(p.success, hex(0x1F, 0x9D, 0x62));
        assert_eq!(p.error, hex(0xD6, 0x45, 0x45));
    }

    #[test]
    fn resolve_auto_light_dark() {
        // Auto 跟随系统；拿不到系统主题时默认深色。
        assert!(resolve(Theme::Auto, Some(true)));
        assert!(!resolve(Theme::Auto, Some(false)));
        assert!(resolve(Theme::Auto, None));
        // 明确指定的主题不受系统影响。
        assert!(!resolve(Theme::Light, Some(true)));
        assert!(!resolve(Theme::Light, None));
        assert!(resolve(Theme::Dark, Some(false)));
        assert!(resolve(Theme::Dark, None));
    }

    #[test]
    fn parse_accepts_trimmed_and_case_insensitive() {
        assert_eq!(Theme::parse("auto"), Ok(Theme::Auto));
        assert_eq!(Theme::parse("light"), Ok(Theme::Light));
        assert_eq!(Theme::parse("dark"), Ok(Theme::Dark));
        assert_eq!(Theme::parse("  AUTO  "), Ok(Theme::Auto));
        assert_eq!(Theme::parse("Light"), Ok(Theme::Light));
        assert_eq!(Theme::parse("\tDaRk\n"), Ok(Theme::Dark));
    }

    #[test]
    fn parse_rejects_unknown_and_empty_with_chinese_hint() {
        let err = Theme::parse("system").unwrap_err();
        assert!(err.contains("system"), "错误信息应带上输入值：{err}");
        assert!(err.contains("auto") && err.contains("light") && err.contains("dark"));

        let empty = Theme::parse("   ").unwrap_err();
        assert!(empty.contains("不能为空"), "空输入应单独提示：{empty}");
        assert!(empty.contains("auto"));

        // 中文标签不是合法输入值。
        assert!(Theme::parse("深色").is_err());
    }

    #[test]
    fn as_str_and_label() {
        assert_eq!(Theme::Auto.as_str(), "auto");
        assert_eq!(Theme::Light.as_str(), "light");
        assert_eq!(Theme::Dark.as_str(), "dark");
        assert_eq!(Theme::Auto.label(), "自动");
        assert_eq!(Theme::Light.label(), "浅色");
        assert_eq!(Theme::Dark.label(), "深色");
        assert_eq!(Theme::default(), Theme::Auto);
    }

    #[test]
    fn serde_uses_lowercase_names() {
        assert_eq!(serde_json::to_string(&Theme::Auto).unwrap(), "\"auto\"");
        assert_eq!(serde_json::to_string(&Theme::Light).unwrap(), "\"light\"");
        assert_eq!(serde_json::to_string(&Theme::Dark).unwrap(), "\"dark\"");
        assert_eq!(
            serde_json::from_str::<Theme>("\"dark\"").unwrap(),
            Theme::Dark
        );
        assert_eq!(
            serde_json::from_str::<Theme>("\"light\"").unwrap(),
            Theme::Light
        );
        assert_eq!(
            serde_json::from_str::<Theme>("\"auto\"").unwrap(),
            Theme::Auto
        );
        // 与 `parse` 不同，serde 只认小写字符串。
        assert!(serde_json::from_str::<Theme>("\"DARK\"").is_err());
    }

    fn assert_visuals_match_palette(v: &Visuals, dark: bool) {
        let p = palette(dark);

        assert_eq!(v.dark_mode, dark);
        assert_eq!(v.window_fill, p.window);
        assert_eq!(v.panel_fill, p.panel);
        assert_eq!(v.extreme_bg_color, p.card);
        assert_eq!(v.text_edit_bg_color(), p.card);
        assert_eq!(v.faint_bg_color, p.panel);
        assert_eq!(v.window_stroke, Stroke::new(1.0, p.border));
        assert_eq!(v.window_corner_radius, CornerRadius::same(12));
        assert_eq!(v.menu_corner_radius, CornerRadius::same(10));

        assert_eq!(v.override_text_color, None);
        assert_eq!(v.weak_text_color, Some(p.muted));
        assert_eq!(v.weak_text_color(), p.muted);
        assert_eq!(v.hyperlink_color, p.accent);
        assert_eq!(v.error_fg_color, p.error);
        assert_eq!(v.warn_fg_color, p.success);
        assert_eq!(v.text_cursor.stroke, Stroke::new(2.0, p.accent));

        assert_eq!(v.selection.bg_fill, p.accent);
        assert_eq!(v.selection.stroke, Stroke::new(1.0, p.text));

        assert_eq!(v.code.bg_color, p.border);
        assert_eq!(v.code.stroke, Stroke::NONE);
        assert_eq!(v.code.text_color, Some(p.text));
        assert_eq!(v.code.corner_radius, CornerRadius::same(6));
        assert_eq!(
            v.code.margin,
            Margin {
                left: 5,
                right: 5,
                top: 1,
                bottom: 1,
            }
        );

        let w = &v.widgets;
        assert_eq!(w.noninteractive.bg_fill, p.panel);
        assert_eq!(w.noninteractive.weak_bg_fill, p.panel);
        assert_eq!(w.noninteractive.bg_stroke, Stroke::new(1.0, p.border));
        assert_eq!(w.noninteractive.fg_stroke, Stroke::new(1.0, p.text));

        assert_eq!(w.inactive.bg_fill, p.card);
        assert_eq!(w.inactive.weak_bg_fill, p.card);
        assert_eq!(w.inactive.bg_stroke, Stroke::new(1.0, p.border));
        assert_eq!(w.inactive.fg_stroke, Stroke::new(1.0, p.text));

        assert_eq!(w.hovered.bg_fill, p.card);
        assert_eq!(w.hovered.weak_bg_fill, p.card);
        assert_eq!(w.hovered.bg_stroke, Stroke::new(1.0, p.accent));
        assert_eq!(w.hovered.fg_stroke, Stroke::new(1.0, p.text));

        assert_eq!(w.active.bg_fill, p.border);
        assert_eq!(w.active.weak_bg_fill, p.border);
        assert_eq!(w.active.bg_stroke, Stroke::new(1.0, p.accent));
        assert_eq!(w.active.fg_stroke, Stroke::new(1.0, p.text));

        assert_eq!(w.open.bg_fill, p.border);
        assert_eq!(w.open.weak_bg_fill, p.border);
        assert_eq!(w.open.bg_stroke, Stroke::new(1.0, p.accent));
        assert_eq!(w.open.fg_stroke, Stroke::new(1.0, p.text));

        for state in [
            &w.noninteractive,
            &w.inactive,
            &w.hovered,
            &w.active,
            &w.open,
        ] {
            assert_eq!(state.corner_radius, CornerRadius::same(8));
            assert_eq!(state.expansion, 0.0);
        }
    }

    #[test]
    fn build_visuals_dark_uses_dark_palette() {
        let v = build_visuals(true);
        assert_visuals_match_palette(&v, true);
        assert!(v.dark_mode);
    }

    #[test]
    fn build_visuals_light_uses_light_palette() {
        let v = build_visuals(false);
        assert_visuals_match_palette(&v, false);
        assert!(!v.dark_mode);
    }

    #[test]
    fn card_frame_uses_card_colors_and_roadmap_geometry() {
        for dark in [true, false] {
            let p = palette(dark);
            let frame = card_frame(p);
            assert_eq!(frame.fill, p.card);
            assert_eq!(frame.stroke, Stroke::new(1.0, p.border));
            assert_eq!(frame.corner_radius, CornerRadius::same(12));
            assert_eq!(frame.inner_margin, Margin::same(16));
        }
    }

    #[test]
    fn apply_theme_sets_both_styles_and_switches_active_theme() {
        let ctx = egui::Context::default();

        // 深色：当前样式用深色调色板，间距 / 字号 / 圆角统一。
        apply_theme(&ctx, Theme::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        {
            let style = ctx.global_style();
            assert_eq!(style.visuals.window_fill, palette(true).window);
            assert_eq!(style.visuals.panel_fill, palette(true).panel);
            assert_eq!(
                style.visuals.widgets.inactive.weak_bg_fill,
                palette(true).card
            );
            assert_eq!(style.spacing.item_spacing, egui::vec2(8.0, 8.0));
            assert_eq!(style.spacing.button_padding, egui::vec2(12.0, 7.0));
            assert_eq!(style.spacing.window_margin, Margin::same(16));
            assert_eq!(style.spacing.menu_margin, Margin::same(8));
            assert_eq!(
                style.text_styles.get(&TextStyle::Body),
                Some(&FontId::new(14.0, FontFamily::Proportional))
            );
            assert_eq!(
                style.text_styles.get(&TextStyle::Button),
                Some(&FontId::new(14.0, FontFamily::Proportional))
            );
            assert_eq!(
                style.text_styles.get(&TextStyle::Small),
                Some(&FontId::new(12.0, FontFamily::Proportional))
            );
            assert_eq!(
                style.text_styles.get(&TextStyle::Heading),
                Some(&FontId::new(17.0, FontFamily::Proportional))
            );
            assert_eq!(
                style.text_styles.get(&TextStyle::Monospace),
                Some(&FontId::new(13.0, FontFamily::Monospace))
            );
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                CornerRadius::same(8)
            );
            assert_eq!(style.visuals.widgets.hovered.expansion, 0.0);
        }

        // 浅色：浅色风格生效，同时深色风格仍保留我们装进去的配色与样式。
        apply_theme(&ctx, Theme::Light);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(
            ctx.global_style().visuals.window_fill,
            palette(false).window
        );
        assert_eq!(ctx.global_style().visuals.panel_fill, palette(false).panel);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).visuals.window_fill,
            palette(true).window
        );
        assert_eq!(
            ctx.style_of(egui::Theme::Light).visuals.window_fill,
            palette(false).window
        );
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(theme);
            assert_eq!(style.spacing.item_spacing, egui::vec2(8.0, 8.0));
            assert_eq!(style.spacing.button_padding, egui::vec2(12.0, 7.0));
            assert_eq!(
                style.text_styles.get(&TextStyle::Body),
                Some(&FontId::new(14.0, FontFamily::Proportional))
            );
            assert_eq!(
                style.visuals.widgets.hovered.corner_radius,
                CornerRadius::same(8)
            );
        }

        // Auto 且系统主题未知时回退深色（保持原有深色观感）。
        apply_theme(&ctx, Theme::Auto);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.global_style().visuals.window_fill, palette(true).window);
    }

    #[test]
    fn auto_theme_follows_system_theme_each_frame() {
        let ctx = egui::Context::default();
        apply_theme(&ctx, Theme::Auto);

        // 没有系统主题时回退深色。
        assert_eq!(ctx.theme(), egui::Theme::Dark);

        // 系统切到浅色：egui 下一帧自动换成浅色配色。
        ctx.run_pass(
            egui::RawInput {
                system_theme: Some(egui::Theme::Light),
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(
            ctx.global_style().visuals.window_fill,
            palette(false).window
        );
        assert_eq!(ctx.global_style().visuals.panel_fill, palette(false).panel);

        // 系统切回深色。
        ctx.run_pass(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.global_style().visuals.window_fill, palette(true).window);

        // 明确指定浅色时不受系统深色影响。
        apply_theme(&ctx, Theme::Light);
        ctx.run_pass(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        assert_eq!(ctx.theme(), egui::Theme::Light);
    }

    #[test]
    fn detect_system_dark_reads_system_theme_and_defaults_to_none() {
        let ctx = egui::Context::default();
        // 还没跑过任何一帧、也没有系统主题时返回 None。
        assert_eq!(detect_system_dark(&ctx), None);

        // egui 0.38：系统主题在 RawInput::system_theme（不是 ViewportInfo）。
        ctx.run_pass(
            egui::RawInput {
                system_theme: Some(egui::Theme::Light),
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        assert_eq!(detect_system_dark(&ctx), Some(false));

        ctx.run_pass(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |_| {},
        )
        .drop_without_applying_deltas();
        assert_eq!(detect_system_dark(&ctx), Some(true));
    }
}
