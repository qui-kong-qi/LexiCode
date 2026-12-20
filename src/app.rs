//! The egui front-end: lookup, word book and settings tabs.

use crate::autostart;
use crate::capture::{self, CaptureSource};
use crate::conflict;
use crate::hotkey::{self, HotkeySpec};
use crate::i18n::Lang;
use crate::llm::{self, Explanation};
use crate::settings::{self, AnswerStyle, Settings};
use crate::term::{looks_like_text, normalize_term, split_identifier, spoken_form};
use crate::theme::{self, Theme};
use crate::tray;
use crate::tts::{Speaker, TtsEngine, UsedVoice};
use crate::wordbook::{LookupStats, WordEntry, Wordbook};

use eframe::egui;
use global_hotkey::GlobalHotKeyManager;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
/// 默认全局热键的显示文本（`Settings.hotkey` 的默认值，见 `hotkey::DEFAULT_HOTKEY`）。
pub const HOTKEY_LABEL: &str = hotkey::DEFAULT_HOTKEY;
const MAX_TERM_CHARS: usize = 200;
const MAX_TEXT_CHARS: usize = 2000;

/// Messages coming back from background threads.
enum WorkerMsg {
    Captured {
        outcome: Result<capture::Captured, String>,
    },
    Explained {
        term: String,
        style: AnswerStyle,
        text_mode: bool,
        seq: u64,
        outcome: Result<Explanation, String>,
    },
    /// 流式输出的一段增量；`seq` 对应 `LexiCodeApp::lookup_seq`。
    Delta {
        seq: u64,
        term: String,
        text: String,
    },
    Pinged {
        outcome: Result<(), String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Lookup,
    Wordbook,
    Settings,
}

#[derive(Clone, Default)]
struct Status {
    text: String,
    error: bool,
}

impl Status {
    fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LookupAction {
    None,
    Speak,
    StopSpeak,
    Save,
    Reexplain,
    Copy,
    PasteClipboard,
}

enum WordbookAction {
    None,
    Delete(i64),
    Speak(String),
    StopSpeak,
    View(WordEntry),
    ImportCsv,
    ImportAnki,
    ImportTxt,
    ExportCsv,
    ExportAnki,
    ExportTxt,
}

/// 启动时全局热键的状态：由 `main.rs` 注册完后交给界面。
pub struct HotkeyStartup {
    /// 热键管理器；`None` = `GlobalHotKeyManager::new()` 失败。
    pub manager: Option<GlobalHotKeyManager>,
    /// 已成功注册的热键；`None` = 启动时没注册上（被占用等）。
    pub registered: Option<HotkeySpec>,
    /// 配置里想用的热键（规范显示），注册失败时也显示它。
    pub label: String,
    /// 注册失败的中文说明。
    pub error: Option<String>,
}

pub struct LexiCodeApp {
    settings: Settings,
    wordbook: Wordbook,
    speaker: Speaker,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,

    tab: Tab,
    input: String,
    result: String,
    result_term: String,
    in_book: bool,
    pending: bool,
    testing: bool,
    status: Status,
    /// 查词页当前选择的回答档位（临时切换，不改设置里的默认档位）。
    style_sel: AnswerStyle,
    /// 当前结果的档位 / token 用量 / 是否来自缓存 / 是否整句翻译。
    result_style: AnswerStyle,
    result_usage: Option<llm::Usage>,
    result_cached: bool,
    result_is_text: bool,
    /// 每次发起新查询自增；流式增量与结果只接受当前这一次查询的。
    lookup_seq: u64,

    entries: Vec<WordEntry>,
    entries_loaded: bool,
    filter: String,

    draft: Settings,
    show_key: bool,
    /// 设置页「热键冲突白名单」输入框（逗号分隔；保存时规范化为 `Settings.conflict_processes`）。
    conflict_text: String,
    /// 启动/重试注册失败时，白名单里当前正在运行的进程。
    conflict_found: Vec<(String, u32)>,
    /// 「关闭它们并重试」的二次确认状态。
    confirm_conflict_kill: bool,
    /// 启动时热键注册失败的提示卡是否显示。
    show_hotkey_prompt: bool,
    /// 设置页「查询与缓存」统计（进入设置页时按需刷新）。
    stats: LookupStats,
    cache_entries: i64,
    stats_loaded: bool,

    /// 上一次发给视口的窗口偏好，只在变化时发 ViewportCommand。
    applied_pinned: bool,
    applied_fixed_size: bool,

    /// 界面语言（D-续3）：保存设置后立即生效。
    lang: Lang,
    /// 用户选择的主题（C-续1）：保存设置后立即生效。
    theme: Theme,
    /// 上一次实际应用的主题明暗（`None` = 尚未应用）；Auto 跟随系统切换时据此重刷配色。
    applied_dark: Option<bool>,

    /// 全局热键管理器：必须在主线程创建并一直活着，所以由界面持有（运行期改键也用它）。
    hotkey_manager: Option<GlobalHotKeyManager>,
    /// 当前真正注册成功的热键；`None` 表示现在没有可用的全局热键。
    current_hotkey: Option<HotkeySpec>,
    /// 界面上显示的热键文本（= `Settings.hotkey` 的规范写法）。
    hotkey_label: String,
    /// 最近一次热键注册失败的中文说明。
    hotkey_error: Option<String>,

