# LexiCode 架构说明

> 状态说明：本稿 2026-12-19 21:12 初稿，21:15 同步 B3/B4/B7、A4 与 `docs/uia-research.md`，21:19 同步 Codex 于 21:15–21:16 新增的「深度思考（thinking）」能力，21:22–21:32 按 21:21 源码同步 Codex 于 21:19–21:20 的一批修复（涉及 `settings`/`llm`/`wordbook`/`tts`/`app`/`main`，见 9.1、9.2）与 lead 于 21:26 落地的 B-续3 回归集成测试（`tests/regression_integration.rs`，6 例）；21:35 同步 Codex 于 21:33 的窗口恢复原生实现（`app.rs` 的 `restore_window_native`，`Cargo.toml` 新增 `Win32_UI_WindowsAndMessaging`，`app.rs` 现 1114 行）；21:41 同步 Codex 于 21:38–21:39 的取词/热键线程改动（`capture.rs` 新增 `wait_modifiers_released`，热键监听线程内直接取词并恢复窗口后发送 `Captured`，`app.rs` 1104→1087 行，release exe 11,608,064 B 于 21:39:59 重建、PID 31648 于 21:40:04 启动真机验证；21:43 Codex 精简重构：移除 `show_window` 与非 Windows `ViewportCommand` 回退，窗口恢复只在热键线程做一次，`status_bar`/`test_connection` 拆为独立方法，单测改为直接调用 `clean_captured`；release exe 于 21:43:51 再次重建（11,608,064 B）、PID 23460 于 21:43:54 启动真机验证；21:46 Codex 给生词本页「朗读」补上「正在朗读「…」」状态提示（`app.rs` 1090 行），21:46:55 重建 release exe（11,608,576 B）、PID 26972 于 21:48:46 启动真机验证；21:49 lead 复跑 `cargo test --locked` 仍 58 passed、`fmt --check`、`clippy -D warnings` 全通过）。A1/A2 已通过；**最新实测（2026-12-19 21:26，Codex/lead；21:34 与 21:40 lead 按最新源码复跑仍为 58 passed）**：`cargo test --locked` **58 passed（24 单元 + 34 集成）**（单元 app 4 / llm 7 / term 5 / wordbook 8；集成 `tests/term_integration.rs` 10 例、`tests/wordbook_integration.rs` 12 例、`tests/settings_integration.rs` 6 例、`tests/regression_integration.rs` 6 例），`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 通过（exit 0）；`cargo build --release --locked` 于 21:20:34 通过并生成 release exe（11,614,720 B），启动验证成功（PID 31464，窗口标题 `LexiCode`）；21:39:59 Codex 重建 release exe（11,608,064 B，已去除临时调试代码）并启动 PID 31648。B3 CI（`.github/workflows/ci.yml`）与 B4 Release（`.github/workflows/release.yml`）已落地，但均未在 GitHub runner 实跑，**尚无 GitHub Release 发布包**；**A3 真机冒烟仍待完成**（thinking 的真实模型行为、热键取词与窗口恢复、TTS 等也未做真机验证）。本文依据当前 `src/**`、`tests/**`、`.github/workflows/**` 撰写（`src` 以 2026-12-19 21:46 版本为准，`tests/` 以 21:26 版本为准），运行时行为最终以 A3/联调为准。本文作者只读源码与测试/工作流文件，并用只读命令核对了 release exe 大小/时间、PID 31464 的窗口标题、各测试文件的 `#[test]` 数量与 `.gitignore`；未运行 `cargo`/`git`、未调用真实 LLM，测试与构建结论引用团队记录与 lead 实测。
>
> 范围：0.1 版本，单 crate 同时提供库（`src/lib.rs`）与可执行文件（`src/main.rs`）；不包含尚未实现的功能，相关条目在「后续扩展点」中明确标注。

## 1. 项目形态与模块关系

- 技术栈：Rust 2021 + `eframe`/`egui`（0.38，桌面 GUI）+ `reqwest`（blocking，OpenAI 兼容 HTTP 接口）+ `rusqlite`（SQLite）+ `global-hotkey`（全局热键）+ `arboard` + `windows` 0.101 + `rfd` / `csv` / `chrono` / `serde` / `anyhow`。
- 目标平台：Windows（`capture.rs` 与 `tts.rs` 的 Windows 实现是主路径；非 Windows 下取词按键与朗读有降级/报错分支）。
- 模块组织：
  - `src/lib.rs`：库入口，导出 `app`、`capture`、`llm`、`settings`、`term`、`tts`、`wordbook` 七个模块，供二进制与集成测试共用（`tests/*.rs` 已落地）。
  - `src/main.rs`：二进制入口，只负责注册全局热键并启动 eframe，业务代码全部在库模块内。
  - 其余 7 个模块均为库模块，无循环依赖（`app` 是编排层，依赖其余模块；`llm`、`tts` 只依赖 `settings` / `term` 等底层模块）。

```mermaid
flowchart LR
    MAIN[main.rs] -->|注册热键 / run_native| APP[app.rs]
    MAIN --> LIB[lib.rs]
    LIB --> APP
    LIB --> CAP[capture.rs]
    LIB --> LLM[llm.rs]
    LIB --> WB[wordbook.rs]
    LIB --> TTS[tts.rs]
    LIB --> SET[settings.rs]
    LIB --> TERM[term.rs]
    APP --> CAP
    APP --> LLM
    APP --> WB
    APP --> TTS
    APP --> SET
    APP --> TERM
    LLM --> SET
    LLM --> TERM
    TTS --> TERM
    CAP --> ARB[arboard / windows SendInput]
    WB --> SQL[(SQLite wordbook.db)]
```

## 2. 模块职责

| 文件 | 职责 | 关键接口 / 入口 | 备注 |
| --- | --- | --- | --- |
| `src/main.rs` | 二进制入口（现 53 行）：创建并注册全局热键 `Ctrl+Alt+D`；配置窗口（560×720，最小 460×560，居中，标题 `LexiCode`）；启动 eframe 事件循环；保持热键管理器存活到进程结束。 | `main()`；`GlobalHotKeyManager::new()`、`manager.register(HotKey::new(Some(CONTROL \| ALT), Code::KeyD))`；`eframe::run_native` 中创建 `app::LexiCodeApp::new(cc, hotkey_ok)`。 | 文件首行 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`：release 构建隐藏控制台窗口，debug 构建保留控制台。**热键管理器初始化失败或注册失败都不再退出**：初始化失败时 `eprintln!` 记录并继续（`manager = None`、`hotkey_ok = false`，`main.rs:17-23`）；注册失败（如被占用）时 `eprintln!` 记录并继续（`hotkey_ok = false`，`main.rs:26-33`）；窗口照常打开，由 `app` 在状态栏提示。`eprintln!` 在 release 无控制台，仅调试/重定向时可见。 |
| `src/lib.rs` | 库入口：`pub mod` 导出 7 个业务模块，使 `tests/*.rs` 可直接使用库接口而不启动 GUI。 | `pub mod app; pub mod capture; pub mod llm; pub mod settings; pub mod term; pub mod tts; pub mod wordbook;` | A2 新增；`main.rs` 通过 `use lexicode::app;` 使用。 |
| `src/app.rs` | egui 前端与总控（现 1090 行）：查词 / 生词本 / 设置三页签；应用状态机与 `pending` / `testing` 标志；后台线程与 `mpsc` channel；简易 Markdown 渲染；生词本列表、导入导出 UI；设置页（含「思考模式」）与连接测试；全局热键监听线程内直接取词并恢复窗口置前（Windows 上用 `restore_window_native` 走 Win32 `ShowWindow`+`SetForegroundWindow`）；丢弃过期查询结果。 | `LexiCodeApp { pub fn new(cc, hotkey_ok); }`、`impl eframe::App for LexiCodeApp { fn ui(&mut self, ui, frame) }`、`HOTKEY_LABEL = "Ctrl+Alt+D"`；内部 `WorkerMsg`（`Captured`/`Explained`/`Pinged`）、`start_lookup(ctx, raw, force)`、`save_current`、`poll_worker`、`status_bar`、`test_connection`、`restore_window_now`、`restore_window_native`、`clean_captured`、`render_markdown`、`preview`、`inline_segments`、`configure_style`。 | 唯一持有 `Wordbook`、`Speaker`、`Settings`、`Receiver<WorkerMsg>` 的模块；后台线程不直接访问 UI 或数据库；全局热键监听线程（`app.rs:130-151`）在收到 `Pressed` 后直接同步执行 `capture::copy_selection`（窗口最小化时 UI 不重绘，不能先通知 UI）→ `restore_window_now()` → 发送 `WorkerMsg::Captured`；`poll_worker` 在 UI 线程排空消息，`Captured` 只处理取词结果（窗口已在热键线程恢复），`Explained` 按当前 `input` 过滤过期结果，`auto_save` 失败时保留结果并 `continue`。Windows 上 `restore_window_native`（`app.rs:884-906`）按标题 `LexiCode` 查主窗口并恢复置前；`restore_window_now`（`app.rs:876-881`）为唯一调度入口（非 Windows 为空操作，不恢复窗口）。启动状态栏、设置页连接测试分别由 `status_bar`（`app.rs:374`）、`test_connection`（`app.rs:829`）承担。 |
| `src/llm.rs` | OpenAI 兼容 `/chat/completions` 客户端（现 281 行）：构造系统/用户 prompt，非流式请求，解释词条与连接测试；按端点决定是否启用 DeepSeek `thinking` 字段；对 `length` 截断追加可见警告。 | `pub fn explain(settings, raw_term) -> anyhow::Result<String>`；`pub fn ping(settings) -> anyhow::Result<()>`；内部 `SYSTEM_PROMPT`、`build_user_prompt`、`validate`、`sends_thinking_flag`、`build_payload`、`request`、`post`、`extract_error_message`、`truncate`。 | 单次请求新建 `reqwest::blocking::Client`，总超时 120 秒、连接超时 15 秒；`build_payload`（`llm.rs:106-123`）的基础字段为 `model`、`messages`、`temperature`、`max_tokens`、`stream: false`，仅当 `base_url` 指向 DeepSeek 官方接口（`sends_thinking_flag`，`llm.rs:101-104`）时额外附加 `thinking: {"type": "enabled" 或 "disabled"}`（默认 `disabled`）；官方端点返回 400/422 且响应体小写含 `thinking` 时去掉该字段重试一次（`request`，`llm.rs:125-158`，重试在 `llm.rs:135-148`）。`ping` 与 `explain` 共用 `request`。`explain` 在 `content` 为空时按 `finish_reason` 报错；`content` 非空且 `finish_reason == "length"` 时在末尾追加「⚠️ 输出达到 max_tokens 上限，可能被截断…」警告（`llm.rs:70-76`）。详见 `docs/PROMPT.md`。 |
| `src/wordbook.rs` | SQLite 生词本（现 414 行）：建表、增删改查、CSV / Anki 文本导入导出。 | `pub struct Wordbook`：`open`、`open_in_memory`、`upsert`、`find`、`list`、`delete`、`delete_by_term`、`count`、`export_csv`、`import_csv`、`import_anki`、`import_anki_str`、`export_anki`；`pub struct WordEntry { id, term, explanation, created_at, updated_at }`。 | 使用 `rusqlite`（bundled SQLite）；`Connection` 私有，随 `LexiCodeApp` 由 UI 线程独占使用；时间戳为本地时间字符串 `%Y-%m-%d %H:%M:%S`。`import_csv` 只认第一行表头、识别本程序导出的 4 列行只取解释列（`is_header_row` / `is_own_export_row`）；`import_anki` 只跳过已知 Anki 元信息前缀（`is_anki_header`）；模块内 8 个单元测试。 |
| `src/capture.rs` | 从当前前台应用取选中文本：等修饰键松开后模拟 `Ctrl+C` 写入剪贴板，再读取剪贴板文本（现 137 行）。 | `pub fn read_clipboard_text() -> Result<String, String>`；`pub fn copy_selection(timeout: Duration) -> Result<String, String>`；内部 `wait_modifiers_released`（`capture.rs:66-87`）、`clipboard_sequence`、`send_ctrl_c`。 | Windows 下先 `wait_modifiers_released(800ms)`（`GetAsyncKeyState` 轮询 Ctrl/Alt/Shift/左右 Win 全松开，避免热键按下时的修饰键污染 Ctrl+C）再睡 30ms，用 `SendInput` 与 `GetClipboardSequenceNumber` 检测复制，用 `arboard` 读剪贴板；非 Windows 下 `send_ctrl_c`/`wait_modifiers_released` 直接返回，`copy_selection` 仍可读取剪贴板；无文本时返回「没有取到文本：请先在任意应用里选中一个词，再按热键」。会覆盖用户剪贴板且不恢复；序列号未变但旧剪贴板非空时仍可能把旧内容当作结果。 |
| `src/tts.rs` | Windows 朗读（现 132 行）：通过 PowerShell 5.1 调 `System.Speech.Synthesis.SpeechSynthesizer`，无原生语音 SDK 依赖。 | `#[derive(Clone)] pub struct Speaker { current: Arc<SpeechHandle> }`（`SpeechHandle { current: Mutex<Option<Child>> }`）；`new`、`speak(&self, text) -> Result<(), String>`、`stop(&self)`、`Default`、`Drop for SpeechHandle`。 | 文本经子进程 stdin 传入；非 CJK 文本优先尝试 `en-US` 语音；新朗读前 `kill` + `wait` 上一次子进程；`CREATE_NO_WINDOW`（`tts.rs:8-10,104-105`）避免闪控制台；最后一个 `Speaker` 被 drop（应用退出）时由 `SpeechHandle::drop` 杀并等待当前子进程（`tts.rs:16-37`）；`stop()` 仍未接入 UI。 |
| `src/settings.rs` | 配置模型与路径（现 104 行）：读写 `settings.json`；环境变量兜底；拼接 `/chat/completions` 地址；计算应用数据目录。 | `pub const APP_DIR_NAME = "LexiCode"`、`DEFAULT_BASE_URL`、`DEFAULT_MODEL`；`Settings` 字段 `api_key` / `base_url` / `model` / `max_tokens` / `temperature` / `auto_save` / `thinking`；`Settings::load()`、`save()`、`has_api_key()`、`endpoint()`；`app_data_dir()`、`settings_path()`、`wordbook_path()`。 | `thinking: bool` 默认 `false`，用于 DeepSeek 官方接口的深度思考开关；配置字段缺失时由 `#[serde(default)]` + `Default` 补齐；API Key 只在 `settings.json` 为空时从 `DEEPSEEK_API_KEY` 读取；`load()` 会把空白 `base_url`/`model` 回填为默认值（`settings.rs:46-53`）；`endpoint()` 在 `settings.rs:78-85`，`app_data_dir()` 在 `88-96`，`settings_path()`/`wordbook_path()` 在 `98-100`/`102-104`。 |
| `src/term.rs` | 词条处理纯函数：清理复制带来的标点；按 camelCase / snake_case / 缩写边界拆分标识符；生成适合 TTS 的朗读形式；判断是否含 CJK。 | `pub fn normalize_term(&str) -> String`；`pub fn split_identifier(&str) -> Vec<String>`；`pub fn spoken_form(&str) -> String`；`pub fn has_cjk(&str) -> bool`。 | 无 I/O、无全局状态，便于单元测试；`split_identifier` 也是 `build_user_prompt` 与 UI「拆分」标签的来源；`normalize_term` 会 trim 首尾空白、常见标点与 `()[]{}`/`<>`（尾随泛型的 `>` 会被去掉，见 9.2 第 5 条），弯引号不处理。 |

## 3. 一次查词完整数据流

### 3.1 启动阶段（与缓存相关）

1. `main()` 在主线程创建 `GlobalHotKeyManager` 并注册 `Ctrl+Alt+D`；初始化或注册失败都只记录 `hotkey_ok = false` 并继续，随后调用 `eframe::run_native`。
2. `LexiCodeApp::new` 执行：
   - `configure_style` 设置控件间距/圆角；
   - `Settings::load()` 读取 `%APPDATA%\LexiCode\settings.json`（文件不存在或解析失败则用默认值；空白 `base_url`/`model` 回填默认值，见 `settings.rs:46-53`；API Key 为空时尝试 `DEEPSEEK_API_KEY`）；
   - `Wordbook::open(&settings::wordbook_path())` 打开 SQLite（失败则回退 `Wordbook::open_in_memory()` 并在状态栏报错，本次会话数据不落盘）；
   - 建立 `mpsc::channel::<WorkerMsg>()`；若 `hotkey_ok` 为真，启动热键监听线程；
   - 构造 `LexiCodeApp` 后立即 `ensure_entries()`：通过 `wordbook.list()` 把全部生词加载到 `entries`，供生词本页使用。
3. 注意：查词时的「缓存命中」并不读取内存中的 `entries`，而是每次在 `start_lookup` 里直接调用 `wordbook.find(&term)` 查询 SQLite。因为数据库持久化，**上一次程序运行保存过的词条，重启后第一次查询即可命中**。

### 3.2 热键取词到展示（编号步骤）

1. 用户在任意前台应用里选中文本，按下全局热键 `Ctrl+Alt+D`。
2. 热键监听线程（`app.rs:130-151`）从 `global_hotkey::GlobalHotKeyEvent::receiver()` 阻塞接收事件；仅处理 `event.state() == HotKeyState::Pressed`（KeyUp 忽略）。
3. 监听线程在收到 `Pressed` 后**直接**调用 `capture::copy_selection(Duration::from_millis(500))`：窗口最小化时 Windows 不发 `WM_PAINT`，egui 的 `update()`/`poll_worker` 不会运行，因此不能先通知 UI 再取词。`copy_selection`（`capture.rs:25-64`）内部：
   - 先 `wait_modifiers_released(800ms)`（`capture.rs:66-87`）：`GetAsyncKeyState` 轮询 Ctrl/Alt/Shift/左右 Win，直到全部松开（热键按下瞬间用户还按着 Ctrl/Alt，否则 Ctrl+C 会变成 Ctrl+Alt+C），再等 30 ms；
   - 记录 `clipboard_sequence()` 作为 `sequence_before`，`send_ctrl_c()` 用 `SendInput` 发送 Ctrl 按下、C 按下、C 抬起、Ctrl 抬起（`capture.rs:99-132`）；
   - 在 500 ms 内每 15 ms 轮询一次剪贴板序列号，变化即认为复制已发生；
   - 之后用 `arboard` 循环读取剪贴板文本：序列号变化时最多再等 400 ms，未变化时等 120 ms，每 20 ms 重试一次，返回第一个非空文本（未检查序列号是否变化，旧剪贴板非空时仍可能被当作结果）；
   - 若最终仍无文本，返回错误「没有取到文本：请先在任意应用里选中一个词，再按热键」。
4. 监听线程随即调用 `restore_window_now()`（`app.rs:876-881`）把最小化/后台窗口恢复置前：先取词再恢复，否则 Ctrl+C 会发给 LexiCode 自己。这是唯一的窗口恢复调用点（21:43 起移除了 `show_window` 二次恢复与非 Windows `ViewportCommand` 回退）；非 Windows 下 `restore_window_now` 为空操作，窗口不会自动恢复。
5. 监听线程发送 `WorkerMsg::Captured { outcome }` 到 channel，并调用 `ctx_hot.request_repaint()` 唤醒 egui 事件循环。
6. UI 线程每帧在 `eframe::App::ui` 开头调用 `poll_worker(&ctx)`（`app.rs:279-341`），用 `rx.try_recv()` 排空 channel；收到 `Captured` 时窗口已由热键线程恢复，这里只处理取词结果（`app.rs:282-297`）。
   - `Ok(raw)`：执行 `clean_captured(&raw)`，即取第一行非空内容并 `trim`，再 `normalize_term`，超过 200 字符则截断到 200 字符；
   - 清理后为空：状态栏报错「没有取到可查询的词条」；
   - 非空：调用 `start_lookup(ctx, term, false)`；
   - `Err(e)`：状态栏显示该错误（窗口同样已置前）。
9. `start_lookup` 再次 `normalize_term(&raw)` 并校验：空串报「请输入要查询的单词或标识符」；超过 200 字符报「词条太长，请只选中一个单词或标识符」。随后写入 `input`、切到查词页签。
10. 当 `force == false` 时查询生词本缓存：`wordbook.find(&term)`（SQLite `term` 列为 `COLLATE NOCASE`，大小写不敏感）。
    - 命中且 `explanation.trim()` 非空：直接展示缓存——`result = entry.explanation`、`result_term = entry.term`、`in_book = true`、`pending = false`，状态栏显示「已从生词本读取；点「重新解释」可让模型给出最新解释」，**不发起网络请求，流程结束**。
    - 未命中，或命中但解释为空：继续下一步。
11. 检查 `pending`：若已有查询在途，显示「上一个查询还没结束，请稍候…」并返回（注意该检查发生在缓存查询之后，缓存命中路径不会受 `pending` 阻挡）。
12. 开始新查询：`pending = true`；清空 `result`；设置 `result_term = term`、`in_book = false`；状态栏显示「正在请求模型解释「{term}」…」。
13. 克隆 `tx`、`ctx` 与当前 `settings`，启动查询线程：调用 `llm::explain(&settings, &term)`（内部再次规范化词条、校验密钥/模型、构造 prompt、按 `settings.thinking` 经 `build_payload` 决定是否附加 `thinking`、发起阻塞 HTTP 请求；若为 DeepSeek 官方端点且返回 400/422、响应体提到 `thinking`，则去掉该字段重试一次，见 3.6；若 `content` 非空但 `finish_reason == "length"`，在末尾追加截断警告，`llm.rs:70-76`）；得到结果后发送 `WorkerMsg::Explained { term, outcome }`，并 `ctx.request_repaint()`。
14. UI 线程 `poll_worker` 收到 `Explained`：先 `pending = false`；**若 `term != normalize_term(&self.input)`，说明用户已换词条，直接 `continue` 丢弃过期结果**（不覆盖当前 `result`、不写库；`app.rs:299-303`；残余边界见 9.2 第 2 条）。通过校验后：
    - `Ok(text)`：`result = text`、`result_term = term`、`in_book = false`；若 `settings.auto_save == true`，执行 `wordbook.upsert(&term, &result)`：成功则 `in_book = true`、`reload_entries()`，状态栏显示「已解释并自动加入生词本「{term}」」；失败则显示「自动加入生词本失败：{e}」、保留本次 `result`（`in_book = false`）并 `continue` 处理后续消息（`app.rs:310-319`）；`auto_save == false` 时仅显示「已解释「{term}」」；
    - `Err(e)`：清空 `result`，状态栏显示该错误。
15. 查词页 `ScrollArea` 中：有 `result` 时调用 `render_markdown(ui, &result)` 渲染；`pending` 时显示 spinner 与「模型思考中…」；`in_book` 控制「加入生词本」按钮是否可用，并显示「已在生词本」提示。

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

    U->>OS: 选中文本并按 Ctrl+Alt+D
    OS-->>HT: GlobalHotKeyEvent（Pressed）
    HT->>HT: copy_selection(500ms)：等修饰键松开→SendInput Ctrl+C→轮询序列号/读剪贴板
    HT->>OS: restore_window_native 恢复并前置 LexiCode 窗口（先取词再恢复）
    HT->>UI: WorkerMsg::Captured + request_repaint
    UI->>UI: clean_captured 取首行、normalize、截断 200（窗口已恢复）
    UI->>DB: find(term)（force=false）
    alt 命中且 explanation 非空
        DB-->>UI: WordEntry
        UI->>UI: 直接展示缓存，in_book=true
    else 未命中且 pending=false
        UI->>QT: 启动线程 llm::explain(settings, term)
        QT->>API: POST /chat/completions（stream=false；官方端点带 thinking）
        API-->>QT: choices[0].message.content（length 截断时追加警告）
        QT->>UI: WorkerMsg::Explained + request_repaint
        UI->>UI: 校验 term == normalize_term(input)；不符则丢弃
        UI->>UI: 渲染 result
        opt auto_save=true
            UI->>DB: upsert(term, explanation)（失败时保留 result 并报错）
        end
    end
```

### 3.4 缓存命中与「重新解释」

- **缓存命中**：见 3.2 第 10 步。命中条件为 `force == false`、`find` 返回 `Some`、且 `explanation.trim()` 非空。`find` 使用 `WHERE term = ?1`，由于列定义为 `TEXT NOT NULL UNIQUE COLLATE NOCASE`，ASCII 大小写不同也会命中同一行；返回的 `entry.term` 是首次插入时保留的原始大小写，界面展示和「重新解释」会使用该 `entry.term`。
- **「重新解释」**：查词页按钮在 `!pending && !result_term.is_empty()` 时可用；点击后取 `result_term`（为空时回退到 `input`），调用 `start_lookup(ctx, term, true)`。`force = true` 会跳过第 10 步的 `wordbook.find`，直接向模型发请求。成功后是否写库取决于 `auto_save`：
  - `auto_save == true`：`upsert` 命中冲突并更新同一行的 `explanation` 与 `updated_at`，`created_at` 保留，`in_book = true`；
  - `auto_save == false`：结果只展示在内存，`in_book = false`（即使数据库中已有该词条），需要再点「加入生词本」才会写库。
- **过期结果丢弃**：查询线程回传的 `term` 与当前 `normalize_term(&self.input)` 不一致时，`poll_worker` 直接 `continue` 丢弃该结果，不覆盖当前 `result`、不写库（`app.rs:299-303`）；`pending = false` 在匹配校验前执行，仍有窄边界（见 9.2 第 2 条）。
- **启动后缓存命中**：数据库位于 `%APPDATA%\LexiCode\wordbook.db`，跨会话保留；启动时 `ensure_entries()` 只预加载 `entries` 列表，真正的查词命中仍由 `start_lookup` 调 `wordbook.find` 完成（见 3.1 第 3 点）。
- **生词本页「查看」**：不经过 `find` 或网络，直接把 `WordEntry` 的 `term`/`explanation` 填入查词页（`in_book = true`，切到查词页签），状态栏提示可点「重新解释」刷新。

### 3.5 其他查词入口

| 入口 | 行为 |
| --- | --- |
| 输入框回车 / 「解释」按钮 | 取输入框文本调用 `start_lookup(ctx, input, false)`；`pending` 时按钮禁用，文案变为「查询中…」。 |
| 「从剪贴板取词」 | 调用 `capture::read_clipboard_text()` 读取当前剪贴板，经 `clean_captured` 后调用 `start_lookup(ctx, term, false)`；不模拟按键、不修改剪贴板；读不到文本时报「剪贴板里没有可查询的文本」。不依赖全局热键是否注册成功。 |
| 热键取词 | 见 3.2；即使没有选中文本，也可能读到剪贴板里原有内容（见 9.2）。 |
| 生词本页「查看」 | 直接展示已保存解释，不触发请求。 |
| 「重新解释」 | `force = true`，绕开缓存重新请求，见 3.4。 |

### 3.6 失败与边界分支

| 场景 | 行为 / 用户可见提示 |
| --- | --- |
| 全局热键注册失败 | 应用继续启动，`hotkey_ok = false`；状态栏提示注册失败，建议手动复制后用「从剪贴板取词」；不启动热键监听线程。`eprintln!` 在 release 无控制台时不可见。 |
| 热键管理器初始化失败 | **不再退出**：`GlobalHotKeyManager::new()` 失败时 `eprintln!` 记录并继续（`manager = None`、`hotkey_ok = false`），窗口照常打开并由状态栏显示提示（`main.rs:17-23`、`app.rs:122-125`；若同时发生数据库回退错误，数据库错误优先显示）；不启动热键监听线程。 |
| 取词超时或剪贴板为空 | `copy_selection` 返回「没有取到文本：请先在任意应用里选中一个词，再按热键」，状态栏展示。 |
| 取到的文本清理后为空 | 状态栏「没有取到可查询的词条」。 |
| 词条为空 / 超过 200 字符 | `start_lookup` 直接报错，不请求模型；`llm::explain` 内还有同样上限的二次校验（「词条太长（上限 200 字符），请只选一个单词或标识符」）。 |
| 未配置 API Key / 模型名为空 | `llm::validate` 返回错误，状态栏展示；不会发起网络请求。 |
| 查询尚未结束又发起新查询 | 显示「上一个查询还没结束，请稍候…」；缓存命中路径除外。过期结果不会覆盖当前词条（按 `term` 丢弃），但 `input` 在 `pending` 检查前已被改写，仍可能丢弃在途结果（见 9.2 第 2 条）。 |
| 网络超时 / 连接失败 | `llm` 分别报「请求超时（120 秒），请检查网络或稍后重试」「无法连接到 {endpoint}：…」或「请求失败：…」。 |
| 接口返回非 2xx | 报「接口返回 {status}：…」，错误信息优先从响应 JSON 的 `error.message`、`message`、`error` 字段提取，否则截断响应正文到 300 字符。 |
| 接口返回 400/422 且响应体提及 `thinking` | 仅当本次 payload 含 `thinking`（DeepSeek 官方端点）时触发：`request` 去掉 `thinking` 字段后自动重试一次；重试仍失败则按普通「接口返回 {status}：…」报错。其它状态码或未提及 `thinking` 的 400/422 不重试。 |
| 接口返回非 JSON | 报「接口返回的不是合法 JSON：…」。 |
| 模型返回空内容（`content` 为空或缺失） | 若 JSON 中有 `choices[0].finish_reason`，报「模型没有返回解释（finish_reason = {reason}），可以尝试调大 max_tokens」；否则报「模型返回了空内容，请稍后重试」（`llm.rs:63-68`）。 |
| 内容非空但 `finish_reason == "length"` | `llm::explain` **不报错**，在内容末尾追加「⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。」（`llm.rs:70-76`）后正常返回；界面、复制、自动保存/生词本都会带上该警告。其它 `finish_reason` 不追加警告。 |
| 开启深度思考（`thinking = true`，DeepSeek 官方接口） | 请求体带 `"thinking": {"type": "enabled"}`；模型耗时与 token 消耗可能明显增加，仍受 120 秒总超时与 `max_tokens` 上限约束；界面仍只显示 spinner 与「模型思考中…」。非官方端点不会发送该字段，开关不生效。 |
| 自动保存失败 | 状态栏报「自动加入生词本失败：…」；本次解释仍保留在 `result`，`in_book = false`；`poll_worker` 用 `continue` 继续处理同一帧的后续消息，不中断（`app.rs:310-319`）。 |
| 生词本数据库打开失败 | 回退内存库运行，状态栏提示路径与错误，本次会话保存的词条在退出后丢失。 |
| 朗读启动失败 | `Speaker::speak` 返回错误，状态栏展示（如「无法启动 Windows 朗读引擎：…」）。 |

## 4. 线程模型与共享状态

### 4.1 线程一览

| 线程 / 进程 | 创建位置 | 数量与生命周期 | 职责 | 回传 UI 的消息 |
| --- | --- | --- | --- | --- |
| UI 主线程 | `main` 中的 `eframe::run_native`（winit 事件循环） | 1 个，进程级 | 初始化 `LexiCodeApp`、绘制三页签、每帧 `poll_worker`、全部 `Wordbook` 读写、TTS 调用、文件对话框、设置保存 | 消费所有 `WorkerMsg` |
| 热键监听线程 | `LexiCodeApp::new`，仅当 `hotkey_ok == true`（热键管理器初始化或注册失败时为 `false`，不启动） | 1 个，持续运行；channel 发送失败（UI 退出）时 `break`；连续按键串行处理 | 阻塞等待 `GlobalHotKeyEvent::receiver().recv()`；过滤 `Pressed`；**直接同步取词**（`copy_selection(500ms)`，等待修饰键松开后模拟 Ctrl+C 并读剪贴板）再调用 `restore_window_now()` 恢复窗口 | `WorkerMsg::Captured { outcome }` |
| 查询线程 | `start_lookup`（UI 线程） | 每次 LLM 查询 1 个；正常由 `pending` 限制为 1 个；过期结果按词条丢弃，状态机残余边界见 9.2 第 2 条 | `llm::explain`（阻塞 HTTP，最长 120 秒） | `WorkerMsg::Explained { term, outcome }` |
| 连接测试线程 | `test_connection`（UI 线程） | 每次测试 1 个；`testing` 防重入 | `llm::ping`（`max_tokens = 1`；与 `explain` 共用 `build_payload`，DeepSeek 官方接口下同样按 `settings.thinking` 带 `thinking`，默认 `disabled`） | `WorkerMsg::Pinged { outcome }` |
| PowerShell 子进程 | `Speaker::speak`（UI 线程触发） | 每次朗读 1 个；新朗读前 `kill` + `wait` 上一个；`CREATE_NO_WINDOW` 启动；最后一个 `Speaker` drop 时结束当前子进程（`tts.rs:16-37`） | 调 `System.Speech` 朗读文本 | 无（通过 stdin 传文本，stdout/stderr 丢弃） |

说明：`eframe` 的事件循环在 UI 主线程运行；`LexiCodeApp` 不是 `Send`/`Sync` 共享对象，后台线程只获得 `Sender<WorkerMsg>`、`egui::Context` 克隆以及必要的 `Settings` 克隆，不会触碰 `LexiCodeApp` 内部状态。

### 4.2 `WorkerMsg` 与 channel 唤醒

`app.rs` 内定义：

```rust
enum WorkerMsg {
    Captured { outcome: Result<String, String> },
    Explained { term: String, outcome: Result<String, String> },
    Pinged { outcome: Result<(), String> },
}
```

- channel 为 `std::sync::mpsc::channel::<WorkerMsg>()`（无界）；`Sender` 通过 `tx.clone()` 分发给后台线程，`Receiver` 只保存在 `LexiCodeApp`，仅在 UI 线程使用。
- 每个后台线程在 `send` 之后调用 `ctx.request_repaint()`（`egui::Context` 的克隆可跨线程使用），主动唤醒 UI 事件循环；因此即使窗口没有鼠标/键盘输入，UI 也会尽快执行下一帧并排空 channel。
- 发送结果一般用 `let _ = tx.send(...)` 忽略：接收端被丢弃说明应用正在退出；热键监听线程遇到发送失败会 `break` 退出循环。
- UI 线程在 `eframe::App::ui` 开头调用 `poll_worker(&ctx)`，用 `while let Ok(msg) = self.rx.try_recv()` 一次性处理当前已到达的所有消息，再绘制本帧界面。
- 消息与状态标志的对应关系：
  - `Captured` → 处理取词结果（窗口已由热键线程恢复并置前），成功且清洗后非空则 `start_lookup`，失败/空则报错；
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

`LookupAction` 与 `WordbookAction` 枚举用于在 egui 闭包内记录用户意图，闭包结束后统一处理，避免在 UI 闭包中同时可变借用 `self` 的多个字段；这是 UI 层的主要状态机组织方式。

### 4.4 共享数据归属

- **`Wordbook`（`rusqlite::Connection`）**：由 `LexiCodeApp` 独占持有，构造、查询、写入、列表刷新、导入导出、删除全部在 UI 线程执行。后台线程不持有 `Wordbook`，因此没有为 SQLite 连接加锁，也没有跨线程使用 `Connection`。代价是导入/导出大文件、删除等同步数据库操作会阻塞 UI 线程（当前数据规模下可接受）。
- **`Speaker`**：内部为 `Arc<SpeechHandle>`（`SpeechHandle { current: Mutex<Option<Child>> }`），可 `Clone` 且共享当前子进程；当前只在 UI 线程调用 `speak`。`speak` 在持锁期间 `kill` + `wait` 旧子进程、用 `CREATE_NO_WINDOW` 启动新进程并保存 `Child`；锁中毒时返回「朗读进程状态被污染」。最后一个 `Speaker` 释放（应用退出）时 `SpeechHandle::drop` 会 `kill` + `wait` 当前子进程；`stop()` 存在但未接入 UI（见 9.2 第 4 条）。
- **`Settings`**：`Clone` 的普通结构体。`LexiCodeApp` 同时持有生效配置 `settings` 和设置页草稿 `draft`；`Settings::load()` 会把空白 `base_url`/`model` 回填默认值，`save_settings` 再修剪字段、补齐空值，然后把 `draft` 克隆给 `settings` 并写盘。查询线程与连接测试线程各自获得 `self.settings.clone()` 快照，因此修改设置后必须保存（或点「保存并测试连接」）才会影响后续请求。`auto_save` 在 UI 线程处理 `Explained` 时读取；`thinking` 随 `Settings` 克隆进入查询/测试线程，保存在 `draft` 中并在 `save_settings` 后生效。环境变量兜底得到的 `api_key` 会随 `draft` 在保存时写入 `settings.json`（见 9.2 第 13 条）。
- **`egui::Context`**：每个后台线程持有 `cc.egui_ctx.clone()` / `ctx.clone()`，仅用于 `request_repaint()`，不访问 UI 数据。
- **`entries` / `filter`**：纯 UI 状态，只在 UI 线程修改，不共享。
- **热键管理器**：在 `main` 中创建并持有（初始化失败时为 `None`），直到 `run_native` 返回后 `drop(manager)`；`app` 只通过 `hotkey_ok` 得知初始化/注册是否成功（失败时为 `false`，不启动监听线程并在状态栏提示），热键监听线程从 `global_hotkey` 的全局事件接收端读取事件。

## 5. 数据层（SQLite、CSV、Anki）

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

### 5.3 CSV 格式

- 导出（`export_csv`，UTF-8 CSV，`csv` crate 负责转义）：
  - 表头固定为 `term,explanation,created_at,updated_at`；
  - 之后每条记录一行（解释中的换行由 CSV 引号包裹，仍是单个字段）；
  - 顺序为 `list()` 的 `updated_at DESC, id DESC`。
- 导入（`import_csv`，`wordbook.rs:147-180`）：
  - `ReaderBuilder::new().has_headers(false).flexible(true)`：不按表头跳过，允许各行字段数不同；
  - 每行字段先 `trim`；**第一列作为 `term`**，为空则跳过；
  - **表头只认第一行**：仅当 `line == 0` 且首列（忽略 ASCII 大小写）为 `term`、`word`、`单词` 或 `词条` 时跳过（`is_header_row`，`wordbook.rs:242-250`）；后面数据行中即使首列是 `word`/`term` 也照常导入；
  - **本程序导出的 4 列行**：若一行至少 4 列且第 3、4 列都能按 `%Y-%m-%d %H:%M:%S` 解析为时间戳（`is_own_export_row` / `is_timestamp`，`wordbook.rs:252-259`），说明它是本程序 `export_csv` 的输出，**只取 `fields[1]` 作为解释**，不把 `created_at`/`updated_at` 拼进去，因此导出再导入解释保持原样；
  - **其它行**（如 `word,meaning` 两列列表或手动整理的多列 CSV）：把第 2 列起的非空字段用换行 `\n` 拼接成 `explanation`；
  - 每行调用 `upsert`，已存在词条会被更新；返回成功导入的行数（跳过的不计）。
  - 已知边界：外部 CSV 若恰好 4 列且后两列长得像时间戳，会被误判为本程序导出、丢弃后两列；非本程序导出但含 4 列及以上的行会把所有后续列拼进解释；导入无事务，中途失败时已导入的行保留（见 9.2 第 8 条）。

### 5.4 Anki 文本格式

- 导出（`export_anki`，Anki「纯文本笔记」风格）：
  - 固定头部三行：
    ```text
    #separator:tab
    #html:true
    #columns:Word	Explanation
    ```
    其中 `#columns` 行里 `Word` 与 `Explanation` 之间是一个制表符（`\t`）。
  - 每条记录：`{term}\t{explanation}`，其中解释里的制表符替换为空格，换行 `\n` 替换为 `<br>`；其余内容不转义。
- 导入（`import_anki` / `import_anki_str`）：
  - 逐行处理；`trim()` 后为空的行跳过；
  - **只跳过已知的 Anki 元信息行**：`is_anki_header`（`wordbook.rs:261-273`）把行 `trim_start()` 并转小写后，若以 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 开头则跳过；`#define`、`#include` 等其它 `#` 词条照常导入；
  - 每行用 `splitn(2, '\t')` 拆成 `term` 与解释两部分；`term` 去首尾空白后为空则跳过；
  - 解释中的 `<br>`、`<br/>`、`<br />` 替换为换行 `\n`，再 `trim`；
  - 每行 `upsert`，返回导入行数。
  - 已知边界：解释中的字面 `<br>` 会被当成换行；导出不处理 `term` 中的制表符/换行；其它 HTML 标签不解析（见 9.2 第 9 条）。

### 5.5 存储位置与降级

- 数据库路径：`settings::wordbook_path()` → `app_data_dir().join("wordbook.db")`。
- 默认 Windows 位置：`%APPDATA%\LexiCode\wordbook.db`；回退规则见 6.3。
- 打开失败（权限、磁盘、路径异常等）时，`LexiCodeApp::new` 捕获错误并回退内存库，状态栏提示「无法打开生词本（{path}），本次会话使用临时内存库：{e}」。内存库功能可用，但退出即丢失。

## 6. 启动与配置

### 6.1 启动流程

1. 初始化全局热键管理器；失败则 `eprintln!` 记录并继续（`manager = None`、`hotkey_ok = false`），不再退出（`main.rs:17-23`）。
2. 注册 `Ctrl+Alt+D`；失败则 `eprintln!` 记录 `hotkey_ok = false`，仍继续启动（`main.rs:26-33`）。
3. 配置 eframe 窗口并调用 `run_native`，创建 `LexiCodeApp`。
4. `LexiCodeApp::new` 加载设置、打开数据库、建立 channel、按需启动热键监听线程、加载生词本列表。
5. 窗口默认显示查词页签；状态栏显示启动阶段产生的错误（数据库回退、热键初始化/注册失败等）；若数据库回退与热键失败同时发生，只显示数据库错误（`app.rs:122-125` 仅在 `status.text` 为空时写入热键提示）。

### 6.2 `settings.json` 字段与默认值

文件位置：`%APPDATA%\LexiCode\settings.json`（`settings::settings_path()`，由 `app_data_dir()` 决定）。`Settings` 结构体带 `#[serde(default)]`，缺失字段按 `Default` 补齐：

| 字段 | 默认值 | 设置页控件 | 说明 |
| --- | --- | --- | --- |
| `api_key` | `""` | 单行输入框，默认掩码；「显示」复选框可切换明文 | 保存时 `trim`；请求中以 `Authorization: Bearer <api_key>` 发送。仅保存在本机 `settings.json`。 |
| `base_url` | `https://api.deepseek.com`（`DEFAULT_BASE_URL`） | 单行输入框 | 保存时 `trim`，为空则回填默认值；请求地址由 `endpoint()` 拼接。 |
| `model` | `deepseek-flash`（`DEFAULT_MODEL`） | 单行输入框 | 保存时 `trim`，为空则回填默认值；请求体 `"model"` 使用 `settings.model.trim()`。 |
| `max_tokens` | `1200` | Slider，范围 `200..=4000` | 请求体 `"max_tokens"`；`ping()` 固定用 1，不受此值影响。 |
| `temperature` | `0.2` | Slider，范围 `0.0..=1.5`，两位小数 | 请求体 `"temperature"`。 |
| `auto_save` | `false` | 复选框「解释成功后自动保存」 | 为真时，每次 LLM 解释成功后在 UI 线程 `upsert` 入库。 |
| `thinking` | `false`（关闭） | 复选框「开启深度思考」+ 灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」 | 仅 DeepSeek 官方接口的请求体附加 `"thinking": {"type": "enabled" 或 "disabled"}`（本字段为真时 `enabled`，否则 `disabled`）；非官方端点不发送该字段，开关不生效。`ping` 同样遵循。开启后模型耗时/token 消耗可能明显增加，仍受 120 秒超时与 `max_tokens` 限制。 |

`settings.json` 完整示例（字段顺序与 `Settings` 定义一致，由 `Settings::save()` 以 `serde_json::to_string_pretty` 写出）：

```json
{
  "api_key": "",
  "base_url": "https://api.deepseek.com",
  "model": "deepseek-flash",
  "max_tokens": 1200,
  "temperature": 0.2,
  "auto_save": false,
  "thinking": false
}
```

其中 `api_key` 仅为占位空串，不要提交真实 Key；缺失字段按 `Default` 补齐，未知字段在反序列化时被忽略（见 `tests/settings_integration.rs`）。

- `Settings::load()`（`settings.rs:39-63`）：读取并解析 `settings_path()`；读取或解析失败则用 `Settings::default()`。解析成功后，若 `base_url.trim()` 为空则回填 `DEFAULT_BASE_URL`、若 `model.trim()` 为空则回填 `DEFAULT_MODEL`（`settings.rs:46-53`，避免手改配置删空字段后 `endpoint()` 拼出相对地址）。随后若 `api_key.trim()` 为空，尝试读取环境变量 `DEEPSEEK_API_KEY`，非空则填入内存中的 `settings.api_key`（不写回文件；但之后在设置页点保存会把该值随草稿写入 `settings.json`，见 9.2 第 13 条）。环境变量仅在 `settings.json` 的 Key 为空时生效；`base_url`、`model` 没有环境变量兜底。
- `Settings::save()`（`settings.rs:65-72`）：`create_dir_all(parent)` 后以 `serde_json::to_string_pretty` 写入 `settings.json`。
- `endpoint()`（`settings.rs:78-85`）：对 `base_url` 做 `trim().trim_end_matches('/')`；若结果以 `/chat/completions` 结尾则原样使用，否则追加 `/chat/completions`。所以既支持填 `https://api.deepseek.com`，也支持填完整 endpoint（含或不含末尾 `/`）。
- 设置页按钮：
  - 「保存设置」：`save_settings()`；
  - 「恢复默认」：把 `draft` 重置为 `Settings::default()`，只改草稿，不自动保存；
  - 「保存并测试连接」：先 `save_settings()`，再 `test_connection(ctx)` 启动线程调用 `llm::ping(&settings)`；
  - 设置页同时显示当前热键、`settings.json` 路径与 `wordbook.db` 路径。
- 设置页表单依次为：API Key（含「显示」复选框）、Base URL、模型、max_tokens Slider、temperature Slider、自动加入生词本复选框、思考模式（复选框「开启深度思考」+ 灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」）；`draft.thinking` 随 `save_settings` 写入。
- 切到设置页签时会把 `draft` 重置为当前 `settings` 的克隆；未保存的草稿在切换页签后可能丢失。

### 6.3 数据路径回退逻辑

`app_data_dir()` 按以下顺序选择目录：

1. 环境变量 `APPDATA` 存在 → `%APPDATA%\LexiCode`（Windows 常规路径）；
2. 否则取 `USERPROFILE`，不存在再取 `HOME` → `<home>/.lexicode`；
3. 都不存在 → 当前工作目录下的 `./.lexicode`。

`settings.json` 与 `wordbook.db` 都放在该目录下。

### 6.4 连接测试

- 按钮「保存并测试连接」先保存设置，再启动线程执行 `llm::ping(&settings)`：校验 API Key 与模型名后，向 `endpoint()` 发送 `messages = [{"role": "user", "content": "ping"}]`、`max_tokens = 1` 的请求。请求体经同一个 `build_payload` 构造：DeepSeek 官方接口下 `ping` 同样会带 `thinking`（默认 `{"type": "disabled"}`；若 `settings.thinking == true` 则为 `"enabled"`），非官方端点不带；返回 400/422 且响应体提到 `thinking` 时同样会去字段重试一次。因此 `ping` 并不绕过思考开关，开启思考后连接测试也可能变慢。
- `ping` 只检查 HTTP 成功与响应为合法 JSON，不检查 `choices` 内容；成功提示「连接成功：API Key、Base URL 与模型都可用」，失败提示「连接失败：{e}」。
- 测试线程由 `testing` 标志防重入；测试期间按钮禁用并显示「测试中…」。

## 7. UI 与简易 Markdown 渲染

### 7.1 三页签

- **查词**（默认）：输入框（提示「输入单词或代码标识符，例如 getUserById」）+「解释 / 查询中…」按钮；当 `split_identifier(&input)` 多于 1 段时显示「拆分」标签与各段 chip；操作按钮「朗读」「加入生词本」「重新解释」「复制解释」「从剪贴板取词」；`pending` 时显示 spinner；下方可滚动区域渲染解释或使用说明。
- **生词本**：搜索框（仅按 `term` 做大小写不敏感子串过滤，不搜索解释内容）、条数「共 N 条」、导入/导出按钮；列表按 `list()` 顺序显示每条词条的 `term`、`updated_at`、解释预览（`preview`，最多 90 字符）以及「查看」「朗读」「删除」按钮；空库/无匹配有对应提示。导入/导出通过 `rfd::FileDialog` 选择文件：CSV 过滤器为 `csv`/`txt`，Anki 为 `txt`/`tsv`，导出默认文件名分别为 `lexicode-wordbook.csv`、`lexicode-anki.txt`。
- **设置**：见 6.2。
- 顶部栏：标题「LexiCode」、副标题「AI 编程词典」、右侧「查词 / 生词本 / 设置」页签；底部状态栏：左侧状态信息（错误为红色），右侧固定显示「热键 Ctrl+Alt+D」。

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
| UI Automation 取词 | **未实现**。当前 0.1 只有「模拟 Ctrl+C + 读剪贴板」（`capture.rs`）；无 `TextPattern`、无焦点元素读取、无 UIA 回退。B8 调研文档已落盘：`docs/uia-research.md`。其结论：0.1 继续以 Ctrl+C 为主（已实现基线）；推荐目标管道为 **UIA TextPattern 取选区 → 失败回退模拟 Ctrl+C（仅接受剪贴板序列变化）→ 再失败改为显式「从剪贴板取词」或手动输入**；P1 先加固 Ctrl+C 语义（无选区不返回旧剪贴板、等待修饰键释放、自窗口/终端风险、更明确的失败文案），P2 再引入 UIA-first；UIA 需新增 COM/`Win32_UI_Accessibility` 相关依赖或封装 crate，并做真机矩阵。引用以 `docs/uia-research.md` 为准。 | 新增 UIA 取词模块（独立 MTA 线程）；`capture::copy_selection` 作为兜底；`start_capture` 取词线程改为按「UIA → Ctrl+C → 显式剪贴板」顺序；P1 加固项可先在现有 `capture.rs`/`app.rs` 实现。 |
| 热键可配置 | **未实现**。热键固定为 `main.rs` 中硬编码的 `Ctrl+Alt+D`；`HOTKEY_LABEL` 是 `app.rs` 里的 UI 展示常量；`Settings` 没有热键字段，也没有运行时重新注册逻辑。 | `Settings` 增加字段 + 设置页；`main.rs` 注册流程与热键监听线程的重新绑定。 |
| 流式输出 | **未实现**。`llm::request` 请求体固定 `"stream": false`，使用 `reqwest::blocking` 等待完整 JSON；UI 只显示 spinner，不支持逐段渲染或中途取消。 | 改为流式 HTTP + SSE 解析；UI 增量更新 `result`；`request`/`explain` 接口调整。 |
| 深度思考（`thinking`） | **已实现（0.1，2026-12-19 21:15–21:16）**。`Settings.thinking`（默认 `false`）+ 设置页「思考模式」复选框；`sends_thinking_flag` 判定为 DeepSeek 官方接口时，`build_payload` 才附加 `thinking: {"type": "enabled" 或 "disabled"}`，非官方端点不发送；官方接口返回 400/422 且响应体小写含 `thinking` 时自动去字段重试一次；`ping` 同样遵循（默认带 `disabled`）。无流式输出，开启后耗时/token 消耗可能明显增加且仍受 120 秒超时限制；真实思考效果与超时表现未在 A3 验证。 | 扩展 `sends_thinking_flag` 以覆盖其它支持该字段的端点；若要展示推理过程需解析额外响应字段（当前只读 `choices[0].message.content`）。 |
| 托盘图标 / 单实例 | **未实现**。没有系统托盘、最小化到托盘、关闭窗口后驻留或开机自启；也没有单实例锁，重复启动时后启动实例可能热键注册失败。 | `main.rs` 窗口/生命周期配置；新增单实例与托盘依赖（需先经 Codex/用户同意加依赖）。 |
| 安装包 / 图标 | **未实现（安装器与图标）**。当前发布产物是单文件 exe 的 zip 压缩包（见下一条 Release）；`NativeOptions` 未设置窗口图标，无 MSI/NSIS 安装器配置。 | `Cargo.toml` 资源、`NativeOptions` 图标、安装器配置。 |
| CI 与 Release 工作流 | **已落地，未在 GitHub runner 实跑**。`.github/workflows/ci.yml`：`windows-latest` 上依次 fmt → clippy `-D warnings` → test → build，使用 `--locked` 与 `Swatinem/rust-cache`；`.github/workflows/release.yml`：`v*` tag 触发，zip 含 exe/LICENSE/README 与 `.sha256`，打包脚本本地实测通过。本机 21:20:34 重新构建 release exe（11,614,720 B）并启动验证成功（PID 31464，标题 `LexiCode`）。 | 首次 push/PR 后观察 runner 结果；本机验证不能替代 runner 验证；发 tag 前核对版本号与 README/文档。 |
| 集成测试 | **已落地**。`src/lib.rs` 已在 A2 拆出并导出 7 个模块；B7 新增 `tests/term_integration.rs`（10 例）、`tests/wordbook_integration.rs`（12 例）、`tests/settings_integration.rs`（6 例），B-续3（lead 21:26）新增 `tests/regression_integration.rs`（6 例），共 34 个集成用例，通过 `lexicode` 库公开接口调用；2026-12-19 21:26 实测 `cargo test --locked` 58 passed（24 单元 + 34 集成）。部分辅助函数（`build_user_prompt`、`clean_captured`、`render_markdown`、`preview`、`inline_segments`、`build_payload`、`sends_thinking_flag`）仍是模块私有，继续由模块内单元测试覆盖；集成测试只测公开契约。 | 新增行为优先加到 `tests/*.rs`（只新增测试文件，不改 `src`）；若需覆盖私有纯函数，需由 Codex 调整可见性或走单元测试。 |
| 开机自启 | **未实现**（`AGENTS.md` 列为后续功能）。 | 安装/注册表或启动项设置；设置页开关。 |
| schema 迁移 | **未实现**。仅 `CREATE TABLE/INDEX IF NOT EXISTS`，无版本号与迁移。 | `Wordbook::from_conn` 增加迁移步骤。 |

## 9. 待同步与已知问题

### 9.1 待同步（外部状态与并行任务）

- **A3 真机冒烟待完成**：全局热键注册/监听、`SendInput` 模拟 Ctrl+C、剪贴板轮询时序、PowerShell TTS 的语音与中断、文件对话框、thinking 的真实接口行为等只在源码层面确认；运行效果以 A3 结果为准。若 A3 暴露行为差异，需同步本文对应小节。
- **A4 已确认（release 构建）**：Codex 21:16 确认 `cargo build --release` 通过、exe 启动成功且窗口标题为 `LexiCode`（lead 21:14 同步）；21:20:34 再次 `cargo build --release --locked` 生成 release exe（11,614,720 B）并启动 `lexicode.exe`（PID 31464）做真机验证，窗口标题 `LexiCode`（lead 21:21 同步；本文作者用只读命令核对了 exe 大小/时间与该进程窗口标题，未重复运行构建）。
- **B7 测试与 B3/B4 工作流**：`tests/` 已落地 4 个文件、34 个集成用例（B7 的 `term_integration.rs` 10、`wordbook_integration.rs` 12、`settings_integration.rs` 6，以及 B-续3 的 `regression_integration.rs` 6）；2026-12-19 21:26 lead/Codex 实测 `cargo test --locked` **58 passed（24 单元 + 34 集成）**，`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 通过（exit 0），`cargo build --release --locked` 此前于 21:20:34 通过（lead/Codex 报告；本文作者未运行）。`.github/workflows/ci.yml` 与 `.github/workflows/release.yml` 已存在，但**均未在 GitHub runner 实跑**，**尚无 GitHub Release 发布包**；runner 结果待首次 push/PR 与 tag 验证。历史状态：A2 阶段仅有单元测试；B7 于 21:13 合入 28 个集成用例，21:15–21:16 新增 thinking 后单元测试共 21 个（21:16 实测 49 passed = 21 单元 + 28 集成）；21:19–21:20 修复批次后单元测试共 24 个（52 passed = 24 单元 + 28 集成）；B-续3 新增 6 个回归集成测试后为 58 passed（24 单元 + 34 集成）。
- **深度思考（thinking，21:15–21:16，Codex）**：`src/settings.rs` 新增 `Settings.thinking`（默认 `false`）；`src/app.rs` 设置页新增「思考模式」复选框与灰色提示；`src/llm.rs` 新增 `sends_thinking_flag`、`build_payload`，仅 DeepSeek 官方接口发送 `thinking: {"type": "enabled" 或 "disabled"}`，官方接口 400/422 且响应体提及 `thinking` 时去字段重试一次；`ping` 同样带 `thinking`（默认 `disabled`）。新增 3 个 payload 单元测试，`llm.rs` 现 7 个单测；`tests/settings_integration.rs` 的 `Settings` 字面量补了 `thinking: false`。21:19–21:20 修复未改变 thinking/重试逻辑；本文与 `docs/PROMPT.md` 已按 21:21 源码同步；该特性**尚未在 A3/真实 DeepSeek 接口上验证**（是否接受字段、耗时、超时、返回内容形态均待联调）。
- **21:19–21:20 修复批次（Codex）**：`settings::load()` 回填空白 `base_url`/`model`；`llm::explain` 对非空且 `finish_reason == "length"` 的内容追加截断警告；`wordbook` 修复 CSV 往返/表头误判与 Anki `#` 词条误丢（新增 3 个单测）；`tts` 加 `CREATE_NO_WINDOW` 并在退出时结束朗读子进程；`main` 热键管理器初始化失败仍开窗口；`app` 取词后置前聚焦、丢弃过期结果、`auto_save` 失败不再中断消息循环。已修复项与剩余项见 9.2。
- **B-续3 回归集成测试（lead，21:26）**：新增 `tests/regression_integration.rs`（6 例），覆盖 CSV 精确往返/多次往返稳定、`word`/`term` 数据行保留、Anki 跳过 6 个元信息头并保留 `#define`/`#include`、`Settings.thinking` 序列化与默认 `false`、旧版无 `thinking` 的 `settings.json` 反序列化。仅新增测试文件，未改 `src/**`；集成测试由 28 增至 34、总数 58。
- **默认模型名 `deepseek-flash`**：`src/settings.rs` 的 `DEFAULT_MODEL`。`docs/分工详情单.md` 的「待确认事项」仍列有默认模型名待用户确认；若最终模型名调整，需要同步源码默认值与文档。
- **并行交付物**：`README.md` 与 `docs/uia-research.md` 均已落盘（分别由 readme-docs、uia-research 产出；本文未逐段核对全文）。第 8 节与 9.2 第 3 条已按 `docs/uia-research.md` 的结论摘要（0.1 保留 Ctrl+C 基线、P1 加固、P2 再 UIA-first）更新；若该文档后续修改或与本文表述不一致，以 `docs/uia-research.md` 为准并同步本文。`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/issues-from-dsh.md`、`docs/分工详情单.md` 由 lead/readme-docs 维护，本 agent 只改 `docs/ARCHITECTURE.md` 与 `docs/PROMPT.md`（B-续1 清单见 `docs/分工详情单.md` §13）。
- **本文作者未执行**：未运行 `cargo`、未调用真实 LLM、未做真机冒烟；文中带实测数字或命令结果的结论来自 `AGENTS.md`、`docs/分工详情单.md` 与 lead 在 21:13–21:27 的状态同步（含 Codex 21:16、21:20–21:21 与 lead 21:26 实测记录）；本文作者仅用只读 PowerShell 核对 exe 大小/修改时间、PID 31464 的进程窗口标题、各测试文件的 `#[test]` 数量与 `.gitignore` 内容。thinking 的模型侧行为未经本 agent 验证。

### 9.2 源码审阅观察（仅记录，未修改 `src/**`）

以下为阅读 2026-12-19 21:21 源码与 21:26 测试清单时发现的边界行为，供 Codex 评估；未经运行验证，不构成对 A2/A3 结论的否定。先列已修复/已确认项，再列仍存在或残余的边界。21:35 按 21:33 `app.rs` 的窗口恢复原生实现补充了第 16 条与 9.1 的对应行；21:41 按 21:38–21:39 的 `capture.rs`/`app.rs` 同步了取词与热键线程改动，并更新第 1、2、3、4、16 条及 `start_lookup` 行号。

**已修复 / 已确认（21:19–21:20 修复批次 + B-续1 核对）**

- **热键取词后自动置前聚焦（`app.rs`）**：全局热键监听线程（`app.rs:130-151`）在收到 `Pressed` 后**直接同步取词**，紧接着调用 `restore_window_now()`（`app.rs:876-881`）→ `restore_window_native()`（`app.rs:884-906`：`FindWindowW` 按标题 `LexiCode` 查主窗口 → `IsIconic` 决定 `ShowWindow(SW_RESTORE)` 还是 `SW_SHOW` → `SetForegroundWindow`），随后发送 `Captured`；这是唯一的窗口恢复调用点（21:43 起移除了 `show_window` 二次恢复与非 Windows `ViewportCommand` 回退，非 Windows 下 `restore_window_now` 为空操作），因此 Windows 上窗口从最小化/后台恢复并聚焦。21:33 由纯 `ViewportCommand::Minimized(false)`（对已最小化窗口不生效）改为 Win32 原生恢复，`Cargo.toml` 新增 `Win32_UI_WindowsAndMessaging`；21:38–21:39 为解决「窗口最小化时 `update()` 不运行、先通知 UI 会卡住」，改为热键线程内取词并恢复窗口，`app.rs` 由 1114 行降到 1104 行（`HotkeyPressed`、`start_capture`、`capture_running` 已移除）；21:43 进一步降到 1087 行（移除 `show_window`，拆分 `status_bar`/`test_connection`）；21:46 因生词本页「朗读」补状态提示增至 1090 行。残余边界见下方第 16 条。
- **过期的在途结果被丢弃（`app.rs`）**：`Explained` 分支先清 `pending`，再比较 `term != normalize_term(&self.input)`，不一致则 `continue`（`app.rs:299-303`），旧结果不会覆盖当前词条或写库；残余边界见下方第 2 条。
- **`auto_save` 失败不中断消息循环（`app.rs`）**：`upsert` 失败时显示「自动加入生词本失败：{e}」，保留本次解释（`in_book = false`），并 `continue` 处理同一帧后续消息（`app.rs:310-319`）。
- **CSV 4 列导出往返不拼时间戳（`wordbook.rs`）**：`import_csv` 识别本程序导出的 4 列行（`is_own_export_row`，`wordbook.rs:252-259`：`len >= 4` 且第 3、4 列匹配 `%Y-%m-%d %H:%M:%S`），只取 `fields[1]` 作为解释（`wordbook.rs:163-175`）；新增单测 `csv_roundtrip_does_not_append_timestamps_to_explanation`（`wordbook.rs:373`）与集成测试 `csv_export_import_preserves_explanation_exactly`、`csv_export_import_roundtrip_is_stable_across_repeated_passes`。
- **CSV 表头只认第一行（`wordbook.rs`）**：`is_header_row` 仅当 `line == 0` 且首列为 `term`/`word`/`单词`/`词条` 时跳过（`wordbook.rs:242-250`）；数据行中的 `word`/`term` 照常导入；新增单测 `csv_import_keeps_data_rows_that_look_like_header_words`（`wordbook.rs:392`）与集成测试 `csv_data_rows_named_word_or_term_are_kept`。
- **Anki 只跳过 6 个元信息前缀（`wordbook.rs`）**：`is_anki_header`（`wordbook.rs:261-273`）只跳过 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:`；`#define`/`#include` 等按词条导入；新增单测 `anki_import_keeps_hash_terms`（`wordbook.rs:404`）与集成测试 `anki_import_skips_metadata_headers_and_keeps_hash_terms`。
- **`finish_reason == "length"` 截断警告（`llm.rs`）**：`content` 非空且 `finish_reason == "length"` 时，在末尾追加 `⚠️ 输出达到 max_tokens 上限，可能被截断…`（`llm.rs:70-76`），不再静默展示截断内容；残余边界见下方第 7 条。
- **空 `base_url`/`model` 回填（`settings.rs`）**：`Settings::load()` 在解析后回填空白 `base_url`/`model`（`settings.rs:46-53`），手改配置删空字段后不再得到相对 `endpoint()` 或空模型校验错误。
- **TTS 不闪控制台且退出即停（`tts.rs`）**：`CREATE_NO_WINDOW`（`tts.rs:8-10,104-105`）；`Speaker` 内部改为 `Arc<SpeechHandle>`，`SpeechHandle::drop` 在最后一个 `Speaker` 释放时 `kill` + `wait` 当前子进程（`tts.rs:16-37`）。
- **热键管理器初始化失败仍开窗（`main.rs` / `app.rs`）**：`GlobalHotKeyManager::new()` 或注册失败都只记录 `hotkey_ok = false`，窗口照常打开并在状态栏提示（`main.rs:17-33`、`app.rs:122-125`）；不再 `exit(1)`。
- **`start_lookup(force)`（`app.rs`）**：`start_lookup(ctx, raw, force)`（`app.rs:215`）在 `force=false` 时先查生词本缓存（命中且解释非空即展示，`app.rs:229-241`）；`force=true` 绕过缓存直接请求模型，由「重新解释」按钮传入（`app.rs:497`）；`pending` 在缓存命中之后检查（`app.rs:243-246`）。此行为在 A2 已实现，B-续1 核对确认。

**仍存在 / 残余边界（重新编号）**

1. **热键只在启动时注册一次，失败提示可能被覆盖（`main.rs` / `app.rs`）**：运行期间没有重新注册或注销路径，`HotKeyState::Pressed` 之外的事件（如释放）被忽略；注册失败后只能「从剪贴板取词」。`LexiCodeApp::new` 只在 `status.text.is_empty()` 时写入热键失败提示（`app.rs:122-125`），若同时发生生词本打开失败，界面只显示数据库错误。
2. **查询状态机的窄竞态仍在（`app.rs`）**：`start_lookup` 在 `pending` 检查之前就写 `self.input = term`（`app.rs:223-246`）；若 A 查询在途时提交 B（被「上一个查询还没结束」拒绝），A 的结果到达时会因 `term != normalize_term(&self.input)` 被当成过期结果丢弃，用户需重新提交 B。另外 `Explained` 在词条匹配校验之前先执行 `pending = false`（`app.rs:299-303`），旧查询的过期结果可能提前清掉新查询的 `pending`（结果本身会被丢弃，不会覆盖当前词条）。
3. **剪贴板不恢复与无选区取旧值（`capture.rs`）**：`copy_selection` 模拟 Ctrl+C 会覆盖用户剪贴板且不写回；21:38 已先等修饰键松开（最多 800 ms）再发送 Ctrl+C，并在剪贴板仍为空时返回明确错误（`capture.rs:21-87`）。但无选区且旧剪贴板非空时，读取循环未检查序列号是否变化（`capture.rs:50-62`），仍可能把旧内容当成本次取词结果；终端误中断、管理员窗口 UIPI 限制等 P1 风险见 `docs/uia-research.md`；0.1 保留 Ctrl+C，后续按 UIA-first 改造。
4. **`Speaker::stop` 仍未接入 UI（`tts.rs` / `app.rs`）**：已有 `stop()`（`tts.rs:118-125`）与退出时 `Drop` 杀进程，但界面没有「停止朗读」按钮，`app.rs` 只调用 `speaker.speak`（`app.rs:486,651`；生词本页朗读成功时状态栏显示「正在朗读「…」」）；运行期间只能靠再次朗读或退出打断。
5. **`normalize_term` 会吃掉泛型尾括号（`term.rs`）**：`trim_matches` 把首尾 `<>` 当作标点（`term.rs:6-35`），例如 `normalize_term("Vec<T>") == "Vec<T"`，尾部泛型参数丢失 `>`；`()`/`[]`/`{}` 同样会被从两端 trim（`foo()` → `foo` 通常是期望，但也会改变 `arr[]` 等写法）；`“`/`”` 等弯引号不在清理集合中（`term.rs:137-140` 的测试明确保留）。
6. **`thinking` 判定与重试的边界（`llm.rs`）**：`sends_thinking_flag` 对 `base_url.trim().to_ascii_lowercase()` 只做 `contains("://api.deepseek.com")` / `starts_with("api.deepseek.com")` 判断（`llm.rs:101-104`），不解析 URL host：形如 `https://api.deepseek.com.example.test` 或把官方地址放在路径/查询里的代理会被误判并发送 `thinking`；其它域名/IP 访问官方服务则不会带。400/422 去字段重试只以「响应体转小写含 `thinking`」为条件（`llm.rs:135-148`），若错误文本碰巧提到该词但根因无关仍会多一次请求；重试仅一次。开启思考后只读取 `choices[0].message.content`（`llm.rs:58-76`），不解析 `reasoning_content` 等推理字段；120 秒总超时与 `max_tokens` 对思考模式可能偏紧；重试分支与真实思考行为无自动化/真机覆盖。
7. **截断警告的残余边界（`llm.rs` / `app.rs`）**：仅当 `content` 非空且 `finish_reason == "length"` 时追加一次性警告（`llm.rs:70-76`）；若服务端未给 `length` 或截断原因不同，仍会静默展示不完整内容。警告文本拼在 `result` 尾部，开启 `auto_save`（或手动「加入生词本」）时会一并写入生词本，之后缓存命中/「查看」仍带警告，直到「重新解释」刷新。
8. **CSV 导入启发式与无事务（`wordbook.rs`）**：`is_own_export_row` 只要「至少 4 列且第 3、4 列匹配 `%Y-%m-%d %H:%M:%S`」就按本程序导出处理，外部 CSV 若恰好 4 列且后两列是时间戳格式会被丢弃后两列；非本程序导出的 4 列以上数据会把第 2 列起全部非空字段用换行拼进解释。导入逐行 `upsert`、无事务，中途失败时已导入行保留。
9. **Anki 导入/导出的剩余边界（`wordbook.rs`）**：只识别 6 种元信息前缀，其它以 `#` 开头的行会当作词条（为保留 `#define`/`#include` 的设计，但普通注释 `# note` 也会被导入）；导出只把解释中的 `\t` 替换为空格、`\n` 替换为 `<br>`，不转义解释中字面的 `<br>`（再导入会变成换行），不处理 `term` 中的 `\t`/换行；导入只识别 `<br>`、`<br/>`、`<br />` 三种写法。
10. **Markdown 渲染器不校验配对（`app.rs`）**：`**` 与反引号只做状态翻转，未配对时标记被吞掉且后续文本沿用当前粗体/代码状态，格式异常的模型输出可能污染后续整段；不支持表格、围栏代码块、链接等（见 7.2）。
11. **SQLite 细节（`wordbook.rs`）**：`COLLATE NOCASE` 只折叠 ASCII 大小写；`created_at`/`updated_at` 为本地时间秒级精度，同秒多次 upsert 的排序由 `id DESC` 兜底；无 schema 版本与迁移（仅 `CREATE ... IF NOT EXISTS`）；无事务；单连接只在 UI 线程使用，无并发访问设计。
12. **非 Windows 降级（`capture.rs` / `tts.rs`）**：`capture::send_ctrl_c` 在非 Windows 返回错误，`copy_selection` 仍会尝试读剪贴板；`tts.rs` 直接调用 PowerShell，非 Windows 下 `speak` 报「无法启动 Windows 朗读引擎…」；窗口恢复自 21:43 起在非 Windows 为空操作（需手动切回）。项目目标平台为 Windows。
13. **`DEEPSEEK_API_KEY` 兜底会被写回文件（`settings.rs` / `app.rs`）**：`Settings::load()` 在文件 Key 为空时把环境变量填入内存中的 `api_key`（`settings.rs:55-61`）；`LexiCodeApp::new` 将其克隆进 `draft`，之后用户在设置页点「保存设置」/「保存并测试连接」会把该环境变量值写进 `settings.json`（`app.rs:193-213`），与「环境变量仅兜底」的直觉不符；README 已提示注意。
14. **`.gitignore` 未覆盖本地数据文件**：当前仅忽略 `/target/`、`*.pdb`、`*.rs.bk`、`.DS_Store`、`/lexicode-wordbook.csv`；若使用 `./.lexicode` 回退目录，或把 `settings.json`、`wordbook.db`、`lexicode-anki.txt` 放在仓库内，可能被误提交（其中 `settings.json` 可能含 API Key，风险最高）。
15. **托盘、单实例与开机自启未实现**：无系统托盘/最小化到托盘/关闭驻留/开机自启，也没有单实例锁；重复启动时后启动实例可能因热键注册失败而只能手动取词（但现在会正常开窗并提示，见第 1 条与第 8 节）。
16. **窗口恢复的残余边界（`app.rs`）**：`restore_window_native()` 通过 `FindWindowW(None, "LexiCode")` 按标题查找主窗口（`app.rs:893`），多实例同时运行或窗口标题变化时会命中错误/找不到窗口，失败时静默返回；`SetForegroundWindow`（`app.rs:903`）受 Windows 前台锁定策略限制，后台进程在部分场景可能无法真正抢到前台，且未调用 `SetWindowPos(HWND_TOPMOST)` 或 `ShowWindowAsync`；`restore_window_now()` 现在只在热键线程调用一次（`app.rs:143`），连续两次按热键时第二次会排在第一次取词（含最多 800 ms 修饰键等待）之后才处理；非 Windows 下 `restore_window_now` 为空操作，窗口不会自动恢复（需手动切回）。21:43 已移除 `show_window` 并把说明注释并入热键线程（`app.rs:137-141`），`clean_captured` 的文档注释在其上方（`app.rs:907`）。上述行为需在 A3 真机（最小化后按热键、其它程序全屏/前台时按热键、多实例、连续两次取词）验证。

### 9.3 测试现状

2026-12-19 21:26 lead/Codex 实测、21:34、21:40、21:44 与 21:49 lead 按最新源码复跑：`cargo test --locked` **58 passed（24 个单元测试 + 34 个集成测试）**；`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 通过（exit 0），`cargo build --release --locked` 于 21:20:34 通过并生成 release exe（11,614,720 B），启动验证成功（PID 31464，标题 `LexiCode`）（lead/Codex 报告；本文作者未自行运行 `cargo`，仅用只读命令核对 exe 元数据、进程窗口标题与各测试文件的 `#[test]` 数量）。21:33 Codex 把 `show_window` 的 Windows 实现改为 Win32 原生恢复（`app.rs` 1079→1114 行、`Cargo.toml` 新增 `Win32_UI_WindowsAndMessaging`）；21:38–21:39 Codex 又把取词移到热键线程并新增修饰键等待（`capture.rs` 137 行、`app.rs` 1104 行），改为热键线程内先取词再恢复窗口、移除 `HotkeyPressed`/`start_capture`/`capture_running`，21:39:59 重建 release exe（11,608,064 B）并启动 PID 31648；21:43 Codex 精简重构（移除 `show_window` 与非 Windows `ViewportCommand` 回退，窗口恢复只在热键线程做一次，拆出 `status_bar`/`test_connection`，`app.rs` 1087 行），21:43:51 重建 release exe（11,608,064 B）并启动 PID 23460；21:46 Codex 给生词本页「朗读」补「正在朗读「…」」状态提示（`app.rs` 1090 行），21:46:55 重建 release exe（11,608,576 B）并启动 PID 26972，21:49 lead 复跑 `cargo test --locked`（58 passed）/`fmt --check`/`clippy -D warnings` 全通过；21:34、21:40、21:44 与 21:49 复跑 `cargo test`/`fmt --check`/`clippy -D warnings` 仍全部通过；21:40 未重做 release 构建（Codex 的 exe 正在运行，Windows 上会锁定文件）。历史状态：A2 阶段仅有单元测试；B7 于 21:13 合入 28 个集成用例；21:15–21:16 新增 thinking 后单元测试共 21 个（21:16 实测 49 passed = 21 单元 + 28 集成）；21:19–21:20 修复批次为 `wordbook.rs` 新增 3 个单测，单元测试共 24 个（52 passed = 24 单元 + 28 集成）；B-续3（lead 21:26）新增 `tests/regression_integration.rs` 6 例后为 58 passed（24 单元 + 34 集成）。当前测试分布如下。

**单元测试（模块内 `#[cfg(test)]`，共 24）**

| 模块 | 测试数 | 覆盖点 |
| --- | --- | --- |
| `src/llm.rs` | 7 | `build_user_prompt` 对标识符追加拆分推测、简单单词不追加；OpenAI 错误响应解析；缺少 API Key 时不发网络请求；`build_payload`：官方接口默认 `thinking.type = "disabled"`、`thinking = true` 时为 `"enabled"`、非官方端点（如 `https://dashscope.aliyuncs.com/compatible-mode/v1`）即使开启也不含 `thinking` 字段 |
| `src/app.rs` | 4 | `clean_captured` 只保留首个非空行并按 200 字符截断；行内粗体/代码解析；`preview` 去掉标题标记并截断 |
| `src/wordbook.rs` | 8 | upsert/find 大小写不敏感且不新增行；删除与列表顺序；CSV 往返；CSV 表头跳过与简单两列列表；Anki 往返（含 `<br>` 与换行）；CSV 往返不把时间戳拼进解释（`wordbook.rs:373`）；CSV 数据行中的 `word`/`term` 不被当表头丢弃（`wordbook.rs:392`）；Anki 保留 `#define`/`#include` 词条（`wordbook.rs:404`） |
| `src/term.rs` | 5 | camelCase、缩写边界、snake/kebab、标点清理（含弯引号保留）、朗读形式 |
| `src/capture.rs`、`src/settings.rs`、`src/tts.rs`、`src/main.rs` | 0 | 涉及系统 API/GUI/子进程，无单元测试；`settings` 的公开行为另由集成测试覆盖，`capture`/`tts`/`main` 仍待 A3 冒烟覆盖 |

**集成测试（`tests/`，通过 `lexicode` 库公开接口，共 34）**

| 文件 | 用例数 | 覆盖点（依据测试函数名、源码阅读与 lead 报告；`regression_integration.rs` 已逐条阅读） |
| --- | --- | --- |
| `tests/term_integration.rs` | 10 | `normalize_term` 的首尾空白/半角与全角标点清理、内部文本保留；`split_identifier` 的空输入/分隔符、camel/Pascal/snake/kebab、缩写边界、数字与混合分隔符、Unicode；`spoken_form`；`has_cjk` |
| `tests/wordbook_integration.rs` | 12 | 内存库 upsert/find/count；`term` 去空白与原地更新；拒绝空词条；`list` 按更新时间排序；按 id/term 删除；文件库跨重开持久化；CSV 特殊字符往返、重复导入更新、表头跳过与多列拼接；Anki 往返、`import_anki_str` 注释/空行/`<br>`；导入导出路径不存在时报错 |
| `tests/settings_integration.rs` | 6 | 默认值与文档一致；`has_api_key` 忽略纯空白 Key；`endpoint` 各种 `base_url` 形态；`settings.json` 往返及缺失/未知字段容忍（`Settings` 字面量含 `thinking: false`）；数据路径位于应用目录下；热键标签为 `Ctrl+Alt+D` |
| `tests/regression_integration.rs` | 6 | B-续3 新增（lead 21:26）：CSV 精确往返（含换行/逗号/引号/制表符、空解释、含逗号词条）；连续 3 次导入→再导出→导入后解释不变长；`word`/`term` 数据行保留；Anki 跳过 6 个元信息头（`#separator:`/`#html:`/`#columns:`/`#notetype:`/`#deck:`/`#tags:`）并保留 `#define`/`#include`（`<br>` 转换行）；`Settings.thinking` 默认 `false`、序列化显式含 `thinking: false`、`thinking=true` 往返；旧版无 `thinking` 的 `settings.json` 反序列化默认 `false`，仅含 `api_key` 时回落到默认值。只走公开 `lexicode::wordbook` / `lexicode::settings` API，不启 GUI、不读写 `%APPDATA%\LexiCode`，临时文件在 OS 临时目录并清理。 |

集成测试只通过 `lexicode` 库的公开接口调用，不依赖 GUI 或真实网络/LLM；`capture`、`tts`、`main`、`length` 截断警告、触发式 400/422 重试及真实模型调用不在自动化测试覆盖范围内，需 A3/联调验证。所有现有测试均不访问真实 LLM 或网络（`llm.rs` 的缺 Key 测试在 `validate` 阶段就返回错误；3 个 thinking 测试只调用 `build_payload` 构造 JSON，不发请求）。thinking 的真实接口行为（字段是否被接受、开启后耗时与超时、返回形态）以及 400/422 重试分支没有自动化覆盖，待 A3/联调。
