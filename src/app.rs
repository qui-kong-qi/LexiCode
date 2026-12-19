//! The egui front-end: lookup, word book and settings tabs.

use crate::capture::{self, CaptureSource};
use crate::llm;
use crate::settings::{self, Settings};
use crate::term::{normalize_term, split_identifier, spoken_form};
use crate::tts::Speaker;
use crate::wordbook::{WordEntry, Wordbook};

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
/// Label of the global hotkey registered in `main.rs`.
pub const HOTKEY_LABEL: &str = "Ctrl+Alt+D";
const MAX_TERM_CHARS: usize = 200;

/// Messages coming back from background threads.
enum WorkerMsg {
    Captured {
        outcome: Result<capture::Captured, String>,
    },
    Explained {
        term: String,
        outcome: Result<String, String>,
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
    ExportCsv,
    ExportAnki,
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

    entries: Vec<WordEntry>,
    entries_loaded: bool,
    filter: String,

    draft: Settings,
    show_key: bool,

    /// 上一次发给视口的窗口偏好，只在变化时发 ViewportCommand。
    applied_pinned: bool,
    applied_fixed_size: bool,
}

impl LexiCodeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, hotkey_ok: bool) -> Self {
        configure_style(&cc.egui_ctx);

        let settings = Settings::load();
        let mut status = Status::default();
        let wordbook = match Wordbook::open(&settings::wordbook_path()) {
            Ok(wb) => wb,
            Err(e) => {
                status = Status::error(format!(
                    "无法打开生词本（{}），本次会话使用临时内存库：{e}",
                    settings::wordbook_path().display()
                ));
                Wordbook::open_in_memory().expect("无法创建内存数据库")
            }
        };

        if !hotkey_ok && status.text.is_empty() {
            status = Status::error(format!(
                "全局热键 {HOTKEY_LABEL} 注册失败（可能被其他程序占用），请手动复制后用「从剪贴板取词」"
            ));
        }

        let (tx, rx) = channel();

        if hotkey_ok {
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
            entries: Vec::new(),
            entries_loaded: false,
            filter: String::new(),
            show_key: false,
            applied_pinned: startup_pinned,
            applied_fixed_size: startup_fixed_size,
        };
        app.ensure_entries();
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
            Err(e) => self.status = Status::error(format!("读取生词本失败：{e}")),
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

    /// 顶栏「置顶」按钮：立刻切换并写盘，同时把 `draft` 对齐，免得设置页保存时又改回去。
    fn toggle_pinned(&mut self) {
        let pinned = !self.settings.pinned;
        self.settings.pinned = pinned;
        self.draft.pinned = pinned;
        match self.settings.save() {
            Ok(()) => {
                self.status = Status::info(if pinned {
                    "已置顶窗口：始终显示在其他窗口之上"
                } else {
                    "已取消置顶"
                })
            }
            Err(e) => self.status = Status::error(format!("保存设置失败：{e}")),
        }
    }

    fn save_settings(&mut self) {
        self.draft.api_key = self.draft.api_key.trim().to_string();
        self.draft.base_url = self.draft.base_url.trim().to_string();
        self.draft.model = self.draft.model.trim().to_string();
        if self.draft.base_url.is_empty() {
            self.draft.base_url = settings::DEFAULT_BASE_URL.to_string();
        }
        if self.draft.model.is_empty() {
            self.draft.model = settings::DEFAULT_MODEL.to_string();
        }
        self.settings = self.draft.clone();
        match self.settings.save() {
            Ok(()) => {
                self.status = Status::info(format!(
                    "设置已保存到 {}",
                    settings::settings_path().display()
                ))
            }
            Err(e) => self.status = Status::error(format!("保存设置失败：{e}")),
        }
    }