    /// 系统托盘图标；`None` = 托盘创建失败（关闭窗口时直接退出，不驻留）。
    tray: Option<tray::Tray>,
    /// 允许真正关闭（托盘菜单「退出」时置 `true`）；否则点关闭只是隐藏到托盘。
    allow_close: bool,
    /// 以 `--minimized` 启动：首帧后隐藏主窗口，只驻留托盘。
    start_hidden: bool,
}

impl LexiCodeApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        hotkey: HotkeyStartup,
        start_hidden: bool,
    ) -> Self {
        let settings = Settings::load();
        // 主题与界面语言（C-续1 / D-续3）：`Settings::load()` 已把非法值规范化，这里再兜底。
        let theme_mode = Theme::parse(&settings.theme).unwrap_or(Theme::Auto);
        let lang = Lang::parse(&settings.ui_language).unwrap_or(Lang::ZhCn);
        // 应用主题（`theme::apply_theme` 内部会调 `theme::apply_style`，旧的 `configure_style` 已删除）。
        theme::apply_theme(&cc.egui_ctx, theme_mode);
        let applied_dark = Some(theme::resolve(
            theme_mode,
            theme::detect_system_dark(&cc.egui_ctx),
        ));

        let style_sel = settings.answer_style;
        let conflict_text = settings.conflict_processes.join(", ");
        let hotkey_prompt = hotkey.error.is_some();
        let mut status = Status::default();
        let wordbook_path = settings::wordbook_path_for(&settings);
        let wordbook = match Wordbook::open(&wordbook_path) {
            Ok(wb) => wb,
            Err(e) => {
                status = Status::error(tr(
                    lang,
                    format!(
                        "无法打开生词本（{}），本次会话使用临时内存库：{e}",
                        wordbook_path.display()
                    ),
                    format!(
                        "Failed to open the word book ({}); using a temporary in-memory database for this session: {e}",
                        wordbook_path.display()
                    ),
                ));
                Wordbook::open_in_memory().unwrap_or_else(|_| {
                    panic!(
                        "{}",
                        lang.pick(
                            "无法创建内存数据库",
                            "failed to create the in-memory database"
                        )
                    )
                })
            }
        };

        let (tx, rx) = channel();

        // 托盘：创建失败不致命，退化成「关闭窗口即退出」。没有托盘时也不要以隐藏状态启动，
        // 否则热键再失败就真的找不回窗口了。
        let tray = tray::Tray::new(&cc.egui_ctx).ok();
        let start_hidden = start_hidden && tray.is_some();

        // 监听线程无条件启动：启动时注册失败（热键被占用）也要能收到「以后改键成功」的事件。
        {
            let tx_hot = tx.clone();
            let ctx_hot = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                let receiver = global_hotkey::GlobalHotKeyEvent::receiver();
                while let Ok(event) = receiver.recv() {
                    if event.state() == global_hotkey::HotKeyState::Pressed {
                        // 取词必须在这个线程里直接做完：窗口最小化时 Windows 不发
                        // WM_PAINT，egui 的 update()（poll_worker）根本不会运行，
                        // 先通知界面再取词就会一直卡着。
                        // 顺序也重要：先让 capture 把 Ctrl+C 发给用户正在用的程序，
                        // 再恢复 LexiCode 窗口，否则 Ctrl+C 会发给 LexiCode 自己。
                        let outcome = capture::copy_selection(Duration::from_millis(500));
                        // 窗口隐藏到托盘时先把视口标回可见，再让 Win32 把窗口提到前台，
                        // 否则 eframe 还认为窗口是隐藏的，不会恢复正常绘制。
                        ctx_hot.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        restore_window_now();
                        if tx_hot.send(WorkerMsg::Captured { outcome }).is_err() {
                            break;
                        }
                        ctx_hot.request_repaint();
                    }
                }
            });
        }

        let startup_pinned = settings.pinned;
        let startup_fixed_size = settings.fixed_size;
        let mut app = Self {
            draft: settings.clone(),
            settings,
            wordbook,
            speaker: Speaker::new(),
            tx,
            rx,
            tab: Tab::Lookup,
            input: String::new(),
            result: String::new(),
            result_term: String::new(),
            in_book: false,
            pending: false,
            testing: false,
            status,
            style_sel,
            result_style: style_sel,
            result_usage: None,
            result_cached: false,
            result_is_text: false,
            lookup_seq: 0,
            entries: Vec::new(),
            entries_loaded: false,
            filter: String::new(),
            show_key: false,
            conflict_text,
            conflict_found: Vec::new(),
            confirm_conflict_kill: false,
            show_hotkey_prompt: hotkey_prompt,
            stats: LookupStats::default(),
            cache_entries: 0,
            stats_loaded: false,
            applied_pinned: startup_pinned,
            applied_fixed_size: startup_fixed_size,
            lang,
            theme: theme_mode,
            applied_dark,
            hotkey_manager: hotkey.manager,
            current_hotkey: hotkey.registered,
            hotkey_label: hotkey.label,
            hotkey_error: hotkey.error,
            tray,
            allow_close: false,
            start_hidden,
        };
        app.ensure_entries();
        app.refresh_conflict_processes();
        app
    }

    // ------------------------------------------------------------------ state helpers

    fn ensure_entries(&mut self) {
        if !self.entries_loaded {
            self.entries_loaded = true;
            self.reload_entries();
        }
    }

    fn reload_entries(&mut self) {
        match self.wordbook.list() {
            Ok(list) => self.entries = list,
            Err(e) => {
                self.status = Status::error(tr(
                    self.lang,
                    format!("读取生词本失败：{e}"),
                    format!("Failed to read the word book: {e}"),
                ))
            }
        }
    }

    /// 设置页的查询统计与缓存条数：进入设置页时按需刷新（写库失败时保持旧值，不打扰用户）。
    fn refresh_stats(&mut self) {
        if !self.stats_loaded {
            self.stats_loaded = true;
            self.stats = self.wordbook.lookup_stats().unwrap_or_default();
            self.cache_entries = self.wordbook.cache_count().unwrap_or(0);
        }
    }

    /// 启动/重试注册失败时，看看白名单里有哪些进程正在运行（用于提示卡与确认关闭）。
    fn refresh_conflict_processes(&mut self) {
        self.conflict_found =
            if self.current_hotkey.is_none() && !self.settings.conflict_processes.is_empty() {
                conflict::find_running(&self.settings.conflict_processes)
            } else {
                Vec::new()
            };
    }

    /// 每帧按当前主题与系统明暗重算实际深/浅色；变化时重新应用主题（Auto 跟随系统切换）。
    ///
    /// `theme::apply_theme` 会把深浅两套配色一起装进 egui 并设置 `ThemePreference`；
    /// 这里额外记住上次的明暗，保证 `Auto` 在系统切换后即使 egui 状态被重置也能重刷。
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let dark = theme::resolve(self.theme, theme::detect_system_dark(ctx));
        if self.applied_dark != Some(dark) {
            theme::apply_theme(ctx, self.theme);
            self.applied_dark = Some(dark);
        }
    }

    /// 把「置顶」「固定大小」的变化发给视口（egui 的窗口级指令）。
    ///
    /// 启动时的初值由 `main.rs` 写进 `ViewportBuilder`，这里只处理运行期的热更新：
    /// 顶栏「置顶」按钮和设置页「保存设置」都会改 `self.settings`，下一次 `ui()`
    /// 的开头对比 `applied_*` 后补发指令。
    fn apply_window_prefs(&mut self, ctx: &egui::Context) {
        if self.settings.pinned != self.applied_pinned {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                if self.settings.pinned {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                },
            ));
            self.applied_pinned = self.settings.pinned;
        }
        if self.settings.fixed_size != self.applied_fixed_size {
            let resizable = !self.settings.fixed_size;
            ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(resizable));
            // 只发 Resizable(false) 的话，winit 只去掉缩放边框，标题栏上的最大化按钮
            // 还在（它的 MAXIMIZABLE 标记没变，之后重写窗口样式还会把位加回来）。
            // egui 0.38 有 EnableButtons，顺带把 winit 的按钮标记一起改掉。
            ctx.send_viewport_cmd(egui::ViewportCommand::EnableButtons {
                close: true,
                minimized: true,
                maximize: resizable,
            });
            self.applied_fixed_size = self.settings.fixed_size;
        }

        // 兜底：窗口样式和设定不一致（winit 重写样式、命令没赶上）就直接改 Win32 位。
        sync_window_frame(!self.settings.fixed_size);
    }

    /// 把主窗口从托盘中恢复出来并置前。
    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        // 窗口隐藏时 winit 没收到 WM_PAINT，Win32 这边再补一次显示与置前。
        restore_window_now();
        ctx.request_repaint();
    }

    /// 隐藏主窗口到系统托盘，并把工作集换出物理内存（后台尽量省内存）。
    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        tray::trim_working_set();
    }

    /// 顶栏「置顶」按钮：立刻切换并写盘，同时把 `draft` 对齐，免得设置页保存时又改回去。
    fn toggle_pinned(&mut self) {
        let lang = self.lang;
        let pinned = !self.settings.pinned;
        self.settings.pinned = pinned;
        self.draft.pinned = pinned;
        match self.settings.save() {
            Ok(()) => {
                self.status = Status::info(lang.pick(
                    if pinned {
                        "已置顶窗口：始终显示在其他窗口之上"
                    } else {
                        "已取消置顶"
                    },
                    if pinned {
                        "Window pinned: it now stays above other windows"
                    } else {
                        "Window unpinned"
                    },
                ))
            }
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("保存设置失败：{e}"),
                    format!("Failed to save settings: {e}"),
                ))
            }
        }
    }

    /// 保存设置页的改动；保存成功后立刻应用主题与界面语言（`ctx` 用于重刷 egui 样式）。
    fn save_settings(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        self.draft.api_key = self.draft.api_key.trim().to_string();
        self.draft.base_url = self.draft.base_url.trim().to_string();
        self.draft.model = self.draft.model.trim().to_string();
        if self.draft.base_url.is_empty() {
            self.draft.base_url = settings::DEFAULT_BASE_URL.to_string();
        }
        if self.draft.model.is_empty() {
            self.draft.model = settings::DEFAULT_MODEL.to_string();
        }
        // 外观（C-续1 / D-续3）：下拉框理论上传不出非法值，这里仍做校验并规范化。
        let theme_text = self.draft.theme.trim().to_string();
        let next_theme = match Theme::parse(&theme_text) {
            Ok(theme) => theme,
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("主题无效：{e}"),
                    format!("Invalid theme: {theme_text}"),
                ));
                return;
            }
        };
        self.draft.theme = next_theme.as_str().to_string();
        let ui_language_text = self.draft.ui_language.trim().to_string();
        let next_lang = match Lang::parse(&ui_language_text) {
            Ok(lang) => lang,
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("界面语言无效：{e}"),
                    format!("Invalid interface language: {ui_language_text}"),
                ));
                return;
            }
        };
        self.draft.ui_language = next_lang.as_str().to_string();
        // 解释语言只接受白名单里的代码（下拉框理论上选不出别的，防手改配置）。
        let language = self.draft.explain_language.trim().to_string();
        if !settings::EXPLAIN_LANGUAGES
            .iter()
            .any(|(code, _)| *code == language)
        {
            self.status = Status::error(tr(
                lang,
                format!("解释语言无效：{language}"),
                format!("Invalid explanation language: {language}"),
            ));
            return;
        }
        self.draft.explain_language = language;
        // TTS 引擎：下拉框只能选合法值，这里兜底规范化（手改配置/旧值一律回退 auto）。
        self.draft.tts_engine = TtsEngine::parse(&self.draft.tts_engine)
            .as_str()
            .to_string();
        // 热键冲突白名单（逗号 / 分号 / 换行分隔；保存时规范化为小写 exe 名）。
        self.draft.conflict_processes = conflict::normalize_process_names(&self.conflict_text);
        self.conflict_text = self.draft.conflict_processes.join(", ");
        // 数据目录：先校验（避免热键切一半才发现目录不可用），最后再迁移数据库。
        self.draft.data_dir = self.draft.data_dir.trim().to_string();
        let target_dir = match settings::resolve_data_dir(&self.draft) {
            Ok(resolved) => resolved.dir,
            Err(e) => {
                self.status = Status::error(e);
                return;
            }
        };
        // 热键输入框改过但还没点「应用」的话，这里顺手应用；切不过去就不保存，
        // 免得把没生效的组合写进 settings.json。
        match hotkey::normalize_hotkey(&self.draft.hotkey) {
            Ok(spec) => {
                let label = spec.display();
                if label != self.hotkey_label {
                    if let Err(msg) = self.switch_hotkey(spec) {
                        self.status = Status::error(tr(
                            lang,
                            format!("{msg}；其它设置未保存"),
                            format!("{msg}; other settings were not saved"),
                        ));
                        return;
                    }
                }
                self.draft.hotkey = label;
            }
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("热键无效：{e}；请改正后再保存"),
                    format!("Invalid hotkey: {e}; please fix it before saving"),
                ));
                return;
            }
        }
        // 切数据目录：必要时校验/复制/重开数据库；失败就不保存设置（保留旧目录现状）。
        let dir_note = match self.migrate_data_dir(&target_dir) {
            Ok(note) => note,
            Err(e) => {
                self.status = Status::error(e);
                return;
            }
        };
        self.settings = self.draft.clone();
        match self.settings.save() {
            Ok(()) => {
                // 主题与界面语言立刻生效（不用等下次启动）；保存失败时维持旧外观。
                self.theme = next_theme;
                self.lang = next_lang;
                theme::apply_theme(ctx, self.theme);
                self.applied_dark =
                    Some(theme::resolve(self.theme, theme::detect_system_dark(ctx)));
                let autostart_note = match autostart::sync(self.settings.start_with_windows) {
                    Ok(()) => String::new(),
                    Err(e) => tr(
                        next_lang,
                        format!("；但开机启动设置失败：{e}"),
                        format!("; but updating start-with-Windows failed: {e}"),
                    ),
                };
                let dir_note = match dir_note {
                    Some(note) => {
                        let sep = if next_lang.is_en() { "; " } else { "；" };
                        format!("{sep}{}", data_dir_note_text(note, next_lang))
                    }
                    None => String::new(),
                };
                self.status = Status::info(tr(
                    next_lang,
                    format!(
                        "设置已保存到 {}{autostart_note}{dir_note}",
                        settings::settings_path().display()
                    ),
                    format!(
                        "Settings saved to {}{autostart_note}{dir_note}",
                        settings::settings_path().display()
                    ),
                ));
                self.refresh_conflict_processes();
                if self.current_hotkey.is_none() {
                    self.show_hotkey_prompt = true;
                }
            }
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("保存设置失败：{e}"),
                    format!("Failed to save settings: {e}"),
                ))
            }
        }
    }

    /// 把数据目录切到 `target`（D-续1）：无变化直接返回；否则校验可写、按需复制生词本与音频
    /// 缓存、重开数据库。成功返回说明枚举（`None` = 没动），失败返回错误且尽量保持旧库可用。
    fn migrate_data_dir(
        &mut self,
        target: &std::path::Path,
    ) -> Result<Option<DataDirNote>, String> {
        let lang = self.lang;
        let current_dir = settings::data_dir_or_default(&self.settings);
        if target == current_dir {
            return Ok(None);
        }
        std::fs::create_dir_all(target).map_err(|e| {
            tr(
                lang,
                format!("创建数据目录失败（{}）：{e}", target.display()),
                format!(
                    "Failed to create the data directory ({}): {e}",
                    target.display()
                ),
            )
        })?;
        // 可写性检查：目标目录可能是只读盘 / 无权限。
        let probe = target.join(format!(".lexicode-write-test-{}", std::process::id()));
        std::fs::write(&probe, b"ok").map_err(|e| {
            tr(
                lang,
                format!("数据目录不可写（{}）：{e}", target.display()),
                format!(
                    "The data directory is not writable ({}): {e}",
                    target.display()
                ),
            )
        })?;
        let _ = std::fs::remove_file(&probe);

        let current_db = current_dir.join("wordbook.db");
        let target_db = target.join("wordbook.db");
        let note = if target_db.exists() {
            DataDirNote::ExistingTarget
        } else if current_db.exists() {
            // 先 checkpoint 把 WAL 并回主库，再复制 db / wal，保证副本完整。
            let _ = self.wordbook.checkpoint();
            std::fs::copy(&current_db, &target_db).map_err(|e| {
                tr(
                    lang,
                    format!("复制生词本失败：{e}"),
                    format!("Failed to copy the word book: {e}"),
                )
            })?;
            for suffix in ["-wal", "-shm"] {
                let src = current_dir.join(format!("wordbook.db{suffix}"));
                if src.exists() {
                    let dst = target.join(format!("wordbook.db{suffix}"));
                    let _ = std::fs::copy(&src, &dst);
                }
            }
            // 音频缓存是纯派生数据：尽力复制，失败不阻断迁移。
            let audio_from = current_dir.join("audio");
            let audio_to = target.join("audio");
            if audio_from.is_dir() {
                let _ = std::fs::create_dir_all(&audio_to);
                if let Ok(entries) = std::fs::read_dir(&audio_from) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Some(name) = path.file_name() {
                                let _ = std::fs::copy(&path, audio_to.join(name));
                            }
                        }
                    }
                }
            }
            DataDirNote::Copied
        } else {
            DataDirNote::Created
        };

        match Wordbook::open(&target_db) {
            Ok(wb) => {
                self.wordbook = wb;
                self.entries_loaded = false;
                self.ensure_entries();
                self.stats_loaded = false;
                Ok(Some(note))
            }
            Err(e) => {
                // 打开失败：尽量回到原目录，避免本次会话数据断掉。
                if let Ok(old) = Wordbook::open(&current_db) {
                    self.wordbook = old;
                    self.entries_loaded = false;
                    self.ensure_entries();
                    self.stats_loaded = false;
                }
                Err(tr(
                    lang,
                    format!(
                        "打开新数据目录的生词本失败（{}）：{e}；已保留原目录",
                        target_db.display()
                    ),
                    format!(
                        "Failed to open the word book in the new data directory ({}): {e}; kept the original directory",
                        target_db.display()
                    ),
                ))
            }
        }
    }

    /// 把全局热键切到 `spec`：先注销旧键再注册新键；新键失败就把旧键注册回去。
    ///
    /// 成功返回规范显示文本并更新 `hotkey_label`；失败返回中文错误，
    /// `current_hotkey` 保持/回滚成仍可用的那个（`hotkey_error` 同步更新）。
    fn switch_hotkey(&mut self, spec: HotkeySpec) -> Result<String, String> {
        let label = spec.display();
        if self.current_hotkey == Some(spec) {
            self.hotkey_label = label.clone();
            self.hotkey_error = None;
            self.show_hotkey_prompt = false;
            self.conflict_found.clear();
            return Ok(label);
        }
        let old = self.current_hotkey;
        match try_switch_hotkey(self.hotkey_manager.as_ref(), old, spec, self.lang) {
            Ok(()) => {
                self.current_hotkey = Some(spec);
                self.hotkey_label = label.clone();
                self.hotkey_error = None;
                self.show_hotkey_prompt = false;
                self.conflict_found.clear();
                Ok(label)
            }
            Err((msg, still)) => {
                self.current_hotkey = still;
                self.hotkey_error = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// 设置页「应用」按钮：校验输入 → 切换热键 → 成功则写盘。
    fn apply_hotkey(&mut self) {
        let lang = self.lang;
        let spec = match hotkey::normalize_hotkey(&self.draft.hotkey) {
            Ok(spec) => spec,
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("热键无效：{e}"),
                    format!("Invalid hotkey: {e}"),
                ));
                return;
            }
        };
        match self.switch_hotkey(spec) {
            Ok(label) => {
                self.draft.hotkey = label.clone();
                self.settings.hotkey = label.clone();
                match self.settings.save() {
                    Ok(()) => {
                        self.status = Status::info(tr(
                            lang,
                            format!("全局热键已改为 {label}"),
                            format!("Global hotkey changed to {label}"),
                        ))
                    }
                    Err(e) => {
                        self.status = Status::error(tr(
                            lang,
                            format!("全局热键已改为 {label}，但保存设置失败：{e}"),
                            format!(
                                "Global hotkey changed to {label}, but saving settings failed: {e}"
                            ),
                        ))
                    }
                }
            }
            Err(msg) => self.status = Status::error(msg),
        }
    }

    /// 提示卡「重试注册」：用当前热键再注册一次；成功则关提示卡并写盘。
    fn retry_hotkey(&mut self) {
        let lang = self.lang;
        let spec = match hotkey::normalize_hotkey(&self.hotkey_label) {
            Ok(spec) => spec,
            Err(_) => match hotkey::normalize_hotkey(&self.settings.hotkey) {
                Ok(spec) => spec,
                Err(e) => {
                    self.status = Status::error(tr(
                        lang,
                        format!("热键无效：{e}"),
                        format!("Invalid hotkey: {e}"),
                    ));
                    return;
                }
            },
        };
        match self.switch_hotkey(spec) {
            Ok(label) => {
                self.settings.hotkey = label.clone();
                self.draft.hotkey = label.clone();
                self.status = Status::info(tr(
                    lang,
                    format!("全局热键已注册：{label}"),
                    format!("Global hotkey registered: {label}"),
                ));
                let _ = self.settings.save();
            }
            Err(_) => {
                self.refresh_conflict_processes();
                let label = self.hotkey_label.clone();
                self.status = Status::error(tr(
                    lang,
                    format!("热键 {label} 仍不可用，请查看窗口顶部的提示卡"),
                    format!("Hotkey {label} is still unavailable; see the notice at the top of the window"),
                ));
            }
        }
    }

    /// 热键注册失败时显示在窗口顶部的提示卡（C-续4）：重试 / 换键 / 关闭提示 + 白名单进程。
    fn hotkey_prompt(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let _ = ctx;
        let lang = self.lang;
        let label = self.hotkey_label.clone();
        ui.add_space(4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let detail = self.hotkey_error.clone().unwrap_or_else(|| {
                tr(
                    lang,
                    format!("热键 {label} 已被其它程序占用。"),
                    format!("Hotkey {label} is already used by another program."),
                )
            });
            ui.label(egui::RichText::new(detail).color(ui.visuals().error_fg_color));
            ui.label(
                egui::RichText::new(lang.pick(
                    "关闭占用它的程序后，点「重试注册」；或者点「更换热键」换一个组合。",
                    "Close the program using it and click \"Retry registration\"; or click \"Change hotkey\" to pick another combination.",
                ))
                .size(12.0)
                .weak(),
            );
            if self.conflict_found.is_empty() {
                if !self.settings.conflict_processes.is_empty() {
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            format!(
                                "白名单（{}）里没有检测到正在运行的进程。",
                                self.settings.conflict_processes.join(", ")
                            ),
                            format!(
                                "No running processes from the whitelist ({}) were detected.",
                                self.settings.conflict_processes.join(", ")
                            ),
                        ))
                        .size(12.0)
                        .weak(),
                    );
                }
            } else {
                let sep = if lang.is_en() { ", " } else { "、" };
                let list = self
                    .conflict_found
                    .iter()
                    .map(|(name, pid)| {
                        tr(
                            lang,
                            format!("{name}（PID {pid}）"),
                            format!("{name} (PID {pid})"),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(sep);
                ui.label(tr(
                    lang,
                    format!("白名单里检测到正在运行的进程：{list}"),
                    format!("Running processes detected from the whitelist: {list}"),
                ));
                if self.confirm_conflict_kill {
                    ui.label(lang.pick(
                        "确认结束这些进程并重试注册？",
                        "End these processes and retry registration?",
                    ));
                    ui.horizontal(|ui| {
                        if ui.button(lang.pick("确认关闭", "Confirm close")).clicked() {
                            let pids: Vec<u32> =
                                self.conflict_found.iter().map(|(_, pid)| *pid).collect();
                            let terminated = match conflict::terminate(&pids) {
                                Ok(n) => {
                                    self.status = Status::info(tr(
                                        lang,
                                        format!("已关闭 {n} 个白名单进程，正在重试注册…"),
                                        format!(
                                            "Closed {n} whitelisted process(es); retrying registration…"
                                        ),
                                    ));
                                    true
                                }
                                Err(e) => {
                                    self.status = Status::error(tr(
                                        lang,
                                        format!("关闭白名单进程失败：{e}"),
                                        format!("Failed to close whitelisted processes: {e}"),
                                    ));
                                    false
                                }
                            };
                            self.confirm_conflict_kill = false;
                            if terminated {
                                // Windows 回收被结束进程占用的热键需要一点时间：稍等并连续重试几次。
                                for _ in 0..4 {
                                    std::thread::sleep(std::time::Duration::from_millis(150));
                                    self.retry_hotkey();
                                    if self.hotkey_error.is_none() {
                                        break;
                                    }
                                }
                                self.refresh_conflict_processes();
                            }
                        }
                        if ui.button(lang.pick("取消", "Cancel")).clicked() {
                            self.confirm_conflict_kill = false;
                            self.status = Status::info(lang.pick(
                                "已取消：没有结束任何进程",
                                "Cancelled: no processes were ended",
                            ));
                        }
                    });
                } else if ui
                    .button(lang.pick("关闭它们并重试", "Close them & retry"))
                    .clicked()
                {
                    self.confirm_conflict_kill = true;
                    self.status = Status::info(lang.pick(
                        "请确认：只会结束白名单里列出的这些进程",
                        "Please confirm: only the processes listed in the whitelist will be ended",
                    ));
                }
            }
            ui.horizontal(|ui| {
                if ui
                    .button(lang.pick("重试注册", "Retry registration"))
                    .clicked()
                {
                    self.retry_hotkey();
                }
                if ui.button(lang.pick("更换热键", "Change hotkey")).clicked() {
                    self.tab = Tab::Settings;
                    self.show_hotkey_prompt = false;
                    self.status = Status::info(lang.pick(
                        "请在「设置 → 数据与热键」里输入新的热键并点「应用」",
                        "Enter a new hotkey in Settings → Data & hotkey and click \"Apply\"",
                    ));
                }
                if ui.button(lang.pick("关闭提示", "Dismiss")).clicked() {
                    self.show_hotkey_prompt = false;
                }
            });
        });
        ui.add_space(4.0);
    }

    fn start_lookup(&mut self, ctx: &egui::Context, raw: String, force: bool) {
        let lang = self.lang;
        let text_mode = looks_like_text(&raw);
        let term = if text_mode {
            let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            if collapsed.chars().count() > MAX_TEXT_CHARS {
                self.status = Status::error(lang.pick(
                    "文本太长（上限 2000 字符），请缩短后重试",
                    "Text is too long (limit: 2000 characters); shorten it and try again",
                ));
                return;
            }
            collapsed
        } else {
            normalize_term(&raw)
        };
        if term.is_empty() {
            self.status = Status::error(lang.pick(
                if text_mode {
                    "请输入要翻译的文本"
                } else {
                    "请输入要查询的单词或标识符"
                },
                if text_mode {
                    "Enter the text to translate"
                } else {
                    "Enter a word or identifier to look up"
                },
            ));
            return;
        }
        if !text_mode && term.chars().count() > MAX_TERM_CHARS {
            self.status = Status::error(lang.pick(
                "词条太长，请只选中一个单词或标识符",
                "Term is too long; select just one word or identifier",
            ));
            return;
        }

        self.input = term.clone();
        self.tab = Tab::Lookup;

        if !force && !text_mode {
            if let Ok(Some(entry)) = self.wordbook.find(&term) {
                if !entry.explanation.trim().is_empty() {
                    self.lookup_seq = self.lookup_seq.wrapping_add(1);
                    self.result = entry.explanation;
                    self.result_term = entry.term;
                    self.in_book = true;
                    self.pending = false;
                    self.result_style = self.settings.answer_style;
                    self.result_usage = None;
                    self.result_cached = false;
                    self.result_is_text = false;
                    self.status = Status::info(lang.pick(
                        "已从生词本读取；点「重新解释」可让模型给出最新解释",
                        "Loaded from the word book; click \"Re-explain\" to ask the model for a fresh explanation",
                    ));
                    return;
                }
            }
        }

        if self.pending {
            self.status = Status::info(lang.pick(
                "上一个查询还没结束，请稍候…",
                "The previous lookup is still running; please wait…",
            ));
            return;
        }

        let style = if text_mode {
            self.settings.answer_style
        } else {
            self.style_sel
        };
        let model = self.settings.model.trim().to_string();
        let language = self.settings.explain_language.clone();

        // 查询缓存（C-续6）：同一 term / 档位 / 模型 / 语言 / prompt 版本直接复用结果，0 token。
        if !force && !text_mode {
            if let Ok(Some(cached)) = self.wordbook.cache_get(
                &term,
                style.as_str(),
                &model,
                &language,
                llm::PROMPT_VERSION,
            ) {
                self.lookup_seq = self.lookup_seq.wrapping_add(1);
                self.result = cached.markdown;
                self.result_term = term.clone();
                self.in_book = false;
                self.result_style = style;
                self.result_usage = None;
                self.result_cached = true;
                self.result_is_text = false;
                self.pending = false;
                let _ = self
                    .wordbook
                    .record_lookup(&term, style.as_str(), &model, 0, 0, 0);
                self.stats_loaded = false;
                self.status = Status::info(tr(
                    lang,
                    format!("缓存命中（0 token）「{term}」；点「重新解释」可重新请求模型"),
                    format!(
                        "Cache hit (0 tokens) for \"{term}\"; click \"Re-explain\" to request the model again"
                    ),
                ));
                return;
            }
        }

        self.pending = true;
        self.result.clear();
        self.result_term = term.clone();
        self.in_book = false;
        self.result_style = style;
        self.result_usage = None;
        self.result_cached = false;
        self.result_is_text = text_mode;
        self.status = Status::info(if lang.is_en() {
            format!(
                "Requesting model to {} \"{term}\"…",
                if text_mode { "translate" } else { "explain" }
            )
        } else {
            format!(
                "正在请求模型{}「{term}」…",
                if text_mode { "翻译" } else { "解释" }
            )
        });

        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let settings = self.settings.clone();
        self.lookup_seq = self.lookup_seq.wrapping_add(1);
        let seq = self.lookup_seq;
        std::thread::spawn(move || {
            let tx_delta = tx.clone();
            let ctx_delta = ctx.clone();
            let delta_term = term.clone();
            let on_delta = move |delta: &str| {
                let _ = tx_delta.send(WorkerMsg::Delta {
                    seq,
                    term: delta_term.clone(),
                    text: delta.to_string(),
                });
                ctx_delta.request_repaint();
            };
            let outcome = if text_mode {
                llm::explain_text_stream(&settings, &term, on_delta).map_err(|e| e.to_string())
            } else {
                llm::explain_stream(&settings, &term, style, on_delta).map_err(|e| e.to_string())
            };
            let _ = tx.send(WorkerMsg::Explained {
                seq,
                term,
                style,
                text_mode,
                outcome,
            });
            ctx.request_repaint();
        });
    }

    fn save_current(&mut self) {
        let lang = self.lang;
        let term = self.result_term.trim().to_string();
        if term.is_empty() || self.result.is_empty() {
            return;
        }
        if looks_like_text(&term) {
            self.status = Status::error(lang.pick(
                "整句或长文本不写入生词本；请只选中单个单词或标识符",
                "Sentences or long text are not saved to the word book; select a single word or identifier",
            ));
            return;
        }
        match self.wordbook.upsert(&term, &self.result) {
            Ok(_) => {
                self.in_book = true;
                self.reload_entries();
                self.status = Status::info(tr(
                    lang,
                    format!("已加入生词本「{term}」"),
                    format!("Added \"{term}\" to the word book"),
                ));
            }
            Err(e) => {
                self.status = Status::error(tr(
                    lang,
                    format!("加入生词本失败：{e}"),
                    format!("Failed to add to the word book: {e}"),
                ))
            }
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Captured { outcome } => {
                    // 窗口恢复已经在热键线程里做完了（见 LexiCodeApp::new），这里只处理结果。
                    // 注意不要再在这里抢焦点：模拟的 Ctrl+C 必须发给用户原来正在用的应用。
                    match outcome {
                        Ok(captured) => {
                            let term = clean_captured(&captured.text);
                            if term.is_empty() {
                                self.status = Status::error(lang.pick(
                                    "没有取到可查询的词条",
                                    "Nothing to look up was captured",
                                ));
                            } else {
                                let lookup_term = term.clone();
                                self.start_lookup(ctx, term, false);
                                // 没有选区时会沿用旧剪贴板，查出来的词很可能不是用户刚选的东西，
                                // 必须说清楚，否则看着像灵异事件。
                                if captured.source == CaptureSource::Clipboard
                                    && self
                                        .status
                                        .text
                                        .starts_with(lang.pick("正在请求模型", "Requesting model"))
                                {
                                    self.status = Status::info(tr(
                                        lang,
                                        format!(
                                            "没有取到选区，已沿用剪贴板内容「{lookup_term}」（正在请求模型处理…）"
                                        ),
                                        format!(
                                            "No selection captured; using clipboard content \"{lookup_term}\" instead (requesting model…)"
                                        ),
                                    ));
                                }
                            }
                        }
                        Err(e) => self.status = Status::error(e),
                    }
                }
                WorkerMsg::Explained {
                    term,
                    style,
                    text_mode,
                    seq,
                    outcome,
                } => {
                    // 过期查询的结果（例如缓存命中后旧请求才返回）直接丢弃。
                    if seq != self.lookup_seq {
                        continue;
                    }
                    self.pending = false;
                    // 输入框已经换词条了（例如生词本缓存命中后用户又改了词）：丢弃过期结果，
                    // 否则旧结果会覆盖当前词条的解释。
                    let expected = if looks_like_text(&self.input) {
                        self.input.trim().to_string()
                    } else {
                        normalize_term(&self.input)
                    };
                    if term != expected {
                        continue;
                    }
                    let model = self.settings.model.trim().to_string();
                    let language = self.settings.explain_language.clone();
                    match outcome {
                        Ok(explanation) => {
                            self.result = explanation.markdown.clone();
                            self.result_term = term.clone();
                            self.in_book = false;
                            self.result_style = style;
                            self.result_usage = explanation.usage;
                            self.result_cached = false;
                            self.result_is_text = text_mode;
                            let usage = explanation.usage.unwrap_or_default();
                            let style_key = if text_mode { "text" } else { style.as_str() };
                            // 记账失败不影响结果展示（统计只是辅助信息）。
                            let _ = self.wordbook.record_lookup(
                                &term,
                                style_key,
                                &model,
                                usage.prompt_tokens,
                                usage.completion_tokens,
                                usage.prompt_cache_hit_tokens,
                            );
                            // 查询缓存（C-续6）：只缓存成功且未被截断的解释；整句翻译不缓存。
                            if !text_mode && explanation.finish_reason != "length" {
                                if let Err(e) = self.wordbook.cache_put(
                                    &term,
                                    style.as_str(),
                                    &model,
                                    &language,
                                    llm::PROMPT_VERSION,
                                    &explanation.markdown,
                                    &explanation.finish_reason,
                                ) {
                                    self.status = Status::error(tr(
                                        lang,
                                        format!("写入查询缓存失败：{e}"),
                                        format!("Failed to write the lookup cache: {e}"),
                                    ));
                                }
                            }
                            self.stats_loaded = false;
                            if self.settings.auto_save && !text_mode {
                                if let Err(e) = self.wordbook.upsert(&term, &self.result) {
                                    self.status = Status::error(tr(
                                        lang,
                                        format!("自动加入生词本失败：{e}"),
                                        format!("Failed to auto-add to the word book: {e}"),
                                    ));
                                    continue;
                                }
                                self.in_book = true;
                                self.reload_entries();
                                self.status = Status::info(tr(
                                    lang,
                                    format!("已解释并自动加入生词本「{term}」"),
                                    format!("Explained and auto-added \"{term}\" to the word book"),
                                ));
                            } else if text_mode {
                                self.status = Status::info(lang.pick("已翻译", "Translated"));
                            } else {
                                self.status = Status::info(tr(
                                    lang,
                                    format!("已解释「{term}」"),
                                    format!("Explained \"{term}\""),
                                ));
                            }
                        }
                        Err(e) => {
                            self.result_usage = None;
                            self.result_cached = false;
                            // 流式输出到一半失败时保留已生成的内容，别让用户白等一场。
                            if self.result.is_empty() {
                                self.status = Status::error(e);
                            } else {
                                self.status = Status::error(tr(
                                    lang,
                                    format!("生成中断：{e}（已保留已生成的部分内容）"),
                                    format!("Generation interrupted: {e} (partial output kept)"),
                                ));
                            }
                        }
                    }
                }
                WorkerMsg::Delta { seq, term, text } => {
                    if seq != self.lookup_seq {
                        continue;
                    }
                    let expected = if looks_like_text(&self.input) {
                        self.input.trim().to_string()
                    } else {
                        normalize_term(&self.input)
                    };
                    if term != expected {
                        continue;
                    }
                    if self.result.is_empty() {
                        self.status = Status::info(tr(
                            lang,
                            format!("正在生成「{term}」…"),
                            format!("Generating \"{term}\"…"),
                        ));
                    }
                    self.result.push_str(&text);
                }
                WorkerMsg::Pinged { outcome } => {
                    self.testing = false;
                    match outcome {
                        Ok(()) => {
                            self.status = Status::info(lang.pick(
                                "连接成功：API Key、Base URL 与模型都可用",
                                "Connection OK: API key, base URL, and model all work",
                            ))
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("连接失败：{e}"),
                                format!("Connection failed: {e}"),
                            ))
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ UI: top / bottom

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("LexiCode").size(19.0).strong());
            ui.label(
                egui::RichText::new(lang.pick("AI 编程词典", "AI coding dictionary"))
                    .size(12.0)
                    .weak(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pinned = self.settings.pinned;
                let pin_label = if pinned {
                    lang.pick("已置顶", "Pinned")
                } else {
                    lang.pick("置顶", "Pin")
                };
                if ui
                    .selectable_label(pinned, pin_label)
                    .on_hover_text(lang.pick(
                        "让窗口始终显示在其他窗口之上（立即保存）",
                        "Keep the window above all other windows (saved immediately)",
                    ))
                    .clicked()
                {
                    self.toggle_pinned();
                }
                ui.separator();
                if ui
                    .selectable_label(self.tab == Tab::Settings, lang.pick("设置", "Settings"))
                    .clicked()
                {
                    self.tab = Tab::Settings;
                    self.draft = self.settings.clone();
                }
                if ui
                    .selectable_label(self.tab == Tab::Wordbook, lang.pick("生词本", "Wordbook"))
                    .clicked()
                {
                    self.tab = Tab::Wordbook;
                    self.ensure_entries();
                }
                if ui
                    .selectable_label(self.tab == Tab::Lookup, lang.pick("查词", "Lookup"))
                    .clicked()
                {
                    self.tab = Tab::Lookup;
                }
            });
        });
        ui.add_space(6.0);
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.current_hotkey.is_some() {
                    tr(
                        lang,
                        format!("热键 {}", self.hotkey_label),
                        format!("Hotkey {}", self.hotkey_label),
                    )
                } else {
                    tr(
                        lang,
                        format!("热键 {}（未生效）", self.hotkey_label),
                        format!("Hotkey {} (inactive)", self.hotkey_label),
                    )
                };
                ui.label(egui::RichText::new(label).size(11.0).weak());
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if !self.status.text.is_empty() {
                        let color = if self.status.error {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        let text = self.status.text.clone();
                        ui.add(
                            egui::Label::new(egui::RichText::new(&text).size(12.0).color(color))
                                .truncate(),
                        )
                        .on_hover_text(text);
                    }
                });
            });
        });
        ui.add_space(4.0);
    }

    // ------------------------------------------------------------------ UI: lookup tab

    fn lookup_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.lang;
        ui.add_space(4.0);

        let typing_text = looks_like_text(&self.input);
        let mut submit = false;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 96.0).max(140.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .hint_text(lang.pick(
                        "输入单词、代码标识符，或粘贴一段要翻译的文本",
                        "Type a word or code identifier, or paste text to translate",
                    ))
                    .desired_width(width),
            );
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            let label = if self.pending {
                lang.pick("查询中…", "Looking up…")
            } else if typing_text {
                lang.pick("翻译", "Translate")
            } else {
                lang.pick("解释", "Explain")
            };
            if ui
                .add_enabled(!self.pending, egui::Button::new(label))
                .clicked()
            {
                submit = true;
            }
        });
        if submit {
            let input = self.input.clone();
            self.start_lookup(ctx, input, false);
        }

        // 只有单个单词/标识符才显示拆分；整句/多词文本按翻译处理，避免几十个词
        // 铺满整屏（也避免把英文句子当成词条解释）。
        if !looks_like_text(&self.input) {
            let words = split_identifier(&self.input);
            if words.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.label(
                        egui::RichText::new(lang.pick("拆分", "Split"))
                            .size(12.0)
                            .weak(),
                    );
                    for word in &words {
                        chip(ui, word);
                    }
                });
            }
        }

        // 回答档位（C-续5）：查词页临时切换，不改设置里的默认档位；
        // 当前结果就是这个词条时，切换档位会立即重新请求。
        let mut style_changed = false;
        if !typing_text {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(lang.pick("回答", "Answer"))
                        .size(12.0)
                        .weak(),
                );
                for style in [AnswerStyle::Compact, AnswerStyle::Detailed] {
                    if ui
                        .selectable_label(self.style_sel == style, answer_style_label(style, lang))
                        .clicked()
                        && self.style_sel != style
                    {
                        self.style_sel = style;
                        style_changed = true;
                    }
                }
                ui.label(
                    egui::RichText::new(lang.pick(
                        "简洁更省 token；详解给出完整六段",
                        "Compact uses fewer tokens; Detailed gives the full six-section breakdown",
                    ))
                    .size(12.0)
                    .weak(),
                );
            });
        }
        if style_changed && !self.pending {
            let current = if typing_text {
                String::new()
            } else {
                normalize_term(&self.input)
            };
            if !current.is_empty() && current == normalize_term(&self.result_term) {
                let term = self.result_term.clone();
                self.start_lookup(ctx, term, true);
            }
        }

        let has_result = !self.result.is_empty();
        let is_text = looks_like_text(&self.input) || looks_like_text(&self.result_term);
        let mut action = LookupAction::None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(has_result, egui::Button::new(lang.pick("朗读", "Speak")))
                .clicked()
            {
                action = LookupAction::Speak;
            }
            if ui
                .add_enabled(
                    has_result,
                    egui::Button::new(lang.pick("停止朗读", "Stop speaking")),
                )
                .clicked()
            {
                action = LookupAction::StopSpeak;
            }
            if ui
                .add_enabled(
                    has_result && !self.pending && !self.in_book && !is_text,
                    egui::Button::new(lang.pick("加入生词本", "Add to wordbook")),
                )
                .clicked()
            {
                action = LookupAction::Save;
            }
            if self.in_book {
                ui.label(
                    egui::RichText::new(lang.pick("已在生词本", "In wordbook"))
                        .size(12.0)
                        .weak(),
                );
            }
            if ui
                .add_enabled(
                    !self.pending && !self.result_term.is_empty(),
                    egui::Button::new(if is_text {
                        lang.pick("重新翻译", "Retranslate")
                    } else {
                        lang.pick("重新解释", "Re-explain")
                    }),
                )
                .clicked()
            {
                action = LookupAction::Reexplain;
            }
            if ui
                .add_enabled(
                    has_result,
                    egui::Button::new(lang.pick("复制解释", "Copy explanation")),
                )
                .clicked()
            {
                action = LookupAction::Copy;
            }
            if ui
                .button(lang.pick("从剪贴板取词", "Paste from clipboard"))
                .clicked()
            {
                action = LookupAction::PasteClipboard;
            }
        });

        match action {
            LookupAction::None => {}
            LookupAction::Speak => {
                let text = if is_text {
                    self.result_term.clone()
                } else {
                    spoken_form(&self.result_term)
                };
                let engine = TtsEngine::parse(&self.settings.tts_engine);
                match self
                    .speaker
                    .speak_with_options(&text, self.settings.tts_cache, engine)
                {
                    Ok(voice) => {
                        self.status = Status::info(tr(
                            lang,
                            format!("正在朗读「{text}」（{}）", voice.label()),
                            format!("Speaking \"{text}\" ({})", voice_label_en(voice)),
                        ))
                    }
                    Err(e) => self.status = Status::error(e),
                }
            }
            LookupAction::StopSpeak => {
                self.speaker.stop();
                self.status = Status::info(lang.pick("已停止朗读", "Stopped speaking"));
            }
            LookupAction::Save => self.save_current(),
            LookupAction::Reexplain => {
                let term = if self.result_term.is_empty() {
                    self.input.clone()
                } else {
                    self.result_term.clone()
                };
                self.start_lookup(ctx, term, true);
            }
            LookupAction::Copy => {
                ctx.copy_text(self.result.clone());
                self.status = Status::info(lang.pick(
                    if is_text {
                        "结果已复制到剪贴板"
                    } else {
                        "解释已复制到剪贴板"
                    },
                    if is_text {
                        "Result copied to clipboard"
                    } else {
                        "Explanation copied to clipboard"
                    },
                ));
            }
            LookupAction::PasteClipboard => match capture::read_clipboard_text() {
                Ok(text) => {
                    let term = clean_captured(&text);
                    if term.is_empty() {
                        self.status = Status::error(lang.pick(
                            "剪贴板里没有可查询的文本",
                            "No text to look up on the clipboard",
                        ));
                    } else {
                        self.start_lookup(ctx, term, false);
                    }
                }
                Err(e) => self.status = Status::error(e),
            },
        }

        ui.add_space(4.0);
        ui.separator();

        if self.pending && self.result.is_empty() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new(lang.pick(
                        if is_text {
                            "模型翻译中…"
                        } else {
                            "模型思考中…"
                        },
                        if is_text {
                            "Model is translating…"
                        } else {
                            "Model is thinking…"
                        },
                    ))
                    .weak(),
                );
            });
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if !self.result.is_empty() {
                    if self.pending {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                egui::RichText::new(lang.pick("正在生成…", "Streaming…"))
                                    .size(12.0)
                                    .weak(),
                            );
                        });
                    }
                    if let Some(line) = format_usage_line(
                        self.result_style,
                        self.result_is_text,
                        self.result_usage,
                        self.result_cached,
                        lang,
                    ) {
                        ui.label(egui::RichText::new(line).size(12.0).weak());
                        ui.add_space(2.0);
                    }
                    render_markdown(ui, &self.result);
                } else if !self.pending {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(lang.pick("怎么用", "How to use")).strong());
                    ui.add_space(2.0);
                    ui.label(tr(
                        lang,
                        format!(
                            "1. 在任意应用里选中单词、代码标识符或一句话，按 {} 直接取词/翻译；",
                            self.hotkey_label
                        ),
                        format!(
                            "1. Select a word, code identifier, or a sentence in any app and press {} to look it up / translate;",
                            self.hotkey_label
                        ),
                    ));
                    ui.label(lang.pick(
                        "2. 或在上面的输入框输入后回车；",
                        "2. Or type in the box above and press Enter;",
                    ));
                    ui.label(lang.pick(
                        "3. 单个词条可朗读、复制或加入生词本；整句会给出翻译与术语说明。",
                        "3. Single terms can be spoken, copied, or added to the wordbook; full sentences get a translation and terminology notes.",
                    ));
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(lang.pick(
                            "默认使用 DeepSeek，第一次使用请先到「设置」填 API Key。",
                            "DeepSeek is used by default; first-time users should enter an API key in Settings.",
                        ))
                        .size(12.0)
                        .weak(),
                    );
                }
            });
    }

    // ------------------------------------------------------------------ UI: word book tab

    fn wordbook_tab(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let lang = self.lang;
        self.ensure_entries();
        let mut action = WordbookAction::None;

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(lang.pick("搜索生词本…", "Search wordbook…"))
                    .desired_width(240.0),
            );
            ui.label(
                egui::RichText::new(tr(
                    lang,
                    format!("共 {} 条", self.entries.len()),
                    format!("{} entries", self.entries.len()),
                ))
                .size(12.0)
                .weak(),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.pick("导入 CSV", "Import CSV")).clicked() {
                action = WordbookAction::ImportCsv;
            }
            if ui.button(lang.pick("导入 Anki", "Import Anki")).clicked() {
                action = WordbookAction::ImportAnki;
            }
            if ui.button(lang.pick("导入 TXT", "Import TXT")).clicked() {
                action = WordbookAction::ImportTxt;
            }
            if ui.button(lang.pick("导出 CSV", "Export CSV")).clicked() {
                action = WordbookAction::ExportCsv;
            }
            if ui.button(lang.pick("导出 Anki", "Export Anki")).clicked() {
                action = WordbookAction::ExportAnki;
            }
            if ui.button(lang.pick("导出 TXT", "Export TXT")).clicked() {
                action = WordbookAction::ExportTxt;
            }
            if ui.button(lang.pick("停止朗读", "Stop speaking")).clicked() {
                action = WordbookAction::StopSpeak;
            }
        });
        ui.separator();

        let needle = self.filter.trim().to_lowercase();
        let snapshot: Vec<WordEntry> = self
            .entries
            .iter()
            .filter(|e| needle.is_empty() || e.term.to_lowercase().contains(&needle))
            .cloned()
            .collect();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if snapshot.is_empty() {
                    ui.add_space(12.0);
                    let hint = if self.entries.is_empty() {
                        lang.pick(
                            "生词本还是空的：查词后点「加入生词本」，或在「设置」里打开自动保存。",
                            "Your wordbook is empty: click \"Add to wordbook\" after a lookup, or turn on auto-save in Settings.",
                        )
                    } else {
                        lang.pick("没有匹配的词条。", "No matching entries.")
                    };
                    ui.label(egui::RichText::new(hint).weak());
                    return;
                }
                for entry in &snapshot {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&entry.term).strong().size(15.0));
                            ui.label(egui::RichText::new(&entry.updated_at).size(11.0).weak());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button(lang.pick("删除", "Delete")).clicked() {
                                        action = WordbookAction::Delete(entry.id);
                                    }
                                    if ui.small_button(lang.pick("朗读", "Speak")).clicked() {
                                        action = WordbookAction::Speak(entry.term.clone());
                                    }
                                    if ui.small_button(lang.pick("查看", "View")).clicked() {
                                        action = WordbookAction::View(entry.clone());
                                    }
                                },
                            );
                        });
                        ui.label(
                            egui::RichText::new(preview(&entry.explanation))
                                .size(12.0)
                                .weak(),
                        );
                    });
                }
            });

        match action {
            WordbookAction::None => {}
            WordbookAction::Delete(id) => match self.wordbook.delete(id) {
                Ok(()) => {
                    self.reload_entries();
                    self.status =
                        Status::info(lang.pick("已从生词本删除", "Deleted from the word book"));
                }
                Err(e) => {
                    self.status = Status::error(tr(
                        lang,
                        format!("删除失败：{e}"),
                        format!("Delete failed: {e}"),
                    ))
                }
            },
            WordbookAction::Speak(term) => {
                let text = spoken_form(&term);
                let engine = TtsEngine::parse(&self.settings.tts_engine);
                match self
                    .speaker
                    .speak_with_options(&text, self.settings.tts_cache, engine)
                {
                    Ok(voice) => {
                        self.status = Status::info(tr(
                            lang,
                            format!("正在朗读「{text}」（{}）", voice.label()),
                            format!("Speaking \"{text}\" ({})", voice_label_en(voice)),
                        ))
                    }
                    Err(e) => self.status = Status::error(e),
                }
            }
            WordbookAction::StopSpeak => {
                self.speaker.stop();
                self.status = Status::info(lang.pick("已停止朗读", "Stopped speaking"));
            }
            WordbookAction::View(entry) => {
                self.input = entry.term.clone();
                self.result = entry.explanation;
                self.result_term = entry.term;
                self.in_book = true;
                self.pending = false;
                self.tab = Tab::Lookup;
                self.status = Status::info(lang.pick(
                    "已从生词本打开，可点「重新解释」刷新",
                    "Opened from the word book; click \"Re-explain\" to refresh",
                ));
            }
            WordbookAction::ImportCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("CSV 文件", "CSV files"), &["csv"])
                    .pick_file()
                {
                    match self.wordbook.import_csv(&path) {
                        Ok(n) => {
                            self.reload_entries();
                            self.status = Status::info(tr(
                                lang,
                                format!("已从 CSV 导入 {n} 条"),
                                format!("Imported {n} entries from CSV"),
                            ));
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导入 CSV 失败：{e}"),
                                format!("CSV import failed: {e}"),
                            ))
                        }
                    }
                }
            }
            WordbookAction::ImportAnki => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("Anki 文本", "Anki text"), &["txt", "tsv"])
                    .pick_file()
                {
                    match self.wordbook.import_anki(&path) {
                        Ok(n) => {
                            self.reload_entries();
                            self.status = Status::info(tr(
                                lang,
                                format!("已从 Anki 文本导入 {n} 条"),
                                format!("Imported {n} entries from Anki text"),
                            ));
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导入 Anki 失败：{e}"),
                                format!("Anki import failed: {e}"),
                            ))
                        }
                    }
                }
            }
            WordbookAction::ImportTxt => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("文本文件", "Text files"), &["txt", "tsv"])
                    .pick_file()
                {
                    match self.wordbook.import_txt(&path) {
                        Ok(n) => {
                            self.reload_entries();
                            self.status = Status::info(tr(
                                lang,
                                format!("已从 TXT 导入 {n} 条"),
                                format!("Imported {n} entries from TXT"),
                            ));
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导入 TXT 失败：{e}"),
                                format!("TXT import failed: {e}"),
                            ))
                        }
                    }
                }
            }
            WordbookAction::ExportCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("CSV 文件", "CSV files"), &["csv"])
                    .set_file_name("lexicode-wordbook.csv")
                    .save_file()
                {
                    match self.wordbook.export_csv(&path) {
                        Ok(n) => {
                            self.status = Status::info(tr(
                                lang,
                                format!("已导出 {n} 条到 CSV"),
                                format!("Exported {n} entries to CSV"),
                            ))
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导出 CSV 失败：{e}"),
                                format!("CSV export failed: {e}"),
                            ))
                        }
                    }
                }
            }
            WordbookAction::ExportAnki => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("Anki 文本", "Anki text"), &["txt"])
                    .set_file_name("lexicode-anki.txt")
                    .save_file()
                {
                    match self.wordbook.export_anki(&path) {
                        Ok(n) => {
                            self.status = Status::info(tr(
                                lang,
                                format!("已导出 {n} 条到 Anki 文本"),
                                format!("Exported {n} entries to Anki text"),
                            ))
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导出 Anki 失败：{e}"),
                                format!("Anki export failed: {e}"),
                            ))
                        }
                    }
                }
            }
            WordbookAction::ExportTxt => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(lang.pick("文本文件", "Text files"), &["txt"])
                    .set_file_name("lexicode-wordbook.txt")
                    .save_file()
                {
                    match self.wordbook.export_txt(&path) {
                        Ok(n) => {
                            self.status = Status::info(tr(
                                lang,
                                format!("已导出 {n} 条到 TXT"),
                                format!("Exported {n} entries to TXT"),
                            ))
                        }
                        Err(e) => {
                            self.status = Status::error(tr(
                                lang,
                                format!("导出 TXT 失败：{e}"),
                                format!("TXT export failed: {e}"),
                            ))
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ UI: settings tab

    fn settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.lang;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
        ui.add_space(4.0);

        // 外观（C-续1 / D-续3）：主题与界面语言，保存设置后立即生效。
        ui.label(
            egui::RichText::new(lang.pick("外观", "Appearance"))
                .strong()
                .size(15.0),
        );
        ui.add_space(4.0);
        egui::Grid::new("appearance_grid")
            .num_columns(2)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                ui.label(lang.pick("主题", "Theme"));
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(theme_choice_label(
                        Theme::parse(&self.draft.theme).unwrap_or(Theme::Auto),
                        lang,
                    ))
                    .show_ui(ui, |ui| {
                        for option in [Theme::Auto, Theme::Light, Theme::Dark] {
                            ui.selectable_value(
                                &mut self.draft.theme,
                                option.as_str().to_string(),
                                theme_choice_label(option, lang),
                            );
                        }
                    });
                ui.end_row();

                ui.label(lang.pick("界面语言", "Interface language"));
                egui::ComboBox::from_id_salt("ui_language")
                    .selected_text(Lang::parse(&self.draft.ui_language).unwrap_or(lang).label())
                    .show_ui(ui, |ui| {
                        for option in [Lang::ZhCn, Lang::EnUs] {
                            ui.selectable_value(
                                &mut self.draft.ui_language,
                                option.as_str().to_string(),
                                option.label(),
                            );
                        }
                    });
                ui.end_row();
            });
        ui.label(
            egui::RichText::new(lang.pick(
                "保存设置后立即切换；主题选「跟随系统」时会随 Windows 深色 / 浅色模式自动切换。",
                "Applied immediately after saving; \"Follow system\" tracks the Windows dark / light mode automatically.",
            ))
                .size(12.0)
                .weak(),
        );

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.pick("模型接口", "Model API"))
                .strong()
                .size(15.0),
        );
        ui.label(
            egui::RichText::new(lang.pick(
                "任何 OpenAI 兼容的 /chat/completions 接口都可以，默认 DeepSeek。",
                "Any OpenAI-compatible /chat/completions endpoint works; DeepSeek is the default.",
            ))
            .size(12.0)
            .weak(),
        );
        ui.add_space(8.0);

        egui::Grid::new("settings_grid")
            .num_columns(2)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                ui.label("API Key");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.draft.api_key)
                            .password(!self.show_key)
                            .hint_text("sk-…")
                            .desired_width(250.0),
                    );
                    ui.checkbox(&mut self.show_key, lang.pick("显示", "Show"));
                });
                ui.end_row();

                ui.label("Base URL");
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.base_url)
                        .hint_text(settings::DEFAULT_BASE_URL)
                        .desired_width(320.0),
                );
                ui.end_row();

                ui.label(lang.pick("模型", "Model"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.model)
                        .hint_text(settings::DEFAULT_MODEL)
                        .desired_width(320.0),
                );
                ui.end_row();

                ui.label("max_tokens");
                ui.add(egui::Slider::new(&mut self.draft.max_tokens, 200..=4000));
                ui.end_row();

                ui.label("temperature");
                ui.add(egui::Slider::new(&mut self.draft.temperature, 0.0..=1.5).fixed_decimals(2));
                ui.end_row();

                ui.label(lang.pick("自动加入生词本", "Auto-add to wordbook"));
                ui.checkbox(
                    &mut self.draft.auto_save,
                    lang.pick(
                        "解释成功后自动保存",
                        "Auto-save after explaining",
                    ),
                );
                ui.end_row();

                ui.label(lang.pick("思考模式", "Thinking mode"));
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.draft.thinking,
                        lang.pick("开启深度思考", "Enable deep thinking"),
                    );
                    ui.label(
                        egui::RichText::new(lang.pick(
                            "仅对 DeepSeek 官方接口生效",
                            "Official DeepSeek API only",
                        ))
                        .size(12.0)
                        .weak(),
                    );
                });
                ui.end_row();

                ui.label(lang.pick("默认回答档位", "Default answer style"));
                ui.horizontal(|ui| {
                    for style in [AnswerStyle::Compact, AnswerStyle::Detailed] {
                        ui.selectable_value(
                            &mut self.draft.answer_style,
                            style,
                            answer_style_label(style, lang),
                        );
                    }
                    ui.label(
                        egui::RichText::new(lang.pick(
                            "简洁约 180–250 token",
                            "Compact ≈180–250 tokens",
                        ))
                        .size(12.0)
                        .weak(),
                    );
                });
                ui.end_row();

                ui.label(lang.pick("解释语言", "Explanation language"));
                egui::ComboBox::from_id_salt("explain_language")
                    .selected_text(llm::explain_language_name(&self.draft.explain_language))
                    .show_ui(ui, |ui| {
                        for (code, name) in settings::EXPLAIN_LANGUAGES {
                            ui.selectable_value(
                                &mut self.draft.explain_language,
                                (*code).to_string(),
                                *name,
                            );
                        }
                    });
                ui.end_row();

                ui.label(lang.pick("窗口", "Window"));
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.draft.pinned,
                        lang.pick("窗口置顶", "Always on top"),
                    );
                    ui.checkbox(
                        &mut self.draft.fixed_size,
                        lang.pick("固定窗口大小", "Fixed window size"),
                    );
                });
                ui.end_row();

                ui.label(lang.pick("启动", "Startup"));
                ui.checkbox(
                    &mut self.draft.start_with_windows,
                    lang.pick(
                        "开机自动启动（静默到托盘）",
                        "Start with Windows (silently to tray)",
                    ),
                );
                ui.end_row();
            });

        ui.label(
            egui::RichText::new(lang.pick(
                "「窗口置顶」「固定窗口大小」保存后立即生效；顶栏右上角的「置顶」按钮也可以直接切换。",
                "\"Always on top\" and \"Fixed window size\" take effect after saving; the \"Pin\" button at the top right can also toggle pinning directly.",
            ))
                .size(12.0)
                .weak(),
        );
        ui.label(
            egui::RichText::new(lang.pick(
                "关闭窗口会最小化到系统托盘，不占任务栏；单击托盘图标或按全局热键即可打开，右键托盘图标选「退出」彻底结束程序。开启「开机自动启动」后登录 Windows 会静默驻留托盘（写入当前用户注册表 Run 项，不需要管理员权限）。",
                "Closing the window hides it to the system tray without a taskbar button; click the tray icon or press the global hotkey to reopen it, or right-click the tray icon and choose \"Exit\" to quit. With \"Start with Windows\" enabled, the app silently stays in the tray after you sign in to Windows (written to the current user's Run registry key; no admin rights required).",
            ))
            .size(12.0)
            .weak(),
        );

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        // 朗读（C-续7）：TTS 音频缓存开关，保存设置后生效。
        ui.label(
            egui::RichText::new(lang.pick("朗读", "Speech"))
                .strong()
                .size(15.0),
        );
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.draft.tts_cache,
            lang.pick(
                "缓存朗读音频（首次生成后再次朗读更快、可离线播放）",
                "Cache spoken audio (faster on repeat and plays offline)",
            ),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(lang.pick("朗读引擎", "Speech engine"));
            let current = TtsEngine::parse(&self.draft.tts_engine);
            egui::ComboBox::from_id_salt("lexicode_tts_engine")
                .selected_text(tts_engine_label(current, lang))
                .show_ui(ui, |ui| {
                    for engine in [
                        TtsEngine::Auto,
                        TtsEngine::Baidu,
                        TtsEngine::Youdao,
                        TtsEngine::Sapi,
                    ] {
                        ui.selectable_value(
                            &mut self.draft.tts_engine,
                            engine.as_str().to_string(),
                            tts_engine_label(engine, lang),
                        );
                    }
                });
        });
        ui.label(
            egui::RichText::new(lang.pick(
                "自动：英文词优先百度/有道在线音色，失败或中文内容回退 SAPI；在线朗读需要联网，首次播放后会缓存到 <数据目录>/audio。",
                "Auto: online voices (Baidu/Youdao) for English words, falling back to SAPI on failure or Chinese text; online playback needs network and is cached under <data dir>/audio after the first play.",
            ))
            .size(12.0)
            .weak(),
        );
        ui.label(
            egui::RichText::new(lang.pick(
                "关闭后每次都用 PowerShell 即时朗读、不写入音频缓存；「清除音频缓存」按钮只删除 <数据目录>/audio 下的 wav/mp3，不影响生词本。",
                "When off, PowerShell synthesizes speech on the fly every time and nothing is written to the audio cache; the \"Clear audio cache\" button only deletes wav/mp3 files under <data dir>/audio and does not affect the word book.",
            ))
            .size(12.0)
            .weak(),
        );

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(lang.pick("保存设置", "Save settings")).clicked() {
                self.save_settings(ctx);
            }
            if ui
                .button(lang.pick("恢复默认", "Restore defaults"))
                .clicked()
            {
                self.draft = Settings::default();
                self.status = Status::info(lang.pick(
                    "已恢复默认值（还没有保存）",
                    "Defaults restored (not saved yet)",
                ));
            }
            let label = if self.testing {
                lang.pick("测试中…", "Testing…")
            } else {
                lang.pick("保存并测试连接", "Save & test connection")
            };
            if ui
                .add_enabled(!self.testing, egui::Button::new(label))
                .clicked()
            {
                self.save_settings(ctx);
                self.test_connection(ctx);
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.pick("数据与热键", "Data & hotkey"))
                .strong()
                .size(15.0),
        );
        ui.add_space(4.0);

        // 数据目录（D-续1）：留空 = %APPDATA%\LexiCode；`LEXICODE_DATA_DIR` 优先。
        let effective_dir = settings::data_dir_or_default(&self.settings);
        let resolved = settings::resolve_data_dir(&self.draft);
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.pick("数据目录", "Data directory"));
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.data_dir)
                    .hint_text(lang.pick(
                        "留空 = 默认 %APPDATA%\\LexiCode",
                        "Empty = default %APPDATA%\\LexiCode",
                    ))
                    .desired_width(200.0),
            );
            if ui
                .button(lang.pick("更改目录…", "Change folder…"))
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.draft.data_dir = dir.display().to_string();
                }
            }
            if ui
                .button(lang.pick("恢复默认", "Restore default"))
                .clicked()
            {
                self.draft.data_dir.clear();
            }
            if ui.button(lang.pick("打开目录", "Open folder")).clicked() {
                let _ = std::process::Command::new("explorer")
                    .arg(&effective_dir)
                    .spawn();
            }
        });
        match &resolved {
            Ok(ok) => {
                let source = match ok.source {
                    "env" => lang.pick(
                        "来自环境变量 LEXICODE_DATA_DIR",
                        "from environment variable LEXICODE_DATA_DIR",
                    ),
                    "setting" => lang.pick("来自设置", "from settings"),
                    _ => lang.pick("默认目录", "default directory"),
                };
                ui.label(
                    egui::RichText::new(tr(
                        lang,
                        format!("当前生效：{}（{}）", ok.dir.display(), source),
                        format!("In effect: {} ({})", ok.dir.display(), source),
                    ))
                    .size(12.0)
                    .weak(),
                );
            }
            Err(err) => {
                ui.label(
                    egui::RichText::new(err)
                        .size(12.0)
                        .color(ui.visuals().error_fg_color),
                );
            }
        }
        ui.label(
            egui::RichText::new(lang.pick(
                "保存后生效：换目录时会把当前生词本和音频缓存复制过去（旧目录保留）；目标目录已有 wordbook.db 则沿用目标现有数据。settings.json 始终在 %APPDATA%\\LexiCode。若设置了环境变量 LEXICODE_DATA_DIR，会覆盖这里的设置。",
                "Applied after saving: changing the directory copies the current word book and audio cache there (the old directory is kept); if the target already has wordbook.db, its existing data is used. settings.json always stays in %APPDATA%\\LexiCode. If the LEXICODE_DATA_DIR environment variable is set, it overrides this setting.",
            ))
            .size(12.0)
            .weak(),
        );
        ui.add_space(8.0);

        // 全局热键：输入框 + 「应用」（立即注销旧键、注册新键并写盘）。
        let mut apply_hotkey = false;
        ui.horizontal(|ui| {
            ui.label(lang.pick("全局热键", "Global hotkey"));
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.hotkey)
                    .hint_text(hotkey::DEFAULT_HOTKEY)
                    .desired_width(150.0),
            );
            apply_hotkey = ui
                .button(lang.pick("应用", "Apply"))
                .on_hover_text(lang.pick(
                    "立即切换全局热键（并写入 settings.json）",
                    "Switch the global hotkey immediately (and write settings.json)",
                ))
                .clicked();
            if self.current_hotkey.is_some() {
                ui.label(
                    egui::RichText::new(tr(
                        lang,
                        format!("当前生效：{}", self.hotkey_label),
                        format!("In effect: {}", self.hotkey_label),
                    ))
                    .size(12.0)
                    .weak(),
                );
            } else {
                ui.label(
                    egui::RichText::new(lang.pick(
                        "当前没有生效的全局热键",
                        "No global hotkey is currently active",
                    ))
                    .size(12.0)
                    .color(ui.visuals().error_fg_color),
                );
            }
        });
        ui.label(
            egui::RichText::new(lang.pick(
                "在任意应用里选中文本后按下热键即可取词（自动复制并查询）。写法：修饰键 + 主键，如 Ctrl+Alt+D、Ctrl+Shift+F9；修饰键 Ctrl / Alt / Shift / Win，主键 A–Z、0–9、F1–F12，至少要有一个修饰键。",
                "Select text in any app and press the hotkey to capture it (auto-copy and lookup). Syntax: modifier(s) + main key, e.g. Ctrl+Alt+D or Ctrl+Shift+F9; modifiers Ctrl / Alt / Shift / Win; main keys A–Z, 0–9, F1–F12; at least one modifier is required.",
            ))
            .size(12.0)
            .weak(),
        );
        if let Some(err) = &self.hotkey_error {
            ui.label(
                egui::RichText::new(err)
                    .size(12.0)
                    .color(ui.visuals().error_fg_color),
            );
        }
        if apply_hotkey {
            self.apply_hotkey();
        }

        // 热键冲突白名单（C-续4）：默认空 = 绝不结束任何程序。
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(lang.pick("热键冲突白名单", "Hotkey conflict whitelist"));
            ui.add(
                egui::TextEdit::singleline(&mut self.conflict_text)
                    .hint_text(lang.pick(
                        "如 YoudaoDict.exe, Spotify.exe（可留空）",
                        "e.g. YoudaoDict.exe, Spotify.exe (optional)",
                    ))
                    .desired_width(320.0),
            );
        });
        ui.label(
            egui::RichText::new(lang.pick(
                "留空 = 热键被占用时只提示、绝不结束任何程序；填写后仅当你在提示卡里点「关闭它们并重试」并确认，才会结束这些白名单进程。",
                "Empty = only show a prompt when the hotkey is taken, never end any program; when filled in, these whitelisted processes are only ended after you click \"Close them & retry\" on the prompt card and confirm.",
            ))
            .size(12.0)
            .weak(),
        );

        ui.label(tr(
            lang,
            format!("设置文件：{}", settings::settings_path().display()),
            format!("Settings file: {}", settings::settings_path().display()),
        ));
        ui.label(tr(
            lang,
            format!(
                "生词本：{}",
                settings::wordbook_path_for(&self.draft).display()
            ),
            format!(
                "Wordbook: {}",
                settings::wordbook_path_for(&self.draft).display()
            ),
        ));

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.pick("查询与缓存", "Lookups & cache"))
                .strong()
                .size(15.0),
        );
        ui.add_space(2.0);
        self.refresh_stats();
        ui.label(tr(
            lang,
            format!(
                "查询：今日 {} 次 / 累计 {} 次；输出 token：今日 {} / 累计 {}",
                self.stats.today_queries,
                self.stats.total_queries,
                self.stats.today_output_tokens,
                self.stats.total_output_tokens
            ),
            format!(
                "Lookups: today {} / total {}; output tokens: today {} / total {}",
                self.stats.today_queries,
                self.stats.total_queries,
                self.stats.today_output_tokens,
                self.stats.total_output_tokens
            ),
        ));
        ui.horizontal(|ui| {
            ui.label(tr(
                lang,
                format!("查询缓存：{} 条（命中 0 token）", self.cache_entries),
                format!(
                    "Lookup cache: {} entries (cache hits cost 0 tokens)",
                    self.cache_entries
                ),
            ));
            if ui
                .button(lang.pick("清除查询缓存", "Clear lookup cache"))
                .clicked()
            {
                match self.wordbook.cache_clear() {
                    Ok(n) => {
                        self.stats_loaded = false;
                        self.status = Status::info(tr(
                            lang,
                            format!("已清除 {n} 条查询缓存（生词本与查词统计不受影响）"),
                            format!(
                                "Cleared {n} lookup cache entries (word book and lookup stats are unaffected)"
                            ),
                        ));
                    }
                    Err(e) => {
                        self.status = Status::error(tr(
                            lang,
                            format!("清除查询缓存失败：{e}"),
                            format!("Failed to clear the lookup cache: {e}"),
                        ))
                    }
                }
            }
            if ui
                .button(lang.pick("清除音频缓存", "Clear audio cache"))
                .clicked()
            {
                match crate::tts::clear_audio_cache() {
                    Ok(n) => {
                        self.status = Status::info(tr(
                            lang,
                            format!("已清除 {n} 个音频缓存文件"),
                            format!("Cleared {n} cached audio files"),
                        ));
                    }
                    Err(e) => {
                        self.status = Status::error(tr(
                            lang,
                            format!("清除音频缓存失败：{e}"),
                            format!("Failed to clear the audio cache: {e}"),
                        ))
                    }
                }
            }
        });
        ui.label(
            egui::RichText::new(lang.pick(
                "缓存只保存成功的解释（被截断的结果不缓存）；清缓存不影响生词本。",
                "Only successful explanations are cached (truncated results are not); clearing the cache does not affect the word book.",
            ))
                .size(12.0)
                .weak(),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.pick(
                "提示：API Key 只保存在本机的 settings.json 里，不会上传到别处。",
                "Note: the API key is stored only in the local settings.json and is never uploaded anywhere else.",
            ))
                .size(12.0)
                .weak(),
        );
        if let Some(env_key) = settings::env_api_key() {
            if self.draft.api_key.trim() == env_key {
                ui.label(
                    egui::RichText::new(lang.pick(
                        "当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。",
                        "The current API key comes from the DEEPSEEK_API_KEY environment variable: it is used only for this run and is not written to settings.json when settings are saved.",
                    ))
                    .size(12.0)
                    .weak(),
                );
            }
        }
        });
    }

    fn test_connection(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        self.testing = true;
        self.status = Status::info(lang.pick("正在测试连接…", "Testing connection…"));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let settings = self.settings.clone();
        std::thread::spawn(move || {
            let outcome = llm::ping(&settings).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::Pinged { outcome });
            ctx.request_repaint();
        });
    }
}

