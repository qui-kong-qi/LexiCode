# LexiCode 架构说明

> 状态说明：本稿 2026-12-19 21:12 初稿，先后同步 B3/B4/B7、`docs/uia-research.md`、thinking、21:19–21:20 修复、B-续3 回归测试、窗口恢复/取词线程改动（21:33–21:49）、A-续1/2/4/5/6/7、C-续2/3、D-续4、托盘/关闭到托盘/开机自启/图标等。**最近一轮为 2026-12-20 00:16 按 00:16 源码（`src/**` 以 00:16 版本为准；`src/single_instance.rs` 为 00:15–00:16 新增；`tests/**` 以 00:01–00:16 版本为准）同步单实例修复与 92 passed 状态**，并依据 `AGENTS.md`（00:18 更新）、`docs/roadmap-v0.2.md` 与 lead 在 00:16–00:18 的同步记录核对。**A1/A2/A3/A4 均已通过**（A3 真机冒烟通过：设置页「思考模式」可见、保存并测试连接成功、朗读不闪控制台且退出无残留、生词本持久化、CSV/Anki/TXT 往返、最小化 + 热键恢复取词等，记录见 `AGENTS.md` 变更记录与 `docs/分工详情单.md` §11；本文作者未运行 `cargo` 或真机）。**最新实测（2026-12-20 00:16，lead 00:18 同步）**：`cargo test --locked` **92 passed（52 单元 + 40 集成）**，`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release` 通过；**release exe 11,807,744 B、mtime 2026-12-20 00:16:36**（当前产物；本文作者只读核对了字节数与 mtime）。按 00:16 源码/测试清点：单元 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14（合计 52）；集成 `regression_integration.rs` 6 / `settings_integration.rs` 6 / `term_integration.rs` 10 / `txt_integration.rs` 6 / `wordbook_integration.rs` 12（合计 40）。**单实例修复（lead，2026-12-20 00:15–00:16）**：新增 `src/single_instance.rs`（命名互斥量 `Local\LexiCode.SingleInstance`；第二实例不建窗口/不注册热键，请已有实例恢复主窗口后 exit 0）；`src/tray.rs` 新增 `TRAY_WINDOW_CLASS` 与 `SHOW_REQUEST_MESSAGE`（`WM_APP+2`）及 `tray_wnd_proc` 分支；`src/lib.rs` 导出 11 个模块；`Cargo.toml` 的 `windows` features 增加 `Win32_Security`。真机（00:17–00:18，lead）：首实例可见前台；重复启动第二进程 exit 0、进程数 1；关闭到托盘/最小化/`--minimized` 场景下重复启动均恢复旧窗口并置前。`tests/tmp_txt_real.rs` 临时文件 00:01 仍在、00:09 已不在 `tests/`（不计入正式测试，见 9.1）。B3 CI（`.github/workflows/ci.yml`）与 B4 Release（`.github/workflows/release.yml`）已落地，**均未在 GitHub runner 实跑，尚无 GitHub Release 发布包**。本文依据当前 `src/**`、`tests/**`、`.github/workflows/**`、`AGENTS.md`、`docs/roadmap-v0.2.md` 与 lead 同步撰写；运行时行为最终以真机/联调为准。本文作者只读源码、测试与工作流文件，并用只读命令核对文件时间戳/大小、`#[test]` 数量与 `.gitignore`，未修改 `src/**`、未运行 `cargo`/`git`。
>
> 范围：0.1 版本，并把 v0.2 中已提前落地的增量（置顶/固定大小、热键可配置、单实例激活旧窗口、TXT 导入导出、托盘/关闭到托盘/开机自启、窗口与托盘图标、桌面快捷方式相关说明）一并记录；其余未实现项在「后续扩展点」明确标注「未实现」。

## 1. 项目形态与模块关系

- 技术栈：Rust 2021 + `eframe`/`egui`（0.38，桌面 GUI）+ `reqwest`（blocking，OpenAI 兼容 HTTP 接口）+ `rusqlite`（SQLite）+ `global-hotkey`（全局热键）+ `arboard` + `windows` 0.101（features 含 `Win32_Security`（单实例 `CreateMutexW`）、`Win32_UI_WindowsAndMessaging`、`Win32_System_Threading` 等）+ `rfd` / `csv` / `chrono` / `serde` / `anyhow`；构建脚本 `build.rs` 用 Windows SDK `rc.exe` 嵌入 EXE 图标与版本信息。
- 目标平台：Windows（`capture.rs`、`tts.rs`、`tray.rs`、`autostart.rs` 的 Windows 实现是主路径；非 Windows 有降级/报错分支）。
- 模块组织：
  - `src/lib.rs`：库入口，导出 `app`、`autostart`、`capture`、`hotkey`、`llm`、`settings`、`single_instance`、`term`、`tray`、`tts`、`wordbook` 十一个模块，供二进制与集成测试共用（`tests/*.rs` 已落地）。
  - `src/main.rs`：二进制入口，先做单实例检查（已有实例则激活旧窗口后直接退出，不建窗口/不注册热键/不建托盘），再读设置、解析并注册全局热键、配置窗口/图标/初始可见性，最后启动 eframe；业务代码全部在库模块内。
  - 其余 11 个模块均为库模块，无循环依赖（`app` 是编排层；`llm`、`tts` 只依赖 `settings` / `term` 等底层模块；`hotkey` 只做解析/格式化/错误文案；`tray` 只做托盘窗口；`autostart` 只做注册表 Run 项；`single_instance` 只做命名互斥量单实例锁与激活旧窗口，依赖 `tray` 的窗口类名/私有消息常量）。

```mermaid
flowchart LR
    MAIN[main.rs] -->|先取单实例锁 / 激活旧窗口| SI[single_instance.rs]
    MAIN -->|读设置 / 注册热键 / run_native| APP[app.rs]
    MAIN --> HOT[hotkey.rs]
    MAIN --> AUTO[autostart.rs]
    MAIN --> LIB[lib.rs]
    LIB --> APP
    LIB --> SI
    LIB --> CAP[capture.rs]
    LIB --> LLM[llm.rs]
    LIB --> WB[wordbook.rs]
    LIB --> TTS[tts.rs]
    LIB --> SET[settings.rs]
    LIB --> TERM[term.rs]
    LIB --> HOT
    LIB --> TRAY[tray.rs]
    SI -->|TRAY_WINDOW_CLASS / SHOW_REQUEST_MESSAGE| TRAY
    LIB --> AUTO
    APP --> CAP
    APP --> LLM
    APP --> WB
    APP --> TTS
    APP --> SET
    APP --> TERM
    APP --> HOT
    APP --> TRAY
    APP --> AUTO
    LLM --> SET
    LLM --> TERM
    TTS --> TERM
    CAP --> ARB[arboard / windows SendInput]
    WB --> SQL[(SQLite wordbook.db)]
    TRAY --> WIN[(Win32 Shell_NotifyIconW)]
    AUTO --> REG[(HKCU Run 注册表项)]
```

## 2. 模块职责