    fn start_lookup(&mut self, ctx: &egui::Context, raw: String, force: bool) {
        let term = normalize_term(&raw);
        if term.is_empty() {
            self.status = Status::error("请输入要查询的单词或标识符");
            return;
        }
        if term.chars().count() > MAX_TERM_CHARS {
            self.status = Status::error("词条太长，请只选中一个单词或标识符");
            return;
        }

        self.input = term.clone();
        self.tab = Tab::Lookup;

        if !force {
            if let Ok(Some(entry)) = self.wordbook.find(&term) {
                if !entry.explanation.trim().is_empty() {
                    self.result = entry.explanation;
                    self.result_term = entry.term;
                    self.in_book = true;
                    self.pending = false;
                    self.status =
                        Status::info("已从生词本读取；点「重新解释」可让模型给出最新解释");
                    return;
                }
            }
        }

        if self.pending {
            self.status = Status::info("上一个查询还没结束，请稍候…");
            return;
        }

        self.pending = true;
        self.result.clear();
        self.result_term = term.clone();
        self.in_book = false;
        self.status = Status::info(format!("正在请求模型解释「{term}」…"));

        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let settings = self.settings.clone();
        std::thread::spawn(move || {
            let outcome = llm::explain(&settings, &term).map_err(|e| e.to_string());
            let _ = tx.send(WorkerMsg::Explained { term, outcome });
            ctx.request_repaint();
        });
    }