impl eframe::App for LexiCodeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 窗口隐藏到托盘时 eframe 不跑 `ui()`，只跑 `logic()`；消息轮询、托盘请求、
        // 关闭拦截都必须放在这里，否则隐藏后后台的查词结果和托盘点击都没有反应。
        self.sync_theme(ctx);
        self.poll_worker(ctx);

        if self.start_hidden {
            self.start_hidden = false;
            self.hide_to_tray(ctx);
        }

        if tray::take_quit_request() {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if tray::take_show_request() {
            self.show_window(ctx);
        }

        // 点窗口关闭按钮：有托盘就拦截，改成隐藏到托盘；托盘菜单「退出」会先置 `allow_close`。
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_theme(&ctx);
        self.apply_window_prefs(&ctx);

        egui::Panel::top("lexicode_top").show(ui, |ui| self.top_bar(ui));
        if self.show_hotkey_prompt && self.current_hotkey.is_none() {
            egui::Panel::top("lexicode_hotkey_prompt").show(ui, |ui| self.hotkey_prompt(ui, &ctx));
        }
        egui::Panel::bottom("lexicode_bottom").show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Lookup => self.lookup_tab(ui, &ctx),
            Tab::Wordbook => self.wordbook_tab(ui, &ctx),
            Tab::Settings => self.settings_tab(ui, &ctx),
        });
    }
}