| 文件 | 职责 | 关键接口 / 入口 | 备注 |
| --- | --- | --- | --- |
| `src/main.rs` | 二进制入口（现 116 行）：**开头先取单实例锁**（`single_instance::acquire()`）：`Ok(Some(guard))` 时 guard 以 `_guard` 活到 `main` 结束；`Ok(None)` 时调用 `activate_existing()` 请已有实例显示主窗口后直接 `return Ok(())`（不建窗口、不注册热键、不建托盘）；`Err(e)` 只 `eprintln!` 后继续启动（放行，避免完全起不来）。随后 `Settings::load()`；识别 `--minimized`；解析热键并创建/注册 `GlobalHotKeyManager`；配置窗口（560×720，最小 460×560，居中，标题 `LexiCode`，窗口/任务栏图标，初始置顶/固定大小/可见性）；启动 eframe 事件循环；把热键管理器交给 `app` 持有。 | `main()`；`single_instance::{acquire, activate_existing, InstanceGuard}`；`autostart::MINIMIZED_ARG`；`hotkey::normalize_hotkey`、`HotkeyStartup`；`GlobalHotKeyManager::new()` / `register`；`ViewportBuilder::with_icon/with_resizable/with_maximize_button/with_window_level/with_visible`；`eframe::run_native` 中创建 `app::LexiCodeApp::new(cc, hotkey, start_hidden)`。 | 首行 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`：release 隐藏控制台，debug 保留。**热键管理器初始化/注册失败都不退出**：初始化失败 `eprintln!` 后 `manager = None`（`main.rs:48-54`）；注册失败把 `hotkey::describe_register_error` 的文案放进 `HotkeyStartup.error`（`main.rs:56-72`）；窗口照常打开，由 `app` 在状态栏提示。`start_hidden` 为 `args().skip(1).any(|a| a == "--minimized")`（`main.rs:36-38`），配合 `with_visible(!start_hidden)`（`main.rs:100`）。窗口图标来自 `assets/icon-64.rgba`（`include_bytes!`，64×64，`main.rs:87-91`）。**单实例失败分支**：`acquire()` 返回 `Err`（如 `CreateMutexW` 失败）时只打印并继续启动，理论上可能双开（见 9.2 第 1 条）；`Ok(None)` 时即使 `activate_existing()` 返回 `false` 也退出（避免出现两个实例）。 |
| `src/lib.rs` | 库入口：`pub mod` 导出 11 个业务模块，使 `tests/*.rs` 可直接使用库接口而不启动 GUI。 | `pub mod app; autostart; capture; hotkey; llm; settings; single_instance; term; tray; tts; wordbook;` | A2 拆出；后续加入 `hotkey`（C-续3）、`tray` / `autostart`（23:57 批次）、`single_instance`（C-续4 单实例，2026-12-20 00:15–00:16）。 |
| `src/app.rs` | egui 前端与总控（现 1578 行）：查词 / 生词本 / 设置三页签；应用状态机与 `pending` / `testing` / `allow_close` / `start_hidden` 等标志；后台线程与 `mpsc` channel；**全局热键监听线程（无条件启动）**、热键运行期切换与失败回滚；系统托盘、关闭到托盘、隐藏启动、`EmptyWorkingSet` 降内存；置顶/固定大小的运行期应用与 Win32 兜底；简易 Markdown 渲染；生词本列表、CSV/Anki/TXT 导入导出 UI；设置页（模型、窗口、启动、思考模式、热键、路径）与连接测试；TTS 朗读/停止；丢弃过期查询结果。 | `LexiCodeApp { pub fn new(cc, hotkey: HotkeyStartup, start_hidden: bool) }`、`impl eframe::App { fn logic(&mut self, ctx, frame); fn ui(&mut self, ui, frame) }`；`WorkerMsg`（`Captured`/`Explained`/`Pinged`）、`HotkeyStartup`、`start_lookup(ctx, raw, force)`、`save_current`、`poll_worker`、`save_settings`、`switch_hotkey`、`apply_hotkey`、`try_switch_hotkey`、`show_window`、`hide_to_tray`、`apply_window_prefs`、`toggle_pinned`、`status_bar`、`test_connection`、`restore_window_now`、`clean_captured`、`render_markdown`、`preview`、`inline_segments`、`configure_style`。 | 唯一持有 `Wordbook`、`Speaker`、`Settings`、`Tray`、`GlobalHotKeyManager` 的模块；后台线程不直接访问 UI 或数据库。**`logic()`（`app.rs:1200-1227`）负责 `poll_worker`、托盘请求、关闭拦截与首次隐藏——窗口隐藏到托盘时 eframe 不跑 `ui()` 只跑 `logic()`**；`ui()`（`app.rs:1229-1240`）只绘制并应用窗口偏好。热键监听线程（`app.rs:180-204`）在收到 `Pressed` 后直接同步取词 → `ViewportCommand::Visible(true)` → `restore_window_now()` → 发 `Captured`（顺序原因见 3.2）。`Explained` 按当前 `input` 过滤过期结果；`auto_save` 失败保留结果并 `continue`。 |
| `src/llm.rs` | OpenAI 兼容 `/chat/completions` 客户端（现 281 行）：构造系统/用户 prompt，非流式请求，解释词条与连接测试；按端点决定是否启用 DeepSeek `thinking` 字段；对 `length` 截断追加可见警告。 | `pub fn explain(settings, raw_term) -> anyhow::Result<String>`；`pub fn ping(settings) -> anyhow::Result<()>`；内部 `SYSTEM_PROMPT`、`build_user_prompt`、`validate`、`sends_thinking_flag`、`build_payload`、`request`、`post`、`extract_error_message`、`truncate`。 | 单次请求新建 `reqwest::blocking::Client`，总超时 120 秒、连接超时 15 秒；`build_payload`（`llm.rs:106-123`）基础字段为 `model`、`messages`、`temperature`、`max_tokens`、`stream: false`，仅当 `base_url` 指向 DeepSeek 官方接口（`sends_thinking_flag`，`llm.rs:101-104`）时额外附加 `thinking: {"type": "enabled" 或 "disabled"}`（默认 `disabled`）；官方端点返回 400/422 且响应体小写含 `thinking` 时去掉该字段重试一次（`request`，`llm.rs:125-158`，重试在 `llm.rs:135-148`）。`ping` 与 `explain` 共用 `request`。`explain` 在 `content` 为空时按 `finish_reason` 报错（`llm.rs:63-68`）；`content` 非空且 `finish_reason == "length"` 时在末尾追加「⚠️ 输出达到 max_tokens 上限，可能被截断…」警告（`llm.rs:70-76`）。详见 `docs/PROMPT.md`。 |
| `src/wordbook.rs` | SQLite 生词本（现 662 行）：建表、增删改查、CSV / Anki / TXT 文本导入导出。 | `pub struct Wordbook`：`open`、`open_in_memory`、`upsert`、`find`、`list`、`delete`、`delete_by_term`、`count`、`export_csv`、`import_csv`、`import_anki`、`import_anki_str`、`export_anki`、`export_txt`、`import_txt`、`import_txt_str`；`pub struct WordEntry { id, term, explanation, created_at, updated_at }`。 | `rusqlite`（bundled SQLite）；`Connection` 私有，随 `LexiCodeApp` 由 UI 线程独占使用；时间戳为本地时间 `%Y-%m-%d %H:%M:%S`。`import_csv` 只认第一行表头、识别本程序导出的 4 列行只取解释列；`import_anki` 只跳过已知 Anki 元信息前缀；`import_txt` 自动识别块格式 / TSV 行格式 / 纯词表（见 5.5）；模块内 14 个单元测试。 |
| `src/capture.rs` | 从当前前台应用取选中文本：等修饰键松开后模拟 `Ctrl+C` 写入剪贴板，读取文本并区分来源；取到选区后还原用户原剪贴板（纯文本）（现 303 行）。 | `pub enum CaptureSource { Selection, Clipboard }`；`pub struct Captured { pub text: String, pub source: CaptureSource }`；`pub fn read_clipboard_text() -> Result<String, String>`；`pub fn copy_selection(timeout: Duration) -> Result<Captured, String>`；内部 `decide(previous, changed, text) -> CaptureOutcome`、`restore_clipboard`、`wait_modifiers_released`（`capture.rs:66-87` 附近，现 `155-171`）、`clipboard_sequence`、`send_ctrl_c`。 | Windows 下先 `wait_modifiers_released(800ms)`（`GetAsyncKeyState` 轮询 Ctrl/Alt/Shift/左右 Win 全松开，避免热键按下时的修饰键污染 Ctrl+C）再睡 30ms；取词前记下 `previous` 剪贴板文本与序列号；`SendInput` 模拟 Ctrl+C 后每 15ms 轮询序列号（最多 `timeout`）；随后读剪贴板（序列号变化最多等 400ms，未变化等 120ms，每 20ms 重试，取第一个非空文本）。`decide` 纯函数：`changed && text` → `Selection { text, restore }`；`!changed && text` → `Clipboard { text }`；无文本 → `Empty { restore }`。取到选区或剪贴板被改时把原文本写回（仅纯文本；图片/富文本还原不了）；无选区时沿用旧剪贴板、不写回。非 Windows 下 `send_ctrl_c` 返回错误，`wait_modifiers_released` 为空操作。6 个单元测试覆盖 `decide` 与 `Captured`。 |
| `src/tts.rs` | Windows 朗读（现 132 行）：通过 PowerShell 5.1 调 `System.Speech.Synthesis.SpeechSynthesizer`，无原生语音 SDK 依赖。 | `#[derive(Clone)] pub struct Speaker { current: Arc<SpeechHandle> }`（`SpeechHandle { current: Mutex<Option<Child>> }`）；`new`、`speak(&self, text) -> Result<(), String>`、`stop(&self)`、`Default`、`Drop for SpeechHandle`。 | 文本经子进程 stdin 传入；非 CJK 文本优先尝试 `en-US` 语音；新朗读前 `kill` + `wait` 上一次子进程；`CREATE_NO_WINDOW`（`tts.rs:8-10,104-105`）避免闪控制台；最后一个 `Speaker` 被 drop（应用退出）时由 `SpeechHandle::drop` 杀并等待当前子进程（`tts.rs:16-37`）。**`stop()` 已接入 UI**：查词页与生词本页各有「停止朗读」按钮（A-续5，`app.rs` 的 `LookupAction::StopSpeak` / `WordbookAction::StopSpeak`），状态栏提示「已停止朗读」；朗读成功提示「正在朗读「…」」。 |
| `src/settings.rs` | 配置模型与路径（现 230 行）：读写 `settings.json`；环境变量兜底且兜底 Key 不落盘；拼接 `/chat/completions` 地址；计算应用数据目录。 | `pub const APP_DIR_NAME`、`DEFAULT_BASE_URL`、`DEFAULT_MODEL`；`Settings` 字段 `api_key` / `base_url` / `model` / `max_tokens` / `temperature` / `auto_save` / `thinking` / `pinned` / `fixed_size` / `hotkey` / `start_with_windows`；`Settings::load()`、`save()`、`for_disk(env_key)`、`has_api_key()`、`endpoint()`；`env_api_key()`；`app_data_dir()`、`settings_path()`、`wordbook_path()`。 | 新字段全部 `#[serde(default)]`，旧 `settings.json` 缺字段走默认。`load()`（`settings.rs:51-80`）回填空白 `base_url`/`model`（`60-65`）、规范化热键（非法回退 `DEFAULT_HOTKEY`，`69-72`）、文件 Key 为空时用 `DEEPSEEK_API_KEY` 兜底（`74-78`）。`save()`（`82-90`）写盘的是 `for_disk(env_api_key())` 副本：等于当前环境变量值的 `api_key` 会被清空（A-续6，`96-105`），用户手填的 Key 照常写盘。`endpoint()` 在 `111-118`，`app_data_dir()` 在 `129-137`，`settings_path()`/`wordbook_path()` 在 `139-141`/`143-145`；3 个单元测试。 |
| `src/term.rs` | 词条处理纯函数：清理复制带来的标点、保留泛型尖括号；按 camelCase / snake_case / 缩写边界拆分标识符；生成适合 TTS 的朗读形式；判断是否含 CJK。 | `pub fn normalize_term(&str) -> String`；`pub fn split_identifier(&str) -> Vec<String>`；`pub fn spoken_form(&str) -> String`；`pub fn has_cjk(&str) -> bool`。 | 无 I/O、无全局状态。`normalize_term`（`term.rs:8-17`）循环执行「`trim_outer_punctuation`（`23-51`，标点表**不含** `<` `>`）+ `strip_wrapping_angle_brackets`（`58-84`）」直到长度不再变化：`<Vec<T>>` → `Vec<T>`、`<div>` → `div`，而 `Vec<T>` / `Option<Vec<T>>` / `HashMap<String, Vec<u8>>` / `a < b` / `x >= y` / `<a> <b>` / `< unclosed` 保持原样（A-续4）；`()[]{}` 仍在普通标点表里（`foo()` → `foo`、`arr[]` → `arr`）；弯引号不处理（`normalize_term("“config_loader”")` 保持原样）。`split_identifier` 也是 `build_user_prompt` 与 UI「拆分」标签的来源。6 个单元测试（含 `keeps_generic_angle_brackets`）。 |
| `src/hotkey.rs` | 全局热键的解析、规范化显示与注册错误中文文案（现 323 行）；纯函数，不直接碰 `GlobalHotKeyManager`。 | `pub const DEFAULT_HOTKEY = "Ctrl+Alt+D"`；`pub struct HotkeySpec { mods: Modifiers, code: Code }`（`new` / `to_hotkey` / `display` / `Display`）；`pub fn normalize_hotkey(&str) -> Result<HotkeySpec, String>`；`pub fn format_hotkey(mods, code) -> String`；`pub fn format_hotkey_of(&HotKey) -> String`；`pub fn describe_register_error(&global_hotkey::Error, label) -> String`。 | 规则：至少一个修饰键（`Ctrl`/`Control`、`Alt`/`Option`、`Shift`、`Win`/`Windows`/`Super`/`Meta`/`Cmd`/`Command`）+ 恰好一个主键；主键仅支持 A–Z、0–9、F1–F12（不支持 Space/Tab/Enter/Esc/方向键）；大小写、前后顺序、空白无所谓；重复修饰键/多主键/未知部分/空部分/缺主键都返回中文错误。`format_hotkey` 固定按 Ctrl → Alt → Shift → Win 排序。`describe_register_error` 把 `AlreadyRegistered`、`FailedToRegister`、`OsError` 等统一翻成「可能被其他程序占用」的提示（依据 `global-hotkey` 0.11 的 Windows 行为：1409 也会落到 `AlreadyRegistered`）。9 个单元测试。 |
| `src/tray.rs` | Windows 系统托盘（现 280 行）：隐藏窗口类 `LexiCodeTray`、`Shell_NotifyIconW` 添加/移除图标、左键/双击恢复、右键菜单「打开 LexiCode / 退出」；非 Windows 为 `Err("系统托盘仅支持 Windows")`。 | `pub struct Tray`（Windows 下包装 `HWND`；非 Windows 空结构）；`pub const TRAY_WINDOW_CLASS: &str = "LexiCodeTray"`、`pub const SHOW_REQUEST_MESSAGE: u32 = 0x8002`（`WM_APP+2`）；`Tray::new(&egui::Context) -> Result<Self, String>`、`Drop`；`pub fn take_show_request() -> bool`、`take_quit_request() -> bool`、`trim_working_set()`。 | 托盘窗口在 UI 线程创建（`LexiCodeApp::new` 中 `tray::Tray::new(&cc.egui_ctx).ok()`），`APP_CTX` 存 `egui::Context` 供回调 `request_repaint()`；`SHOW_REQUESTED` / `QUIT_REQUESTED` 原子标志由 `logic()` 消费。图标用 EXE 资源 ID 1（`LoadIconW`，失败回退 `IDI_APPLICATION`）；tooltip 为「LexiCode · AI 编程词典（单击打开，右键退出）」。`tray_wnd_proc`（`tray.rs:235-266`）**首先**处理 `msg == SHOW_REQUEST_MESSAGE`（`WM_APP+2`，`243-246`）→ `request_show()`（与托盘单击同一显示流程：`SHOW_REQUESTED` 置位 + `APP_CTX.request_repaint()`，由 `logic()` 的 `take_show_request()` 消费 → `show_window`），供单实例激活旧窗口；`WM_TRAY`（`WM_APP+1`）处理 `WM_LBUTTONUP`/`WM_LBUTTONDBLCLK` → 请求显示，`WM_RBUTTONUP`/`WM_CONTEXTMENU` → 弹出菜单，`WM_COMMAND` 处理「打开 LexiCode」（`MENU_SHOW`）与「退出」（`MENU_QUIT`）。`Drop` 删除图标并销毁窗口。**任务栏重建消息 `WM_TASKBARCREATED` 尚未实现**（`AGENTS.md` 00:18 已注明）；Explorer 重启后托盘图标不自动恢复，见 9.2 第 2/15 条。`trim_working_set()` 调 `EmptyWorkingSet(GetCurrentProcess())`。 |
| `src/single_instance.rs` | 单实例保护（Windows 生效；非 Windows 空实现；现 157 行）：同一登录会话只允许一个 LexiCode；第二个实例不建窗口、不注册热键、不建托盘，请已有实例恢复主窗口到前台后退出。 | `pub struct InstanceGuard`（Drop 调 `CloseHandle`；Windows 下 `unsafe impl Send`）；`pub fn acquire() -> Result<Option<InstanceGuard>, String>`；`pub fn activate_existing() -> bool`；内部 `acquire_named`、`activate_existing_native(retries, interval)`、`MUTEX_NAME`、`WINDOW_TITLE`。 | `acquire()`（`single_instance.rs:39-48`）在 Windows 调 `acquire_named("Local\LexiCode.SingleInstance")`（`65-84`）：`CreateMutexW` 后必须看 `GetLastError() == ERROR_ALREADY_EXISTS`；已存在则立即 `CloseHandle` 并返回 `Ok(None)`，否则返回 `Ok(Some(guard))`。`activate_existing()`（`53-62`）→ `activate_existing_native(50, 100ms)`（`87-136`，最多约 5 秒）：每轮先 `FindWindowW(TRAY_WINDOW_CLASS, null)` 并向其 `PostMessageW(SHOW_REQUEST_MESSAGE)`（成功即返回）；找不到托盘窗口/Post 失败则 `FindWindowW(null, "LexiCode")` 按 `IsIconic` 选 `SW_RESTORE`/`SW_SHOW` 再 `SetForegroundWindow`（成功即返回）；都不行返回 `false`（调用方仍退出）。非 Windows：`acquire()` 返回 `Ok(Some(InstanceGuard {}))`（不做限制）、`activate_existing()` 返回 `false`。1 个 Windows-only 单测 `same_mutex_is_exclusive_until_first_guard_drops`（`144-156`，用 `Local\LexiCode.Test.{pid}` 验证 first/second/drop 后 third）。 |
| `src/autostart.rs` | 开机自启（现 189 行）：读写当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，命令为 `"<exe>" --minimized`；非 Windows 下 `enable` 报错、`is_enabled` 为 `false`。 | `pub const MINIMIZED_ARG = "--minimized"`；`pub fn startup_command(exe: &Path) -> String`、`is_enabled() -> Result<bool, String>`、`enable() -> Result<(), String>`、`disable() -> Result<(), String>`、`sync(enabled: bool) -> Result<(), String>`；内部 `current_exe`（去掉 `\\?\` 前缀）、注册表读写辅助。 | 注册表值类型 `REG_SZ`，数据为 UTF-16（含结尾 NUL）；删除不存在的值视为成功（`ERROR_FILE_NOT_FOUND`）；错误文案为中文（打开/读取/写入/删除注册表失败）。`sync` 在「保存设置」成功后调用，按 `start_with_windows` 写入或删除 Run 项（失败只在状态栏追加「；但开机启动设置失败：…」，不阻止设置保存）。2 个单元测试（`startup_command` 的引号/`--minimized` 与常量稳定性）。 |

## 3. 一次查词完整数据流

### 3.1 启动阶段（与缓存、托盘、隐藏启动相关）

1. `main()` 先取单实例锁：`single_instance::acquire()` → `CreateMutexW("Local\LexiCode.SingleInstance")` 后检查 `GetLastError()`。
   - `Ok(Some(guard))`：本进程是第一个实例，`guard` 以 `_guard` 形式活到 `main` 结束（互斥量在进程存活期间保持占用；退出时 `Drop` 调 `CloseHandle`）；继续后续启动。
   - `Ok(None)`：已有实例在跑。调用 `activate_existing()`（`activate_existing_native(50, 100ms)`，最多约 5 秒）：优先 `FindWindowW(TRAY_WINDOW_CLASS, null)` 找到旧实例托盘窗口并 `PostMessageW(SHOW_REQUEST_MESSAGE)`（旧实例走托盘单击同一显示流程）；托盘窗口还没建好/不可用则 `FindWindowW(null, "LexiCode")` 恢复（`IsIconic` ? `SW_RESTORE` : `SW_SHOW`）并 `SetForegroundWindow`。随后 `return Ok(())`：**不读设置、不建窗口、不注册热键、不建托盘**。找不到旧窗口时只 `eprintln!` 一句，仍退出（避免双开）。
   - `Err(e)`：互斥量 API 失败（少见），`eprintln!` 后继续启动（放行，避免完全起不来；此极端情况下可能双开，见 9.2 第 1 条）。
2. `main()`：`Settings::load()` 读取配置（含 `hotkey`、`pinned`、`fixed_size`、`start_with_windows`）；检查命令行是否有 `--minimized`（`autostart::MINIMIZED_ARG`）。
3. 解析热键：`hotkey::normalize_hotkey(&startup.hotkey).unwrap_or_default()`（配置里的非法/空热键已由 `Settings::load` 回退默认）；创建 `GlobalHotKeyManager`（失败记录 `None`，不退出）；尝试注册当前热键（失败把 `hotkey::describe_register_error` 文案放进 `HotkeyStartup.error`，不退出）；组装 `HotkeyStartup { manager, registered, label, error }`。
4. `eframe::run_native` 以 `ViewportBuilder` 设置窗口 560×720、最小 460×560、居中、标题 `LexiCode`、图标、`with_resizable(!fixed_size)`、`with_maximize_button(!fixed_size)`、初始 `WindowLevel`（`pinned`）、`with_visible(!start_hidden)`。
5. `LexiCodeApp::new(cc, hotkey, start_hidden)` 执行（`app.rs:146-239`）：
   - `configure_style` 设置控件间距/按钮内边距/圆角；
   - `Settings::load()`（再次）并打开 `Wordbook::open(&settings::wordbook_path())`；失败则回退 `Wordbook::open_in_memory()` 并把错误写入 `status`；
   - 若此前 `status` 为空，把 `hotkey.error` 写入状态栏（数据库错误优先）；
   - 建立 `mpsc::channel::<WorkerMsg>()`；
   - `tray::Tray::new(&cc.egui_ctx).ok()`；若托盘创建失败则为 `None`（关闭窗口即退出），且 `start_hidden` 被强制置 `false`（否则热键再失败用户找不到窗口）；
   - **无条件**启动全局热键监听线程（即使启动时注册失败，也为了以后在设置页改键成功后能收到事件）；
   - 构造 `LexiCodeApp`（`draft = settings.clone()`、`applied_pinned`/`applied_fixed_size` 取启动值、`hotkey_manager / current_hotkey / hotkey_label / hotkey_error`、`tray`、`allow_close = false`、`start_hidden`）；随后 `ensure_entries()` 预加载生词本列表。
6. 第一帧 `logic()`：若 `start_hidden` 为真（仅当托盘存在时保留），立即 `hide_to_tray(ctx)`（`Visible(false)` + `trim_working_set()`），把标志清 `false`。
7. 注意：查词时的「缓存命中」并不读取内存中的 `entries`，而是每次在 `start_lookup` 里直接调用 `wordbook.find(&term)` 查询 SQLite。因为数据库持久化，**上一次程序运行保存过的词条，重启后第一次查询即可命中**。

### 3.2 热键取词到展示（编号步骤）

1. 用户在任意前台应用里选中文本，按下全局热键（默认 `Ctrl+Alt+D`，可在设置页修改）。
2. 热键监听线程（`app.rs:180-204`）从 `global_hotkey::GlobalHotKeyEvent::receiver()` 阻塞接收事件；仅处理 `HotKeyState::Pressed`（释放等事件忽略）。
3. 监听线程在收到 `Pressed` 后**直接**调用 `capture::copy_selection(Duration::from_millis(500))`：窗口最小化/隐藏到托盘时 Windows 不发 `WM_PAINT`，egui 的 `ui()`/`poll_worker` 不会运行，因此不能先通知 UI 再取词。`copy_selection`（`capture.rs:89-152`）内部：
   - 先 `wait_modifiers_released(800ms)`（`capture.rs:155-171`）：`GetAsyncKeyState` 轮询 Ctrl/Alt/Shift/左右 Win 全部松开（热键按下瞬间用户还按着 Ctrl/Alt，否则 Ctrl+C 会变成 Ctrl+Alt+C），再等 30 ms；
   - 记录 `previous = read_clipboard_text().ok()`（取词前剪贴板），再记 `sequence_before = clipboard_sequence()`，`send_ctrl_c()` 用 `SendInput` 发送 Ctrl 按下、C 按下、C 抬起、Ctrl 抬起（`capture.rs:186-219`）；
   - 在 500 ms 内每 15 ms 轮询剪贴板序列号，变化即 `changed = true`；
   - 之后用 `arboard` 循环读取剪贴板文本：序列号变化时最多再等 400 ms，未变化时等 120 ms，每 20 ms 重试一次，取第一个 `trim` 后非空的文本；
   - `decide(previous, changed, text)` 决定结果（`capture.rs:67-83`）：
     - `changed && text` → `Selection { text, restore: 原非空文本 }`：取词成功后用 `restore_clipboard` 把原纯文本写回（A-续1；图片/富文本还原不了）；
     - `!changed && text` → `Clipboard { text }`：说明前台没有选区，沿用旧剪贴板（「先复制再按热键」的用法），不写回；
     - 无文本 → `Empty { restore: 若 changed 且原文本非空 }`：需要时写回，返回错误「没有取到文本：请先在任意应用里选中一个词，再按热键」。
   - 返回 `Result<Captured, String>`，`Captured.source` 标明 `Selection` 或 `Clipboard`。
4. 监听线程先发送 `ctx_hot.send_viewport_cmd(egui::ViewportCommand::Visible(true))`（窗口隐藏到托盘时 eframe 还认为视口不可见，不先标回可见就不会恢复绘制），再调用 `restore_window_now()`（`app.rs:1305-1310`）→ `restore_window_native()`（`app.rs:1325-1348`：`FindWindowW(None, "LexiCode")` 找主窗口 → `IsIconic` 决定 `ShowWindow(SW_RESTORE)` 还是 `SW_SHOW` → `SetForegroundWindow`）。**先取词再恢复窗口**，否则 Ctrl+C 会发给 LexiCode 自己；这是唯一的窗口恢复调用点（非 Windows 下 `restore_window_now` 为空操作）。
5. 监听线程发送 `WorkerMsg::Captured { outcome }` 到 channel，并调用 `ctx_hot.request_repaint()` 唤醒 egui 事件循环；发送失败（接收端已丢弃，应用退出中）则 `break`。
6. UI 线程每帧在 `eframe::App::logic`（`app.rs:1200-1227`）开头调用 `poll_worker(&ctx)`（`app.rs:483-553`），用 `rx.try_recv()` 排空 channel；收到 `Captured`（`app.rs:486-510`）时窗口已由热键线程恢复，这里只处理取词结果：
   - `Ok(captured)`：`clean_captured(&captured.text)`（`app.rs:1396-1406`：取第一行非空内容并 `trim`，再 `normalize_term`，超过 200 字符截断到 200）；
     - 清理后为空：状态栏报错「没有取到可查询的词条」；
     - 非空：`start_lookup(ctx, term, false)`；若 `captured.source == CaptureSource::Clipboard` 且状态栏以「正在请求模型解释」开头，改为「没有取到选区，已沿用剪贴板内容「{term}」（正在请求模型解释…）」（缓存命中时不覆盖缓存提示）；
   - `Err(e)`：状态栏显示该错误（窗口同样已置前）。
7. `start_lookup`（`app.rs:419-466`）再次 `normalize_term(&raw)` 并校验：空串报「请输入要查询的单词或标识符」；超过 200 字符报「词条太长，请只选中一个单词或标识符」。随后写入 `input`、切到查词页签（**注意：`input` 在 `pending` 检查之前写入，见 9.2 第 3 条**）。
8. 当 `force == false` 时查询生词本缓存：`wordbook.find(&term)`（SQLite `term` 列为 `COLLATE NOCASE`，大小写不敏感）。
   - 命中且 `explanation.trim()` 非空：直接展示缓存——`result = entry.explanation`、`result_term = entry.term`、`in_book = true`、`pending = false`，状态栏显示「已从生词本读取；点「重新解释」可让模型给出最新解释」，**不发起网络请求，流程结束**。
   - 未命中，或命中但解释为空：继续下一步。
9. 检查 `pending`：若已有查询在途，显示「上一个查询还没结束，请稍候…」并返回（注意该检查发生在缓存查询之后，缓存命中路径不会受 `pending` 阻挡）。
10. 开始新查询：`pending = true`；清空 `result`；设置 `result_term = term`、`in_book = false`；状态栏显示「正在请求模型解释「{term}」…」。
11. 克隆 `tx`、`ctx` 与当前 `settings`，启动查询线程：调用 `llm::explain(&settings, &term)`（内部再次规范化词条、校验密钥/模型、构造 prompt、按 `settings.thinking` 经 `build_payload` 决定是否附加 `thinking`、发起阻塞 HTTP 请求；若为 DeepSeek 官方端点且返回 400/422、响应体提到 `thinking`，则去掉该字段重试一次；若 `content` 非空但 `finish_reason == "length"`，在末尾追加截断警告，`llm.rs:70-76`）；得到结果后发送 `WorkerMsg::Explained { term, outcome }`，并 `ctx.request_repaint()`。
12. UI 线程 `poll_worker` 收到 `Explained`（`app.rs:511-541`）：先 `pending = false`；**若 `term != normalize_term(&self.input)`，说明用户已换词条，直接 `continue` 丢弃过期结果**（不覆盖当前 `result`、不写库；`app.rs:515-517`；残余边界见 9.2 第 3 条）。通过校验后：
    - `Ok(text)`：`result = text`、`result_term = term`、`in_book = false`；若 `settings.auto_save == true`，执行 `wordbook.upsert(&term, &result)`：成功则 `in_book = true`、`reload_entries()`，状态栏显示「已解释并自动加入生词本「{term}」」；失败则显示「自动加入生词本失败：{e}」、保留本次 `result`（`in_book = false`）并 `continue` 处理同一帧后续消息；`auto_save == false` 时仅显示「已解释「{term}」」；
    - `Err(e)`：清空 `result`，状态栏显示该错误。
13. 查词页 `ScrollArea` 中：有 `result` 时调用 `render_markdown(ui, &result)` 渲染；`pending` 时显示 spinner 与「模型思考中…」；`in_book` 控制「加入生词本」按钮是否可用，并显示「已在生词本」提示。

### 3.3 时序图

```mermaid
sequenceDiagram
    actor U as 用户
    participant OS as 前台应用 / Windows
    participant HT as 热键监听线程
    participant UI as UI 线程（egui）
    participant DB as SQLite（Wordbook）
    participant QT as 查询线程
    participant API as OpenAI 兼容接口

    U->>OS: 选中文本并按热键（默认 Ctrl+Alt+D）
    OS-->>HT: GlobalHotKeyEvent（Pressed）
    HT->>HT: copy_selection(500ms)：等修饰键松开→记原剪贴板/序列号→SendInput Ctrl+C→轮询序列号/读剪贴板→decide
    HT->>OS: Visible(true) + restore_window_native（先取词再恢复并前置 LexiCode）
    HT->>UI: WorkerMsg::Captured { outcome } + request_repaint
    UI->>UI: logic() → poll_worker → clean_captured（首行/normalize/200 字符）
    UI->>DB: find(term)（force=false）
    alt 命中且 explanation 非空
        DB-->>UI: WordEntry
        UI->>UI: 直接展示缓存，in_book=true
    else 未命中且 pending=false
        UI->>QT: 启动线程 llm::explain(settings, term)
        QT->>API: POST /chat/completions（stream=false；官方端点带 thinking）
        API-->>QT: choices[0].message.content（length 截断时追加警告）
        QT->>UI: WorkerMsg::Explained + request_repaint
        UI->>UI: pending=false；校验 term == normalize_term(input)；不符则丢弃
        UI->>UI: 渲染 result
        opt auto_save=true
            UI->>DB: upsert(term, explanation)（失败时保留 result 并报错）
        end
    end
```

重复启动（第二实例）的激活消息流（与上面的取词流程独立）：

1. 第二个 `lexicode.exe` 启动 → `main()` 开头 `single_instance::acquire()` 返回 `Ok(None)`（命名互斥量已存在）；
2. 调用 `activate_existing()`：循环 `FindWindowW("LexiCodeTray", null)` 找到旧实例托盘窗口 → `PostMessageW(hwnd, WM_APP+2, 0, 0)` → 成功即返回 `true`；
3. 旧实例托盘窗口的 `tray_wnd_proc` 命中 `SHOW_REQUEST_MESSAGE` 分支 → `request_show()`（`SHOW_REQUESTED = true` + `APP_CTX.request_repaint()`）；
4. 旧实例 `logic()` 的 `take_show_request()` 取到请求 → `show_window(ctx)`：`ViewportCommand::Visible(true)` + `Focus` + `restore_window_now()`（`FindWindowW(None, "LexiCode")` 恢复/置前）+ `request_repaint()`；
5. 若旧实例托盘窗口尚未建好（如刚启动）或托盘不可用：第二实例走 `FindWindowW(null, "LexiCode")` 兜底，直接 `ShowWindow(SW_RESTORE/SW_SHOW)` + `SetForegroundWindow`；
6. 第二实例 `return Ok(())` 退出（不建窗口、不注册热键、不占托盘；`activate_existing()` 返回 `false` 时也只 `eprintln!` 一句并退出）。

### 3.4 缓存命中与「重新解释」

- **缓存命中**：见 3.2 第 8 步。命中条件为 `force == false`、`find` 返回 `Some`、且 `explanation.trim()` 非空。`find` 使用 `WHERE term = ?1`，由于列定义为 `TEXT NOT NULL UNIQUE COLLATE NOCASE`，ASCII 大小写不同也会命中同一行；返回的 `entry.term` 是首次插入时保留的原始大小写，界面展示和「重新解释」会使用该 `entry.term`。
- **「重新解释」**：查词页按钮在 `!pending && !result_term.is_empty()` 时可用；点击后取 `result_term`（为空时回退到 `input`），调用 `start_lookup(ctx, term, true)`（`app.rs:727-734`）。`force = true` 会跳过第 8 步的 `wordbook.find`，直接向模型发请求。成功后是否写库取决于 `auto_save`：
  - `auto_save == true`：`upsert` 命中冲突并更新同一行的 `explanation` 与 `updated_at`，`created_at` 保留，`in_book = true`；
  - `auto_save == false`：结果只展示在内存，`in_book = false`（即使数据库中已有该词条），需要再点「加入生词本」才会写库。
- **过期结果丢弃**：查询线程回传的 `term` 与当前 `normalize_term(&self.input)` 不一致时，`poll_worker` 直接 `continue` 丢弃该结果，不覆盖当前 `result`、不写库（`app.rs:511-517`）；`pending = false` 在匹配校验前执行，仍有窄边界（见 9.2 第 3 条）。
- **启动后缓存命中**：数据库位于 `%APPDATA%\LexiCode\wordbook.db`，跨会话保留；启动时 `ensure_entries()` 只预加载 `entries` 列表，真正的查词命中仍由 `start_lookup` 调 `wordbook.find` 完成（见 3.1 第 6 点）。
- **生词本页「查看」**：不经过 `find` 或网络，直接把 `WordEntry` 的 `term`/`explanation` 填入查词页（`in_book = true`，切到查词页签），状态栏提示可点「重新解释」刷新。

### 3.5 其他查词与显示入口

| 入口 | 行为 |
| --- | --- |
| 输入框回车 / 「解释」按钮 | 取输入框文本调用 `start_lookup(ctx, input, false)`；`pending` 时按钮禁用，文案变为「查询中…」。 |
| 「从剪贴板取词」 | 调用 `capture::read_clipboard_text()` 读取当前剪贴板，经 `clean_captured` 后调用 `start_lookup(ctx, term, false)`；不模拟按键、不修改剪贴板；读不到文本时报「剪贴板里没有可查询的文本」。不依赖全局热键是否注册成功。 |
| 热键取词 | 见 3.2；没有选中文本时可能沿用剪贴板里原有内容，状态栏会注明「没有取到选区，已沿用剪贴板内容…」（见 9.2 第 4 条）。 |
| 生词本页「查看」 | 直接展示已保存解释，不触发请求。 |
| 「重新解释」 | `force = true`，绕开缓存重新请求，见 3.4。 |
| 托盘图标左键 / 双击 | 托盘回调置 `SHOW_REQUESTED`；`logic()` 取到后调用 `show_window(ctx)`（`Visible(true)` + `Focus` + `restore_window_now()` + `request_repaint`）。 |
| 托盘右键菜单「打开 LexiCode」 | 同左键显示；「退出」置 `QUIT_REQUESTED`，`logic()` 设 `allow_close = true` 并 `ViewportCommand::Close` 真正退出。 |
| `--minimized` 启动 | 启动时窗口初始不可见；首帧 `logic()` 调 `hide_to_tray` 只驻留托盘（托盘创建失败时忽略该参数并正常显示窗口）。 |

### 3.6 失败与边界分支

| 场景 | 行为 / 用户可见提示 |
| --- | --- |
| 全局热键管理器初始化失败 | 不退出：`manager = None`、`hotkey_ok = false`；窗口照常打开，状态栏显示错误（若同时数据库打开失败，数据库错误优先，`app.rs:166-170`）；热键监听线程仍启动；状态栏右侧显示「热键 X（未生效）」；设置页可换组合，但 `try_switch_hotkey` 会返回「全局热键管理器初始化失败，无法注册热键（重启程序再试）」。`eprintln!` 在 release 无控制台时不可见。 |
| 全局热键注册失败（被占用等） | 不退出：`HotkeyStartup.registered = None`，`error` 为中文说明，状态栏显示错误（数据库错误优先）；监听线程仍启动；状态栏显示「热键 X（未生效）」；可手动复制后用「从剪贴板取词」，或到设置页换组合/关闭占用程序后重试。 |
| 运行期改键失败 | `switch_hotkey` / `try_switch_hotkey`（`app.rs:371-392, 1248-1287`）：先注销旧键 → 注册新键；新键失败则尝试把旧键注册回去，错误文案带「（已保留旧热键 X）」；若旧键也恢复失败则提示「旧热键 X 也没能恢复」，`current_hotkey = None`；不写盘。设置页「应用」或「保存设置」时失败会显示红字，保存设置场景还会注明「；其它设置未保存」。 |
| 修改热键输入非法 | `normalize_hotkey` 返回中文错误：空、空部分、重复修饰键、缺主键、多主键、无法识别的部分、缺修饰键等；状态栏「热键无效：{e}」，旧热键继续生效，不写盘。 |
| 托盘创建失败（或非 Windows） | `tray = None`：关闭窗口即正常退出；`--minimized` 被忽略（`start_hidden = false`），窗口正常显示；不影响查词/热键。 |
| 关闭窗口（有托盘） | `logic()` 检测到 `close_requested` 且 `allow_close == false` 且 `tray.is_some()`：发 `ViewportCommand::CancelClose` 并 `hide_to_tray`（`Visible(false)` + `EmptyWorkingSet`）；进程继续驻留托盘。托盘菜单「退出」会先置 `allow_close = true` 再 `Close`，此时不再拦截。 |
| 重复启动（已有实例在跑） | `single_instance::acquire()` 返回 `Ok(None)`；`activate_existing()` 最多等约 5 秒，优先给旧实例托盘窗口 Post `WM_APP+2`（走 `show_window`），兜底按标题 `LexiCode` 恢复并置前；随后第二实例以 `exit 0` 退出，不建窗口/不注册热键/不建托盘。找不到旧窗口时只 `eprintln!` 一句，仍退出（不会双开）；若 `acquire()` 本身报错则打印后继续启动（放行，极端情况可能双开）。详见 3.1、3.3 与 9.2 第 1 条。 |
| 托盘图标丢失（Explorer 重启） | 当前 `tray.rs` 未处理 `WM_TASKBARCREATED`，图标不会自动重建（见 9.2 第 2/15 条）；窗口若已隐藏，可用热键、重启或再次启动 exe（第二实例会激活旧实例主窗口）找回。 |
| 取词超时或剪贴板为空 | `copy_selection` 返回「没有取到文本：请先在任意应用里选中一个词，再按热键」，状态栏展示。 |
| 没选区但旧剪贴板非空 | 返回 `Captured { source: Clipboard }`；按旧剪贴板内容查词，状态栏显示「没有取到选区，已沿用剪贴板内容「{term}」（正在请求模型解释…）」（缓存命中时为缓存提示）；原剪贴板不动。 |
| 取到的文本清理后为空 | 状态栏「没有取到可查询的词条」。 |
| 词条为空 / 超过 200 字符 | `start_lookup` 直接报错，不请求模型；`llm::explain` 内还有同样上限的二次校验（「词条太长（上限 200 字符），请只选一个单词或标识符」）。 |
| 未配置 API Key / 模型名为空 | `llm::validate` 返回错误，状态栏展示；不会发起网络请求。 |
| 查询尚未结束又发起新查询 | 显示「上一个查询还没结束，请稍候…」；缓存命中路径除外。过期结果不会覆盖当前词条（按 `term` 丢弃），但 `input` 在 `pending` 检查前已被改写，仍可能丢弃在途结果（见 9.2 第 3 条）。 |
| 网络超时 / 连接失败 | `llm` 分别报「请求超时（120 秒），请检查网络或稍后重试」「无法连接到 {endpoint}：…」或「请求失败：…」。 |
| 接口返回非 2xx | 报「接口返回 {status}：…」，错误信息优先从响应 JSON 的 `error.message`、`message`、`error` 字段提取，否则截断响应正文到 300 字符。 |
| 接口返回 400/422 且响应体提及 `thinking` | 仅当本次 payload 含 `thinking`（DeepSeek 官方端点）时触发：`request` 去掉 `thinking` 字段后自动重试一次；重试仍失败则按普通「接口返回 {status}：…」报错。其它状态码或未提及 `thinking` 的 400/422 不重试。 |
| 接口返回非 JSON | 报「接口返回的不是合法 JSON：…」。 |
| 模型返回空内容（`content` 为空或缺失） | 若 JSON 中有 `choices[0].finish_reason`，报「模型没有返回解释（finish_reason = {reason}），可以尝试调大 max_tokens」；否则报「模型返回了空内容，请稍后重试」（`llm.rs:63-68`）。 |
| 内容非空但 `finish_reason == "length"` | `llm::explain` **不报错**，在内容末尾追加「⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。」（`llm.rs:70-76`）后正常返回；界面、复制、自动保存/生词本都会带上该警告。其它 `finish_reason` 不追加警告。 |
| 开启深度思考（`thinking = true`，DeepSeek 官方接口） | 请求体带 `"thinking": {"type": "enabled"}`；模型耗时与 token 消耗可能明显增加，仍受 120 秒总超时与 `max_tokens` 上限约束；界面仍只显示 spinner 与「模型思考中…」。非官方端点不会发送该字段，开关不生效。 |
| 自动保存失败 | 状态栏报「自动加入生词本失败：…」；本次解释仍保留在 `result`，`in_book = false`；`poll_worker` 用 `continue` 继续处理同一帧的后续消息，不中断（`app.rs:523-527`）。 |
| 生词本数据库打开失败 | 回退内存库运行，状态栏提示路径与错误，本次会话保存的词条在退出后丢失。 |
| 朗读启动失败 / 停止朗读 | `Speaker::speak` 返回错误，状态栏展示；点「停止朗读」调用 `Speaker::stop()`，状态栏显示「已停止朗读」（查词页与生词本页均可用）。 |
| 保存设置时热键/开机自启失败 | 热键切不过去时**不保存任何设置**（「{msg}；其它设置未保存」）；热键输入非法时「热键无效：{e}；请改正后再保存」。设置本身保存成功但 `autostart::sync` 失败时，状态栏为「设置已保存到 {path}；但开机启动设置失败：{e}」。 |
| 置顶按钮保存设置失败 | 顶栏「置顶/已置顶」会切换内存中的 `settings`/`draft` 并由下一帧应用；`Settings::save()` 失败时状态栏显示「保存设置失败：{e}」，但**不回滚**内存状态（见 9.2 第 17 条）。 |

## 4. 线程模型与共享状态

### 4.1 线程一览

| 线程 / 进程 | 创建位置 | 数量与生命周期 | 职责 | 回传 UI 的消息 |
| --- | --- | --- | --- | --- |
| UI 主线程 | `main` 中的 `eframe::run_native`（winit 事件循环） | 1 个，进程级 | 初始化 `LexiCodeApp`（含托盘窗口创建）；`logic()` 每帧 `poll_worker`、处理托盘请求/关闭拦截/首次隐藏；`ui()` 绘制三页签并应用窗口偏好；全部 `Wordbook` 读写、TTS 调用、文件对话框、设置保存、热键切换（`GlobalHotKeyManager` 的 `unregister`/`register`）；托盘窗口过程也在本线程消息泵中执行 | 消费所有 `WorkerMsg`；消费 `take_show_request`/`take_quit_request` |
| 热键监听线程 | `LexiCodeApp::new`（**无条件启动**，`app.rs:180-204`） | 1 个，持续运行；channel 发送失败（UI 退出）时 `break`；连续按键串行处理 | 阻塞等待 `GlobalHotKeyEvent::receiver().recv()`；过滤 `Pressed`；**直接同步取词**（`copy_selection(500ms)`，含最多 800 ms 等待修饰键松开、模拟 Ctrl+C、读剪贴板并还原）→ `Visible(true)` → `restore_window_now()` | `WorkerMsg::Captured { outcome: Result<capture::Captured, String> }` |
| 查询线程 | `start_lookup`（UI 线程） | 每次 LLM 查询 1 个；正常由 `pending` 限制为 1 个；过期结果按词条丢弃，状态机残余边界见 9.2 第 3 条 | `llm::explain`（阻塞 HTTP，最长 120 秒） | `WorkerMsg::Explained { term, outcome }` |
| 连接测试线程 | `test_connection`（UI 线程） | 每次测试 1 个；`testing` 防重入 | `llm::ping`（`max_tokens = 1`；与 `explain` 共用 `build_payload`，DeepSeek 官方接口下同样按 `settings.thinking` 带 `thinking`，默认 `disabled`） | `WorkerMsg::Pinged { outcome }` |
| PowerShell 子进程 | `Speaker::speak`（UI 线程触发） | 每次朗读 1 个；新朗读前 `kill` + `wait` 上一个；`CREATE_NO_WINDOW` 启动；点「停止朗读」或最后一个 `Speaker` drop 时结束（`tts.rs:16-37`） | 调 `System.Speech` 朗读文本 | 无（通过 stdin 传文本，stdout/stderr 丢弃） |

说明：`eframe` 的事件循环在 UI 主线程运行；`LexiCodeApp` 不是 `Send`/`Sync` 共享对象，后台线程只获得 `Sender<WorkerMsg>`、`egui::Context` 克隆以及必要的 `Settings` 克隆，不会触碰 `LexiCodeApp` 内部状态。托盘窗口（隐藏的 Win32 窗口）在 UI 线程创建，其窗口过程 `tray_wnd_proc` 只设置原子标志并 `request_repaint()`；真正的显示/退出动作由 `logic()` 在 UI 线程执行。

### 4.2 `WorkerMsg` 与 channel 唤醒

`app.rs` 内定义（`app.rs:22-33`）：

```rust
enum WorkerMsg {
    Captured { outcome: Result<capture::Captured, String> },
    Explained { term: String, outcome: Result<String, String> },
    Pinged { outcome: Result<(), String> },
}
```

- channel 为 `std::sync::mpsc::channel::<WorkerMsg>()`（无界）；`Sender` 通过 `tx.clone()` 分发给后台线程，`Receiver` 只保存在 `LexiCodeApp`，仅在 UI 线程使用。
- 每个后台线程在 `send` 之后调用 `ctx.request_repaint()`（`egui::Context` 的克隆可跨线程使用），主动唤醒 UI 事件循环；因此即使窗口没有鼠标/键盘输入，UI 也会尽快执行下一帧并排空 channel。
- 发送结果一般用 `let _ = tx.send(...)` 忽略：接收端被丢弃说明应用正在退出；热键监听线程遇到发送失败会 `break` 退出循环。
- **`poll_worker` 在 `eframe::App::logic` 中调用**（`app.rs:1200-1203`），用 `while let Ok(msg) = self.rx.try_recv()` 一次性处理当前已到达的所有消息；`ui()` 只负责绘制。窗口隐藏到托盘时 eframe 不跑 `ui()` 但会跑 `logic()`，所以隐藏期间的查词结果、托盘请求、关闭拦截仍能处理。
- 消息与状态标志的对应关系：
  - `Captured` → 处理取词结果（窗口已由热键线程恢复并置前）；`Ok` 且清洗后非空则 `start_lookup`，`Clipboard` 来源会补充「没有取到选区…」状态；失败/空则报错；
  - `Explained` → 清除 `pending`；若 `term` 与当前输入不符则丢弃；否则写入 `result`，按 `auto_save` 决定是否写库（失败时保留结果、报错并 `continue`）；
  - `Pinged` → 清除 `testing`，更新状态栏。

### 4.3 UI 状态标志

| 标志 | 置位 | 清除 | 作用 |
| --- | --- | --- | --- |
| `pending` | `start_lookup` 启动查询线程前 | 收到 `Explained`（先清除再校验词条，过期结果也会清）；或缓存命中分支；或生词本「查看」 | 禁用「解释」「重新解释」按钮；阻止新 LLM 查询；显示 spinner |
| `testing` | `test_connection` 启动测试线程前 | 收到 `Pinged` | 禁用「保存并测试连接」按钮，文案变「测试中…」 |
| `in_book` | 缓存命中、手动保存成功、自动保存成功、生词本「查看」 | 新查询开始时、`Explained` 成功时（随后可由自动保存重新置位） | 控制「加入生词本」按钮与「已在生词本」提示 |
| `entries_loaded` | 首次 `ensure_entries` | 不重置（`reload_entries` 只刷新 `entries`） | 标记生词本列表是否已从数据库加载 |
| `tab` | 页签点击、`start_lookup` 会切到 `Lookup`、生词本「查看」 | — | 当前显示 `Lookup` / `Wordbook` / `Settings` 页签 |
| `status` | 各操作 | 各操作 | 底部状态栏文本与是否为错误（错误用 `error_fg_color`，普通信息用弱化文字色） |
| `allow_close` | `logic()` 收到托盘退出请求 | 不重置 | 为真时允许窗口真正关闭；否则有托盘时关闭请求被改写成隐藏 |
| `start_hidden` | `LexiCodeApp::new`（命令行 `--minimized` 且托盘创建成功） | 首帧 `logic()` 隐藏后置 `false` | 启动时静默驻留托盘 |
| `show_key` | 设置页「显示」复选框 | 同左 | 是否明文显示 API Key（仅 UI 草稿，不写盘） |
| `applied_pinned` / `applied_fixed_size` | 启动时取 `settings` 初值；`apply_window_prefs` 应用后同步 | — | 与 `settings` 对比，决定是否补发 `ViewportCommand` |
| `current_hotkey` / `hotkey_label` / `hotkey_error` | 启动时来自 `HotkeyStartup`；改键成功/失败时更新 | 改键成功时清 `hotkey_error` | 当前生效热键（`None` 表示未生效）；状态栏显示 `热键 {label}` 或 `热键 {label}（未生效）`；设置页显示「当前生效」与错误提示 |

`LookupAction` 与 `WordbookAction` 枚举用于在 egui 闭包内记录用户意图，闭包结束后统一处理，避免在 UI 闭包中同时可变借用 `self` 的多个字段；这是 UI 层的主要状态机组织方式。

### 4.4 共享数据归属

- **`Wordbook`（`rusqlite::Connection`）**：由 `LexiCodeApp` 独占持有，构造、查询、写入、列表刷新、导入导出、删除全部在 UI 线程执行。后台线程不持有 `Wordbook`，因此没有为 SQLite 连接加锁，也没有跨线程使用 `Connection`。代价是导入/导出大文件、删除等同步数据库操作会阻塞 UI 线程（当前数据规模下可接受）。
- **`Speaker`**：内部为 `Arc<SpeechHandle>`（`SpeechHandle { current: Mutex<Option<Child>> }`），可 `Clone` 且共享当前子进程；只在 UI 线程调用 `speak` / `stop`。`speak` 在持锁期间 `kill` + `wait` 旧子进程、用 `CREATE_NO_WINDOW` 启动新进程并保存 `Child`；锁中毒时返回「朗读进程状态被污染」。`stop()` 已接入 UI 的「停止朗读」按钮（A-续5）；最后一个 `Speaker` 释放（应用退出）时 `SpeechHandle::drop` 会 `kill` + `wait` 当前子进程。
- **`Settings`**：`Clone` 的普通结构体。`LexiCodeApp` 同时持有生效配置 `settings` 和设置页草稿 `draft`；`Settings::load()` 会把空白 `base_url`/`model` 回填默认值、把热键规范化（非法回退默认）。`save_settings` 会先修剪字段、补默认值、必要时切换热键（失败则中止保存），再把 `draft` 克隆给 `settings` 并用 `Settings::save()` 写盘；`Settings::save()` 写盘前用 `for_disk(env_api_key())` 生成副本，**等于当前 `DEEPSEEK_API_KEY` 的 `api_key` 会被清空**，用户手填的 Key 照常落盘（A-续6）。查询线程与连接测试线程各自获得 `self.settings.clone()` 快照，因此修改设置后必须保存（或点「保存并测试连接」）才会影响后续请求。`auto_save`、`thinking`、`pinned`、`fixed_size`、`hotkey` 随保存生效（`pinned` 顶栏按钮会立即写盘并同步 `draft`）。
- **`egui::Context`**：每个后台线程持有 `cc.egui_ctx.clone()` / `ctx.clone()`，仅用于 `request_repaint()`，不访问 UI 数据；托盘模块把 `egui::Context` 存在 `APP_CTX`（`OnceLock`）里，也只用于 `request_repaint()`。
- **`entries` / `filter`**：纯 UI 状态，只在 UI 线程修改，不共享。
- **热键管理器**：在 `main` 中创建并交给 `LexiCodeApp` 持有（`hotkey_manager: Option<GlobalHotKeyManager>`）；运行期改键在 UI 线程对同一 manager 执行 `unregister`/`register`；`main` 不再自己长期持有它。热键监听线程从 `global_hotkey` 的全局事件接收端读取事件（该线程与 manager 的创建线程不同，`global-hotkey` 0.11 支持跨线程接收事件）。`HotkeyStartup` 携带启动时的 manager、已注册 spec、显示 label 与错误。
- **`Tray` / `tray` 全局标志**：`Tray`（Windows 下仅一个 `HWND`）随 `LexiCodeApp` 留在 UI 线程；`SHOW_REQUESTED`/`QUIT_REQUESTED` 是模块级 `AtomicBool`，托盘窗口过程写、`logic()` 读；`APP_CTX` 是模块级 `OnceLock<egui::Context>`。这些是进程级单例（单实例由 `single_instance` 保证同一会话只一个进程，见 9.2 第 1 条）。

## 5. 数据层（SQLite、CSV、Anki、TXT）

### 5.1 SQLite schema

`Wordbook::from_conn` 每次打开数据库时执行以下 `execute_batch`（原文）：

```sql
CREATE TABLE IF NOT EXISTS words (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    term        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    explanation TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_words_updated ON words(updated_at DESC);
```

要点：

- `id`：`INTEGER PRIMARY KEY AUTOINCREMENT`，删除后不复用旧 id（SQLite AUTOINCREMENT 语义）。
- `term`：非空、唯一，且列排序规则为 `COLLATE NOCASE`，因此 `term = ?1` 的等值查询与唯一约束均按大小写不敏感比较（SQLite 的 `NOCASE` 仅折叠 ASCII 大小写）。
- `explanation`：非空默认空串；保存模型返回的 Markdown 原文。
- `created_at` / `updated_at`：`TEXT NOT NULL`，写入 `chrono::Local::now().format("%Y-%m-%d %H:%M:%S")`（本地时间，无时区信息）。
- 索引 `idx_words_updated ON words(updated_at DESC)` 服务 `list()` 的排序。
- 当前没有 schema 版本表、迁移逻辑、WAL 或显式事务；`CREATE ... IF NOT EXISTS` 仅保证首次可用。后续若修改 schema 需自行加迁移（见第 8 节）。

### 5.2 操作语义

| 方法 | SQL / 行为 | 说明 |
| --- | --- | --- |
| `open(path)` | `create_dir_all(parent)` 后 `Connection::open`，再执行 schema 初始化 | 目录不存在会自动创建；失败带上下文错误「无法创建目录 …」「无法打开生词本数据库 …」「初始化生词本数据表失败」。 |
| `open_in_memory()` | `Connection::open_in_memory` + 同样 schema | 用于测试；应用在磁盘库打开失败时也回退到它。 |
| `upsert(term, explanation)` | `INSERT ... VALUES (?1, ?2, ?3, ?3) ON CONFLICT(term) DO UPDATE SET explanation = excluded.explanation, updated_at = excluded.updated_at`，随后 `SELECT id FROM words WHERE term = ?1` 返回行 id | `term` 先 `trim`，为空报「词条不能为空」。插入时 `created_at` 与 `updated_at` 相同。冲突按 `term` 的 `NOCASE` 唯一约束触发：大小写不同的同一词条更新原行，**保留原 `term` 大小写与 `created_at`**，只替换 `explanation` 与 `updated_at`。 |
| `find(term)` | `SELECT id, term, explanation, created_at, updated_at FROM words WHERE term = ?1`，配合 `.optional()` | `term` 先 `trim`；借助列的 `NOCASE` 规则大小写不敏感命中；无结果返回 `Ok(None)`。 |
| `list()` | `SELECT ... FROM words ORDER BY updated_at DESC, id DESC` | 最近更新在前；时间戳相同则 id 大者在前。`updated_at` 字符串格式固定，字典序即时间序。 |
| `delete(id)` | `DELETE FROM words WHERE id = ?1` | 按主键删除。 |
| `delete_by_term(term)` | `DELETE FROM words WHERE term = ?1` | 返回受影响行数；`term` 先 `trim`；同样受 `NOCASE` 影响。 |
| `count()` | `SELECT COUNT(*) FROM words` | 当前 UI 未直接使用，主要供测试与后续功能。 |
| `export_csv(path)` | 写表头后按 `list()` 顺序写全部行，返回导出行数 | 详见 5.3。 |
| `import_csv(path)` | 逐条导入并 `upsert`，返回导入行数 | 仅第 1 行判表头；本程序导出的 4 列行只取 `fields[1]` 作解释；其余行把第 2 列起的非空字段用 `\n` 拼接。详见 5.3。 |
| `import_anki(path)` / `import_anki_str(text)` | 解析 tab 分隔文本并 `upsert`，返回导入行数 | 只跳过 6 种已知 Anki 元信息前缀，`#define`/`#include` 等其它 `#` 行按词条处理；`import_anki_str` 为 `pub`。详见 5.4。 |
| `export_anki(path)` | 写 Anki 头部后按 `list()` 顺序写全部行，返回导出行数 | 详见 5.4。 |
| `export_txt(path)` | 写 TXT 块格式（`=== 词条 ===` + 解释），返回导出行数 | 详见 5.5；不做时间戳保存；`term` 中的 `\t`/`\n`/`\r` 替换为空格。 |
| `import_txt(path)` / `import_txt_str(text)` | 自动识别块格式 / TSV 行格式 / 纯词表并 `upsert`，返回导入行数 | 详见 5.5；`import_txt_str` 为 `pub`；UTF-8（容忍 BOM）、CRLF 兼容；空词条跳过；重复词条覆盖。 |

### 5.3 CSV 格式

- 导出（`export_csv`，UTF-8 CSV，`csv` crate 负责转义）：
  - 表头固定为 `term,explanation,created_at,updated_at`；
  - 之后每条记录一行（解释中的换行由 CSV 引号包裹，仍是单个字段）；
  - 顺序为 `list()` 的 `updated_at DESC, id DESC`。
- 导入（`import_csv`，`wordbook.rs:147-180`）：
  - `ReaderBuilder::new().has_headers(false).flexible(true)`：不按表头跳过，允许各行字段数不同；
  - 每行字段先 `trim`；**第一列作为 `term`**，为空则跳过；
  - **表头只认第一行**：仅当 `line == 0` 且首列（忽略 ASCII 大小写）为 `term`、`word`、`单词` 或 `词条` 时跳过（`is_header_row`，`wordbook.rs:300-307`）；后面数据行中即使首列是 `word`/`term` 也照常导入；
  - **本程序导出的 4 列行**：若一行至少 4 列且第 3、4 列都能按 `%Y-%m-%d %H:%M:%S` 解析为时间戳（`is_own_export_row` / `is_timestamp`，`wordbook.rs:309-315`），说明它是本程序 `export_csv` 的输出，**只取 `fields[1]` 作为解释**，不把 `created_at`/`updated_at` 拼进去，因此导出再导入解释保持原样；
  - **其它行**（如 `word,meaning` 两列列表或手动整理的多列 CSV）：把第 2 列起的非空字段用换行 `\n` 拼接成 `explanation`；
  - 每行调用 `upsert`，已存在词条会被更新（后出现的行覆盖先出现的）；返回成功导入的行数（跳过的不计）。
  - 已知边界：外部 CSV 若恰好 4 列且后两列长得像时间戳，会被误判为本程序导出、丢弃后两列；非本程序导出但含 4 列及以上的行会把所有后续列拼进解释；导入无事务，中途失败时已导入的行保留（见 9.2 第 8 条）。

### 5.4 Anki 文本格式

- 导出（`export_anki`，Anki「纯文本笔记」风格，`wordbook.rs:216-231`）：
  - 固定头部三行：
    ```text
    #separator:tab
    #html:true
    #columns:Word	Explanation
    ```
    其中 `#columns` 行里 `Word` 与 `Explanation` 之间是一个制表符（`\t`）。
  - 每条记录：`{term}\t{explanation}`；`term` 中的 `\t`/`\n`/`\r` 替换为空格（A-续7，`wordbook.rs:227`），解释里的制表符替换为空格、换行 `\n` 替换为 `<br>`；其余内容不转义。
- 导入（`import_anki` / `import_anki_str`）：
  - 逐行处理；`trim()` 后为空的行跳过；
  - **只跳过已知的 Anki 元信息行**：`is_anki_header`（`wordbook.rs:318-330`）把行 `trim_start()` 并转小写后，若以 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 开头则跳过；`#define`、`#include` 等其它 `#` 词条照常导入；
  - 每行用 `splitn(2, '\t')` 拆成 `term` 与解释两部分；`term` 去首尾空白后为空则跳过；
  - 解释中的 `<br>`、`<br/>`、`<br />` 替换为换行 `\n`，再 `trim`；
  - 每行 `upsert`，返回导入行数。
  - 已知边界：解释中的字面 `<br>` 会被当成换行；其它 HTML 标签不解析；普通注释 `# note` 也会被当作词条导入（见 9.2 第 9 条）。

### 5.5 TXT 格式（D-续4，2026-12-19 23:48 加入）

面向「可读、可手改、能重新导入」的生词本纯文本格式，自动识别三种内容（按文件内容判断，不靠扩展名）：

- **统一预处理**：`import_txt_str` 先去掉开头的 UTF-8 BOM（`\u{feff}`），按 `lines()` 切行并去掉行尾 `\r`。若**至少有一行** `trim` 后匹配块标记 `^=== .+ ===$`（`txt_block_term`，`wordbook.rs:332-339`：`trim` 后以 `=== ` 开头、` ===` 结尾，中间 `trim` 后非空）→ 按**块格式**解析；否则按**行格式**解析（`parse_txt_rows`，`wordbook.rs:346-356`）。
- **块格式（本程序导出的 TXT，可往返）**（`parse_txt_blocks` / `join_txt_block_body`，`wordbook.rs:358-390`）：
  - `=== 词条 ===` 单独一行开始一个词条；第一个块之前的行忽略（文件头注释）；之后直到下一个块标记或文件末尾的所有行都是解释；
  - 解释首尾空行忽略、内部空行保留；每行若以 `\` 开头则去掉一个 `\`（`join_txt_block_body`，用于还原导出时对 `\` 开头行与 `=== ... ===` 样行的转义）；
  - 每块 `upsert`，`term` 为 `===` 中间 trim 后的文本。
- **TSV 行格式**（兼容用户桌面 `wordbook.txt` 的 `词条\t\t释义`）（`parse_txt_lines`，`wordbook.rs:392-412`）：
  - 每行 `trim` 后为空或行首为 `# `（`#` 后跟空格，`is_txt_comment`，`wordbook.rs:342-344`）则跳过；`#define`、`#include` 这类无空格的 `#` 词条照常保留；
  - 用 `split_once('\t')`：左边 `trim` 为词条；右边先 `trim_start_matches('\t')` 再去首尾空白作为解释（保留解释内部的 `\t` 与空格）；没有 `\t` 的行整行作为词条、解释为空；空词条跳过；
  - 例：`remove\t\t移除  动词: 删除; …` → 词条 `remove`、解释 `移除  动词: 删除; …`；`getUserById\t根据 ID 查询用户` → 词条 `getUserById`、解释 `根据 ID 查询用户`。
- **纯词表**：没有块标记也没有 `\t` 时，每行 `trim` 后作为词条、解释为空字符串；空行与 `# ` 注释跳过。混合文件按行格式处理：有 tab 的行按 TSV 拆，没有 tab 的行整行当词条。
- **导出**（`export_txt`，`wordbook.rs:238-266`）：
  - 文件头两行固定为：
    ```text
    # LexiCode 生词本 TXT v1
    # 格式：每个词条以「=== 词条 ===」开头，其后到下一个标记之前是解释（Markdown），可直接编辑后再导入。
    ```
  - 顺序同 `list()`（`updated_at DESC, id DESC`）；每个词条：`=== {term} ===` 一行，下面紧跟解释原文（`trim` 后；内部行保留；空解释则没有正文行），词条之间空一行；
  - `term` 中的 `\t`/`\n`/`\r` 替换为空格（`wordbook.rs:249`）；解释里若某行以 `\` 开头或 `trim` 后匹配块标记，则行首加一个 `\`（`wordbook.rs:255-260`）；行尾 LF、UTF-8 无 BOM；返回条数。
  - TXT 不保存 `created_at`/`updated_at`；重新导入会刷新 `updated_at`。
- 已知边界：整份文件只要出现一行块标记就按块格式解析，若 TSV/纯词表文件里恰好有匹配 `^=== .+ ===$` 的解释行，会被误判为块格式（之前的内容被忽略）；块格式首尾空行被裁剪；外部块格式中以 `\` 开头的行会丢失一个 `\`；仅识别精确的 `# ` 注释（`#` 单独一行或 `#\t` 不算）；导入无事务（见 9.2 第 9 条）。

### 5.6 存储位置与降级

- 数据库路径：`settings::wordbook_path()` → `app_data_dir().join("wordbook.db")`。
- 默认 Windows 位置：`%APPDATA%\LexiCode\wordbook.db`；回退规则见 6.3。
- 打开失败（权限、磁盘、路径异常等）时，`LexiCodeApp::new` 捕获错误并回退内存库，状态栏提示「无法打开生词本（{path}），本次会话使用临时内存库：{e}」。内存库功能可用，但退出即丢失。
- 托盘/隐藏/自启不改变数据路径；`settings.json` 与 `wordbook.db` 仍固定在 `app_data_dir()` 下（数据目录可改 D-续1 尚未实现，见第 8 节）。

## 6. 启动与配置

### 6.1 启动流程

1. `main` 开头单实例检查：`single_instance::acquire()`；`Ok(Some(guard))` 把 guard 活到 `main` 结束；`Ok(None)` → `activate_existing()` → `return Ok(())`（不读设置/不建窗口/不注册热键/不建托盘）；`Err(e)` 打印后继续启动。
2. `main`：`Settings::load()`；识别 `--minimized`；解析热键（`normalize_hotkey(...).unwrap_or_default()`）；创建 `GlobalHotKeyManager`（失败记 `None`，不退出）；尝试注册热键（失败把中文错误放进 `HotkeyStartup.error`，不退出）；组装 `HotkeyStartup`。
3. `eframe::run_native` 用 `ViewportBuilder` 设置尺寸/最小值/标题/图标/初始置顶/固定大小/可见性（`with_visible(!start_hidden)`），创建 `LexiCodeApp`。
4. `LexiCodeApp::new`：加载设置、打开数据库（失败回退内存库）、初始化状态栏（数据库错误优先，其次热键错误）、建立 channel、创建托盘（失败则 `tray = None` 且忽略 `--minimized`）、无条件启动热键监听线程、初始化 `applied_pinned` / `applied_fixed_size` 与热键状态、`ensure_entries()`。
5. 首帧 `logic()`：若 `start_hidden` 为真，`hide_to_tray(ctx)` 隐藏到托盘（`Visible(false)` + `EmptyWorkingSet`），之后窗口只驻留托盘。
6. 窗口默认显示查词页签；状态栏显示启动阶段产生的错误（数据库回退、热键初始化/注册失败等）；若数据库回退与热键失败同时发生，只显示数据库错误（`app.rs:166-170` 仅在 `status.text` 为空时写入热键提示）；状态栏右侧显示当前热键（未生效时带「（未生效）」）。

### 6.2 `settings.json` 字段与默认值

文件位置：`%APPDATA%\LexiCode\settings.json`（`settings::settings_path()`，由 `app_data_dir()` 决定）。`Settings` 结构体带 `#[serde(default)]`，缺失字段按 `Default` 补齐：

| 字段 | 默认值 | 设置页控件 | 说明 |
| --- | --- | --- | --- |
| `api_key` | `""` | 单行输入框，默认掩码；「显示」复选框可切换明文 | 保存时 `trim`；请求中以 `Authorization: Bearer <api_key>` 发送。仅保存在本机 `settings.json`。兜底来的环境变量 Key 在保存时被清空（见 4.4、9.2 第 13 条）。 |
| `base_url` | `https://api.deepseek.com`（`DEFAULT_BASE_URL`） | 单行输入框 | 保存时 `trim`，为空则回填默认值；请求地址由 `endpoint()` 拼接。 |
| `model` | `deepseek-flash`（`DEFAULT_MODEL`） | 单行输入框 | 保存时 `trim`，为空则回填默认值；请求体 `"model"` 使用 `settings.model.trim()`。 |
| `max_tokens` | `1200` | Slider，范围 `200..=4000` | 请求体 `"max_tokens"`；`ping()` 固定用 1，不受此值影响。 |
| `temperature` | `0.2` | Slider，范围 `0.0..=1.5`，两位小数 | 请求体 `"temperature"`。 |
| `auto_save` | `false` | 复选框「解释成功后自动保存」 | 为真时，每次 LLM 解释成功后在 UI 线程 `upsert` 入库。 |
| `thinking` | `false`（关闭） | 复选框「开启深度思考」+ 灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」 | 仅 DeepSeek 官方接口的请求体附加 `"thinking": {"type": "enabled" 或 "disabled"}`（本字段为真时 `enabled`，否则 `disabled`）；非官方端点不发送该字段，开关不生效。`ping` 同样遵循。开启后模型耗时/token 消耗可能明显增加，仍受 120 秒超时与 `max_tokens` 限制。 |
| `pinned` | `false` | 顶栏「置顶 / 已置顶」按钮 + 设置页「窗口」行复选框「置顶窗口（始终显示在最前）」 | 顶栏按钮切换后立即写盘并同步 `draft`；设置页保存也生效。启动时由 `main` 写入 `ViewportBuilder::with_window_level`，运行期由 `apply_window_prefs` 发 `WindowLevel` 指令 + `sync_window_frame` 兜底。 |
| `fixed_size` | `false` | 设置页「窗口」行复选框「固定窗口大小（不可拖动边框）」 | 启动时 `with_resizable(!fixed_size)` / `with_maximize_button(!fixed_size)`；运行期 `apply_window_prefs` 发 `Resizable(false)` + `EnableButtons { maximize: false }`，再每帧 `sync_window_frame` 改 Win32 样式位兜底。 |
| `hotkey` | `"Ctrl+Alt+D"`（`hotkey::DEFAULT_HOTKEY`） | 设置页「数据与热键」输入框 + 「应用」按钮 + 「当前生效：X」 | `load()` 规范化，非法/空回退默认；「应用」校验 → 切换 → 成功才写盘；失败保留旧键并报错；「保存设置」时若输入框有未应用的合法改动会顺手应用，失败则整个设置不保存。仅支持修饰键 + A–Z/0–9/F1–F12。 |
| `start_with_windows` | `false` | 设置页「启动」行复选框「开机自动启动（静默到托盘）」 | 保存设置成功后调用 `autostart::sync` 写/删 `HKCU\...\Run` 的 `LexiCode` 值（`"<exe>" --minimized`）；失败只在状态栏追加提示。配合 `main` 的 `--minimized` 与托盘隐藏启动。 |

`settings.json` 完整示例（字段顺序与 `Settings` 定义一致，由 `Settings::save()` 以 `serde_json::to_string_pretty` 写出）：

```json
{
  "api_key": "",
  "base_url": "https://api.deepseek.com",
  "model": "deepseek-flash",
  "max_tokens": 1200,
  "temperature": 0.2,
  "auto_save": false,
  "thinking": false,
  "pinned": false,
  "fixed_size": false,
  "hotkey": "Ctrl+Alt+D",
  "start_with_windows": false
}
```

其中 `api_key` 仅为占位空串，不要提交真实 Key；缺失字段按 `Default` 补齐，未知字段在反序列化时被忽略（见 `tests/settings_integration.rs`）。

- `Settings::load()`（`settings.rs:51-80`）：读取并解析 `settings_path()`；读取或解析失败则用 `Settings::default()`。解析成功后：把空白 `base_url`/`model` 回填默认值（`60-65`）；`normalize_hotkey` 成功则写回规范显示文本、失败回退 `DEFAULT_HOTKEY`（`69-72`）；若 `api_key.trim()` 为空，尝试读取 `DEEPSEEK_API_KEY`（`env_api_key()`，trim + 滤空），非空则填入内存中的 `settings.api_key`（`74-78`）。`base_url`、`model` 没有环境变量兜底。
- `Settings::save()`（`settings.rs:82-90`）：`create_dir_all(parent)` 后，写盘内容为 `self.for_disk(env_api_key().as_deref())` 的 pretty JSON；`for_disk`（`96-105`）只在 `api_key.trim()` 等于当前环境变量值（且环境变量非空）时清空该 Key，其它字段原样保留。
- 设置页环境变量提示：当 `settings.api_key` 等于当前 `DEEPSEEK_API_KEY` 时，设置页显示「当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。」（这是 A-续6 的 UI 提示）。
- `endpoint()`（`settings.rs:111-118`）：对 `base_url` 做 `trim().trim_end_matches('/')`；若结果以 `/chat/completions` 结尾则原样使用，否则追加 `/chat/completions`。所以既支持填 `https://api.deepseek.com`，也支持填完整 endpoint（含或不含末尾 `/`）。
- 设置页按钮：
  - 「保存设置」：`save_settings()`；会修剪/补默认值、必要时应用热键改动、写盘并同步开机自启；
  - 「恢复默认」：把 `draft` 重置为 `Settings::default()`，只改草稿，不自动保存；
  - 「保存并测试连接」：先 `save_settings()`（若热键非法/切换失败则不保存），再 `test_connection(ctx)` 启动线程调用 `llm::ping(&settings)`；
  - 设置页「数据与热键」区显示当前热键、`settings.json` 路径与 `wordbook.db` 路径、环境变量 Key 提示。
- 设置页表单依次为：API Key（含「显示」复选框与来源提示）、Base URL、模型、max_tokens Slider、temperature Slider、自动加入生词本复选框、思考模式（复选框「开启深度思考」+ 灰色提示）、「窗口」行（置顶、固定大小两个复选框）、「启动」行（开机自动启动复选框）及热键/路径/说明；`draft.thinking`、`pinned`、`fixed_size`、`hotkey`、`start_with_windows` 随 `save_settings` 写入。
- 顶栏「置顶 / 已置顶」按钮：`toggle_pinned` 立即切换 `settings.pinned` 与 `draft.pinned` 并调用 `Settings::save()`；保存成功给出「已置顶窗口：始终显示在其他窗口之上」/「已取消置顶」。
- 切到设置页签时会把 `draft` 重置为当前 `settings` 的克隆；未保存的草稿在切换页签后可能丢失。
- 兼容性：旧 `settings.json` 缺 `thinking`/`pinned`/`fixed_size`/`hotkey`/`start_with_windows` 均走默认值（`tests/settings_integration.rs` 与 `tests/regression_integration.rs` 覆盖）；手改配置删空 `base_url`/`model` 或写非法热键会在 `load()` 时回退，不会导致 `endpoint()` 拼出相对地址或启动失败。

### 6.3 数据路径回退逻辑

`app_data_dir()` 按以下顺序选择目录（`settings.rs:129-137`）：

1. 环境变量 `APPDATA` 存在 → `%APPDATA%\LexiCode`（Windows 常规路径）；
2. 否则取 `USERPROFILE`，不存在再取 `HOME` → `<home>/.lexicode`；
3. 都不存在 → 当前工作目录下的 `./.lexicode`。

`settings.json` 与 `wordbook.db` 都放在该目录下。数据目录可配置（`Settings.data_dir` / `LEXICODE_DATA_DIR`，D-续1）**尚未实现**（见第 8 节）。

### 6.4 连接测试

- 按钮「保存并测试连接」先保存设置，再启动线程执行 `llm::ping(&settings)`：校验 API Key 与模型名后，向 `endpoint()` 发送 `messages = [{"role": "user", "content": "ping"}]`、`max_tokens = 1` 的请求。请求体经同一个 `build_payload` 构造：DeepSeek 官方接口下 `ping` 同样会带 `thinking`（默认 `{"type": "disabled"}`；若 `settings.thinking == true` 则为 `"enabled"`），非官方端点不带；返回 400/422 且响应体提到 `thinking` 时同样会去字段重试一次。因此 `ping` 并不绕过思考开关，开启思考后连接测试也可能变慢。
- `ping` 只检查 HTTP 成功与响应为合法 JSON，不检查 `choices` 内容；成功提示「连接成功：API Key、Base URL 与模型都可用」，失败提示「连接失败：{e}」。
- 测试线程由 `testing` 标志防重入；测试期间按钮禁用并显示「测试中…」。

## 7. UI 与简易 Markdown 渲染

### 7.1 三页签与托盘交互

- **顶栏**：标题「LexiCode」、副标题「AI 编程词典」；右侧为「置顶 / 已置顶」按钮、分隔线、「设置 / 生词本 / 查词」页签（从右往左排布）；点「设置」时同时把 `draft` 重置为 `settings` 克隆，点「生词本」时 `ensure_entries()`。
- **查词**（默认）：输入框（提示「输入单词或代码标识符，例如 getUserById」）+「解释 / 查询中…」按钮；当 `split_identifier(&input)` 多于 1 段时显示「拆分」标签与各段 chip；操作按钮「朗读」「停止朗读」「加入生词本」「重新解释」「复制解释」「从剪贴板取词」；`pending` 时显示 spinner；下方可滚动区域渲染解释或使用说明（说明里显示当前热键 `self.hotkey_label` 与「默认使用 DeepSeek，第一次使用请先到「设置」填 API Key。」）。
- **生词本**：搜索框（仅按 `term` 做大小写不敏感子串过滤，不搜索解释内容）、条数「共 N 条」、导入/导出按钮；列表按 `list()` 顺序显示每条词条的 `term`、`updated_at`、解释预览（`preview`，最多 90 字符）以及「查看」「朗读」「删除」按钮；空库/无匹配有对应提示。按钮排（`app.rs:810-832`）为「导入 CSV」「导入 Anki」「导入 TXT」「导出 CSV」「导出 Anki」「导出 TXT」「停止朗读」；导入/导出通过 `rfd::FileDialog` 选择文件：CSV 导入过滤器为 `csv`（已修正为只认 `.csv`，`.txt` 走 TXT 导入），Anki 为 `txt`/`tsv`，TXT 导入为 `txt`/`tsv`；导出默认文件名分别为 `lexicode-wordbook.csv`、`lexicode-anki.txt`、`lexicode-wordbook.txt`。状态文案：「已从 TXT 导入 {n} 条」「已导出 {n} 条到 TXT」等。
- **设置**：见 6.2；含「模型/思考」「窗口」「启动」「数据与热键」等行，按钮「保存设置」「恢复默认」「保存并测试连接」。
- **底部状态栏**：左侧状态信息（错误用红色，普通信息用弱化文字色）；右侧显示「热键 {hotkey_label}」，未生效时为「热键 {hotkey_label}（未生效）」。
- **托盘**：托盘图标单击/双击恢复主窗口；右键菜单「打开 LexiCode」「退出」；关闭按钮在有托盘时改为隐藏到托盘（`EmptyWorkingSet` 降内存）；托盘「退出」才真正退出。`--minimized` 启动时只驻留托盘（托盘创建失败则正常显示窗口）。托盘图标丢失后能否重建见 9.2 第 2/15 条。

### 7.2 `render_markdown` 支持范围

`app.rs` 没有引入 Markdown 解析库，而是按行手写简易渲染器。当前支持：

| 语法 | 行为 |
| --- | --- |
| 空行 | 插入 4 px 间距。 |
| 标题：行首（`trim` 后）为 `### `、`## ` 或 `# ` | 去掉前缀；按 `### ` → `## ` → `# ` 顺序匹配；渲染为 15 px、加粗、`hyperlink_color` 颜色的文本；标题前加 6 px 间距、后加 1 px。**各级标题样式相同**，仅文字不同。 |
| 列表项：行首为 `- `、`* ` 或 `• ` | 渲染为强化的「•」前缀 + 行内内容，使用 `horizontal_wrapped` 自动换行。不支持嵌套层级。 |
| 行内 `**粗体**` | `**` 作为切换开关，成对之间的文本加粗。 |
| 行内 `` `代码` `` | 反引号作为切换开关，成对之间的文本使用等宽字体并加 `extreme_bg_color` 背景。 |
| 行内优先级 | 处于代码段内时不再识别 `**`（所以 `` `**不是粗体**` `` 会原样显示 `**`）；反引号本身总是切换代码状态。 |
| 未配对的 `**` 或反引号 | 标记本身被消耗（不显示），其后的文本按当前状态渲染；没有转义语法。 |

当前**不支持**（会按普通文本渲染或产生非预期显示，修改 Prompt 时应避免依赖）：

- 表格（`| a | b |`）；
- 围栏代码块（三个反引号；会被当作行内代码开关并丢失反引号）、缩进代码块；
- 链接 `[text](url)` 与图片（不会变成可点击链接/图片）；
- 有序列表 `1. `、任务列表、引用 `> `、分割线 `---`、删除线、斜体（单 `*` 行首加空格会被当列表，行内 `*italic*` 原样显示）；
- 4 级及以上标题（`#### ` 不匹配任何标题前缀，按普通行显示）；
- 嵌套列表、HTML 标签（除文字外不解析）；
- 行内多空格/连续换行不会合并（每行独立渲染）。

因此 `SYSTEM_PROMPT` 要求模型只输出 `###` 标题、`- ` 列表、行内反引号代码与少量文本，是与该渲染器配套的设计约束；`docs/PROMPT.md` 有修改 Prompt 时的兼容性清单。

### 7.3 生词本预览 `preview`

`preview(text)` 用于生词本卡片摘要：逐行 `trim`，去掉行首 `#` 再 `trim`（所以 Markdown 标题标记会被去掉、标题文字保留），跳过空行，用空格拼接；累计到 90 字符即停止，最终取前 90 字符，超出则追加「…」。例：`### 一句话\ngetUserById 用来按 id 取用户\n` → `一句话 getUserById 用来按 id 取用户`（`app.rs` 测试覆盖）。

## 8. 后续扩展点

下表同时列出后续扩展点与已落地的工程化项；未实现者特别标注「未实现」，已落地项注明当前状态与实测边界：

| 扩展点 | 当前状态 | 后续可能的改动位置 |
| --- | --- | --- |
| UI Automation 取词 | **未实现**。当前仍只有「模拟 Ctrl+C + 读剪贴板」（`capture.rs`）；无 `TextPattern`、无焦点元素读取、无 UIA 回退。B8 调研文档：`docs/uia-research.md`。其 P1 加固中已落地：等修饰键松开、取到选区后恢复原剪贴板（纯文本）、区分「选区/旧剪贴板」并在状态栏说明、失败文案；仍保留：终端误中断、自窗口/管理员窗口 UIPI、无选区时仍沿用旧剪贴板（现为显式说明而非拒绝）。P2 再引入 UIA-first：UIA TextPattern 取选区 → 失败回退模拟 Ctrl+C（仅接受剪贴板序列变化）→ 再失败转显式「从剪贴板取词」或手动输入；需新增 COM/`Win32_UI_Accessibility` 依赖或封装 crate 并做真机矩阵。引用以 `docs/uia-research.md` 为准。 | 新增 UIA 取词模块（独立 MTA 线程）；`capture::copy_selection` 作为兜底；热键线程改为按「UIA → Ctrl+C → 显式剪贴板」顺序取词；P1 剩余项可先在现有 `capture.rs`/`app.rs` 实现。 |
| 热键可配置 | **已实现（C-续3，2026-12-19 23:17）**。`Settings.hotkey`（默认 `Ctrl+Alt+D`）+ `src/hotkey.rs` 纯函数 + 设置页输入框/「应用」/当前生效提示 + 状态栏动态展示；支持修饰键 + A–Z/0–9/F1–F12，至少一个修饰键；运行期改键先注销旧键再注册新键，失败回滚旧键并报错、不写盘；旧 JSON 缺字段走默认；热键监听线程无条件启动。**未实现**：按键录制按钮（P1 增强）、更多主键（Space/Tab/Enter/Esc/方向键）。 | 录制按钮可复用 `ctx.input` 事件；扩展 `KEYS` 表与 `normalize_hotkey` 校验；改键流程集中在 `app.rs` 的 `try_switch_hotkey`/`switch_hotkey`/`apply_hotkey`。 |
| 热键冲突处理 / 单实例 | **单实例已实现（C-续4 部分，lead 2026-12-20 00:15–00:16）；热键冲突提示卡/重试/白名单未实现**。单实例：`src/single_instance.rs`（命名互斥量 `Local\LexiCode.SingleInstance` + `CreateMutexW`；第二实例不建窗口，`activate_existing()` 最多约 5 秒，优先给旧实例托盘窗口 Post `WM_APP+2`、兜底按标题 `LexiCode` 恢复并置前，随后 exit 0）；`tray.rs` 增加 `TRAY_WINDOW_CLASS` / `SHOW_REQUEST_MESSAGE` 与 `tray_wnd_proc` 分支；`Cargo.toml` 增加 `Win32_Security`；真机双开/托盘/最小化/`--minimized` 均通过（见 9.1）。**仍待做**：启动注册失败只把中文错误放状态栏/设置页，可手动换键；无「重试注册」提示卡、无冲突白名单/关闭第三方进程。 | 提示卡：`main`/`app` 的 `HotkeyStartup.error` 驱动 UI；白名单：`Settings.conflict_processes` + ToolHelp 进程枚举 + 确认后才 `TerminateProcess`（默认空，不自动杀进程）；单实例激活细节在 `single_instance::activate_existing`（按窗口类/标题查找、`PostMessageW`），若窗口标题/类名改动需同步。 |
| 流式输出 | **未实现**。`llm::request` 请求体固定 `"stream": false`，使用 `reqwest::blocking` 等待完整 JSON；UI 只显示 spinner，不支持逐段渲染或中途取消。 | 改为流式 HTTP + SSE 解析；UI 增量更新 `result`；`request`/`explain` 接口调整。 |
| 深度思考（`thinking`） | **已实现（0.1，2026-12-19 21:15–21:16）**。`Settings.thinking`（默认 `false`）+ 设置页「思考模式」复选框；`sends_thinking_flag` 判定为 DeepSeek 官方接口时，`build_payload` 才附加 `thinking: {"type": "enabled" 或 "disabled"}`，非官方端点不发送；官方接口返回 400/422 且响应体小写含 `thinking` 时自动去字段重试一次；`ping` 同样遵循（默认带 `disabled`）。无流式输出，开启后耗时/token 消耗可能明显增加且仍受 120 秒超时限制；A3 已确认设置页可见，但开启后的真实耗时/返回形态无专项记录。 | 扩展 `sends_thinking_flag` 以覆盖其它支持该字段的端点；若要展示推理过程需解析额外响应字段（当前只读 `choices[0].message.content`）。 |
| 回答档位（简洁/详解）/ usage / max_tokens 调整 | **未实现（C-续5）**。当前 `SYSTEM_PROMPT` 固定六段（约 553 字符），`max_tokens` 默认 1200，响应 `usage` 被忽略，无 `Explanation` 结构或 `lookups` 统计表。设计见 `docs/roadmap-v0.2.md` §2.5。 | `src/llm.rs`（提示词、`build_payload`、响应解析、`PROMPT_VERSION`）、`src/settings.rs`（`answer_style`、默认 `max_tokens=800`）、`src/wordbook.rs`/新 `cache.rs`（`lookups` 表）、`src/app.rs`（档位切换与 token 展示）。 |
| 查询缓存（生词本之外） | **未实现（C-续6）**。当前只有生词本命中路径（`find` 且解释非空即直接展示）；无 `lookup_cache`/`lookups` 表、无缓存命中统计、无「清除查询缓存」。设计见 `docs/roadmap-v0.2.md` §2.6。 | 新表 + `wordbook`/`cache` 查询；`start_lookup` 在读生词本后增加缓存读取；`force` 跳过读但成功后可覆盖写；缓存 key 含 `style`/`model`/`prompt_version`；`length` 截断结果不写缓存。 |
| 托盘图标 / 关闭到托盘 / 开机自启 | **已实现（2026-12-19 23:50–23:57，lead）**。`src/tray.rs`（Win32 隐藏窗口 + `Shell_NotifyIconW`；左键/双击显示，右键菜单「打开 LexiCode / 退出」；关闭按钮改为隐藏到托盘并 `EmptyWorkingSet`；托盘「退出」真正退出）；`src/autostart.rs`（HKCU Run 写 `"<exe>" --minimized`，`is_enabled`/`enable`/`disable`/`sync`）；`Settings.start_with_windows`；`main` 识别 `--minimized` 并 `with_visible(!start_hidden)`；`app` 的 `logic()` 处理托盘请求/关闭拦截/首次隐藏；无托盘时关闭即退出且忽略 `--minimized`。**未实现/缺口**：（任务栏重建消息 `WM_TASKBARCREATED` 尚未实现，Explorer 重启后托盘图标不自动恢复，见 9.2 第 2/15 条）、托盘菜单「置顶」开关、关闭行为设置项（目前有托盘就固定隐藏）、开机自启的注册表真实写入仅靠保存设置时 `sync`（未在启动时校验/修复）。单实例激活旧窗口复用本模块的 `SHOW_REQUEST_MESSAGE`/`TRAY_WINDOW_CLASS`（见 9.2 第 1 条）。 | 托盘：在 `tray_wnd_proc` 处理 `RegisterWindowMessageW("TaskbarCreated")` 并 `NIM_ADD` 重建；自启：设置页/启动时调用 `is_enabled` 核对；关闭行为可加设置字段。 |
| 安装包 / 图标 / 桌面快捷方式 | **图标已实现；安装包未实现**。`assets/make_icon.py`（Pillow 生成 1024 母版：蓝紫→天蓝渐变圆角方块 + 白色「A 文」）→ `assets/lexicode.ico`（16–256 多尺寸）、`assets/lexicode-256.png`、`assets/icon-64.rgba`；`build.rs` 调 `rc.exe` 把图标 + VERSIONINFO 嵌进 EXE；`main` 用 `.with_icon(IconData)` 作为窗口图标；托盘 `LoadIconW` 用资源 ID 1；桌面快捷方式 `LexiCode.lnk` 已由 lead 创建并指向 `target\release\lexicode.exe`，快捷方式图标已改指向稳定路径 `%LOCALAPPDATA%\LexiCode\lexicode.ico`（`lexicode.ico` 69,883 B；lead 00:03 补充；记录见 `docs/roadmap-v0.2.md` §7）。**未实现**：MSI/NSIS 安装器、自动更新、签名。 | 安装器配置（C-续8）；`Cargo.toml` 版本与 `CHANGELOG`；`build.rs` 的 `rc.exe` 定位在非 MSVC/缺 SDK 时只给 warning、不嵌图标。 |
| CI 与 Release 工作流 | **已落地，未在 GitHub runner 实跑**。`.github/workflows/ci.yml`：`windows-latest` 上依次 fmt → clippy `-D warnings` → test → build，使用 `--locked` 与 `Swatinem/rust-cache`；`.github/workflows/release.yml`：`v*` tag 触发，zip 含 exe/LICENSE/README 与 `.sha256`，打包脚本本地实测通过。本机 `cargo build --release` 通过（exe 约 11.8 MB；具体字节数随构建变化，构建/真机验证由 lead 并行进行）。**尚无 GitHub Release 发布包，runner 结果待首次 push/PR 与 tag 验证**。 | 首次 push 后观察 runner；发 tag 前核对版本号与 README/文档；C-续8 发布准备（版本号 0.2.0、CHANGELOG、Release）。 |
| 集成测试 | **已落地**。`src/lib.rs` 已拆出并导出 11 个模块；`tests/` 现有 5 个正式测试文件、40 个集成用例（`term_integration.rs` 10、`wordbook_integration.rs` 12、`settings_integration.rs` 6、`regression_integration.rs` 6、`txt_integration.rs` 6），通过 `lexicode` 库公开接口调用；2026-12-20 00:16 实测 `cargo test --locked` 92 passed（52 单元 + 40 集成；新增 `single_instance` 1 个 Windows-only 单测）。部分辅助函数（`build_user_prompt`、`clean_captured`、`render_markdown`、`preview`、`inline_segments`、`build_payload`、`sends_thinking_flag`、`parse_txt_*` 等）仍是模块私有，由模块内单元测试覆盖；集成测试只测公开契约。`tests/tmp_txt_real.rs` 为临时真机验证文件（1 例，读用户桌面 `wordbook.txt`），始终**不应计入/提交**；00:09 复核已不在 `tests/`（见 9.1）。 | 新增行为优先加到 `tests/*.rs`（只新增测试文件，不改 `src`）；若需覆盖私有纯函数，需由 Codex 调整可见性或走单元测试。 |
| schema 迁移 | **未实现**。仅 `CREATE TABLE/INDEX IF NOT EXISTS`，无版本号与迁移；TXT/CSV/Anki 均无事务。 | `Wordbook::from_conn` 增加迁移步骤；导入导出加事务。 |
| 数据目录可修改（D-续1） | **未实现**。`app_data_dir()` 仍按 `APPDATA` → `USERPROFILE`/`HOME/.lexicode` → `./.lexicode` 固定计算；无 `Settings.data_dir`、`LEXICODE_DATA_DIR`、迁移/备份逻辑。设计见 `docs/roadmap-v0.2.md` §6.1。 | `settings`（`data_dir`、`resolve_data_dir`、路径函数签名调整）、`app`（重开 DB/迁移 UI）、文档与测试。 |
| 解释语言 / 界面 i18n（D-续2 / D-续3） | **未实现**。Prompt 仍固定简体中文；设置页/错误/界面文案全为中文硬编码；无 `explain_language` / `ui_language` / `src/i18n.rs`。设计见 `docs/roadmap-v0.2.md` §6.2。 | `llm`（语言参数、`PROMPT_VERSION`/缓存 key）、`settings`、`app`、新 `i18n.rs`。 |
| UI 美化 / 主题（C-续1） | **未实现**。`configure_style` 仅设置 `item_spacing`、`button_padding` 与圆角 6；无 `Settings.theme`、`src/theme.rs`、卡片/分段页签/配色体系。设计见 `docs/roadmap-v0.2.md` §2.1。 | `app.rs` 三页签/顶栏/状态栏、`settings.rs`（`theme`）、新 `theme.rs`。 |
| 音频缓存 / Edge TTS（C-续7） | **未实现**。仍每次 `PowerShell + System.Speech`，无 WAV/MP3 缓存、无 `tts_engine`/`tts_voice`/`tts_rate`/`tts_cache` 设置、无 Edge TTS 与自动回退；`Speaker::stop` 已接 UI（A-续5）。设计见 `docs/roadmap-v0.2.md` §2.7。 | `tts.rs`（WAV 缓存、`PlaySoundW`/`mciSendStringW`、Edge 引擎）、`settings.rs`、`app.rs`（朗读分区 UI）、`Cargo.toml`（如需 WAV/HTTP 依赖）。 |
| 托盘常驻 / 开机自启 | **已实现（见上方「托盘图标 / 关闭到托盘 / 开机自启」行）**；UI Automation 取词仍**未实现**。 | 见上。 |

## 9. 待同步与已知问题

### 9.1 当前状态、实测与待同步事项

- **A1/A2/A3/A4 已通过（至 2026-12-20 00:18 `AGENTS.md`）**：A3 真机冒烟通过——设置页「思考模式」可见；「保存并测试连接」返回「连接成功：API Key、Base URL 与模型都可用」；朗读子进程存在且 `MainWindowHandle=0`（不闪控制台），退出后无残留 `powershell.exe`；「加入生词本」→ 生词本页出现词条 → 重启后仍在；导出/导入 CSV、Anki、TXT 走原生对话框；删除生效；最小化窗口 + 热键能恢复并取到选区（`target/restore-test.log`）。另有 A-续1/2（有选区时还原原剪贴板 `SENTINEL-CLIP`、无选区时沿用剪贴板并提示）、A-续4/5（`Vec<T>` 输入与「停止朗读」）、A-续6（隔离 `APPDATA` + `DEEPSEEK_API_KEY` 验证 Key 不落盘）、C-续2（顶栏置顶、固定大小、重启保持、旧配置兼容）、C-续3（默认键、改 `Ctrl+Shift+F9` 立即生效/重启保持/非法与占用回滚/旧键失效）、D-续4（桌面 `wordbook.txt` 82 条导入与往返；lead 00:03 确认 `import_txt` 导入 82 条且 `export_txt` 再导入无损）、托盘/自启/图标（关闭到托盘进程存活、`--minimized` 隐藏启动、托盘左键恢复、托盘「退出」、`Ctrl+Alt+D` 从托盘恢复、HKCU Run 临时集成测试；桌面快捷方式 `LexiCode.lnk` 图标已改指向稳定路径 `%LOCALAPPDATA%\LexiCode\lexicode.ico`，`lexicode.ico` 69,883 B，见 lead 00:03）、**单实例（lead 00:17–00:18：首实例前台；重复启动第二进程 exit 0 且进程数始终 1；关闭到托盘/最小化/`--minimized` 后重复启动均恢复旧窗口并置前）**等真机记录（见 `AGENTS.md` 变更记录与 lead 00:16–00:18 同步；本文作者未复跑，仅阅读记录）。
- **测试与构建（2026-12-20 00:16 实测，lead 00:18 同步）**：`cargo test --locked` **92 passed（52 单元 + 40 集成）**；`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release` 通过（lead 00:16 实测）；**release exe 11,807,744 B、mtime 2026-12-20 00:16:36**（当前产物；本文作者只读核对了字节数与 mtime）。按 00:16 源码/测试清点，单元分布为 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14 = 52；集成 regression 6 / settings 6 / term 10 / txt 6 / wordbook 12 = 40，与 lead 00:16 的 52 + 40 一致。`AGENTS.md`（00:18）已更新为 92 passed = 52 单元 + 40 集成，与实测一致。历史测试数不再逐项列出（见 `AGENTS.md` 变更记录）；当前为 92（52 + 40）。
- **`tests/tmp_txt_real.rs` 临时文件（已移除）**：`tests/tmp_txt_real.rs`（27 行，1 个 `#[test]`）读取用户桌面 `wordbook.txt` 验证 82 行导入与往返，头部注释写明「Temporary verification ... deleted right after use」；00:01 检查时仍在仓库 `tests/` 下且无 `#[ignore]`，**00:09 只读复核 `tests/` 仅剩 5 个正式测试文件（`regression_integration.rs`、`settings_integration.rs`、`term_integration.rs`、`txt_integration.rs`、`wordbook_integration.rs`），该临时文件已不在 `tests/`**。它始终不计入 40 个集成计数；若保留过，`cargo test` 会依赖本机桌面文件（CI 上会失败）并使计数变成 93（92 + 1）。
- **release exe 与 CI/Release**：`cargo build --release` 已通过（2026-12-20 00:16:36 的 release exe 为 11,807,744 B；构建与真机验证由 lead 并行进行，本文作者仅只读查看过 `target/release/lexicode.exe` 的元数据）；`target/` 被 `.gitignore` 忽略，release exe 不随源码提交。`.github/workflows/ci.yml` 与 `.github/workflows/release.yml` 已存在，但均**未在 GitHub runner 实跑**，**尚无 GitHub Release 发布包**；runner 结果待首次 PR/tag 验证（`main` 已由 A-续3 推送）。
- **托盘/自启/图标的源码与 `AGENTS.md` 的一致性**：`AGENTS.md`（00:18）已注明任务栏重建消息 `WM_TASKBARCREATED` 尚未实现（Explorer 重启后托盘图标不自动恢复）；`src/tray.rs`（现 280 行）实际只处理 `SHOW_REQUEST_MESSAGE`、`WM_TRAY` 与 `WM_COMMAND`，无重建逻辑；菜单项（「打开 LexiCode」「退出」）与测试计数已一致。本文按源码描述；若后续补上重建逻辑，请同步本表与 `src/tray.rs` 行号。
- **深度思考（thinking）**：实现自 21:15–21:16 未变；`ping` 与 `explain` 共用 `build_payload`/`request`；A3 确认设置页可见，但**开启 `thinking=true` 后的真实耗时、超时与返回形态仍无专项真机记录**。21:19–21:20 修复未改变 thinking/重试逻辑；`llm.rs` 仍为 281 行。
- **C-续4 部分完成（单实例，lead 2026-12-20 00:15–00:16）**：`src/single_instance.rs` 命名互斥量 + `activate_existing()`（优先托盘 `WM_APP+2`，兜底按标题恢复）；`tray.rs` 的 `TRAY_WINDOW_CLASS`/`SHOW_REQUEST_MESSAGE`；`main` 开头取锁、第二实例激活旧窗口后退出；`Cargo.toml` 增加 `Win32_Security`；真机 5 场景通过（见上）。**仍待做**：启动注册失败提示卡/「重试注册」/换键按钮、可选冲突白名单/结束占用进程；当前热键冲突仍只能设置页手动换键（`try_switch_hotkey` 未变）。`docs/roadmap-v0.2.md` 的 v0.2 顺序：C-续4 剩余 → C-续1 → …。
- **默认模型名 `deepseek-flash`**：`src/settings.rs` 的 `DEFAULT_MODEL`。`docs/分工详情单.md` 的待确认事项仍列有默认模型名待用户确认；若最终调整，需要同步源码默认值与文档。
- **并行交付物**：`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/uia-research.md`、`docs/roadmap-v0.2.md`、`docs/issues-from-dsh.md`、`docs/分工详情单.md` 由 lead / readme-docs 维护；本 agent 只改 `docs/ARCHITECTURE.md`、`docs/PROMPT.md`（本轮也按 lead 要求同步 `docs/roadmap-v0.2.md` 与 `docs/issues-from-dsh.md` 的状态；`docs/uia-research.md` 未改）。若这些文档与本文表述不一致，以源码为准并请同步；本文未逐段核对 `README.md` / `CHANGELOG.md` / `CONTRIBUTING.md` 全文。
- **本文作者未执行**：未运行 `cargo`、未运行 `git`、未调用真实 LLM、未做真机操作；文中带实测数字或命令结果的结论来自 `AGENTS.md`、`docs/分工详情单.md`、`docs/roadmap-v0.2.md` 与 lead 在 23:57、00:03、00:16–00:18 的同步记录（含 Codex/lead 23:50–23:57 与 lead 00:15–00:18 的真机记录）；本文作者仅用只读命令核对源码/测试文件内容、文件时间戳与大小、`#[test]` 数量、`.gitignore` 与 exe 元数据。thinking、托盘、自启、热键切换、TXT、单实例真机行为未经本 agent 复验。

### 9.2 源码审阅观察（仅记录，未修改 `src/**`）

以下为阅读 2026-12-20 00:16 源码（含 00:15–00:16 新增的单实例修复）与 00:16 测试文件时发现的边界行为，供 Codex/lead 评估；未经运行验证，不构成对 A3 结论的否定。21:19–21:20 修复、B-续1 核对以及 21:33–23:57 的修复（窗口恢复原生实现、取词移入热键线程、A-续 系列、C-续2/3、D-续4、托盘/自启/图标）与 00:15–00:16 的单实例修复见 9.1 与 `AGENTS.md`；下面主要列仍存在或残余的边界。

1. **单实例已实现；热键冲突处理（提示卡/重试/白名单）未做，注册失败仍只能手动换键（`single_instance.rs` / `main.rs` / `app.rs` / `hotkey.rs`）**：**单实例**（C-续4 部分，lead 00:15–00:16）在 `main` 开头 `single_instance::acquire()` 取命名互斥量 `Local\LexiCode.SingleInstance`；`Ok(None)` 时 `activate_existing()` 最多等约 5 秒（50×100ms），优先 `FindWindowW(TRAY_WINDOW_CLASS, null)` + `PostMessageW(SHOW_REQUEST_MESSAGE)`，兜底 `FindWindowW(null, "LexiCode")` 恢复/置前，然后 `return Ok(())`（不建窗口/热键/托盘）；`guard` 活到 `main` 结束。残余边界：`acquire()` 返回 `Err`（`CreateMutexW` 失败，少见）时 `main` 打印后继续启动，此极端情况可能双开；`activate_existing()` 依赖托盘窗口类名 `LexiCodeTray` 或主窗口标题 `LexiCode`，找不到时第二实例仍退出但不提示用户（仅 `eprintln!`，release 无控制台）；`PostMessageW` 成功不等待确认。**热键冲突侧**：启动注册失败只把中文错误放状态栏/设置页，没有「重试注册」提示卡、没有冲突白名单/结束占用进程；`try_switch_hotkey`（`app.rs:1248-1287`）先 `unregister` 旧键，若 `unregister` 失败直接返回 `Err` 且 `current_hotkey` 仍为旧键（`app.rs:1260-1264`，此时旧键实际可能仍在系统注册，也可能已失效，取决于失败原因）；新键注册失败会尝试恢复旧键，旧键也恢复失败则 `current_hotkey = None`（`app.rs:1269-1283`）。`normalize_hotkey` 只支持 A–Z/0–9/F1–F12（roadmap 原设想的 Space/Tab/Enter/Esc/方向键未支持）；无录制按钮。`--minimized` 在托盘创建失败时被忽略（`app.rs:176-177`）。
2. **热键监听与窗口恢复的残余边界（`app.rs` / `tray.rs` / `single_instance.rs`）**：监听线程只在 `Pressed` 时动作，连续按热键会串行排在首次 `copy_selection`（最多 800 ms 修饰键等待 + 读剪贴板）之后（`app.rs:183-203`）；`restore_window_native` 按窗口标题 `LexiCode` 查找（`app.rs:1325-1348`），标题变化或其它同名窗口会命错/找不到，失败静默（单实例已保证本程序不会双开，见第 1 条）；`SetForegroundWindow` 受 Windows 前台锁定策略限制，后台进程可能抢不到前台；非 Windows 下 `restore_window_now` 为空操作。**单实例激活的残余边界**：`activate_existing_native` 优先按窗口类 `LexiCodeTray` 找托盘窗口、兜底按标题 `LexiCode` 找主窗口；托盘窗口存在但 `PostMessageW` 失败时会走标题兜底；`PostMessageW` 成功即返回，不等待/不确认旧窗口已置前；`FindWindowW` 失败时第二实例仍退出（不会双开），但用户可能以为没反应（仅 `eprintln!`）。**托盘没有 `WM_TASKBARCREATED` 处理**（`AGENTS.md` 00:18 已注明尚未实现）：`tray.rs` 只处理 `SHOW_REQUEST_MESSAGE`/`WM_TRAY`/`WM_COMMAND`；Explorer 重启后图标不会自动恢复，窗口若已隐藏只能靠热键/重启/再次启动 exe（第二实例激活旧窗口）找回。`tray::trim_working_set` 只在 `hide_to_tray` 时调用，隐藏期间不周期性换出。
3. **查询状态机的窄竞态仍在（`app.rs`）**：`start_lookup` 在 `pending` 检查之前就写 `self.input = term`（`app.rs:430` 与 `447-450`）；若 A 查询在途时提交 B（被「上一个查询还没结束」拒绝），A 的结果到达时会因 `term != normalize_term(&self.input)` 被当成过期结果丢弃，用户需重新提交 B。另外 `Explained` 在词条匹配校验之前先执行 `pending = false`（`app.rs:512-517`），旧查询的过期结果可能提前清掉新查询的 `pending`（结果本身会被丢弃，不会覆盖当前词条）；缓存命中分支会直接 `pending = false`（`app.rs:439`），若当时有查询在途也可能提前解除 `pending`。`start_lookup` 的缓存命中先于 `pending` 检查，因此缓存命中可以在旧请求在途时立即展示。
4. **剪贴板/取词残余边界（`capture.rs`）**：A-续1 只还原纯文本，图片/富文本被模拟 Ctrl+C 覆盖后还原不了；无选区且旧剪贴板非空时仍沿用旧剪贴板（这是「先复制再按热键」的设计用法），现在靠 `CaptureSource::Clipboard` 与状态栏「没有取到选区，已沿用剪贴板内容…」说明，但用户若没注意仍可能查到旧内容；前台是终端且无选区时 Ctrl+C 可能中断进程；自窗口/管理员窗口（UIPI）等情况见 `docs/uia-research.md`；`copy_selection` 的读剪贴板循环未按序列号二次校验，只取第一个 `trim` 非空文本（`capture.rs:119-132`）。
5. **`normalize_term` 的残余边界（`term.rs`）**：A-续4 已保留泛型尖括号（`Vec<T>`、`Option<Vec<T>>`、`HashMap<String, Vec<u8>>`、`a < b`、`x >= y` 不变；`<Vec<T>>`→`Vec<T>`、`<div>`→`div`），但 `()[]{}` 仍在普通标点表里：`foo()` → `foo`、`arr[]` → `arr`、`(a)` → `a`；弯引号 `“”` 不处理（测试明确保留）；块标记样输入等不在规范化范围。
6. **`thinking` 判定与重试的边界（`llm.rs`）**：`sends_thinking_flag` 对 `base_url.trim().to_ascii_lowercase()` 只做 `contains("://api.deepseek.com")` / `starts_with("api.deepseek.com")` 判断（`llm.rs:101-104`），不解析 URL host：形如 `https://api.deepseek.com.example.test` 或把官方地址放在路径/查询里的代理会被误判并发送 `thinking`；其它域名/IP 访问官方服务则不会带。400/422 去字段重试只以「响应体转小写含 `thinking`」为条件（`llm.rs:135-148`），若错误文本碰巧提到该词但根因无关仍会多一次请求；重试仅一次。开启思考后只读取 `choices[0].message.content`（`llm.rs:58-76`），不解析 `reasoning_content` 等推理字段；120 秒总超时与 `max_tokens` 对思考模式可能偏紧；重试分支与真实思考行为无自动化/真机专项覆盖。
7. **截断警告的残余边界（`llm.rs` / `app.rs`）**：仅当 `content` 非空且 `finish_reason == "length"` 时追加一次性警告（`llm.rs:70-76`）；若服务端未给 `length` 或截断原因不同，仍会静默展示不完整内容。警告文本拼在 `result` 尾部，开启 `auto_save`（或手动「加入生词本」）时会一并写入生词本，之后缓存命中/「查看」仍带警告，直到「重新解释」刷新。
8. **CSV 导入启发式与无事务（`wordbook.rs`）**：`is_own_export_row` 只要「至少 4 列且第 3、4 列匹配 `%Y-%m-%d %H:%M:%S`」就按本程序导出处理，外部 CSV 若恰好 4 列且后两列是时间戳格式会被丢弃后两列；非本程序导出的 4 列以上数据会把第 2 列起全部非空字段用换行拼进解释。CSV/Anki/TXT 导入均逐行 `upsert`、无事务，中途失败时已导入行保留。
9. **Anki / TXT 的剩余边界（`wordbook.rs`）**：
   - Anki：只识别 6 种元信息前缀，其它以 `#` 开头的行会当作词条（为保留 `#define`/`#include`，但普通注释 `# note` 也会被导入）；导出只把解释中的 `\t` 替换为空格、`\n` 替换为 `<br>`，不转义解释中字面的 `<br>`（再导入会变成换行）；导入只识别 `<br>`、`<br/>`、`<br />` 三种写法；`term` 中的 `\t`/`\n`/`\r` 已在导出时替换为空格（A-续7）。
   - TXT：整份文件只要有一行 `trim` 后匹配 `^=== .+ ===$` 就按块格式解析——TSV/纯词表文件若某解释行恰好匹配该模式会被误判（之前的行被当作文件头忽略）；块格式首尾空行会被裁剪、外部块格式中以 `\` 开头的行会丢一个 `\`；只识别 `# `（`#` 后跟空格）注释，`#` 单独一行或 `#\t` 不跳过；无事务；TXT 不保存时间戳（重新导入刷新 `updated_at`）；`term` 中的 `\t`/`\n`/`\r` 导出时替换为空格。
10. **Markdown 渲染器不校验配对（`app.rs`）**：`**` 与反引号只做状态翻转，未配对时标记被吞掉且后续文本沿用当前粗体/代码状态，格式异常的模型输出可能污染后续整段；不支持表格、围栏代码块、链接等（见 7.2）。
11. **SQLite 细节（`wordbook.rs`）**：`COLLATE NOCASE` 只折叠 ASCII 大小写；`created_at`/`updated_at` 为本地时间秒级精度，同秒多次 upsert 的排序由 `id DESC` 兜底；无 schema 版本与迁移（仅 `CREATE ... IF NOT EXISTS`）；无事务；单连接只在 UI 线程使用，无并发访问设计。
12. **非 Windows 降级（`capture.rs` / `tts.rs` / `tray.rs` / `autostart.rs` / `app.rs`）**：`capture::send_ctrl_c` 在非 Windows 返回错误，`copy_selection` 仍会尝试读剪贴板；`tts.rs` 直接调用 PowerShell，非 Windows 下 `speak` 报「无法启动 Windows 朗读引擎…」；`tray::Tray::new` 返回 `Err("系统托盘仅支持 Windows")`（托盘恒为 `None`，关闭窗口即退出、`--minimized` 无效）；`autostart::enable` 在非 Windows 报错、`is_enabled` 为 `false`；`restore_window_now` 在非 Windows 为空操作。项目目标平台为 Windows。
13. **环境变量兜底 Key 不再落盘（A-续6）及残余**：`Settings::save()` 写 `for_disk(env_api_key())`，等于当前 `DEEPSEEK_API_KEY` 的 `api_key` 被清空（`settings.rs:82-105`）；设置页在 Key 来自环境变量时显示提示。残余：若用户**手动输入**的 Key 恰好等于当前环境变量值，保存时也会被清空；若之后删除/更改环境变量，`settings.json` 里没有该 Key；`for_disk` 只做 `trim` 后精确比较；环境变量本身不写入文件。
14. **`.gitignore` 已覆盖主要本地数据，但默认导出的 txt 仍未忽略**：当前忽略 `/target/`、`*.pdb`、`*.rs.bk`、`.DS_Store`、`/lexicode-wordbook.csv`、`/.lexicode/`、`/audio/`、`/settings.json`、`*.db`、`*.db-shm`、`*.db-wal`。`lexicode-anki.txt`、`lexicode-wordbook.txt` 若用户导出到仓库根目录不会被忽略；`settings.json` 仅忽略根目录（回退目录 `./.lexicode` 已整体忽略）。
15. **托盘/隐藏/关闭的残余边界（`app.rs` / `tray.rs`）**：有托盘时点 X（含 Alt+F4）一律隐藏到托盘并 `EmptyWorkingSet`，没有「关闭即退出」设置项；托盘丢失（见第 2 条）后窗口若已隐藏，没有图标可点，只能靠热键、重启或再次启动 exe（第二实例会激活旧窗口）；托盘销毁/退出依赖 `Drop` 与 `allow_close`，`--minimized` 首帧基于 `logic()` 隐藏（窗口在首帧前可能短暂可见，取决于 eframe 调度）；托盘回调与 `logic()` 通过原子标志 + `request_repaint` 通信，`APP_CTX` 为进程级 `OnceLock`（单实例由 `single_instance` 保证，见第 1 条）。
16. **开机自启的残余边界（`autostart.rs`）**：注册表 `Run` 值保存的是写入时的 exe 绝对路径 + `--minimized`；若 exe 被移动/改名，旧路径失效；`sync` 只在保存设置成功后调用，启动时不校验/修复 Run 值；`enable`/`disable` 写入失败只作为保存设置的附加提示；`start_with_windows` 默认 `false`，旧 JSON 兼容；无「开机自启是否生效」的 UI 状态回显（设置页只显示复选框）。
17. **置顶/固定大小的残余边界（`app.rs` / `main.rs`）**：`apply_window_prefs` 只在 `ui()` 中调用（`app.rs:1231`），窗口隐藏到托盘期间不应用（期间也无法从 UI 改设置；但托盘恢复后下一帧会补）；`sync_window_frame` 每帧调用 Win32 改样式位兜底（有少量每帧开销）；`toggle_pinned` 保存失败时内存中的 `settings.pinned`/`draft.pinned` 已切换且下一帧会应用，状态栏报错但不回滚（`app.rs:307-321`）；固定大小同时禁用调整大小与最大化按钮（`with_resizable(false)` / `with_maximize_button(false)` + `EnableButtons`），若窗口已最大化会 `SW_RESTORE`。
18. **`tests/` 中的临时文件（已移除）**：`tests/tmp_txt_real.rs` 曾依赖用户桌面 `wordbook.txt` 绝对路径且未 `#[ignore]`，00:01 仍在、00:09 复核已不在 `tests/`（见 9.1）；`tests/settings_integration.rs` 在 23:55 更新过以覆盖新字段，但本轮未逐条审阅其实现（仅确认无 `#[ignore]`/`cfg` 且用例数为 6）。
19. **文档与实现的一致性核对**：`AGENTS.md`（00:18）已注明 `WM_TASKBARCREATED` 尚未实现，与 `src/tray.rs`（无重建逻辑，见第 2 条）一致；托盘菜单名（「打开 LexiCode」「退出」）、测试计数（92 = 52 + 40）、单实例修复（`single_instance.rs` + `tray.rs` 的 `SHOW_REQUEST_MESSAGE`）与源码/实测一致；`docs/uia-research.md` 顶部已有基线快照说明（UIA 取词仍未实现）。本表无未决的文档差异。

### 9.3 测试现状

2026-12-20 00:16 实测（lead 00:18 同步）：`cargo test --locked` **92 passed（52 个单元测试 + 40 个集成测试）**；`cargo fmt`、`cargo clippy --all-targets -- -D warnings` 通过（exit 0）；`cargo build --release` 通过（release exe **11,807,744 B、mtime 2026-12-20 00:16:36**；构建/真机验证由 lead 并行进行）。本文作者未运行 `cargo`，仅用只读命令清点各文件 `#[test]` 数量并核对测试源码（00:16：单元 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14 = 52；集成 regression 6 / settings 6 / term 10 / txt 6 / wordbook 12 = 40，另 `tests/tmp_txt_real.rs` 1 例为临时文件、不计入，00:09 复核已不在 `tests/`）。历史测试数不再逐项列出（见 `AGENTS.md` 变更记录）；当前为 92（52 + 40）。当前测试分布如下。

**单元测试（模块内 `#[cfg(test)]`，共 52）**

| 模块 | 测试数 | 覆盖点 |
| --- | --- | --- |
| `src/llm.rs` | 7 | `build_user_prompt` 对标识符追加拆分推测、简单单词不追加；OpenAI 错误响应解析；缺少 API Key 时不发网络请求；`build_payload`：官方接口默认 `thinking.type = "disabled"`、`thinking = true` 时为 `"enabled"`、非官方端点（如 `https://dashscope.aliyuncs.com/compatible-mode/v1`）即使开启也不含 `thinking` 字段 |
| `src/app.rs` | 4 | `clean_captured` 只保留首个非空行并按 200 字符截断；行内粗体/代码解析；`preview` 去掉标题标记并截断 |
| `src/wordbook.rs` | 14 | upsert/find 大小写不敏感且不新增行；删除与列表顺序；CSV 往返；CSV 表头跳过与简单两列列表；Anki 往返（含 `<br>` 与换行）；CSV 往返不把时间戳拼进解释；CSV 数据行中的 `word`/`term` 不被当表头丢弃；Anki 保留 `#define`/`#include` 词条；Anki 导出转义 `term` 中的制表符/换行；TXT 块格式往返、TSV 双 tab、纯词表与注释、块格式首尾空行/文件头、重复词条覆盖与 CRLF |
| `src/term.rs` | 6 | camelCase、缩写边界、snake/kebab、标点清理（含弯引号保留）、泛型尖括号（`keeps_generic_angle_brackets` 11 条断言）、朗读形式 |
| `src/capture.rs` | 6 | `decide` 纯函数：选区→还原、无原剪贴板→不还原、无选区→沿用旧剪贴板且不还原、剪贴板被改但没读到文本→仍还原、剪贴板没动也没文本→不还原、`Captured` 字段 |
| `src/hotkey.rs` | 9 | 默认键解析/往返、大小写/空格/修饰键顺序、Win 别名、字母/数字/功能键、空输入、至少一个修饰键、恰好一个主键、重复修饰键/未知部分/空部分、注册错误中文化 |
| `src/settings.rs` | 3 | `for_disk` 只清掉等于环境变量的 Key；热键默认值与规范化；窗口偏好（`pinned`/`fixed_size`）默认关闭与往返 |
| `src/single_instance.rs` | 1 | Windows-only：`same_mutex_is_exclusive_until_first_guard_drops` —— 用带进程 id 的独立互斥量名验证「第一个 `acquire_named` 拿到锁 → 第二个返回 `None` → `drop(first)` 后第三个又能拿到」；不触碰真实 `Local\LexiCode.SingleInstance` |
| `src/autostart.rs` | 2 | `startup_command` 的引号与 `--minimized`；常量稳定 |
| `src/tray.rs`、`src/tts.rs`、`src/main.rs` | 0 | 涉及系统 API/GUI/子进程，无单元测试；`tray`/`autostart`/`capture`/热键切换/窗口恢复/朗读等由真机记录覆盖，待后续自动化 |

**集成测试（`tests/`，通过 `lexicode` 库公开接口，共 40）**

| 文件 | 用例数 | 覆盖点（依据测试函数名、源码阅读与 lead 报告；`regression_integration.rs` 已逐条阅读） |
| --- | --- | --- |
| `tests/term_integration.rs` | 10 | `normalize_term` 的首尾空白/半角与全角标点清理、内部文本保留；`split_identifier` 的空输入/分隔符、camel/Pascal/snake/kebab、缩写边界、数字与混合分隔符、Unicode；`spoken_form`；`has_cjk` |
| `tests/wordbook_integration.rs` | 12 | 内存库 upsert/find/count；`term` 去空白与原地更新；拒绝空词条；`list` 按更新时间排序；按 id/term 删除；文件库跨重开持久化；CSV 特殊字符往返、重复导入更新、表头跳过与多列拼接；Anki 往返、`import_anki_str` 注释/空行/`<br>`；导入导出路径不存在时报错 |
| `tests/settings_integration.rs` | 6 | 默认值与文档一致；`has_api_key` 忽略纯空白 Key；`endpoint` 各种 `base_url` 形态；`settings.json` 往返及缺失/未知字段容忍（`Settings` 字面量含 `thinking`/`pinned`/`fixed_size`/`hotkey`/`start_with_windows` 等新字段）；数据路径位于应用目录下；热键标签为 `Ctrl+Alt+D` |
| `tests/regression_integration.rs` | 6 | B-续3 新增（lead 21:26）：CSV 精确往返（含换行/逗号/引号/制表符、空解释、含逗号词条）；连续 3 次导入→再导出→导入后解释不变长；`word`/`term` 数据行保留；Anki 跳过 6 个元信息头（`#separator:`/`#html:`/`#columns:`/`#notetype:`/`#deck:`/`#tags:`）并保留 `#define`/`#include`（`<br>` 转换行）；`Settings.thinking` 默认 `false`、序列化显式含 `thinking: false`、`thinking=true` 往返；旧版无 `thinking` 的 `settings.json` 反序列化默认 `false`，仅含 `api_key` 时回落到默认值。只走公开 `lexicode::wordbook` / `lexicode::settings` API，不启 GUI、不读写 `%APPDATA%\LexiCode`，临时文件在 OS 临时目录并清理。 |
| `tests/txt_integration.rs` | 6 | D-续4 新增：`desktop_style_tsv_file_imports_all_rows`（TSV `词条\t\t释义` 全量导入）、块格式往返保留 Markdown 与 `===` 样行、纯词表空解释、重复导入覆盖不重复、导出转义 `term` 中的制表符/换行、缺失文件报错；离线、临时文件在 OS 临时目录并清理 |

集成测试只通过 `lexicode` 库的公开接口调用，不依赖 GUI 或真实网络/LLM；`single_instance` 的命名互斥量互斥/释放由 1 个 Windows-only 单测覆盖，跨进程激活旧窗口/托盘消息/双开场景仍由真机记录覆盖；`tray`、`autostart` 的真实注册表写入、热键注册/切换/回滚、窗口恢复、剪贴板还原（真实 Win32 路径）、`tts`、`length` 截断警告、触发式 400/422 重试、`thinking=true` 与真实模型调用不在自动化测试覆盖范围内，需 A3/真机/联调验证。所有现有测试均不访问真实 LLM 或网络（`llm.rs` 的缺 Key 测试在 `validate` 阶段就返回错误；3 个 thinking 测试只调用 `build_payload` 构造 JSON，不发请求）。**`tests/tmp_txt_real.rs`（1 例，读用户桌面 `wordbook.txt`）是临时验证文件，已于 00:09 复核移除，不计入 92 个正式测试**（若保留会引入本机依赖，见 9.1）。