    fn save_current(&mut self) {
        let term = self.result_term.trim().to_string();
        if term.is_empty() || self.result.is_empty() {
            return;
        }
        match self.wordbook.upsert(&term, &self.result) {
            Ok(_) => {
                self.in_book = true;
                self.reload_entries();
                self.status = Status::info(format!("已加入生词本「{term}」"));
            }
            Err(e) => self.status = Status::error(format!("加入生词本失败：{e}")),
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Captured { outcome } => {
                    // 窗口恢复已经在热键线程里做完了（见 LexiCodeApp::new），这里只处理结果。
                    // 注意不要再在这里抢焦点：模拟的 Ctrl+C 必须发给用户原来正在用的应用。
                    match outcome {
                        Ok(captured) => {
                            let term = clean_captured(&captured.text);
                            if term.is_empty() {
                                self.status = Status::error("没有取到可查询的词条");
                            } else {
                                let lookup_term = term.clone();
                                self.start_lookup(ctx, term, false);
                                // 没有选区时会沿用旧剪贴板，查出来的词很可能不是用户刚选的东西，
                                // 必须说清楚，否则看着像灵异事件。
                                if captured.source == CaptureSource::Clipboard
                                    && self.status.text.starts_with("正在请求模型解释")
                                {
                                    self.status = Status::info(format!(
                                        "没有取到选区，已沿用剪贴板内容「{lookup_term}」（正在请求模型解释…）"
                                    ));
                                }
                            }
                        }
                        Err(e) => self.status = Status::error(e),
                    }
                }
                WorkerMsg::Explained { term, outcome } => {
                    self.pending = false;
                    // 输入框已经换词条了（例如生词本缓存命中后用户又改了词）：丢弃过期结果，
                    // 否则旧结果会覆盖当前词条的解释。
                    if term != normalize_term(&self.input) {
                        continue;
                    }
                    match outcome {
                        Ok(text) => {
                            self.result = text;
                            self.result_term = term.clone();
                            self.in_book = false;
                            if self.settings.auto_save {
                                if let Err(e) = self.wordbook.upsert(&term, &self.result) {
                                    self.status = Status::error(format!("自动加入生词本失败：{e}"));
                                    continue;
                                }
                                self.in_book = true;
                                self.reload_entries();
                                self.status =
                                    Status::info(format!("已解释并自动加入生词本「{term}」"));
                            } else {
                                self.status = Status::info(format!("已解释「{term}」"));
                            }
                        }
                        Err(e) => {
                            self.result.clear();
                            self.status = Status::error(e);
                        }
                    }
                }
                WorkerMsg::Pinged { outcome } => {
                    self.testing = false;
                    match outcome {
                        Ok(()) => {
                            self.status = Status::info("连接成功：API Key、Base URL 与模型都可用")
                        }
                        Err(e) => self.status = Status::error(format!("连接失败：{e}")),
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ UI: top / bottom

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("LexiCode").size(19.0).strong());
            ui.label(egui::RichText::new("AI 编程词典").size(12.0).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pinned = self.settings.pinned;
                let pin_label = if pinned { "已置顶" } else { "置顶" };
                if ui
                    .selectable_label(pinned, pin_label)
                    .on_hover_text("让窗口始终显示在其他窗口之上（立即保存）")
                    .clicked()
                {
                    self.toggle_pinned();
                }
                ui.separator();
                if ui
                    .selectable_label(self.tab == Tab::Settings, "设置")
                    .clicked()
                {
                    self.tab = Tab::Settings;
                    self.draft = self.settings.clone();
                }
                if ui
                    .selectable_label(self.tab == Tab::Wordbook, "生词本")
                    .clicked()
                {
                    self.tab = Tab::Wordbook;
                    self.ensure_entries();
                }
                if ui
                    .selectable_label(self.tab == Tab::Lookup, "查词")
                    .clicked()
                {
                    self.tab = Tab::Lookup;
                }
            });
        });
        ui.add_space(6.0);
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if !self.status.text.is_empty() {
                let color = if self.status.error {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.label(
                    egui::RichText::new(&self.status.text)
                        .size(12.0)
                        .color(color),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("热键 {HOTKEY_LABEL}"))
                        .size(11.0)
                        .weak(),
                );
            });
        });
        ui.add_space(4.0);
    }

    // ------------------------------------------------------------------ UI: lookup tab

    fn lookup_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(4.0);

        let mut submit = false;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 96.0).max(140.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .hint_text("输入单词或代码标识符，例如 getUserById")
                    .desired_width(width),
            );
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            let label = if self.pending {
                "查询中…"
            } else {
                "解释"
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

        let words = split_identifier(&self.input);
        if words.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                ui.label(egui::RichText::new("拆分").size(12.0).weak());
                for word in &words {
                    chip(ui, word);
                }
            });
        }

        let has_result = !self.result.is_empty();
        let mut action = LookupAction::None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(has_result, egui::Button::new("朗读"))
                .clicked()
            {
                action = LookupAction::Speak;
            }
            if ui
                .add_enabled(has_result, egui::Button::new("停止朗读"))
                .clicked()
            {
                action = LookupAction::StopSpeak;
            }
            if ui
                .add_enabled(has_result && !self.in_book, egui::Button::new("加入生词本"))
                .clicked()
            {
                action = LookupAction::Save;
            }
            if self.in_book {
                ui.label(egui::RichText::new("已在生词本").size(12.0).weak());
            }
            if ui
                .add_enabled(
                    !self.pending && !self.result_term.is_empty(),
                    egui::Button::new("重新解释"),
                )
                .clicked()
            {
                action = LookupAction::Reexplain;
            }
            if ui
                .add_enabled(has_result, egui::Button::new("复制解释"))
                .clicked()
            {
                action = LookupAction::Copy;
            }
            if ui.button("从剪贴板取词").clicked() {
                action = LookupAction::PasteClipboard;
            }
        });

        match action {
            LookupAction::None => {}
            LookupAction::Speak => {
                let text = spoken_form(&self.result_term);
                match self.speaker.speak(&text) {
                    Ok(()) => self.status = Status::info(format!("正在朗读「{text}」")),
                    Err(e) => self.status = Status::error(e),
                }
            }
            LookupAction::StopSpeak => {
                self.speaker.stop();
                self.status = Status::info("已停止朗读");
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
                self.status = Status::info("解释已复制到剪贴板");
            }
            LookupAction::PasteClipboard => match capture::read_clipboard_text() {
                Ok(text) => {
                    let term = clean_captured(&text);
                    if term.is_empty() {
                        self.status = Status::error("剪贴板里没有可查询的文本");
                    } else {
                        self.start_lookup(ctx, term, false);
                    }
                }
                Err(e) => self.status = Status::error(e),
            },
        }

        ui.add_space(4.0);
        ui.separator();

        if self.pending {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(egui::RichText::new("模型思考中…").weak());
            });
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if !self.result.is_empty() {
                    render_markdown(ui, &self.result);
                } else if !self.pending {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("怎么用").strong());
                    ui.add_space(2.0);
                    ui.label(format!(
                        "1. 在任意应用里选中单词或代码标识符，按 {HOTKEY_LABEL} 直接取词；"
                    ));
                    ui.label("2. 或在上面的输入框输入后回车；");
                    ui.label("3. 解释会显示在这里，可朗读、复制或加入生词本。");
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(
                            "默认使用 DeepSeek，第一次使用请先到「设置」填 API Key。",
                        )
                        .size(12.0)
                        .weak(),
                    );
                }
            });
    }

    // ------------------------------------------------------------------ UI: word book tab

    fn wordbook_tab(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        self.ensure_entries();
        let mut action = WordbookAction::None;

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("搜索生词本…")
                    .desired_width(240.0),
            );
            ui.label(
                egui::RichText::new(format!("共 {} 条", self.entries.len()))
                    .size(12.0)
                    .weak(),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("导入 CSV").clicked() {
                action = WordbookAction::ImportCsv;
            }
            if ui.button("导入 Anki").clicked() {
                action = WordbookAction::ImportAnki;
            }
            if ui.button("导出 CSV").clicked() {
                action = WordbookAction::ExportCsv;
            }
            if ui.button("导出 Anki").clicked() {
                action = WordbookAction::ExportAnki;
            }
            if ui.button("停止朗读").clicked() {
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
                        "生词本还是空的：查词后点「加入生词本」，或在「设置」里打开自动保存。"
                    } else {
                        "没有匹配的词条。"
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
                                    if ui.small_button("删除").clicked() {
                                        action = WordbookAction::Delete(entry.id);
                                    }
                                    if ui.small_button("朗读").clicked() {
                                        action = WordbookAction::Speak(entry.term.clone());
                                    }
                                    if ui.small_button("查看").clicked() {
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
                    self.status = Status::info("已从生词本删除");
                }
                Err(e) => self.status = Status::error(format!("删除失败：{e}")),
            },
            WordbookAction::Speak(term) => {
                let text = spoken_form(&term);
                match self.speaker.speak(&text) {
                    Ok(()) => self.status = Status::info(format!("正在朗读「{text}」")),
                    Err(e) => self.status = Status::error(e),
                }
            }
            WordbookAction::StopSpeak => {
                self.speaker.stop();
                self.status = Status::info("已停止朗读");
            }
            WordbookAction::View(entry) => {
                self.input = entry.term.clone();
                self.result = entry.explanation;
                self.result_term = entry.term;
                self.in_book = true;
                self.pending = false;
                self.tab = Tab::Lookup;
                self.status = Status::info("已从生词本打开，可点「重新解释」刷新");
            }
            WordbookAction::ImportCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV 文件", &["csv", "txt"])
                    .pick_file()
                {
                    match self.wordbook.import_csv(&path) {
                        Ok(n) => {
                            self.reload_entries();
                            self.status = Status::info(format!("已从 CSV 导入 {n} 条"));
                        }
                        Err(e) => self.status = Status::error(format!("导入 CSV 失败：{e}")),
                    }
                }
            }
            WordbookAction::ImportAnki => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Anki 文本", &["txt", "tsv"])
                    .pick_file()
                {
                    match self.wordbook.import_anki(&path) {
                        Ok(n) => {
                            self.reload_entries();
                            self.status = Status::info(format!("已从 Anki 文本导入 {n} 条"));
                        }
                        Err(e) => self.status = Status::error(format!("导入 Anki 失败：{e}")),
                    }
                }
            }
            WordbookAction::ExportCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV 文件", &["csv"])
                    .set_file_name("lexicode-wordbook.csv")
                    .save_file()
                {
                    match self.wordbook.export_csv(&path) {
                        Ok(n) => self.status = Status::info(format!("已导出 {n} 条到 CSV")),
                        Err(e) => self.status = Status::error(format!("导出 CSV 失败：{e}")),
                    }
                }
            }
            WordbookAction::ExportAnki => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Anki 文本", &["txt"])
                    .set_file_name("lexicode-anki.txt")
                    .save_file()
                {
                    match self.wordbook.export_anki(&path) {
                        Ok(n) => self.status = Status::info(format!("已导出 {n} 条到 Anki 文本")),
                        Err(e) => self.status = Status::error(format!("导出 Anki 失败：{e}")),
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ UI: settings tab

    fn settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("模型接口").strong().size(15.0));
        ui.label(
            egui::RichText::new("任何 OpenAI 兼容的 /chat/completions 接口都可以，默认 DeepSeek。")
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
                    ui.checkbox(&mut self.show_key, "显示");
                });
                ui.end_row();

                ui.label("Base URL");
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.base_url)
                        .hint_text(settings::DEFAULT_BASE_URL)
                        .desired_width(320.0),
                );
                ui.end_row();

                ui.label("模型");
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

                ui.label("自动加入生词本");
                ui.checkbox(&mut self.draft.auto_save, "解释成功后自动保存");
                ui.end_row();

                ui.label("思考模式");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.thinking, "开启深度思考");
                    ui.label(
                        egui::RichText::new("仅对 DeepSeek 官方接口生效；查词建议保持关闭")
                            .size(12.0)
                            .weak(),
                    );
                });
                ui.end_row();

                ui.label("窗口");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draft.pinned, "窗口置顶");
                    ui.checkbox(&mut self.draft.fixed_size, "固定窗口大小");
                });
                ui.end_row();
            });

        ui.label(
            egui::RichText::new("「窗口置顶」「固定窗口大小」保存后立即生效；顶栏右上角的「置顶」按钮也可以直接切换。")
                .size(12.0)
                .weak(),
        );

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("保存设置").clicked() {
                self.save_settings();
            }
            if ui.button("恢复默认").clicked() {
                self.draft = Settings::default();
                self.status = Status::info("已恢复默认值（还没有保存）");
            }
            let label = if self.testing {
                "测试中…"
            } else {
                "保存并测试连接"
            };
            if ui
                .add_enabled(!self.testing, egui::Button::new(label))
                .clicked()
            {
                self.save_settings();
                self.test_connection(ctx);
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(egui::RichText::new("数据与热键").strong().size(15.0));
        ui.add_space(4.0);
        ui.label(format!(
            "全局热键：{HOTKEY_LABEL}（在任意应用里选中文本后按下，自动复制并查询）"
        ));
        ui.label(format!("设置文件：{}", settings::settings_path().display()));
        ui.label(format!("生词本：{}", settings::wordbook_path().display()));
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("提示：API Key 只保存在本机的 settings.json 里，不会上传到别处。")
                .size(12.0)
                .weak(),
        );
        if let Some(env_key) = settings::env_api_key() {
            if self.draft.api_key.trim() == env_key {
                ui.label(
                    egui::RichText::new(
                        "当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。",
                    )
                    .size(12.0)
                    .weak(),
                );
            }
        }
    }

    fn test_connection(&mut self, ctx: &egui::Context) {
        self.testing = true;
        self.status = Status::info("正在测试连接…");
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker(&ctx);
        self.apply_window_prefs(&ctx);

        egui::Panel::top("lexicode_top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("lexicode_bottom").show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Lookup => self.lookup_tab(ui, &ctx),
            Tab::Wordbook => self.wordbook_tab(ui, &ctx),
            Tab::Settings => self.settings_tab(ui, &ctx),
        });
    }
}

// ---------------------------------------------------------------------- helpers

fn configure_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(6);
        }
    });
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

/// Normalize text captured from another application: keep the first non-empty line only.
fn clean_captured(raw: &str) -> String {
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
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

fn chip(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).monospace().size(12.0));
        });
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