// ---------------------------------------------------------------------- helpers

/// 界面文案二选一：默认（zh-CN）用中文，英文界面用英文。
fn tr(lang: Lang, zh: impl Into<String>, en: impl Into<String>) -> String {
    if lang.is_en() {
        en.into()
    } else {
        zh.into()
    }
}

/// 回答档位在界面上的名字（简洁 / Compact、详解 / Detailed）。
fn answer_style_label(style: AnswerStyle, lang: Lang) -> &'static str {
    match style {
        AnswerStyle::Compact => lang.pick("简洁", "Compact"),
        AnswerStyle::Detailed => lang.pick("详解", "Detailed"),
    }
}

/// 设置页主题下拉选项的名字（比 `Theme::label()` 多了「跟随系统」的明确说法）。
fn theme_choice_label(theme: Theme, lang: Lang) -> &'static str {
    match theme {
        Theme::Auto => lang.pick("跟随系统", "Follow system"),
        Theme::Light => lang.pick("浅色", "Light"),
        Theme::Dark => lang.pick("深色", "Dark"),
    }
}

/// 设置页「朗读引擎」下拉选项的名字。
fn tts_engine_label(engine: TtsEngine, lang: Lang) -> &'static str {
    match engine {
        TtsEngine::Auto => lang.pick("自动（在线优先）", "Auto (online first)"),
        TtsEngine::Baidu => lang.pick("在线 · 百度女声", "Online · Baidu"),
        TtsEngine::Youdao => lang.pick("在线 · 有道（英文词）", "Online · Youdao (English)"),
        TtsEngine::Sapi => lang.pick("离线 · Windows SAPI", "Offline · Windows SAPI"),
    }
}

/// 实际使用的音色在英文界面下的名字（`UsedVoice::label()` 只有中文）。
fn voice_label_en(voice: UsedVoice) -> &'static str {
    match voice {
        UsedVoice::Baidu => "Online voice · Baidu",
        UsedVoice::Youdao => "Online voice · Youdao",
        UsedVoice::Sapi => "Offline voice · SAPI",
    }
}

/// 数据目录迁移的结果，保存设置时按当前界面语言拼进状态栏。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataDirNote {
    /// 目标目录已有 `wordbook.db`：沿用目标现有数据，不覆盖。
    ExistingTarget,
    /// 已把生词本（和/或音频缓存）复制过去。
    Copied,
    /// 在新目录里新建了空生词本。
    Created,
}

fn data_dir_note_text(note: DataDirNote, lang: Lang) -> &'static str {
    match note {
        DataDirNote::ExistingTarget => lang.pick(
            "目标目录已有 wordbook.db，已沿用目标目录现有数据（旧目录保留）",
            "the target directory already has wordbook.db; using its existing data (old directory kept)",
        ),
        DataDirNote::Copied => lang.pick(
            "已复制生词本与音频缓存到新目录（旧目录保留）",
            "copied the word book and audio cache to the new directory (old directory kept)",
        ),
        DataDirNote::Created => lang.pick(
            "已在新目录创建生词本",
            "created a new word book in the new directory",
        ),
    }
}

/// 真正去动 `GlobalHotKeyManager` 的那一步（不碰 `self`；注册失败时把旧键注册回去）。
///
/// 返回 `Err((错误信息, 现在仍然生效的热键))`；`hotkey::describe_register_error` 的文案保留中文。
fn try_switch_hotkey(
    manager: Option<&GlobalHotKeyManager>,
    old: Option<HotkeySpec>,
    spec: HotkeySpec,
    lang: Lang,
) -> Result<(), (String, Option<HotkeySpec>)> {
    let label = spec.display();
    let Some(manager) = manager else {
        return Err((
            lang.pick(
                "全局热键管理器初始化失败，无法注册热键（重启程序再试）",
                "The global hotkey manager failed to initialize, so the hotkey cannot be registered (restart the app and try again)",
            )
            .to_string(),
            None,
        ));
    };
    if let Some(old) = old {
        if let Err(e) = manager.unregister(old.to_hotkey()) {
            return Err((
                tr(
                    lang,
                    format!("注销旧热键 {} 失败：{e}", old.display()),
                    format!("Failed to unregister the old hotkey {}: {e}", old.display()),
                ),
                Some(old),
            ));
        }
    }
    match manager.register(spec.to_hotkey()) {
        Ok(()) => Ok(()),
        Err(e) => {
            let base = hotkey::describe_register_error(&e, &label);
            match old {
                Some(old) => match manager.register(old.to_hotkey()) {
                    Ok(()) => Err((
                        tr(
                            lang,
                            format!("{base}（已保留旧热键 {}）", old.display()),
                            format!("{base} (kept the old hotkey {})", old.display()),
                        ),
                        Some(old),
                    )),
                    Err(_) => Err((
                        tr(
                            lang,
                            format!(
                                "{base}；旧热键 {} 也没能恢复，请换一个组合再试",
                                old.display()
                            ),
                            format!(
                                "{base}; the old hotkey {} could not be restored either — please try another combination",
                                old.display()
                            ),
                        ),
                        None,
                    )),
                },
                None => Err((base, None)),
            }
        }
    }
}

/// 把主窗口恢复到前台（不依赖 egui 的 `update()`，可以在后台线程里调用）。
fn restore_window_now() {
    #[cfg(windows)]
    restore_window_native();
    // 其它平台暂不处理：用户需手动切回 LexiCode 窗口（Windows 是当前主目标）。
}

/// 按标题找主窗口句柄；找不到（还没创建或被改了标题）时返回 `None`。
///
/// 标题来自 main.rs 里的 `ViewportBuilder::with_title("LexiCode")`。
#[cfg(windows)]
fn main_window_hwnd() -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "LexiCode\0".encode_utf16().collect();
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR::from_raw(title.as_ptr())) }.ok()
}

/// 用 Win32 API 恢复并前置主窗口（Windows 专用）。
#[cfg(windows)]
fn restore_window_native() {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    // 找不到窗口时安静返回，不影响查词流程。
    let Some(hwnd) = main_window_hwnd() else {
        return;
    };
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

/// 把窗口边框样式对齐到「可缩放 / 固定大小」。
///
/// 正常情况下这件事由 `ViewportCommand::Resizable` + `EnableButtons` 完成；这里只是兜底：
/// 每帧读一次 Win32 样式位（WS_SIZEBOX = 缩放边框、WS_MAXIMIZEBOX = 最大化按钮），
/// 一旦和设定不一致（例如 winit 重写窗口样式把位加回来）就直接改回去。
/// 另外窗口正处于最大化时被「固定」，要先还原，否则会一直卡在全屏状态（winit 不管这个）。
fn sync_window_frame(resizable: bool) {
    #[cfg(windows)]
    sync_window_frame_native(resizable);
    #[cfg(not(windows))]
    let _ = resizable;
}

#[cfg(windows)]
fn sync_window_frame_native(resizable: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsZoomed, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE,
        WS_MAXIMIZEBOX, WS_SIZEBOX,
    };

    let Some(hwnd) = main_window_hwnd() else {
        return;
    };
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    let bits = WS_SIZEBOX.0 as isize | WS_MAXIMIZEBOX.0 as isize;
    let want = if resizable { bits } else { 0 };
    let have = style & bits;
    if have != want {
        let new_style = (style & !bits) | want;
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
    if !resizable && unsafe { IsZoomed(hwnd) }.as_bool() {
        // 已经是最大化的窗口被「固定」：先还原，否则会一直卡在全屏状态。
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
}

/// 结果上方那一行「档位 · 本次输入 X / 输出 Y tokens（缓存命中 Z）」（C-续5）；
/// 没有 usage 且不是缓存的旧结果返回 `None`（不显示）。
fn format_usage_line(
    style: AnswerStyle,
    is_text: bool,
    usage: Option<llm::Usage>,
    cached: bool,
    lang: Lang,
) -> Option<String> {
    let label = if is_text {
        lang.pick("整句翻译", "Sentence translation")
    } else {
        answer_style_label(style, lang)
    };
    if cached {
        return Some(tr(
            lang,
            format!("{label} · 缓存命中（0 token）"),
            format!("{label} · cache hit (0 tokens)"),
        ));
    }
    usage.map(|u| {
        tr(
            lang,
            format!(
                "{label} · 本次输入 {} / 输出 {} tokens（缓存命中 {}）",
                u.prompt_tokens, u.completion_tokens, u.prompt_cache_hit_tokens
            ),
            format!(
                "{label} · this request: {} input / {} output tokens (cache hits: {})",
                u.prompt_tokens, u.completion_tokens, u.prompt_cache_hit_tokens
            ),
        )
    })
}

/// Normalize text captured from another application.
///
/// - 单个单词/标识符：只保留第一行，并做标识符规范化（`getUserById()` → `getUserById`）。
/// - 整句/多词文本：折叠所有空白后整段保留（上限 `MAX_TEXT_CHARS`），交给翻译模式。
fn clean_captured(raw: &str) -> String {
    let trimmed = raw.trim();
    let first_line = trimmed
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    if looks_like_text(first_line) {
        let collapsed = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
        return if collapsed.chars().count() > MAX_TEXT_CHARS {
            collapsed.chars().take(MAX_TEXT_CHARS).collect()
        } else {
            collapsed
        };
    }
    let term = normalize_term(first_line);
    if term.chars().count() > MAX_TERM_CHARS {
        term.chars().take(MAX_TERM_CHARS).collect()
    } else {
        term
    }
}

fn preview(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('#').trim();
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
        if out.chars().count() >= 90 {
            break;
        }
    }
    let mut short: String = out.chars().take(90).collect();
    if out.chars().count() > 90 {
        short.push('…');
    }
    short
}

/// 自绘的拆分 chip：用 `allocate_exact_size` 申请空间，才能被 `horizontal_wrapped`
/// 正确换行（`egui::Frame::show` 内部走 `allocate_rect`，不参与 wrap，长词条会把
/// 整行撑出窗口）。
fn chip(ui: &mut egui::Ui, text: &str) {
    let shown: String = if text.chars().count() > 36 {
        let mut short: String = text.chars().take(35).collect();
        short.push('…');
        short
    } else {
        text.to_string()
    };
    let text_color = ui.visuals().text_color();
    let galley = ui
        .painter()
        .layout_no_wrap(shown, egui::FontId::monospace(12.0), text_color);
    let desired = galley.size() + egui::vec2(12.0, 4.0);
    let (rect, _response) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let fill = ui.visuals().extreme_bg_color;
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(4), fill);
    ui.painter()
        .galley(rect.min + egui::vec2(6.0, 2.0), galley, text_color);
}

struct InlineSeg {
    text: String,
    bold: bool,
    code: bool,
}

fn inline_segments(text: &str) -> Vec<InlineSeg> {
    let mut segments = Vec::new();
    let mut buffer = String::new();
    let mut bold = false;
    let mut code = false;
    let mut rest = text;

    fn flush(segments: &mut Vec<InlineSeg>, buffer: &mut String, bold: bool, code: bool) {
        if !buffer.is_empty() {
            segments.push(InlineSeg {
                text: std::mem::take(buffer),
                bold,
                code,
            });
        }
    }

    while !rest.is_empty() {
        if !code && rest.starts_with("**") {
            flush(&mut segments, &mut buffer, bold, code);
            bold = !bold;
            rest = &rest[2..];
            continue;
        }
        if rest.starts_with('`') {
            flush(&mut segments, &mut buffer, bold, code);
            code = !code;
            rest = &rest[1..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        buffer.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut segments, &mut buffer, bold, code);
    segments
}

fn inline_ui(ui: &mut egui::Ui, text: &str) {
    let code_bg = ui.visuals().extreme_bg_color;
    for seg in inline_segments(text) {
        let mut rich = egui::RichText::new(seg.text);
        if seg.bold {
            rich = rich.strong();
        }
        if seg.code {
            rich = rich.monospace().background_color(code_bg);
        }
        ui.label(rich);
    }
}

fn render_markdown(ui: &mut egui::Ui, text: &str) {
    for raw in text.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("### ")
            .or_else(|| trimmed.strip_prefix("## "))
            .or_else(|| trimmed.strip_prefix("# "))
        {
            ui.add_space(6.0);
            let accent = ui.visuals().hyperlink_color;
            ui.label(
                egui::RichText::new(rest.trim())
                    .size(15.0)
                    .strong()
                    .color(accent),
            );
            ui.add_space(1.0);
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(egui::RichText::new("•").strong());
                inline_ui(ui, rest);
            });
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            inline_ui(ui, trimmed);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_text_keeps_first_line_only() {
        assert_eq!(
            clean_captured("\n  getUserById()  \nnext line"),
            "getUserById"
        );
        assert_eq!(clean_captured("   "), "");
    }

    #[test]
    fn captured_text_is_truncated() {
        let long = "a".repeat(500);
        assert_eq!(clean_captured(&long).chars().count(), MAX_TERM_CHARS);
    }

    #[test]
    fn captured_sentence_is_kept_as_a_whole_text() {
        assert_eq!(
            clean_captured("We develop and open-source\nfrontier LLMs.  "),
            "We develop and open-source frontier LLMs."
        );
        let long = "word ".repeat(1000);
        assert_eq!(clean_captured(&long).chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn inline_parser_handles_bold_and_code() {
        let segs = inline_segments("用 `**不是粗体**` 和 **粗体** 说明");
        assert!(segs
            .iter()
            .any(|s| s.code && s.text.contains("**不是粗体**")));
        assert!(segs.iter().any(|s| s.bold && s.text == "粗体"));
        let joined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, "用 **不是粗体** 和 粗体 说明");
    }

    #[test]
    fn preview_skips_headings_and_truncates() {
        let text = "### 一句话\ngetUserById 用来按 id 取用户\n";
        assert_eq!(preview(text), "一句话 getUserById 用来按 id 取用户");
    }
}
