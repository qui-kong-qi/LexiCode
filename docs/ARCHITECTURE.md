# LexiCode 架构说明（v0.3）

> 文档性质：当前仓库的架构与实现说明（面向维护者）。
>
> 适用版本：`Cargo.toml` 版本 `0.3.0`（`build.rs` 的 VERSIONINFO 读取 `CARGO_PKG_VERSION`，当前 `0.3.0`）。v0.2.0 已发布（`main` `7e8f80f`、tag `v0.2.0`、GitHub Release `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B）；**v0.3.0 已发布**：`main` = `35841e6`（`35841e6d76322939e37dc6bd92fa248ce0f80f3d`），tag `v0.3.0` 指向同一提交；CI run **50589684566** 成功、Release run **50589698117** 成功；GitHub Release `v0.3.0` 于 2026-12-20T06:15:25Z（北京时间 14:15）发布（`draft=false`、`prerelease=false`；资产：zip 5,550,054 B / SHA-256 `cd0a99e7…`、setup 4,088,154 B / SHA-256 `76ed4e05…`、各自 `.sha256` 与 `SHA256SUMS.txt` 203 B；lead 已下载核对哈希；**产物未签名**）。发布结果以 lead 的 Git/Release 记录为准。
>
> 代码基线：2026-12-20 13:5x 的 `src/**`、`tests/**`、`Cargo.toml`、`build.rs`、`assets/**`、`installer/**`、`.github/workflows/release.yml`、`docs/SIGNING.md`。
>
> 验证摘要（2026-12-20，lead 13:5x 报告 + 14:15 发布记录）：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release --locked` 全绿；测试 **172 passed = 132 单元（Windows）+ 40 集成**；开发机 release exe 12,187,648 B、mtime 2026-12-20 13:47:52、SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`；本地 NSIS 安装包 `lexicode-v0.3.0-windows-x64-setup.exe` 4,086,729 B（13:54:07，SHA-256 `CC1894DB2D1331B0B4CE51FE53253BCC030A360B616CE2463DCA0C81241DCFF3`），静默安装/启动/卸载实测通过；真机 E2E 见 §9.2；**v0.3.0 的 CI/Release 已在 runner 实跑成功**（CI run 50589684566 / Release run 50589698117），Release 已发布（2026-12-20 14:15），runner 资产 zip 5,550,054 B、setup 4,088,154 B 已由 lead 下载核对（详见 §9.1）；**未配置签名证书，发布产物未签名**，签名路径仅 workflow 代码、未用真实证书验证。本文档由 arch-docs 于 13:55–14:0x 按 v0.3 源码同步，并于 14:1x 回写发布结果。
>
> 适用范围：本文件只描述当前实现，不写路线图（见 `docs/roadmap-v0.2.md`）或提示词细节（见 `docs/PROMPT.md`）。图中/文中提到的行号均为当前源码行号，源码再改后需同步。
>
> 关联文档：`README.md`（用户视角）、`CHANGELOG.md`（版本变更）、`docs/PROMPT.md`（提示词与输出结构）、`docs/roadmap-v0.2.md`（路线图与任务状态）、`docs/uia-research.md`（UIA 取词调研与落地状态）、`docs/issues-from-dsh.md`（审阅项状态）、`docs/SIGNING.md`（安装包与代码签名）。

---

## 1. 概览与模块职责

LexiCode 是 Windows 桌面词典 + 编程术语解释器（Rust + eframe/egui 0.38），面向“读代码时随手查词”：选中一个单词/标识符（或输入一段要翻译的文本）后，调用任意 OpenAI 兼容的 `/chat/completions` 接口（默认 DeepSeek `deepseek-flash`）生成 Markdown 解释；解释可加入 SQLite 生词本、朗读、导出 CSV / Anki / TXT；支持全局热键取词、系统托盘、开机自启、单实例、查询缓存、TTS 音频缓存、主题与中英文界面。

v0.2 相对 v0.1 的关键增量：三种提示词（简洁词条 / 详解词条 / 整句翻译）、回答档位与 token 用量统计、查询缓存、TTS 音频缓存、解释语言、数据目录可配置与迁移、界面 i18n、深/浅/跟随系统主题、可配置全局热键与冲突白名单、单实例、UIA 优先取词、窗口置顶/固定大小、托盘/自启/图标/TXT 导入导出。

v0.3 相对 v0.2 的关键增量：SSE 流式输出（逐字显示、`Delta`/`lookup_seq`、失败保留已生成内容）、在线 TTS 音色（百度/有道 MP3 + MCI 播放，失败回退 SAPI；`tts_engine` 设置）、NSIS 安装包与可选代码签名（`installer/lexicode.nsi`、`.github/workflows/release.yml`、`docs/SIGNING.md`）。

### 1.1 模块职责表

| 模块 | 职责与关键实现 |
| --- | --- |
| `src/main.rs`（约 116 行） | 进程入口。`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`（L1）；先取单实例互斥量（`single_instance::acquire()`），已有实例则 `activate_existing()` 后直接退出；读取 `Settings::load()`；识别 `--minimized`（`autostart::MINIMIZED_ARG`）；创建 `GlobalHotKeyManager` 并注册热键，失败不退出而是把错误放进 `HotkeyStartup`；按设置构造 `ViewportBuilder`（560×720、最小 460×560、标题 `LexiCode`、窗口图标、置顶/固定大小、`with_visible(!start_hidden)`）；`run_native` 启动 `LexiCodeApp::new`。 |
| `src/lib.rs`（约 20 行） | 导出 15 个库模块：`app, autostart, capture, conflict, hotkey, i18n, llm, settings, single_instance, term, theme, tray, tts, uia, wordbook`，供 `tests/**` 集成测试直接调用。 |
| `src/app.rs`（约 3215 行） | egui 应用核心：三页签 UI（查词/生词本/设置）/顶栏/状态栏、查询状态机（`lookup_seq`、流式 `Delta`、过期结果丢弃、pending 期间禁用保存/重解释）、后台线程与 `mpsc` channel、热键提示卡与白名单确认、主题与界面语言即时切换、数据目录迁移、托盘/关闭拦截、热键切换/重试、markdown 简易渲染、生词本/设置/缓存 UI、朗读引擎下拉、自定义预览与内联标记；5 个单测。 |
| `src/llm.rs`（约 869 行） | OpenAI 兼容 `/chat/completions` 客户端（非流式 + SSE 流式）。`PROMPT_VERSION = "v3-2026-12-20"`（L13）；三套 `SYSTEM_PROMPT_*`（简洁/详解/整句，L15–85）；`explain()`（L115）/`explain_text()`（L127）为非流式入口（保留公开 API，UI 改走流式），`explain_stream()`（L142）/`explain_text_stream()`（L159）为流式入口；`ping()`（L442）；`effective_max_tokens()`（简洁词条 `clamp(1, 600)`，L181–186）；`language_instruction`（L197–202）；`sends_thinking_flag()` 只对 `api.deepseek.com` 发 `thinking`（L461–464）；`build_payload` 含 `model/messages/temperature/max_tokens/stream=false`（L466–483），`build_stream_payload` 追加 `stream: true` 与 `stream_options.include_usage`（L486–491）；`request` 非流式超时 120s/连接 15s、400/422 含 `thinking` 时去字段重试一次（L493–522）；`stream_request` 逐行 SSE，400/422 可依次去掉 `thinking`/`stream_options` 重试（最多 4 次尝试，L573–613）；`parse_sse_line`（L291–330）；`build_user_prompt(term, style, language)`（L615–632）、`build_text_prompt`（L634–636）；空内容、`finish_reason == "length"` 警告（`finish_explanation`，L265–278）、错误提取与截断；17 个单测（L661–868）。 |
| `src/wordbook.rs`（约 953 行） | rusqlite 数据层：`Wordbook` 单连接；三张表 `words` / `lookup_cache` / `lookups`（DDL 见 §5.1）；`upsert/find/list/delete/delete_by_term/count`；`cache_get/cache_put/cache_count/cache_clear`；`checkpoint`（迁移前 `PRAGMA wal_checkpoint(TRUNCATE)`）；`record_lookup/lookup_stats`；CSV / Anki / TXT 导入导出与辅助解析；17 个单测（含 TXT 6 个、缓存/统计 3 个）。 |
| `src/capture.rs`（约 583 行） | 取词管道：`read_clipboard_text`（arboard）、`CaptureSource { Selection, Clipboard }`、`Captured`；`copy_selection(500ms)` 先尝试 UIA（独立 worker + 预算），失败回退 Ctrl+C；回退路径等待修饰键释放（最多 800ms + 30ms）、保存原剪贴板、`SendInput` 注入 Ctrl+C、轮询剪贴板序列号（15ms）、读取（变化后 400ms / 未变化 120ms，20ms 间隔）、按 `decide()` 判定、还原纯文本剪贴板；13 个单测（`decide` / UIA 回退策略 / `Captured` 等）。 |
| `src/uia.rs`（约 308 行） | Windows UI Automation `TextPattern` 取选区：COM MTA（`CoInitializeEx` + `CoUninitialize` guard）、`GetFocusedElement`、沿 ControlView 最多 6 层祖先、`GetSelection` 取首个 range、`GetText(-1)`；`sanitize_selection`（≤2000 字符、≤2 行、拒绝非空白控制字符、折叠空白）；非 Windows 返回 `None`；10 个单测（全部测 `sanitize_selection`）。 |
| `src/hotkey.rs`（约 323 行） | 热键文本解析/规范化/格式化：`DEFAULT_HOTKEY = "Ctrl+Alt+D"`、`HotkeySpec`、`normalize_hotkey`、`format_hotkey`/`format_hotkey_of`、`describe_register_error`；修饰键 Ctrl/Alt/Shift/Win，主键 A–Z、0–9、F1–F12，至少一个修饰键；9 个单测。 |
| `src/conflict.rs`（约 126 行） | 热键冲突白名单：`normalize_process_names`（按中英文逗号/分号/换行拆分、取文件名、小写、补 `.exe`、去重排序）；`find_running`（Toolhelp32 进程快照，跳过自身 PID，按 exe 名忽略大小写匹配）；`terminate`（仅对传入 PID 调 `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`，跳过 0/4/自身）；非 Windows 返回空/错误；2 个单测。 |
| `src/settings.rs`（约 490 行） | 设置模型与路径解析：19 个字段（L77–112）及默认值（L114–137）；`AnswerStyle`（L11–40）、`EXPLAIN_LANGUAGES` 8 种语言（L43–52）、`TtsEngine` 默认 `auto`、`ResolvedDataDir`（L68–73）；`Settings::load`（L141，缺省/非法值回退、空 base_url/model 回填、`tts_engine` 规范化、`DEEPSEEK_API_KEY` 兜底）；`save`（L204，写 `for_disk(env_api_key)` 副本）；`for_disk`（L218，抹掉等于环境变量的 Key）；`has_api_key`（L229）、`endpoint`（L233）、`env_api_key`（L244）；`app_data_dir`/`settings_path`（L251/L261，settings.json 固定在 `%APPDATA%\LexiCode`）与 `resolve_data_dir`（L268）/`data_dir_or_default`（L306）/`data_dir_error`（L313）/`wordbook_path_for`（L318）/`audio_dir_for`（L323）；5 个单测。 |
| `src/term.rs`（约 247 行） | 词条规范化与判断：`normalize_term`（外层标点裁剪 + 仅剥一层配对最外层 `<...>` 泛型尖括号，L8–17/23–84）；`split_identifier`（camelCase / snake_case / 缩写边界，L92–126）；`spoken_form`（L129–136）；`has_cjk`（L138–148）；`looks_like_text`（含中文句读或多段空白分隔即按文本，L154–166）；8 个单测。 |
| `src/tts.rs`（约 1868 行） | Windows 朗读：`Speaker`（`Arc<SpeechHandle>` 可克隆共享，L232）；`speak`/`speak_with_cache`/`speak_with_options`（L279）/`stop`；`TtsEngine { Auto, Baidu, Youdao, Sapi }`（L160）、`UsedVoice { Baidu, Youdao, Sapi }`（L206）；在线音色走百度/有道 HTTP MP3（`fetch_mp3` L1171、`mciSendStringW` MCI 播放 L1196–1211），缓存 `<数据目录>/audio/<hash>.mp3`（域 `baidu-mp3-v1`/`youdao-mp3-v1`，L825）；失败/取消回退 SAPI；离线 SAPI WAV 缓存（`sapi-wav-v1`、PowerShell + `PlaySoundW`、生成超时 10s）仍保留；`clear_audio_cache` 清 `.wav`/`.mp3`（L836）；25 个单测（Windows 24 + 1 个 `#[cfg(not(windows))]` 测试）。详见 §8.5。 |
| `src/tray.rs`（约 280 行） | 系统托盘：Win32 隐藏窗口类 `LexiCodeTray`（`TRAY_WINDOW_CLASS`）与 `Shell_NotifyIconW`；左键/双击 → `SHOW_REQUEST`、右键菜单（打开/退出）、`SHOW_REQUEST_MESSAGE`（`WM_APP + 2`）由托盘窗口过程转成显示请求；跨线程原子标记 `SHOW_REQUESTED`/`QUIT_REQUESTED` + `take_show_request`/`take_quit_request`；`trim_working_set`（`EmptyWorkingSet`）；`Drop` 移除托盘图标并销毁窗口；非 Windows `Tray::new` 返回 `Err("系统托盘仅支持 Windows")`。**未处理 `WM_TASKBARCREATED`**（见 §9.3）。 |
| `src/autostart.rs`（约 189 行） | 开机自启：`MINIMIZED_ARG = "--minimized"`；读/写 HKCU `Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值（REG_SZ）；`startup_command(exe)` = `"<exe>" --minimized`；`is_enabled`/`enable`/`disable`/`sync`；非 Windows 的 `is_enabled` 返回 `Ok(false)`、`enable` 报错、`disable` 为 `Ok(())`；2 个单测（命令引号、`--minimized` 稳定）。 |
| `src/single_instance.rs`（约 157 行） | 单实例：命名互斥量 `Local\LexiCode.SingleInstance`；`acquire() -> Result<Option<Guard>>`（`Some` 表示本进程是首实例并持有 guard 直到退出）；`activate_existing()` 最多等 5s，优先给已有实例托盘窗口 Post `SHOW_REQUEST_MESSAGE` 走正常显示流程，兜底按窗口标题 `LexiCode` 恢复并置前；1 个单测（互斥量排他，Windows-only）。 |
| `src/theme.rs`（约 685 行） | 主题：`Theme { Auto, Light, Dark }`（L16）；`Palette` 9 个颜色字段（L66）与 `DARK`/`LIGHT` 调色板（L97–120，hex 见 §7.7）；`palette`、`resolve`（Auto 跟随系统，未知回退深色，L133）、`detect_system_dark`（读 `RawInput::system_theme` / `Context::system_theme`，L146）、`apply_theme`（装深/浅两套 visuals + `ThemePreference`，L159）、`build_visuals`、`apply_style`、`card_frame`；13 个单测。 |
| `src/i18n.rs`（约 147 行） | 界面语言：`Lang { ZhCn = "zh-CN", EnUs = "en-US" }`（L7）；`parse`（接受 `zh-CN`/`zh_cn`/`zh` 与 `en-US`/`en_us`/`en`，空/非法有中文错误，L22–33）；`as_str`/`label`/`is_en`/`pick(zh, en)`；无 key 表，调用方内联双语；6 个单测。 |
| `build.rs`、`assets/` | `build.rs` 在 Windows MSVC 下找 `rc.exe`（PATH 或 Windows Kits），把 `assets/lexicode.ico` 与 VERSIONINFO 编进资源并链接进 exe；VERSIONINFO 的 `FileVersion`/`ProductVersion` 读取 `CARGO_PKG_VERSION`（当前 `0.3.0`）；找不到/失败时打印 `cargo:warning` 跳过。`assets/make_icon.py` 生成 1024 母版图标及 `lexicode.ico`（16–256 多尺寸）、`lexicode-256.png`、`icon-64.rgba`（窗口图标用）、`make_preview.py` 生成宣传图与 GIF。 |
| `installer/`、`.github/`、`docs/SIGNING.md` | `installer/lexicode.nsi`（NSIS 3.13，按用户安装、快捷方式、HKCU 卸载项、卸载保留 `%APPDATA%\LexiCode`）；`.github/workflows/release.yml` 在 tag `v*` 时构建便携 zip（exe+LICENSE+README）与 `-setup.exe`、写 `.sha256`/`SHA256SUMS.txt`、可选 PFX 签名后创建 GitHub Release；`docs/SIGNING.md` 记录本地构建、签名与 SmartScreen 说明。详见 §8.8。 |

### 1.2 测试文件

| 文件 | 测试数 | 覆盖内容 |
| --- | --- | --- |
| `tests/regression_integration.rs` | 6 | CSV 往返不追加时间戳、重复往返稳定、表头样式数据行保留、Anki `#define`/`#include` 等 `#` 词条保留、`thinking` 默认 false 与序列化、旧 settings 缺字段兼容。 |
| `tests/settings_integration.rs` | 6 | 设置默认值/序列化回环、`thinking`/`pinned`/`fixed_size`/`start_with_windows`/`hotkey`/`tts_cache`/`tts_engine` 等新旧字段兼容、`endpoint()` 拼接。 |
| `tests/term_integration.rs` | 10 | `normalize_term`、`split_identifier`、`spoken_form`、`has_cjk` 及泛型尖括号等。 |
| `tests/txt_integration.rs` | 6 | TXT 块格式/TSV/纯词表导入、Markdown 与标记样式行的转义往返、CRLF、重复导入更新、缺失文件报错。 |
| `tests/wordbook_integration.rs` | 12 | SQLite 生词本/缓存/统计/CSV/Anki 的集成行为。 |

集成测试全部离线运行，只用临时目录中的临时文件（文件名带 PID/序号），不启动 GUI、不访问网络、不改 `%APPDATA%`。

---

## 2. 一次查词的数据流

### 2.1 启动与初始状态

1. `main` 先取 `single_instance::acquire()`：若已有实例在跑，`activate_existing()` 后直接 `return`，不创建窗口/托盘/热键。
2. `Settings::load()` 读取 `%APPDATA%\LexiCode\settings.json`（缺失/解析失败用默认值；非法字段回退；空 `base_url`/`model` 回填；`api_key` 为空时用 `DEEPSEEK_API_KEY` 兜底）。
3. 启动参数含 `--minimized` 时记录 `start_hidden = true`。
4. 解析设置中的热键（默认 `Ctrl+Alt+D`），创建 `GlobalHotKeyManager` 并注册；初始化或注册失败不退出，错误放进 `HotkeyStartup`。
5. 用设置构造 `ViewportBuilder`（大小/最小尺寸/标题/图标/置顶/固定大小/可见性）并 `run_native`。
6. `LexiCodeApp::new`（`app.rs:178`）：应用主题（`Theme::parse`）与界面语言（`Lang::parse`）；打开 `Wordbook::open(settings::wordbook_path_for(&settings))`，失败则退回内存库并在状态栏报错；创建托盘（`tray::Tray::new` 失败则该次以隐藏状态启动会被取消，`start_hidden = start_hidden && tray.is_some()`）；创建 `mpsc::channel`；**无条件启动热键监听线程**（`app.rs:239–263`，因为启动时注册失败后仍可能在设置页换键成功）；加载生词本缓存（`ensure_entries`）与刷新冲突进程（`refresh_conflict_processes`）。
7. 生词本表与 `lookup_cache` 表随 `Wordbook::open` 创建/打开；启动时不做预热查询，生词本与查询缓存的命中都是进程内 SQLite 即时查询，因此重启后仍能命中（见 §2.4）。

### 2.2 热键取词到结果展示（主链路）

```text
[热键线程]                         [UI 线程 (egui update)]            [查询线程]
GlobalHotKeyEvent::receiver()      
  Pressed ──► copy_selection(500ms)
              ├─ UIA probe（worker，≤500ms）── 命中 ──► Captured{Selection}
              └─ 回退 Ctrl+C + 剪贴板 ─────────────► Captured{Selection|Clipboard} / Err
  Visible(true) + restore_window_now()
  channel.send(Captured) + request_repaint()
                                    poll_worker（每帧）
                                      clean_captured ─► start_lookup
                                                          ├─ 生词本命中 → 直接展示
                                                          ├─ 查询缓存命中 → 直接展示
                                                          └─ pending=true, spawn ──► llm::explain / explain_text
                                    poll_worker（下一帧） ◄── channel.send(Explained) + request_repaint() ◄──┘
                                      pending=false；过期校验；写 result / 缓存 / 统计 / auto_save
```

1. **热键触发**：热键监听线程（`app.rs:239–263`）阻塞在 `GlobalHotKeyEvent::receiver().recv()`；收到 `HotKeyState::Pressed` 后，**直接在该线程内**调用 `capture::copy_selection(Duration::from_millis(500))`。之所以不在 UI 线程取词：窗口最小化或隐藏到托盘时 Windows 不发 `WM_PAINT`，egui 的 `update()`/`poll_worker` 可能不运行；若先通知 UI 再取词会卡住。顺序也重要：先让 `Ctrl+C` 发给用户正在用的前台程序，再恢复 LexiCode 窗口（否则复制会发给 LexiCode 自己）。
2. **取词（UIA 优先，Ctrl+C 回退）**：
   - UIA：`copy_selection` 在预算 `min(timeout, 500ms)` 内启动 worker（线程名 `lexicode-uia-probe`）调用 `uia::selection_text()`，最多查 6 层祖先；命中后 `sanitize_selection` 清洗，返回 `Captured { text, source: Selection }`，不触碰剪贴板、不发键。若上一次 UIA 探测仍卡着（`UIA_PROBE_IN_FLIGHT`），本次直接跳过 UIA。
   - 回退：`copy_selection_via_ctrl_c`（`capture.rs:199`）先等修饰键释放（最多 800ms）+ 30ms；保存原剪贴板文本；记录剪贴板序列号；`SendInput` 发 Ctrl+C；每 15ms 轮询序列号最多 500ms；序列号变化后最多 400ms、未变化最多 120ms 读取（20ms 间隔）；按 `decide(previous, changed, text)` 得到 `Selection` / `Clipboard` / `Empty`，`Selection` 时尽量还原纯文本剪贴板，`Empty` 报错“没有取到文本：请先在任意应用里选中一个词，再按热键”，`Clipboard` 时沿用旧剪贴板并标记来源。
3. **恢复窗口与投递**：热键线程先 `send_viewport_cmd(Visible(true))`，再 `restore_window_now()`（Win32 `FindWindowW` + `IsIconic` + `ShowWindow` + `SetForegroundWindow`，见 `app.rs:2870`/`2890`），然后 `channel.send(WorkerMsg::Captured { outcome })` 并 `request_repaint()`。
4. **清洗**：UI 线程 `poll_worker`（`app.rs:1168`）收到 `Captured`，先 `clean_captured`（`app.rs:3000`）：按行取第一个非空行 → `normalize_term` → 超过 `MAX_TERM_CHARS = 200` 截断；空则状态栏提示“没有取到可查询的词条”。
5. **发起查询**：`start_lookup(ctx, raw, false)`（`app.rs:970`）。先判断 `looks_like_text`：看起来像整句/段落时走文本模式（折叠空白、长度上限 2000），否则按词条规范化（上限 200、空则提示）。随后：
   - 生词本命中（`!force && !text_mode`）：`wordbook.find(term)` 且解释非空 → `lookup_seq += 1`（作废在途流的旧 seq）后直接展示，状态栏“已从生词本读取；点「重新解释」可让模型给出最新解释”；不请求模型。
   - 若 `pending == true` → 状态栏“上一个查询还没结束，请稍候…”并返回（不改已有结果；注意 `input` 已在检查前写入，见 §9.3 的竞态说明）。
   - 查询缓存命中（`!force && !text_mode`）：`wordbook.cache_get(term, style, model, language, PROMPT_VERSION)` → 命中则展示，状态栏“缓存命中（0 token）「{term}」；点「重新解释」可重新请求模型”，记一次 0 token 的 `record_lookup`，`cache_entries` 刷新。
   - 未命中：`lookup_seq += 1`（把本次查询的 `seq` 交给查询线程）、置 `pending=true`、清空旧结果、设置 `result_style`/`result_is_text`/`result_usage`/`result_cached`，状态栏“正在请求模型解释「{term}」…”（文本模式为“正在请求模型翻译「{term}」…”）；`std::thread::spawn` 查询线程调 `llm::explain_stream(&settings, &term, style, on_delta)` 或 `llm::explain_text_stream(&settings, &term, on_delta)`，`on_delta` 把 `WorkerMsg::Delta { seq, term, text }` 发回并 `request_repaint()`；结束时把 `WorkerMsg::Explained { seq, term, style, text_mode, outcome }` 发回并 `request_repaint()`。
6. **结果处理**：`poll_worker` 收到 `Explained` 后先做 **seq 校验**（`seq != lookup_seq` 直接丢弃；缓存/生词本命中与新查询都会递增 `lookup_seq`，因此旧流不会覆盖新结果或提前清掉 `pending`），再 `pending=false`，然后用当前输入做**词条过期校验**（词条模式 `normalize_term(&input)`、文本模式 `trim`；`term != expected` 则丢弃，不覆盖当前输入对应结果）。成功时写 `result`（完整 Markdown；`length` 截断时含警告后缀）、`result_term`、`result_style`、`result_usage`、`result_cached=false`、`result_is_text`；`record_lookup` 记账（文本模式 `style` 记为 `text`；失败忽略）；非文本且 `finish_reason != "length"` 时写查询缓存（`cache_put`），失败只更新状态栏（`continue` 继续处理后续消息）；非文本且 `auto_save` 开启时 `upsert` 到生词本（失败状态栏提示并 `continue`；成功则 `in_book=true` 并刷新列表）。文本模式不写生词本、不写查询缓存；普通结果状态栏“已解释「{term}」”、文本“已翻译”、自动保存成功“已解释并自动加入生词本「{term}」”。失败时：若流式已收到部分内容（`result` 非空）则保留并状态栏提示“生成中断：{e}（已保留已生成的部分内容）”（不记录本次统计/缓存，`result_usage=None`、`result_cached=false`）；否则清空结果并显示错误。
7. **展示**：`lookup_tab`（`app.rs:1453`）在结果区先显示 `format_usage_line`（简洁/详解、token 用量、缓存命中），再用 `render_markdown` 渲染；流式期间 `pending && result` 为空时显示“模型思考中…”/“模型翻译中…”+ spinner，收到首个 `Delta` 后显示“正在生成…”/“Streaming…”+ spinner，正文随 `Delta` 逐段追加；`pending` 期间“加入生词本”“重新解释/重新翻译”禁用。生词本/缓存命中的结果只读展示，输入框内容保留，可用“重新解释/重新翻译”强制重新请求。
8. **自动保存**：仅 `auto_save && !text_mode`；`upsert` 会把解释写进 `words` 并更新 `updated_at`（保留 `created_at`），同时 `reload_entries`。

### 2.3 文本翻译模式（整句/段落）

- `looks_like_text`（`term.rs:154`）启发式判断：含中文句读 `。！？；，、`，或按空白切分后多于 1 段 → 文本；`getUserById`、`Vec<T>`、`snake_case_name`、`borrow` 等视为词条。
- 文本输入在 `start_lookup` 处折叠空白，长度上限 2000（超限“文本太长（上限 2000 字符），请缩短后重试”）；`llm::explain_text_stream` 再校验 4000 字符上限、空白文本拒绝。文本模式使用 `settings.answer_style` 选系统提示词，输出 `### 翻译 / ### 要点 / ### 术语`；`effective_max_tokens` 用设置值（不按简洁 600 限制）；与词条模式一样走 SSE 流式与 `lookup_seq` 过期丢弃。
- 文本模式不查生词本、不读写查询缓存、不参与 `auto_save`、不占拆分 chips；结果区仍显示用量行，提供“重新翻译/复制/朗读/停止朗读”。最长文本也可用输入框粘贴得到，但热键/“从剪贴板取词”入口会先经 `clean_captured`（只取首个非空行、截 200 字符），因此**通过取词不能得到长段落**（见 §9.3）。
- 文本模式与词条模式共用 `pending` 与 `lookup_seq`：`pending` 期间新的 `start_lookup` 被拒绝；`lookup_seq` 保证旧流/旧结果的 `Delta`/`Explained` 被丢弃。仍存在 §9.3 所述的 `input` 先写、后检查 `pending` 的窄竞态。

### 2.4 生词本、查询缓存与“重新解释”

- **生词本缓存**：`words` 中的行在输入词条且解释非空时直接命中；命中时 `lookup_seq += 1`（作废在途流）、`pending=false`，不写 `lookups`。空解释的占位词条（例如 TXT/CSV 导入的纯词表）不算命中，会继续走查询缓存/LLM，并在保存后补全解释。
- **查询缓存**：`lookup_cache` 的键为 `(term, style, model, language, prompt_version)`。`cache_get` 命中时 `hit_count + 1`、刷新 `last_used_at`；`cache_put` 覆盖同键记录并清零 `hit_count`。只有非文本、`finish_reason != "length"` 的成功结果会写入；`PROMPT_VERSION` 变化会让旧提示词产生的缓存天然失效。缓存命中算一次查询但 token 记 0（`record_lookup(..., 0, 0, 0)`）；设置页显示“查询缓存：N 条（命中 0 token）”，可一键“清除查询缓存”（只清 `lookup_cache`，不清生词本与 `lookups`）。
- **重新解释 / 重新翻译**：`Reexplain` 用 `result_term`（为空则用 `input`）调 `start_lookup(term, true)`；`force = true` 会**跳过生词本命中与查询缓存读取**，直接请求模型；成功后按规则覆盖查询缓存（若 `finish_reason == "length"` 则不写缓存）并可选自动保存。在查词页切换“简洁/详解”档位时，若当前结果词条与输入一致且非 `pending`，也会以 `force=true` 重查。
- **启动/重启后的缓存路径**：`Wordbook::open` 打开数据目录下的 `wordbook.db`；生词本命中是 `words` 查询，查询缓存命中是 `lookup_cache` 查询。两次启动之间只要数据目录不变（或已迁移）就会继续命中；`PROMPT_VERSION`/模型/语言/档位任一变化则查询缓存不命中，生词本仍命中。
- **流式与缓存的关系**：`Delta` 只更新界面文本，不写库；缓存、统计、`auto_save` 都等 `Explained` 到达后按最终结果处理。流中断（部分内容）不写缓存/统计；`finish_reason == "length"` 时最终 `result` 在流式正文后追加截断警告，且不写查询缓存（`auto_save` 仍会写入带警告的解释）。

---

## 3. 线程模型、消息与共享状态

### 3.1 线程一览

| 线程 | 创建位置 | 职责 | 生命周期 |
| --- | --- | --- | --- |
| UI 线程（eframe/egui 事件循环） | `main` → `run_native` | 绘制三页签与流式增量；每帧 `logic`（`app.rs:2679`）→ `sync_theme`/`poll_worker`/托盘与关闭处理；所有 `Wordbook` SQL、`Settings` 保存、数据目录迁移（同步复制）、热键切换/重试、朗读调用（`speak_with_options` 的在线 HTTP 请求与 MCI 播放在此线程同步执行，网络慢时会等待）、`preview`/`render_markdown`；`Tray` 隐藏窗口也在此线程创建并由 winit 消息泵驱动窗口过程。 | 进程主线程 |
| 热键监听线程 | `LexiCodeApp::new`（`app.rs:187` 内启动） | 无条件启动；阻塞 `GlobalHotKeyEvent::receiver().recv()`；收到 Pressed 后直接调用 `capture::copy_selection(500ms)`（内部再起 UIA worker），恢复视口/窗口，发 `WorkerMsg::Captured`，`request_repaint()`。 | 进程期 |
| UIA 探测 worker | `capture::probe_with_budget` | 每次热键探测临时起线程（`lexicode-uia-probe`），MTA 初始化 COM、查焦点元素与祖先；`catch_unwind` 包裹；`ProbeSlot` 在退出/ panic 时清 `UIA_PROBE_IN_FLIGHT`。 | 单次探测（最多等 500ms；卡住的 provider 线程可能滞留，期间后续探测跳过 UIA） |
| 查询线程 | `start_lookup`（`app.rs:970`） | 每次模型请求一个线程；调用 `llm::explain_stream`/`explain_text_stream`（阻塞网络 I/O，SSE 读取；总超时 120s/连接 15s），通过 `on_delta` 发 `Delta{seq,term,text}`，结束发 `Explained{seq,...}` 并 `request_repaint()`。线程不可取消：过期只丢弃其输出，旧线程仍会读到结束或超时。 | 单次查询（直到流结束/出错/120s 超时） |
| 测试/连接线程 | `test_connection`（`app.rs:2663`） | 调用 `llm::ping`（非流式 1-token 请求），发 `WorkerMsg::Pinged`。 | 单次 ping |
| 在线 TTS（同步调用） | `Speaker::speak_with_options`（`tts.rs:279`，由 `app.rs` 查词/生词本朗读按钮在 UI 线程调用） | 在线音色：HTTP 取 MP3（blocking client）→ 写缓存 → MCI 播放；失败/取消按策略回退；`Auto` 英文短词先有道后百度，其它先百度。网络等待期间 UI 线程同步阻塞（见 §9.3）。 | 单次朗读（同步） |
| PowerShell 子进程（非线程） | `tts.rs` | SAPI WAV 生成（10s 超时）或即时朗读；`CREATE_NO_WINDOW`；状态保存在 `SpeechHandle`，`stop()`/Drop 杀掉。 | 单次朗读/生成 |

### 3.2 `WorkerMsg` 与 `poll_worker`

`app.rs:26–46` 定义：

- `WorkerMsg::Captured { outcome: Result<capture::Captured, String> }`
- `WorkerMsg::Explained { seq: u64, term: String, style: AnswerStyle, text_mode: bool, outcome: Result<llm::Explanation, String> }`
- `WorkerMsg::Delta { seq: u64, term: String, text: String }`
- `WorkerMsg::Pinged { outcome: Result<(), String> }`

UI 线程在 `logic()`（`app.rs:2679`）里每帧调用 `poll_worker`（`app.rs:1168`）排空 `rx.try_recv()`：

- `Captured`：`clean_captured` → 空提示；否则 `start_lookup(false)`；若来源为 `Clipboard` 且状态栏是“正在请求模型解释/翻译…”，改写成“没有取到选区，已沿用剪贴板内容「{lookup_term}」（正在请求模型处理…）”。
- `Explained`：先 `seq != lookup_seq` 则丢弃（不触碰 `pending`）；再 `pending=false`、词条过期校验；写结果/缓存/统计/生词本（见 §2.2 步骤 6）；失败且已有流式部分内容则保留并提示“生成中断…”。
- `Delta`：`seq != lookup_seq` 或 `term` 与当前输入不匹配则丢弃；若 `result` 为空，状态栏改为“正在生成「{term}」…”/“Generating ...”；`result.push_str(&text)`（不写库/不记统计）。
- `Pinged`：`testing=false`；成功“连接成功：API Key、Base URL 与模型都可用”，失败“连接失败：{e}”。

通道是 `std::sync::mpsc::channel::<WorkerMsg>()`，在 `LexiCodeApp::new`（`app.rs:187`）中创建。后台线程发送后调用 `ctx.request_repaint()`（`egui::Context` 的克隆），让 UI 线程即使空闲也尽快跑下一帧；`poll_worker` 只在 `update()` 中运行，因此**不能**把需要“窗口最小化时也执行”的动作只放在 `poll_worker` 里（热键取词因此移到了热键线程）。

### 3.3 最小化/托盘隐藏时的行为

- 隐藏到托盘（点关闭或 `--minimized`）：`hide_to_tray` 发 `ViewportCommand::Visible(false)` 并 `tray::trim_working_set()`；关闭请求在 `logic` 中被拦截（`CancelClose` + 隐藏），不退出进程。隐藏期间 egui 可能不再绘制。
- 托盘“打开”：`SHOW_REQUEST_MESSAGE` 或左键点击 → 托盘窗口过程设置 `SHOW_REQUESTED` 并 `request_repaint`；`logic` 在下一帧 `take_show_request()` → `show_window`（`Visible(true)` + `Focus` + `restore_window_now()`）。
- 托盘“退出”：设置 `QUIT_REQUESTED`；`logic` 中 `take_quit_request()` → `allow_close = true` + `Close`，随后 eframe 退出。直接关闭窗口时若无托盘则正常退出；有托盘则隐藏。
- 热键取词：在热键线程完成取词，再 `Visible(true)` + `restore_window_now()`，所以隐藏/最小化状态下也能用；`WorkerMsg::Captured` 之后由 UI 线程（恢复后）处理。
- 注意：`ui`（`app.rs:2709`）只负责布局与绘制；托盘/关闭/轮询都在 `logic`（`app.rs:2679`）。`hotkey_prompt` 卡片（`app.rs:827`）仅在 `show_hotkey_prompt && current_hotkey.is_none()` 时画在顶栏下方。

### 3.4 共享所有权与数据竞争边界

| 状态 | 所有者/共享方式 | 说明 |
| --- | --- | --- |
| `Wordbook`（`rusqlite::Connection`） | 仅 UI 线程（`LexiCodeApp.wordbook`） | 不是 `Send/Sync` 共享；查询线程只拿 `settings.clone()` 做 HTTP；`Delta` 不写库，缓存/统计/生词本写入全部回到 `poll_worker`。日志/测试也只在各自线程内用连接。 |
| `Settings` | UI 持有 `settings` + `draft`；后台线程收到 `settings.clone()` | 查询线程/热键线程不写设置；迁移/保存只在 UI 线程。`hotkey`/`theme`/`ui_language`/`tts_engine` 等变更在 `save_settings`/`apply_hotkey` 时同步回 `settings`。 |
| `lookup_seq`（查询序号） | UI 线程字段 `u64`；查询线程只持有启动时副本 | 每次新请求（生词本/缓存命中或发起流式）递增；`Delta`/`Explained` 携带创建时 `seq`，UI 丢弃不匹配者；不跨线程共享可变状态。 |
| `Speaker` | `Arc<SpeechHandle>`，`Clone` 共享 | `speak_lock` 串行化朗读（含在线请求、MP3 缓存、MCI 播放、SAPI 生成/播放）；`state`/`playing_wav`/`playing_mp3` 在 `Mutex`/`AtomicBool` 中；`SpeechHandle::drop` 在最后一个 clone 释放时停播并杀子进程。 |
| `Tray` | UI 线程创建并持有；Win32 窗口过程在 UI 线程消息泵中运行 | 后台线程不直接调 Win32 窗口函数；跨线程只通过 `SHOW_REQUESTED`/`QUIT_REQUESTED` 原子 + `request_repaint`，或向托盘窗口 Post `SHOW_REQUEST_MESSAGE`。 |
| `UIA_PROBE_IN_FLIGHT` | `static AtomicBool`（`capture.rs:98`） | 防并发叠加 UIA 探测；`ProbeSlot::drop`（含 panic）复位。 |
| 热键/托盘唤醒 | `egui::Context` clone（`Send + Sync`） | `request_repaint`/`send_viewport_cmd` 可从后台线程调用。 |
| 冲突白名单/进程快照 | UI 线程 | `find_running` 在 `refresh_conflict_processes`/`retry_hotkey` 中调用；`terminate` 只在用户确认后由 UI 线程调用。 |

### 3.5 状态位与查询状态机

`LexiCodeApp` 中与查询相关的字段（`app.rs` 的 `LexiCodeApp`，约 L101–176）：`input`、`result`、`result_term`、`in_book`、`pending`、`lookup_seq`、`testing`、`style_sel`、`result_style`、`result_usage`、`result_cached`、`result_is_text`、`entries_loaded`、`stats_loaded`、`applied_pinned`、`applied_fixed_size`、`hotkey_error`、`show_hotkey_prompt`、`confirm_conflict_kill`、`allow_close`、`start_hidden` 等。

```text
                  ┌─────────────── start_lookup(force=false) ───────────────┐
                  ▼                                                         │
  [Idle / 有结果] ──(生词本或缓存命中: lookup_seq++, pending=false)──► [展示结果]
        │
        └─(未命中: lookup_seq++, pending=true)─► [查询中 / 流式]
                                         │  ├─Delta(seq 匹配, term 匹配)──► result 追加、逐段渲染
                                         │  └─Explained(seq 匹配)──► [展示最终结果, pending=false]
                                         └─Explained 失败──► [保留部分内容或清空, 错误状态, pending=false]
  约束：pending=true 时新的 start_lookup 在检查后直接拒绝（状态栏提示），但 input 已写入；
        seq 不匹配的 Delta/Explained 直接丢弃；term 不匹配的 Explained 丢弃（同 seq 下为过期词条）；
        Explained 在 seq 校验后先把 pending 置 false，再做 term 校验（见 §9.3）。
```

- `testing` 为真时“保存并测试连接”按钮禁用；`Pinged` 后复位。
- `lookup_seq`：`start_lookup` 的每个分支（生词本命中、缓存命中、真正发起流式）都会递增；`force=true` 同样递增；该序号随 `Delta`/`Explained` 回传，用于丢弃过期流与旧结果，不再单靠 `pending` 或词条比对。
- `style_sel` 是查词页当前选择（默认取 `Settings.answer_style`），`result_style` 记录展示中结果的档位，用于用量行/重查；`result_cached` 标记缓存命中；`result_is_text` 标记整句结果。
- `entries_loaded`/`stats_loaded` 是惰性刷新标记：生词本页首次显示时 `ensure_entries`，设置页显示查询与缓存时 `refresh_stats`；`auto_save`/删除/导入导出后置 `entries_loaded=false` 或直接 `reload_entries`。

---

## 4. 取词：UI Automation 优先 + Ctrl+C 回退

### 4.1 UIA 路径（`src/uia.rs`）

- `copy_selection`（`capture.rs:184`）把预算设为 `timeout.min(UIA_PROBE_TIMEOUT)`（`UIA_PROBE_TIMEOUT = 500ms`，`capture.rs:93`），通过 `probe_with_budget` 起独立 worker；worker 内 `uia::selection_text()`；结果再经 `sanitize_selection`，非空则直接返回 `Captured { text, source: Selection }`，不等待修饰键、不读写剪贴板、不发送 Ctrl+C。
- 防卡死：`UIA_PROBE_IN_FLIGHT` 在探测开始时 CAS 置位；若上一次 provider 仍卡在 worker 中，本次直接 `None` 回退 Ctrl+C；worker 退出（正常/panic）时 `ProbeSlot::drop` 复位。`probe_with_budget` 用 `catch_unwind` 包住探测；`recv_timeout(budget)` 超时后不会杀 worker（线程可能滞留到 provider 返回）。
- `uia::selection_text`（Windows）：`CoInitializeEx(COINIT_MULTITHREADED)`；若线程已是别的公寓模型（`RPC_E_CHANGED_MODE`）则继续但不 `CoUninitialize`；`ComGuard` 负责配对清理；`CoCreateInstance(CUIAutomation)` → `IUIAutomation`；`GetFocusedElement()`；`ControlViewWalker` 沿父级最多 `MAX_ANCESTOR_DEPTH = 6` 层（含焦点元素共最多 7 个元素）；对每个元素 `GetCurrentPatternAs(UIA_TextPatternId)` → 可选 `SupportedTextSelection() != None` → `GetSelection()` → 取 `GetElement(0)` → `GetText(-1)`（无长度上限，随后清洗）→ 遇到空文本继续向祖先找；`get_Length <= 0` 则视为无选区。
- 非 Windows：`selection_text()` 恒返回 `None`，`copy_selection` 直接走 Ctrl+C 分支（该分支在非 Windows 由桩函数实现，见 `capture.rs` 的 `#[cfg(not(windows))]` 分支）。

### 4.2 回退 Ctrl+C 路径（`src/capture.rs`）

- `copy_selection_via_ctrl_c`（L199）：`wait_modifiers_released(800ms)`（轮询 `GetAsyncKeyState` 等 Ctrl/Alt/Shift/Win 松开）→ sleep 30ms → `read_clipboard_text()` 保存原文本（失败忽略，视为无原文本）→ 记录 `GetClipboardSequenceNumber()` → `send_ctrl_c()`（`SendInput` 4 个事件：Ctrl 下、C 下、C 上、Ctrl 上；返回 0 报“无法模拟 Ctrl+C（SendInput 被系统拒绝）”）→ 每 15ms 轮询序列号最多等 `timeout`（app 传 500ms）→ 若变化则再等最多 400ms 读剪贴板，否则最多 120ms（每 20ms 重试）→ `decide(previous, changed, text)`。
- `decide`（L72）：仅当 `changed == true` 且读到了非空文本 → `Selection { text, restore }`；`restore` 仅在原剪贴板文本存在且非空时给出；`changed == false` 且读到文本 → `Clipboard { text }`（沿用旧剪贴板，不还原）；读不到文本 → `Empty { restore }`（若 `changed` 且原文本非空仍还原）。`copy_selection_via_ctrl_c` 在 `Selection`/`Empty` 时调用 `restore_clipboard`（只写纯文本；图片/富文本/文件列表无法还原），并返回 `Captured` 或“没有取到文本”错误。
- 兜底读取 `read_clipboard_text`（L33）：`arboard::Clipboard::new().get_text()`；`ContentNotAvailable` 视为空串；其它错误“读取剪贴板失败：{e}”；打不开剪贴板“无法访问剪贴板：{e}”。
- 手动入口“从剪贴板取词”（`LookupAction::PasteClipboard`）：`capture::read_clipboard_text()` → `clean_captured` → `start_lookup(false)`；空时提示“剪贴板里没有可查询的文本”（不经过 UIA/Ctrl+C，不改变剪贴板）。

### 4.3 清洗、来源与文案

- `uia::sanitize_selection(raw)`（`uia.rs:35`）：拒绝含非空白控制字符（保留 `\t`/`\n`/`\r` 等交由后续折叠）；`trim`；空 → `None`；`chars().count() > 2000` → `None`；CRLF/CR 归一后 `split('\n').count() > 2`（3 行及以上）→ `None`；内部空白/换行折叠为单个空格；空 → `None`。
- `clean_captured`（`app.rs:2865`）：取第一个非空行、`normalize_term`、`MAX_TERM_CHARS = 200` 截断；空返回空串。注意 UIA 的 2000 字符/2 行清洗先于 `clean_captured`；Ctrl+C 读到文本后同样经 `clean_captured`（因此热键入口最终仍只查首行前 200 字符）。
- 来源：`CaptureSource::Selection` 表示“从选区/剪贴板变化取到”；`Clipboard` 表示“没有选区，沿用旧剪贴板”；**不区分 UIA 与 Ctrl+C**。`poll_worker` 对 `Clipboard` 来源会改写状态栏提示（“没有取到选区，已沿用剪贴板内容…”）；`Selection` 正常走“已解释/已翻译”。
- 错误文案：取不到文本“没有取到文本：请先在任意应用里选中一个词，再按热键”；清洗后为空“没有取到可查询的词条”；热键/窗口错误由热键线程或状态栏显示。`Max` 超时/权限失败均走上述回退或错误。

### 4.4 超时预算

| 阶段 | 预算 | 说明 |
| --- | --- | --- |
| UIA 探测总预算 | `min(500ms, copy_selection timeout)` = 500ms | 单次热键；超时/卡住则回退 Ctrl+C；卡住的 worker 占用 in-flight 标记，后续热键跳过 UIA 直到其返回 |
| 修饰键释放等待 | 最多 800ms + 30ms | 避免 Ctrl+Alt+C |
| 等剪贴板序列变化 | 500ms（15ms 轮询） | 未变化直接判定未复制到新内容 |
| 序列变化后读取 | 最多 400ms（20ms 重试） | 等待剪贴板 owner 发布数据 |
| 序列未变化时读取 | 最多 120ms（20ms 重试） | 用于识别旧剪贴板内容 |
| 总失败路径 | 约 0.6–1.0s（UIA 失败后回退时另加最多 500ms + 等待修饰键时间） | 具体随修饰键释放与 UIA 探测耗时变化 |

### 4.5 取词限制

- 多选区只取 UIA 第一个 range；只读首行/首 200 字符（热键）；整句长文本请手动输入/粘贴到输入框。
- 管理员窗口 / 安全桌面：UIA 与 `SendInput` 都受完整性级别限制，通常失败并回退/报错；无法可靠识别目标是否提权。
- 终端无选区时 Ctrl+C 可能被终端当作中断信号（需按目标终端实测，见 `docs/uia-research.md`）；UIA 成功时不发 Ctrl+C，终端行为取决于 UIA 是否支持。
- UIA 无逐应用能力缓存/自动降级记忆；每次热键都先尝试 UIA（若上次卡住的 provider 仍占用 in-flight 则跳过）。
- 剪贴板还原只支持纯文本；不恢复图片/富文本/文件列表。剪贴板历史/云剪贴板仍可能记录被覆盖的 Ctrl+C 内容。

---

## 5. 数据层（SQLite）

### 5.1 表结构（DDL 原文）

`src/wordbook.rs:55–92`（`CREATE TABLE IF NOT EXISTS ...`；`words` 与 `lookup_cache`/`lookups` 均在同一 `execute_batch` 中）：

```sql
CREATE TABLE IF NOT EXISTS words (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    term        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    explanation TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_words_updated ON words(updated_at DESC);
CREATE TABLE IF NOT EXISTS lookup_cache (
    term           TEXT NOT NULL,
    style          TEXT NOT NULL,
    model          TEXT NOT NULL,
    language       TEXT NOT NULL DEFAULT 'zh-CN',
    prompt_version TEXT NOT NULL,
    markdown       TEXT NOT NULL,
    finish_reason  TEXT NOT NULL DEFAULT '',
    created_at     TEXT NOT NULL,
    last_used_at   TEXT NOT NULL,
    hit_count      INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (term, style, model, language, prompt_version)
);
CREATE TABLE IF NOT EXISTS lookups (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    term               TEXT NOT NULL,
    style              TEXT NOT NULL,
    model              TEXT NOT NULL,
    prompt_tokens      INTEGER NOT NULL DEFAULT 0,
    completion_tokens  INTEGER NOT NULL DEFAULT 0,
    cache_hit_tokens   INTEGER NOT NULL DEFAULT 0,
    created_at         TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_lookups_created ON lookups(created_at);
```

说明：

- 没有 `PRAGMA user_version`/迁移版本管理，也没有显式 `journal_mode`/`synchronous` 设置；`checkpoint()`（`wordbook.rs:255`）会在迁移前执行 `PRAGMA wal_checkpoint(TRUNCATE)` 以尽量把 WAL 改动并入主库文件（代码不显式切 WAL，但保留了对 WAL 场景的处理）。
- `created_at`/`updated_at` 为本地时间字符串 `YYYY-MM-DD HH:MM:SS`（`now_string()`，`wordbook.rs:600`）；`lookups` 的“今日”按 `created_at` 前 10 位与当前日期字符串比较。
- `words.term` 唯一性依赖 `COLLATE NOCASE`（SQLite 内置 NOCASE 仅对 ASCII 字母大小写不敏感；非 ASCII 不做大小写归一）。

### 5.2 生词本操作语义

- `upsert(term, explanation)`（`wordbook.rs:96`）：`term` 先 `trim`，空则错误“词条不能为空”；`INSERT ... ON CONFLICT(term) DO UPDATE SET explanation = excluded.explanation, updated_at = excluded.updated_at`——大小写不敏感命中（ASCII），更新解释与 `updated_at`，**保留原 `created_at`**；随后 `SELECT id` 返回行 id。`auto_save`、手动“加入生词本”、导入、重查后保存都走它。
- `find(term)`：`WHERE term = ?1`（NOCASE 列，ASCII 不区分大小写）；返回 `WordEntry`（`id/term/explanation/created_at/updated_at`）。
- `list()`：`ORDER BY updated_at DESC, id DESC`（最近更新在前，同秒按 id 倒序）。
- `delete(id)` 按主键删；`delete_by_term(term)` 按词条删（返回影响行数）；`count()` 为 `words` 总数。
- 生词本刷新：UI 在 `entries_loaded == false` 时 `ensure_entries`/`reload_entries` 读取全量到内存过滤（过滤只按 `term` 大小写不敏感子串，界面上排序沿用 `list()`）。

### 5.3 查询缓存与查询统计

- `cache_get(term, style, model, language, prompt_version)`（L169）：查 `lookup_cache` 主键；命中则 `UPDATE hit_count = hit_count + 1, last_used_at = now` 并返回 `CachedAnswer { markdown, finish_reason }`；未命中 `None`。
- `cache_put(...)`（L205）：同主键 UPSERT，`created_at`/`last_used_at` 都写当前时间、`hit_count = 0`；**调用方保证不写 `finish_reason == "length"` 的结果**（`poll_worker` 中判断）。
- `cache_count()` 返回条数；`cache_clear()` 清空 `lookup_cache` 并返回删除条数（不动 `words`/`lookups`）；`checkpoint()` 供迁移前调用。
- `record_lookup(term, style, model, prompt_tokens, completion_tokens, cache_hit_tokens)`（L263）：成功查询记一行；词条 `style` 为 `compact`/`detailed`，文本模式为 `text`；缓存命中写 0 token；失败查询不记。`poll_worker` 对 `record_lookup` 的错误忽略（不阻断结果展示）。
- `lookup_stats()`（L290）返回 `{ total_queries, total_output_tokens, today_queries, today_output_tokens }`；`today_*` 用 `substr(created_at,1,10) = 今天`；`total_output_tokens` 只统计 `completion_tokens`，`cache_hit_tokens` 仅入库不在统计接口返回。设置页显示“查询：今日 N 次 / 累计 N 次；输出 token：今日 N / 累计 N”，以及“查询缓存：N 条”。
- 写库时机：`poll_worker` 在 `Explained` 成功后 `record_lookup`，随后在非文本且非 `length` 时 `cache_put`；缓存命中分支 `record_lookup(..., 0,0,0)`；`cache_clear` 由设置页按钮触发。`lookups` 没有清理/归档入口。

### 5.4 CSV 导入导出

- 导出（`export_csv`，L313）：UTF-8 CSV，表头固定 `term,explanation,created_at,updated_at`；按 `list()` 顺序（`updated_at DESC, id DESC`）写全部行；返回条数；写入失败“无法写入 {path}”。
- 导入（`import_csv`，L333）：`csv::ReaderBuilder::new().has_headers(false).flexible(true)`；每行字段先 `trim`；首列为空跳过；`is_header_row(line, &fields)`：**只对第一行（`line == 0`）**，且首列（小写后）为 `term`/`word`/`单词`/`词条` 时跳过，避免把数据行里的 `word`/`term` 词条误当表头。解释列规则：
  - 若 `is_own_export_row(fields)`（`fields.len() >= 4` 且 `fields[2]`、`fields[3]` 都能按 `%Y-%m-%d %H:%M:%S` 解析为时间戳）→ 只取 `fields[1]` 作为解释（不把时间戳拼进解释）；本程序导出的 CSV 由此无损往返。
  - 否则跳过空字段，把 `fields[1..]` 用 `\n` 拼接作为解释（兼容 `word,meaning` 列表或多列说明）。
  - 每行 `upsert`（大小写不敏感更新已有词条）；返回导入行数；解析失败“第 N 行解析失败”；没有导入事务，中途失败会留下已导入行。
- 已知边界：外部 CSV 若恰好 4 列以上且第 3/4 列长得像 `YYYY-MM-DD HH:MM:SS` 时间戳，会被误判为“本程序导出”而丢弃第 3 列以后内容；外部 3–4 列、第 3/4 列不是时间戳的文件会把所有非空列拼进解释（含时间列）；表头只在第一行识别。

### 5.5 Anki 文本导入导出

- 导出（`export_anki`，L402）：三行文件头 `#separator:tab`、`#html:true`、`#columns:Word\tExplanation`；之后每行 `term<TAB>explanation`；`explanation` 中 `\t` → 空格、`\n` → `<br>`；`term` 中 `\t`/`\n`/`\r` → 空格（A-续7）；按 `list()` 顺序；返回条数。
- 导入（`import_anki`/`import_anki_str`，L371/L377）：逐行；空行与 `is_anki_header(line)` 跳过——仅识别已知的 6 个前缀（`#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:`，`trim_start` 后 ASCII 小写比较）；**其它以 `#` 开头的行当词条处理**（保留 `#define`、`#include` 等）；按第一个 `\t` 分成 term 与 explanation（`splitn(2, '\t')`），explanation 中 `<br>`、`<br/>`、`<br />` 替换为换行并 `trim`；其余 HTML 标签不解析；`upsert` 入库；返回导入行数。
- 已知边界：`<br>` 的替换是字面量，解释里原本写 `<br>` 的文本往返会变成换行；export 不转义字面 `<br>`；导入不处理 `<br >` 等其它写法；`#` 开头的词条若恰好匹配 6 个元信息前缀会被跳过；无导入事务。

### 5.6 TXT 导入导出（D-续4）

- 导出（`export_txt`，L424）：UTF-8 文本；开头两行注释：`# LexiCode 生词本 TXT v1` 与格式说明；每个词条先写 `=== {term} ===`（term 中 `\t`/`\n`/`\r` → 空格），随后写解释（`trim` 后按行）；块内以 `\` 开头的行、以及“看起来像 `=== 词条 ===` 标记”的行前统一加一个 `\` 转义；每个词条后空一行；返回条数。可读可编辑，也能无损往返。
- 导入（`import_txt`/`import_txt_str`，L457/L463）：去掉可选 BOM（`\u{feff}`）；`parse_txt_rows` 自动判断：若内容中（块外）存在“块标记行”`=== term ===` 则按块格式解析，否则按逐行 TSV/纯词表。块格式：`parse_txt_blocks` 跳过首块前内容；块内每行去掉一个前导 `\`，去掉首尾空行后以 `\n` 拼接为解释（保留 Markdown 与空行）；TSV/纯词表：跳过空行与以 `# ` 开头的注释行；`split_once('\t')`：term 为第一列 `trim`，解释为剩余部分去掉前导 `\t` 后 `trim`；没有 tab 的整行作 term、解释为空（兼容“每行一个词”的词表与桌面 `wordbook.txt` 的 `词条\t\t释义`）；逐条 `upsert`；返回条数。
- 已知边界：无 tab 的行不能表达多行解释（多行请用块格式）；导出不保留解释首尾空白（`trim`）；纯词表导入的占位词条解释为空，不会命生词本命中（见 §2.4）；导出时 term 的 tab/换行被替换为空格。

### 5.7 数据层限制

- 无 schema 版本/迁移脚本；未来改表需自行加 `ALTER TABLE`/版本迁移。
- 无 WAL/同步级别配置；迁移前只做一次 `wal_checkpoint(TRUNCATE)`。
- 单连接且只在 UI 线程使用；导入/导出/统计/迁移均在 UI 线程同步执行，数据量大时可能短暂卡顿。
- 时间戳只有秒级精度且为本地时间字符串；`updated_at` 相同的词条按 `id DESC` 排序；跨时区/夏令时或改系统时间会影响“今日”统计与排序语义。
- 导入无事务、无去重（按 term NOCASE 覆盖更新）；失败可能留下部分导入；导出失败只返回错误，不产生半成品之外的清理。
- `COLLATE NOCASE` 仅 ASCII；`"Café"`/`"café"` 等非 ASCII 视为不同词条。

---

## 6. 启动、设置与数据目录

### 6.1 启动流程（细节）

1. `single_instance::acquire()`：`CreateMutexW` 命名互斥量 `Local\LexiCode.SingleInstance`；`Ok(Some(guard))` 持有本进程；`Ok(None)` 说明已有实例 → `activate_existing()`（最多等 5s，优先 Post 托盘窗口 `SHOW_REQUEST_MESSAGE`，兜底按标题 `LexiCode` 找窗恢复并置前）→ `return`；`Err` 时 `eprintln` 后继续启动（不因互斥量失败阻止使用）。
2. `Settings::load()`。
3. 解析 `--minimized`；读取/规范化热键；创建热键管理器并注册（失败记录到 `HotkeyStartup.error`，不退出）。
4. 构造 viewport（560×720，最小 460×560，`LexiCode`，图标，置顶/固定大小，`with_visible(!start_hidden)`，居中）并 `run_native`。
5. `LexiCodeApp::new`（见 §2.1 第 6 步）打开数据层、托盘、热键监听线程。
6. 启动后：`logic` 每帧处理 `poll_worker`、`sync_theme`、托盘/关闭；首次 `start_hidden` 为真则在首帧 `hide_to_tray`。

### 6.2 设置字段与默认值（19 项）

`Settings`（`settings.rs:77–112`），`#[serde(default)]`（缺字段用默认值，旧 `settings.json` 兼容）：

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `api_key` | String | `""`（运行时可由 `DEEPSEEK_API_KEY` 兜底） | 保存时 `for_disk` 会把“等于当前环境变量”的 Key 清空（A-续6）。 |
| `base_url` | String | `https://api.deepseek.com` | 空/空白回填默认；`endpoint()` 拼 `/chat/completions`。 |
| `model` | String | `deepseek-flash` | 空/空白回填默认。 |
| `max_tokens` | u32 | `800` | 设置页滑杆 200–4000；简洁词条实际 `clamp(1, 600)`；详解/文本用设置值。 |
| `temperature` | f32 | `0.2` | 设置页滑杆 0.0–1.5。 |
| `auto_save` | bool | `false` | 非文本解释成功后自动 `upsert` 生词本。 |
| `thinking` | bool | `false` | 仅对 DeepSeek 官方接口发 `thinking`（见 `llm.rs`）。 |
| `pinned` | bool | `false` | 窗口置顶。 |
| `fixed_size` | bool | `false` | 固定窗口大小（禁缩放/最大化）。 |
| `hotkey` | String | `Ctrl+Alt+D` | `load()` 规范化；非法回退默认。 |
| `start_with_windows` | bool | `false` | 保存设置时 `autostart::sync` 写/删 HKCU Run 项。 |
| `answer_style` | AnswerStyle | `Compact` | `compact`/`detailed`；非 `detailed` 回退 `compact`。 |
| `explain_language` | String | `zh-CN` | 8 种之一，非法回退 `zh-CN`。 |
| `data_dir` | String | `""` | 空 = 默认 `%APPDATA%\LexiCode`；非空必须是绝对路径。 |
| `tts_cache` | bool | `true` | 朗读音频缓存开关（离线 WAV 与在线 MP3 共用）。 |
| `tts_engine` | String | `auto` | 朗读引擎：`auto`/`baidu`/`youdao`/`sapi`；非法回退 `auto`（`load()` 规范化）。仅 `tts_cache=true` 且非 `sapi` 时尝试在线音色，失败/取消回退 SAPI；`tts_cache=false` 时直接走 SAPI。 |
| `conflict_processes` | Vec\<String\> | `[]` | 热键冲突白名单；空 = 绝不结束任何进程。 |
| `theme` | String | `auto` | `auto`/`light`/`dark`；非法回退 `auto`。 |
| `ui_language` | String | `zh-CN` | `zh-CN`/`en-US`；非法回退 `zh-CN`。 |

默认值也可从 `Settings::default()` 读出；`Settings::load()` 在 `serde` 之后还会做额外规范化：空 `base_url`/`model` 回填、`explain_language` 白名单、`tts_engine` 非法回退 `auto`、`data_dir` trim、`conflict_processes` trim/去空、`theme`/`ui_language`/`hotkey` 非法回退；`api_key` 为空时读 `env_api_key()` 兜底。

### 6.3 `Settings` 读写与 Key 处理

- 文件位置：`settings_path()` = `%APPDATA%\LexiCode\settings.json`（固定，不随 `data_dir` 迁移/变化）；`app_data_dir()` 依次尝试 `APPDATA` → `USERPROFILE`/`HOME` 下 `.lexicode` → 当前目录 `.lexicode`。
- `load()`（L141）：读文件；不存在/解析失败 → `Settings::default()`；解析后做上述规范化；Key 为空时用环境变量兜底（`DEEPSEEK_API_KEY`，trim 且滤空）。
- `save()`（L204）：`create_dir_all` 目录；序列化 `for_disk(env_api_key())` 的 pretty JSON；写盘失败返回错误（状态栏“保存设置失败：…”）；不写日志/不上传。
- `for_disk(env_key)`（L218）：`api_key` trim 后若等于当前环境变量值则清空，其余字段照抄——因此环境变量兜底的 Key 不会在“保存设置”时落盘；用户手填的 Key 正常保存。若用户手填的 Key 恰好等于环境变量值，也会被视为兜底而不落盘（按值比较，不区分来源）。
- `has_api_key()`：`api_key` trim 非空；`env_api_key()`：读环境变量并 trim 滤空。
- 设置页在 Key 来自环境变量时显示提示：“当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。”
- `endpoint()`（L233）：`base_url.trim().trim_end_matches('/')`；若已以 `/chat/completions` 结尾则原样使用，否则追加 `/chat/completions`。例如 `https://api.deepseek.com` → `https://api.deepseek.com/chat/completions`。
- 保存行为（`app.rs:454`）：trim `api_key`/`base_url`/`model`，空回填默认；`theme`/`ui_language`/`explain_language` 逐项校验，非法直接报错不保存；`tts_engine` 经 `TtsEngine::parse` 规范化（非法回退 `auto`）；`conflict_processes = normalize_process_names(conflict_text)`；`data_dir` trim 后 `resolve_data_dir(&draft)` 校验，非法直接报错；若热键输入与当前不同先 `switch_hotkey`，失败则“其它设置未保存”并返回；`data_dir` 改变则 `migrate_data_dir(target)`，失败直接返回；以上成功后才 `self.settings = draft.clone()` 并写盘；成功时立即应用主题/界面语言，`autostart::sync(start_with_windows)`，追加数据目录/开机启动提示；若 `current_hotkey.is_none()` 则显示热键提示卡；状态栏显示“设置已保存到 {settings_path}…”。
- “恢复默认”（设置页）只把 `draft = Settings::default()`，不自动保存；“保存并测试连接”先 `save_settings` 再 `test_connection`（`llm::ping`）。
- 注意：`save_settings` 里的迁移、写盘、注册表同步都是 UI 线程同步操作；失败点前的步骤可能已生效（例如热键切换、迁移成功但写盘失败），状态栏会给出对应错误。

### 6.4 数据目录解析与迁移（D-续1）

- 解析 `resolve_data_dir(&Settings)`（`settings.rs:268`）优先级：
  1. 环境变量 `LEXICODE_DATA_DIR`：非空时优先；必须是绝对路径，否则 `Err("环境变量 LEXICODE_DATA_DIR 必须是绝对路径（当前为 `…`）")`（不再回退到其它来源，防止误写相对/未知目录）。
  2. `settings.data_dir`：非空时使用；必须是绝对路径，否则 `Err("数据目录必须是绝对路径（当前为 `…`），请到「设置」里改回默认或选择有效目录")`。
  3. 默认 `app_data_dir()`；`source` 分别为 `env`/`setting`/`default`。
- `data_dir_or_default(&Settings)`：运行入口（生词本/音频缓存/展示）用，解析失败时回退默认目录；设置页用 `resolve_data_dir` 显示错误。`data_dir_error` 可用于取错误文本。`settings.json` 始终在 `%APPDATA%\LexiCode`；`wordbook.db` 与 `audio/` 位于数据目录。
- 迁移 `migrate_data_dir(target)`（`app.rs:608`），在 `save_settings` 中、写盘/赋值前执行：
  1. 目标与当前数据目录相同 → 不迁移。
  2. `create_dir_all(target)`，写探针文件 `.lexicode-write-test-{pid}` 验证可写（失败返回错误）。
  3. 若目标已有 `wordbook.db` → 不覆盖、不合并，直接沿用目标现有生词本（迁移结果 `ExistingTarget`）。
  4. 否则若当前有 `wordbook.db`：`wordbook.checkpoint()` → 复制 `wordbook.db`，尽力复制 `-wal`/`-shm` 与 `audio/` 目录（音频复制失败不阻断）；再打开目标数据库。
  5. 打开目标成功 → 替换 `self.wordbook`，`entries_loaded=false`、`ensure_entries`、`stats_loaded=false`；失败 → 尽量重开原数据库并回滚，返回错误（“打开新数据目录的生词本失败（…）：{e}；已保留原目录”）。
- 旧目录**保留不删除**（用户可手动清理）；迁移只复制生词本与音频缓存，不复制设置（设置始终在 APPDATA）；若设置了 `LEXICODE_DATA_DIR`，它会覆盖设置页选择的目录（设置页有提示与“来自环境变量”标注）。
- 设置页显示：数据目录输入框（留空=默认）、更改目录…、恢复默认、打开目录（`explorer <当前生效目录>`）；当前生效目录与来源；错误时红字显示；说明“保存后生效…”。

### 6.5 路径与目录汇总

| 用途 | 路径 | 来源 |
| --- | --- | --- |
| 设置文件 | `%APPDATA%\LexiCode\settings.json` | 固定（`settings_path`）；不随数据目录变化 |
| 生词本数据库 | `<数据目录>\wordbook.db` | `wordbook_path_for`/`resolve_data_dir` |
| 音频缓存 | `<数据目录>\audio\*.wav`（SAPI）与 `*.mp3`（在线音色） | `audio_dir_for`（`Settings::load()`） |
| 默认数据目录 | `%APPDATA%\LexiCode` | `app_data_dir` 回退链 |
| 安装目录资源 | 窗口图标 `assets/icon-64.rgba`；EXE 资源 `assets/lexicode.ico` | `main.rs`/`build.rs` 编译期嵌入 |

---

## 7. 界面、主题与 i18n

### 7.1 布局

- 顶栏（`top_bar`，`app.rs:1359`）：品牌“LexiCode”+ 副标题、右上角“置顶/已置顶”按钮（`toggle_pinned`，立即生效并写盘）、页签“查词 / 生词本 / 设置”（选中态高亮）。顶栏下方在 `show_hotkey_prompt && current_hotkey.is_none()` 时显示热键提示卡（`hotkey_prompt`，`app.rs:827`）。
- 底栏（`status_bar`，`app.rs:1412`）：状态信息（成功/错误色，带旋转指示表示请求中或流式生成中）。
- 中央面板：按 `Tab` 显示 `lookup_tab`（1453）/`wordbook_tab`（1773）/`settings_tab`（2071）；均为可滚动区域（查词/生词本/设置内容超出窗口高度时滚动）。
- 窗口：默认 560×720、最小 460×560；`pinned`/`fixed_size` 启动时通过 `ViewportBuilder` 生效，运行期由 `apply_window_prefs`（`app.rs:378`）发送 `WindowLevel`/`Resizable`/`EnableButtons` 并用 `sync_window_frame`（`app.rs:2915`）直接改 Win32 样式位兜底（固定大小且最大化时 `ShowWindow(SW_RESTORE)`），每帧同步。
- 托盘/关闭/隐藏：见 §3.3、§8.1。

### 7.2 查词页（`lookup_tab`，`app.rs:1453`）

- 输入框：提示“输入单词、代码标识符，或粘贴一段要翻译的文本”；Enter 提交；按钮在 `pending` 时为“查询中…”并禁用，否则整句按“翻译”、词条按“解释”显示。
- 词条模式下输入框下方显示“拆分”chips（`term::split_identifier` 结果），用于提示标识符拆分；文本模式不显示。
- “回答”行：简洁/详解分段选择（沿用 `style_sel`，提示“简洁更省 token；详解给出完整六段”）；切换且存在同词结果且非 `pending` 时会 `start_lookup(term, true)` 重查；整句模式不显示档位行。
- 流式显示：`pending` 且 `result` 为空时显示“模型思考中…”/“模型翻译中…”+ spinner；已有部分 `result` 时显示“正在生成…”/“Streaming…”+ spinner，正文随 `Delta` 逐段渲染；完成后显示最终结果（含 `length` 警告后缀）。
- 操作按钮行：朗读（`LookupAction::Speak`，文本模式用 `result_term`、词条用 `spoken_form(result_term)`；按 `settings.tts_engine` 调 `speak_with_options`）、停止朗读、加入生词本（有结果且非文本且 `!in_book` 且非 `pending`）、已在生词本（`in_book`，禁用/提示）、重新解释/重新翻译（有 `result_term` 且非 `pending`；`force=true`）、复制解释、从剪贴板取词（`PasteClipboard`，始终可用）。
- 结果区先 `format_usage_line` 再 `render_markdown` 渲染；缓存命中时用量行标注缓存；流式期间结果区随 `Delta` 更新。
- 无结果时显示“怎么用”及 3 条提示（选中/热键/输入框）与“默认使用 DeepSeek，第一次使用请先到「设置」填 API Key。”。
- 操作反馈（中英双语）：朗读成功“正在朗读「{text}」（{音色}）”（中文用 `UsedVoice::label()`、英文用 `voice_label_en`）、停止“已停止朗读”、复制“解释已复制到剪贴板”/“结果已复制到剪贴板”、加入生词本成功“已加入生词本「{term}」”、从剪贴板取词为空“剪贴板里没有可查询的文本”等。

### 7.3 生词本页（`wordbook_tab`，`app.rs:1773`）

- 顶部：搜索框（按 `term` 大小写不敏感子串过滤，`filter`）、条数“共 N 条”、操作按钮：导入 CSV / 导入 Anki / 导入 TXT、导出 CSV / 导出 Anki / 导出 TXT、停止朗读。
- 导入：`rfd` 原生文件对话框；导入 CSV 过滤器只认 `csv`；导入 Anki/TXT 认 `txt`/`tsv`；导入后刷新列表；状态“已从 TXT 导入 N 条”等（CSV/Anki 有对应文案）。导出默认文件名 `lexicode-wordbook.csv`、`lexicode-anki.txt`、`lexicode-wordbook.txt`；成功状态“已导出 N 条到 …”；失败显示错误。
- 每个词条行：词条名、更新时间/解释预览（`preview`）、查看（`WordbookAction::View` → 弹窗展示完整解释）、朗读（`spoken_form(term)`；按设置 `tts_engine` 调 `speak_with_options`，状态栏显示所用音色）、删除（`confirm_delete`/确认后 `delete(id)`）、停止朗读；查看/删除等反馈走状态栏。删除/加入/导入/导出后刷新 `entries` 与缓存计数。
- 列表来源：`self.entries`（`ensure_entries`/`reload_entries` 从 `wordbook.list()` 读取）；搜索在内存过滤。

### 7.4 设置页（`settings_tab`，`app.rs:2071`）

整页可滚动，分为五区（`ui.separator()` 分隔）：

1. **外观**：主题下拉（跟随系统/浅色/深色）、界面语言下拉（简体中文/English）；提示“保存设置后立即切换；主题选「跟随系统」时会随 Windows 深色/浅色模式自动切换”。
2. **模型接口**：API Key（密码框 + 显示勾选）、Base URL、模型、`max_tokens` 滑杆 200–4000、`temperature` 滑杆 0.0–1.5、自动加入生词本、思考模式（“仅对 DeepSeek 官方接口生效；查词建议保持关闭”）、默认回答档位（简洁/详解，提示“简洁目标是 180–250 token；详解给完整六段”）、解释语言（8 种）、窗口（置顶/固定大小）、启动（开机自动启动（静默到托盘））；附窗口/托盘/自启说明。
3. **朗读**：朗读引擎下拉（自动（在线优先）/ 在线 · 百度女声 / 在线 · 有道（英文词）/ 离线 · Windows SAPI；英文界面用 `tts_engine_label`）；提示“自动：英文词优先百度/有道在线音色，失败或中文内容回退 SAPI；在线朗读需要联网，首次播放后会缓存到 <数据目录>/audio。”；`tts_cache` 勾选（“缓存朗读音频…”）与说明：关闭后直接走 SAPI 即时朗读、不写缓存；清除音频缓存只删 `<数据目录>/audio` 下 wav/mp3，不影响生词本。
4. 操作行：保存设置、恢复默认、保存并测试连接（`testing` 时禁用）；保存成功/失败状态栏提示。
5. **数据与热键**：数据目录（输入框 + 更改目录… + 恢复默认 + 打开目录，显示生效目录/来源/错误）、全局热键（输入框 + 应用 + 当前生效/无、语法说明、`hotkey_error` 红字）、热键冲突白名单（`conflict_text` + 说明“留空=只提示、绝不结束任何程序；填写后仅当在提示卡点「关闭它们并重试」并确认才结束白名单进程”）、设置文件/生词本路径展示（`settings_path()`、`wordbook_path_for(&draft)`）。
6. **查询与缓存**：`refresh_stats` 后展示今日/累计查询次数与输出 token；查询缓存条数与“清除查询缓存”“清除音频缓存”按钮（仅清缓存，不动生词本）；提示“缓存只保存成功的解释（被截断的结果不缓存）；清缓存不影响生词本”；API Key 本地保存提示；环境变量 Key 提示（当 `draft.api_key == env_api_key()`）。

热键切换交互：点击“应用” → `apply_hotkey` → `normalize_hotkey` 成功后 `switch_hotkey`（`try_switch_hotkey`：先注销旧键、注册新键；新键失败尝试恢复旧键并报错，见 §8.4）→ 成功写盘并更新 `hotkey_label`；失败保留旧键并显示 `hotkey_error`。热键提示卡上有“重试注册 / 更换热键（跳到设置页并提示）/ 关闭提示”，并在检测到白名单进程时提供“关闭它们并重试”（二次确认后 `terminate` 再重试）。

### 7.5 热键提示卡与冲突白名单

- 触发：启动时热键管理器初始化失败或注册失败（`hotkey.error` 非空 → `show_hotkey_prompt=true`）；换键失败（`apply_hotkey`）也会设置 `hotkey_error`（不一定自动弹卡，卡片显示条件为 `show_hotkey_prompt && current_hotkey.is_none()`）。
- 卡片：错误详情（`hotkey_error` 或“热键 {label} 已被其它程序占用。”）；引导关闭占用程序后“重试注册”或换键；显示白名单检测到的运行中进程（`conflict_found`，格式 `name（PID n）`）；白名单非空但没检测到时提示“白名单（…）里没有检测到正在运行的进程。”；空列表时只提示、不结束任何进程。
- “关闭它们并重试”：先切 `confirm_conflict_kill=true` 并显示“确认结束这些进程并重试注册？”；点“确认关闭”才调用 `conflict::terminate(&pids)`（只针对 `conflict_found` 中的 PID），随后 `retry_hotkey`；取消则不改任何进程。`retry_hotkey` 成功后清 `hotkey_error`/`show_hotkey_prompt`/`conflict_found` 并写盘；失败则刷新 `conflict_found` 并显示错误。
- 启动时“热键管理器初始化失败”的重试：`try_switch_hotkey` 检测到 `manager == None` 会报“全局热键管理器初始化失败，无法注册热键（重启程序再试）”；即本次会话无法通过换键恢复，需要重启（已知限制，见 §9.3）。

### 7.6 Markdown 简易渲染器（`app.rs:3023–3127`）

- `preview(text, max_chars)` 生成列表/词条预览：折叠空白、截断加“…”。
- `render_markdown(ui, text, lang)`：按行处理；仅识别：
  - 标题行：`#`/`##`/`###`（去前缀后按级别设置字号/粗体）；
  - 列表项：`- `、`* `、`• `（渲染为圆点/缩进；无序列表）；
  - 行内：`**粗体**` 与 `` `代码` ``（`inline_segments`/`inline_ui` 按标记配对切换；代码用等宽/背景色）。
  - 空行/普通行按普通段落绘制；`render_markdown` 不做完整 Markdown 解析，**不支持**表格、代码块（多行 ```）、链接、图片、有序列表、引用块、HTML、转义、嵌套列表/缩进层级等。
- 因此提示词要求模型只用 `###` 标题与 `- ` 列表和少量行内 `**`/`` ` ``；模型若输出其它语法会按纯文本显示。未配对的行内标记会让该行后续状态翻转（已知限制）。

### 7.7 主题（`src/theme.rs`）

- `Theme { Auto, Light, Dark }`，`parse`（`auto`/`light`/`dark` 大小写不敏感，非法返回 `None`，调用方回退 `Auto`）；`Settings.theme` 默认 `"auto"`，保存后立即 `apply_theme`；`logic` 每帧 `sync_theme` 在 Auto 时检测系统明暗变化并重算。
- 调色板（`theme.rs:97–120`）：
  - 深色：window `#14161B`、panel `#1B1F27`、card `#232833`、border `#2E3643`、text `#E6EAF0`、muted `#8A93A3`、accent `#5B8CFF`、success `#3DD68C`、error `#FF6B6B`。
  - 浅色：window `#F5F6F8`、panel/card `#FFFFFF`、border `#E2E6EC`、text `#1D2128`、muted `#6B7382`、accent `#3D6DFF`、success `#1F9D62`、error `#D64545`。
- `resolve(theme, system_dark)`：Auto → `system_dark.unwrap_or(true)`（系统未知时回退深色），Light/Dark 固定；`detect_system_dark` 读 `RawInput::system_theme` / `Context::system_theme()`；`apply_theme` 设置 `fallback_theme = Dark`，同时装深/浅两套 visuals，`apply_style` 统一圆角/间距/字体，`set_theme(ThemePreference)`（Auto=System，Light/Dark 明确指定）；重复调用幂等；`build_visuals` 按调色板生成 `Visuals`（单测断言关键字段）；`card_frame(palette)` 提供卡片样式。
- 应用：`build_visuals`、`apply_style`、`card_frame` 等被 `app.rs` 用于顶栏/卡片/输入/按钮等；`Theme::Auto` 下系统切换由 egui 自动生效（`sync_theme` 处理应用侧状态）。

### 7.8 界面语言（`src/i18n.rs` / `app.rs`）

- `Lang { ZhCn = "zh-CN", EnUs = "en-US" }`；`Lang::parse` 接受 `zh-CN`/`zh_cn`/`zh`、`en-US`/`en_us`/`en`；空/非法返回中文错误；`label()` 为“简体中文”/“English”；`is_en()`；`pick(zh, en)`；`app.rs` 的 `tr(lang, zh, en)` 用于带格式参数的文案。
- 切换：设置页选择后保存，`save_settings` 立即 `self.lang = ...` 并重绘；`Lang` 也用于状态栏/卡片/页签/按钮/提示等。不是 key 表方案：所有文案在调用处内联双语，需要同时维护中英两套字符串；新增文案需在两处补齐。
- 未本地化清单：`llm.rs` 的错误串（网络/超时/接口错误等）与校验文案为中文；`hotkey::describe_register_error` 的底层描述保留中文；托盘菜单、窗口标题（`LexiCode`）、`settings.json` 字段名、`wordbook.db` 内容/CSV/Anki/TXT 格式为英文/原样；数据目录相关错误部分由 `settings.rs` 生成中文（设置页直接显示）。英文界面下这些仍为中文或英文，属已知限制。
- 主题与语言保存在 `settings.json`（`theme`、`ui_language`），不随数据目录迁移。

---

## 8. 系统集成

### 8.1 系统托盘与关闭到托盘（`src/tray.rs` + `app.rs`）

- `Tray::new(&ctx)` 在 UI 线程注册隐藏窗口类 `LexiCodeTray` 并创建隐藏窗口，`Shell_NotifyIconW` 添加图标（提示“LexiCode · AI 编程词典（单击打开，右键退出）”）；创建失败返回 `Err`，app 退化为“关闭即退出”且不会以隐藏状态启动（`start_hidden = start_hidden && tray.is_some()`）。
- 左键/双击托盘图标 → `SHOW_REQUESTED` + repaint；右键菜单“打开 LexiCode”“退出” → 显示/退出；`SHOW_REQUEST_MESSAGE` 由托盘窗口过程转为显示请求；`logic` 中 `take_show_request()` → `show_window`；`take_quit_request()` → `allow_close=true` + `Close`。
- 关闭拦截：`ctx.input(|i| i.viewport().close_requested())` 且 `!allow_close && tray.is_some()` → `CancelClose` + `hide_to_tray`（`Visible(false)` + `trim_working_set()`）；点托盘“退出”才真正退出；无托盘时关闭直接退出。
- `Tray::drop`：`NIM_DELETE` 移图标 + `DestroyWindow`。
- 已知限制：未处理 `WM_TASKBARCREATED`（Explorer 重启后图标不会自动重新添加）；`trim_working_set` 只是调用 `EmptyWorkingSet`，不保证内存立即回落；托盘窗口依赖 eframe/winit 的消息泵（逻辑线程即 UI 线程）。

### 8.2 开机自启（`src/autostart.rs`）

- 设置页“开机自动启动（静默到托盘）”对应 `Settings.start_with_windows`；保存设置时 `save_settings` 调 `autostart::sync(start_with_windows)`；失败只追加状态栏提示“；但开机启动设置失败：{e}”，不影响其它设置。
- `enable()` 写 HKCU `Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，内容 `"<当前 exe 路径>" --minimized`（路径带引号；去掉 `\\?\` 前缀）；`disable()` 删除该值（不存在视为成功）；`is_enabled()` 查询值；`sync(want)` 根据 want 调 enable/disable；不需要管理员权限。
- `main` 识别 `--minimized` 后 `start_hidden=true`（若托盘创建失败则不隐藏）。非 Windows：`is_enabled` false、`enable` 报错、`disable`/`sync` 优雅处理。

### 8.3 单实例（`src/single_instance.rs`）

- 命名互斥量 `Local\LexiCode.SingleInstance`（`Local\` 为当前登录会话命名空间）；`acquire()`：`CreateMutexW` 成功且 `GetLastError() != ERROR_ALREADY_EXISTS` → `Ok(Some(Guard))`；已存在 → `Ok(None)`；其它错误 `Err`。
- 第二个进程：`activate_existing()`（最多等 5s）优先找托盘窗口（`LexiCodeTray`）并 Post `SHOW_REQUEST_MESSAGE`，走已有实例的正常“显示窗口”流程（恢复置前/取消最小化）；若找不到托盘窗口则按标题 `LexiCode` 找主窗口并恢复/置前；之后 `main` 直接返回，不打开窗口、不占托盘、不注册热键。
- 首个实例的 `Guard` 活到 `main` 结束（进程退出释放互斥量）；同名互斥量被占用但旧进程尚未创建托盘/窗口的短暂窗口期，激活可能等满 5s 后放弃；跨登录会话/不同用户可各开一个实例（`Local\` 会话级）。
- 单元测试：`same_mutex_is_exclusive_until_first_guard_drops`（Windows-only）。

### 8.4 热键注册、切换与冲突处理

- 启动：解析 `hotkey`（`normalize_hotkey`）→ `GlobalHotKeyManager::new()`（失败 `manager=None`）→ `register(HotkeySpec::to_hotkey())`（失败记录 `hotkey_error` 且 `current_hotkey=None`）；`HotkeyStartup` 传给 app；热键监听线程无条件启动。
- 运行期切换（`switch_hotkey`/`apply_hotkey`/`retry_hotkey`）：`try_switch_hotkey`（`app.rs:2670`）：
  - `manager == None` → 错误“全局热键管理器初始化失败，无法注册热键（重启程序再试）”，当前无热键；
  - 先 `unregister(old)`（失败：保留 old 并报“注销旧热键 … 失败”），再 `register(new)`；
  - 新键注册失败：尝试重新 `register(old)` 恢复旧键；成功则错误信息附“（已保留旧热键 …）”；旧键也失败则“旧热键 … 也没能恢复，请换一个组合再试”；返回仍然生效的 `Option<HotkeySpec>`。
  - 成功后 app 更新 `current_hotkey`/`hotkey_label`，清除 `hotkey_error`/`show_hotkey_prompt`/`conflict_found`；`apply_hotkey` 会写盘，失败则提示且保留旧键（`settings.hotkey` 仍为旧值）。
- 冲突提示与白名单：错误详情由 `hotkey::describe_register_error` 给出（含“已被其它程序占用”等，中文）；白名单解析/匹配/结束见 §7.5、`conflict.rs`；白名单默认空，空列表不调用 `terminate`；终止进程仅在用户确认后，且 `terminate` 只杀传入 PID、失败/权限不足返回错误。
- 另：`retry_hotkey` 在失败后会 `refresh_conflict_processes`（读白名单列表 + `find_running`）更新提示卡；`retry_hotkey` 用当前设置的热键文本重试；成功时“全局热键已注册：{label}”并保存设置。

### 8.5 朗读与音频缓存（`src/tts.rs`）

- **入口与类型**：`Speaker`（`Arc<SpeechHandle>` 可克隆共享）；`speak(text)`、`speak_with_cache(text, use_cache)`（旧接口，恒走离线 SAPI/PlaySoundW 路径）与 `speak_with_options(text, use_cache, engine)`（v0.3 UI 使用，支持在线音色）；`stop()` 取消当前生成/播放；`SpeechHandle::drop` 在最后一个 clone 释放时 stop 并杀子进程，MP3 由 MCI 停播。
- **引擎与音色**：`TtsEngine { Auto, Baidu, Youdao, Sapi }`（默认 `Auto`，`Settings.tts_engine`）；`UsedVoice { Baidu, Youdao, Sapi }`，`label()` 用于中文状态栏、`app.rs` 的 `voice_label_en` 用于英文。`Auto`：短英文文本（≤60 个可打印 ASCII 字符）先试有道、再试百度；其它文本先百度；`Baidu` 只试百度；`Youdao` 先有道、再百度；`Sapi` 直接离线。`tts_cache=false` 或 `TtsEngine::Sapi` 时不发在线请求，直接 SAPI。
- **在线流程**（`speak_with_options`，见 `tts.rs:405–437`）：在 `speak_lock` 内先停上一次播放/子进程；按 `online_candidates` 顺序对每个候选：若 `<数据目录>/audio/<hash>.mp3` 有效（> 1024 B 且通过 `is_plausible_mp3` 粗检）则直接播放；否则用 blocking HTTP 客户端请求百度/有道公开朗读接口取 MP3（校验 2xx 与内容像 MP3），原子写入 `.tmp` 后再改名；MCI（`mciSendStringW`，`Win32_Media_Multimedia`）播放；播放失败会删缓存并试下一个候选。全部在线候选失败 → 回退 SAPI（`speak_sapi_locked(text, true)`）；用户取消（`stop()`/新朗读）→ 不再回退。在线成功后 `Ok(UsedVoice::Baidu/Youdao)`，回退/离线为 `Ok(UsedVoice::Sapi)`。
- **离线 SAPI 流程**（`speak_sapi_locked` / `speak_with_cache`）：串行（`speak_lock`）；`cache_plan(use_cache, cached_valid)`：`use_cache=false` → `DirectOnly`（PowerShell 即时朗读，不读写 WAV）；`use_cache=true` 且 `is_valid_cached_wav`（存在且 > 44 字节）→ `PlayCached`（`PlaySoundW` 异步播放，不启动 PowerShell）；否则 `Generate`（PowerShell 生成 WAV，10s 超时、10ms 轮询；`cancelled` 时放弃播放）→ 校验 >44 字节后 `PlayCached`；生成失败回退 `speak_direct`（不缓存）。
- **缓存路径与键**：`audio_cache_dir()` = `audio_dir_for(&Settings::load())`（数据目录/audio）；SAPI：`cache_key` = FNV-1a64(`"sapi-wav-v1"` + `\0` + voice + `\0` + trim(text))，voice = 含 CJK ? `zh-default` : `en-US`，文件名 `{:016x}.wav`；在线：`online_cache_key` = FNV-1a64(域 + `\0` + text)，域为 `baidu-mp3-v1` / `youdao-mp3-v1`，文件名 `{:016x}.mp3`。`clear_audio_cache` 先停本进程播放，删除缓存目录顶层的 `.wav`/`.mp3`（不递归），返回删除数；目录不存在 `Ok(0)`。
- **进程**：PowerShell 路径优先 `System32\WindowsPowerShell\v1.0\powershell.exe`，否则 PATH 的 `powershell.exe`；`-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command <script>`；`CREATE_NO_WINDOW`（不闪控制台）；`stdin` 管道、`stdout`/`stderr` 丢弃；WAV 生成/朗读脚本用 `System.Speech`（英文用 en-US 语音、其它用默认语音）。
- **非 Windows**：Windows 专属播放/语音实现走桩分支（MCI/PlaySound/System.Speech 不可用），朗读不可用；`SpeechHandle` 生命周期仍成立；`tts.rs` 有 1 个 `#[cfg(not(windows))]` 单测。
- **已知限制**：在线音色使用的是百度/有道的公开朗读接口（非正式付费 API，可能限流、变更或需要额外参数；失败即回退 SAPI，不保证音质/可用性）；无 Edge TTS（尝试因 TLS 重置放弃，保留为后续候选）；无 `tts_voice`/`tts_rate`/试听/音量/逐字同步；在线 HTTP 请求与 MCI 启动都在 UI 线程同步执行，首次播放或网络慢时界面会等待（SAPI 生成同样可能阻塞，最多 10s）；`.mp3` 缓存仅按 >1 KiB + 粗略帧头判断，无损性/可播性最终由 MCI 实际播放校验；WAV 校验只查 >44 字节，坏文件播放失败后删除重建；缓存键包含完整文本（长文本缓存文件名哈希碰撞概率低但非加密哈希），无缓存容量上限/TTL；`tts_cache=false` 时旧缓存保留、不清理（可手动清）；`tts_engine` 只影响 `speak_with_options`，`speak_with_cache`/`speak` 恒走离线路径；`Sapi`/回退时无在线音色。

### 8.6 图标与构建脚本

- `assets/make_icon.py`（Pillow）：1024 母版（蓝紫→天蓝渐变圆角方块 + 白色“A 文”）；产出 `assets/lexicode.ico`（16–256 多尺寸）、`lexicode-256.png`、`icon-64.rgba`；`assets/make_preview.py` 生成 README 宣传图与演示 GIF（`docs/images/social-preview.png`、`docs/images/demo.gif`）。
- `build.rs`：仅 Windows MSVC 生效；`assets/lexicode.ico` 变化触发重跑；用 `rc.exe`（PATH 或 Windows Kits）把 `1 ICON` 与 VERSIONINFO（产品名 LexiCode 等，`FileVersion`/`ProductVersion` 由 `CARGO_PKG_VERSION` 生成，当前 `0.3.0`，`build.rs:33` 读取版本、`L48/L49` 设 FILEVERSION/PRODUCTVERSION、`L60/L61` 设 FileVersion/ProductVersion）编成 `.res` 并 `cargo:rustc-link-arg-bins` 链接进 exe；找不到/失败输出 warning 并跳过（不阻断构建）。窗口图标在 `main.rs` 用 `include_bytes!("../assets/icon-64.rgba")` 传给 `ViewportBuilder::with_icon`；桌面快捷方式图标指向稳定路径 `%LOCALAPPDATA%\LexiCode\lexicode.ico`（69,883 B，由 lead 在真机创建/校正）。

### 8.7 流式输出（SSE，v0.3）

- **客户端**（`src/llm.rs`）：`explain_stream(settings, term, style, on_delta)` 与 `explain_text_stream(settings, text, on_delta)` 是 UI 实际使用的入口；`explain`/`explain_text` 保留为非流式公开 API（供测试/兼容调用保留，不参与查词页/生词本/整句路径）。`ping` 仍是非流式 1-token 请求。
- **请求体**：`build_stream_payload` 在 `build_payload` 基础上设 `stream: true` 并加 `stream_options: { include_usage: true }`；`thinking` 的附加条件不变（仅 DeepSeek 官方端点）。
- **重试**：`stream_request`（`llm.rs:573–613`）在 400/422 时按错误体文本依次去掉 `thinking`（若存在且报错提到 thinking）或 `stream_options`（若报错提到 stream_options/stream options）后重试；最多 4 次尝试（`attempt in 0..4`），无可去掉字段或再次失败则返回“接口返回 {status}：{error}”；成功非 2xx 响应体用 `extract_error_message`/`truncate(300)`。`request`（非流式）仍只支持去掉 `thinking` 一次。
- **SSE 解析**（`explain_request_stream`，`llm.rs:333–413`）：逐行 `BufReader::lines()`；空行跳过；若某行以 `{` 开头且能解析为 JSON，则兼容“忽略 stream 标志直接返回完整 JSON”的网关（取 `choices[0].message.content`、`finish_reason`、`usage`）；否则 `parse_sse_line`：仅处理 `data:` 行（`data: [DONE]` 结束；`data:` 空行忽略；其它非 `data:` 行/注释/保活行忽略）；解析 JSON 的 `error.message`/`error`（`模型返回错误：…`）、`choices[0].delta.content` 或 `choices[0].message.content`、`finish_reason`、`usage`；`data:` 行单行 JSON，不做多行 `data:` 拼接。网络/读取错误 `读取流式响应失败：{e}`；回调 `on_delta` 在每个非空增量上调用；末尾 `trim` 后空内容按 `finish_reason` 报错（同非流式）；`finish_reason` 为空时默认 `"stop"`；`finish_explanation` 对 `"length"` 追加截断警告。
- **UI 消费**（`src/app.rs`）：`start_lookup` 生成递增的 `lookup_seq`，`on_delta` 发 `WorkerMsg::Delta{seq,term,text}`；`poll_worker` 校验 `seq` 与当前词条后把增量追加到 `result`，避免过期流覆盖新词条；非空 `result` 时显示“正在生成…”/“Streaming…”，逐段重绘 `render_markdown`；`Explained` 到达后按最终 `markdown` 覆盖（含警告后缀）、`pending=false`，再走 `record_lookup`/缓存/`auto_save`。`pending` 期间“加入生词本”“重新解释/重新翻译”禁用；生词本/缓存命中与 `force=true` 都递增 `lookup_seq` 作废旧流。
- **中断与错误**：流中途出错且已收到部分内容时，保留已生成文本并在状态栏显示“生成中断：{e}（已保留已生成的部分内容）”（英文 `Generation interrupted: {e} (partial output kept)`）；不写查询缓存、不记 `lookups`、不自动保存；`result_usage=None`、`result_cached=false`。流干净结束才走缓存/统计/自动保存；`finish_reason == "length"` 不写缓存、`auto_save` 仍写带警告内容。
- **已知限制**：查询线程不可取消——过期流只是输出被丢弃，后台线程仍会读到结束或 120s 总超时（总超时包含整个流式时长，长回答可能被 120s 截断）；无 `AbortController`/增量取消；`stream_options` 对所有端点都先发送，依赖错误体文本触发重试（某些网关静默忽略/报错不含关键字时可能失败）；SSE 只支持 `data:` 单行 JSON 与 `[DONE]`，不处理多行 data/其它事件格式；usage 依赖网关返回（`include_usage` 或末尾 usage 块），否则为 `None`；`finish_reason` 缺失时按 `stop` 处理，不追加截断提示；流式与非流式共用 120s/15s 超时；`Delta` 不写库，崩溃/强退时已生成文本不保留。

### 8.8 安装包、代码签名与发布工作流（v0.3）

- **NSIS 安装包**（`installer/lexicode.nsi`，108 行）：NSIS 3.13、`Unicode true`；默认 `VERSION=0.0.0`、`OUTFILE=lexicode-<VERSION>-windows-x64-setup.exe`（构建时用 `/DVERSION=…`、`/DOUTFILE=…` 覆盖）；按当前用户安装到 `%LOCALAPPDATA%\Programs\LexiCode`（`RequestExecutionLevel user`，无需管理员）；安装 `lexicode.exe`、`LICENSE`、`README.md`，创建开始菜单与桌面快捷方式，写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode`（DisplayName/DisplayVersion/Publisher/DisplayIcon/InstallLocation/UninstallString/QuietUninstallString/NoModify/NoRepair/EstimatedSize 12000）；重复安装提示覆盖；卸载删除文件、快捷方式与卸载项，**保留 `%APPDATA%\LexiCode` 设置/生词本/音频**；MUI 简体中文 + English。
- **发布工作流**（`.github/workflows/release.yml`，196 行）：`push` tag `v*` 触发，`windows-latest`，`permissions: contents: write`；`cargo build --release --locked`；校验 tag（去掉 `v`）与 `Cargo.toml` 版本一致（不一致报错退出）；若配置 `WINDOWS_SIGN_CERT_PFX_BASE64`/`WINDOWS_SIGN_CERT_PASSWORD` 则用 `signtool` 对 exe 签名（SHA-256 + 时间戳，时间戳 URL 默认 `http://timestamp.digicert.com`，可用 repo variable `WINDOWS_SIGN_TIMESTAMP_URL` 覆盖；未配置输出 warning 并跳过）；安装 NSIS（缺失时 `choco install nsis`）并构建 `setup.exe`（`makensis /DVERSION=… /DOUTFILE=… installer\lexicode.nsi`）；生成便携 zip `lexicode-v<ver>-windows-x64.zip`（`target\release\lexicode.exe` + `LICENSE` + `README.md`）；生成各产物 `.sha256`（小写十六进制）与 `SHA256SUMS.txt`；对 setup 也可选签名；用 `softprops/action-gh-release@v2` 创建 Release（自动 notes，附 zip、setup、各自 `.sha256`、`SHA256SUMS.txt` 共 5 个文件）。
- **签名说明**（`docs/SIGNING.md`，113 行）：可选签名，未配置证书时发布未签名产物并给出 SmartScreen 提示说明；`signtool sign /fd SHA256 /f <pfx> /p <password> /tr <timestamp> /td SHA256` + `verify /pa /v`；PFX 证书通过 Secrets 注入，硬件令牌/云签名不在当前流水线支持范围；OV/EV 证书可减少 SmartScreen 警告但需积累声誉；仓库不存证书/密码。
- **本地实测**（lead）：`makensis` 生成 `target\lexicode-v0.3.0-windows-x64-setup.exe` **4,086,729 B**（13:54:07，SHA-256 `CC1894DB2D1331B0B4CE51FE53253BCC030A360B616CE2463DCA0C81241DCFF3`，仓库根目录不保留该文件）；静默安装（文件/快捷方式/HKCU 卸载项 DisplayVersion 0.3.0）→ 安装版 exe 启动（窗口标题 LexiCode）→ 静默卸载后文件/快捷方式/注册表清理、`%APPDATA%\LexiCode` 保留；随后恢复桌面快捷方式指向 `target\release\lexicode.exe`。
- **runner 发布实测**（2026-12-20 14:15，lead 核对）：GitHub Actions CI run **50589684566**（push `35841e6`）与 Release run **50589698117**（tag `v0.3.0`）均成功；Release 在 `windows-latest` 上实跑 release 构建、可选签名判断（未配置证书 → `::warning::` → 未签名产物）、安装 NSIS 并构建 `setup.exe`、生成 `.sha256`/`SHA256SUMS.txt`、发布 GitHub Release。资产：`lexicode-v0.3.0-windows-x64.zip` **5,550,054 B**（SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`）、`lexicode-v0.3.0-windows-x64-setup.exe` **4,088,154 B**（SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`）、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B；lead 已下载核对哈希全部匹配。runner 的 setup（4,088,154 B）与本地构建（4,086,729 B）略有差异（环境/NSIS 版本差异，均成功）；产物未签名。
- **未验证/限制**：发布流水线已在 runner 实跑成功，但**未配置签名证书，发布产物未签名**，签名步骤仅走了「未配置 → warning → 跳过」路径，PFX 签名/时间戳/verify 逻辑**未用真实证书验证**；未做 MSI、自动更新、差分更新、ARM64/32 位安装包、多语言安装界面以外的本地化；安装包仅当前用户安装、不写 HKLM；卸载保留数据属有意设计；NSIS 需本机/runner 有 `makensis`（3.13）；Windows 可能对未签名安装包/exe 提示 SmartScreen。

---

## 9. 验证、限制与待同步

### 9.1 已完成的自动验证与发布（lead 13:5x 报告；发布结果 14:15）

| 项 | 结果 | 来源 |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 通过 | lead 13:5x 实测 |
| `cargo clippy --all-targets -- -D warnings` | 通过 | lead 13:5x 实测 |
| `cargo test` | **172 passed = 132 单元（Windows）+ 40 集成** | lead 13:5x 实测；本文档按当前 `src/**`/`tests/**` 内 `#[test]` 复核为 133 个单元测试标记（`tts.rs` 有 1 个 `#[cfg(not(windows))]`，Windows 下 132）+ 40 集成 = 173 标记 |
| `cargo build --release --locked` | 通过 | lead 构建；exe 12,187,648 B，mtime 2026-12-20 13:47:52；SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`；VERSIONINFO 0.3.0 |
| 本地 NSIS 安装包 | 通过 | `target\lexicode-v0.3.0-windows-x64-setup.exe` 4,086,729 B，mtime 13:54:07，SHA-256 `CC1894DB2D1331B0B4CE51FE53253BCC030A360B616CE2463DCA0C81241DCFF3`；静默安装/启动/卸载由 lead 实测 |
| 单元测试分布 | app 5、autostart 2、capture 13、conflict 2、hotkey 9、i18n 6、llm 17、settings 5、single_instance 1、term 8、theme 13、tts 24（Windows；文件内 25）、uia 10、wordbook 17 | 源码 `#[test]` 计数（Windows 实际 132） |
| 集成测试分布 | regression 6、settings 6、term 10、txt 6、wordbook 12 | `tests/*.rs` 计数 |
| 集成测试性质 | 离线；不启动 GUI、不访问网络；临时文件在系统临时目录；不读写真实 `%APPDATA%` | 测试源码阅读 |
| CI / Release（v0.3.0） | ✅ 已通过 | CI run **50589684566**（push `35841e6`）、Release run **50589698117**（tag `v0.3.0`）成功；Release 已发布（2026-12-20 14:15；`draft=false`、`prerelease=false`） |
| GitHub Release 资产（v0.3.0） | ✅ 已发布并核对 | zip 5,550,054 B、setup 4,088,154 B、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B；lead 下载后 SHA-256 全部匹配（zip `cd0a99e7…`、setup `76ed4e05…`）；**未签名**（证书未配置） |

说明：以上构建/测试/安装包与发布由 lead/Codex 执行；arch-docs 本轮**未运行** `cargo` 或 `git`，只读源码/测试/文档并做静态核对（测试标记计数 133 单元 + 40 集成）；真实运行结果以 lead 记录为准。发布流水线在 runner 上完整实跑：构建 release → 可选签名判断（未配置 → warning）→ NSIS 构建 → 生成 `.sha256`/`SHA256SUMS.txt` → 发布 Release；**签名步骤未用真实证书执行**。开发机 exe 12,187,648 B（13:47:52）与本地 setup 4,086,729 B 是开发机产物；Release 资产是 runner 构建的 zip 5,550,054 B 与 setup 4,088,154 B，runner setup 与本地 setup 体积略有差异（环境/NSIS 版本差异，均成功）。

### 9.2 真机验证状态（截至 2026-12-20 13:5x，来自 lead 报告与 AGENTS 记录）

| 真机项 | 状态 | 备注 |
| --- | --- | --- |
| 设置页滚动/换行（长文案） | ✅ 已通过（11:58；v0.3 中英文 TTS 区无裁剪） | 设置页可滚动，说明文字换行正常；lead 13:5x 复核设置页 TTS 区 |
| 流式输出（真实请求） | ✅ 已通过（13:5x） | 约 1.5s 出现半段、spinner/“正在生成”可见、4.9s 完成；usage/缓存正常；断网/超时/网关报错/长回答边界未逐项记录 |
| 在线 TTS 音色（有道/百度 MP3、停止） | ✅ 已通过（13:5x） | Auto + `getUserById` → 有道 MP3；百度 +「异步编程」→ 百度 MP3；停止正常；在线失败回退 SAPI 由单测覆盖，真机未逐项记录 |
| 安装包（NSIS 本地构建/静默安装/启动/卸载） | ✅ 已通过（13:54） | 本地 setup 4,086,729 B；静默安装（文件/快捷方式/HKCU 卸载项）→ 安装版 exe 启动 → 静默卸载清理；`%APPDATA%\LexiCode` 保留；runner 产物为 4,088,154 B（见下）；未签名 |
| 设置页朗读引擎下拉/保存 | ✅ 已通过（13:5x） | 引擎切换并保存（`tts_engine=auto` 落盘）；中/英文设置页无裁剪 |
| 真实整句翻译（翻译模式/文本结果） | ✅ 已通过（11:25） | 真实选中/输入整句翻译 |
| 单实例（重复启动/托盘隐藏/最小化/`--minimized`） | ✅ 已通过（00:17–00:18） | 第二实例 exit 0、进程数 1、旧窗口恢复置前；`--minimized` 托盘启动后重复启动可显示主窗 |
| TXT 导入导出（含桌面 `wordbook.txt` 82 条） | ✅ 已通过 | 导入/导出往返、标记行/`#` 词条；桌面文件解析 |
| 托盘常驻 + 关闭到托盘 + 低占用 + 自启 | ✅ 已通过 | 关闭隐藏进程存活、托盘打开/退出、`EmptyWorkingSet` 内存下降、HKCU Run 临时测试 |
| 热键取词（最小化/隐藏恢复、修饰键、UIA 回退 Ctrl+C） | ✅ 已通过（基础路径） | 最小化 + 热键恢复并取词；剪贴板还原/无选区提示；UIA 逐应用矩阵另见下 |
| 热键可配置（改键/非法输入/占用回滚/旧键失效/重启保持） | ✅ 已通过 | 改 `Ctrl+Shift+F9` 等，旧键失效，失败回滚；依赖隔离 `%APPDATA%` |
| 窗口置顶 / 固定大小 | ✅ 已通过 | 顶栏切换、保存生效、重启保持 |
| 复制/朗读/停止朗读/剪贴板还原/泛型尖括号 | ✅ 已通过（v0.1.x） | 见 `CHANGELOG.md` / AGENTS 变更记录 |
| 图标（桌面快捷方式/EXE/窗口图标） | ✅ 已通过 | 图标重做后快捷方式指向 exe 图标；稳定图标路径见 §8.6 |
| 主题（深/浅/跟随系统） | ✅ 已通过（12:14 E2E） | `theme.rs` 13 单测；主题切换并持久化通过 |
| 英文界面（`ui_language=en-US`） | ✅ 已通过（12:14 E2E） | `i18n.rs` 6 单测；English 界面通过；未本地化项见 §7.8 |
| 简洁 / 详解 + usage 行 + `max_tokens` 档位 | ✅ 已通过（12:14 E2E） | `llm.rs` 单测覆盖；简洁/详解与 usage 通过 |
| 查询缓存命中 / 清除 | ✅ 已通过（12:14 E2E） | `wordbook.rs` 缓存单测；缓存命中 0 token、清除通过；流式结果同样写缓存 |
| 解释语言（8 种） | ✅ 已通过（12:14 E2E） | `explain_language=en-US` 通过；8 种全矩阵未逐项回填 |
| TTS 音频缓存（SAPI 首次生成/命中/关闭开关/清缓存） | ✅ 已通过（12:14 E2E） | `tts.rs` 单测；WAV 缓存与停止通过；在线 MP3 缓存见上 |
| 数据目录迁移（更改目录/复制/目标已有 DB/环境变量覆盖/回滚） | ✅ 已通过（12:14 E2E） | 迁移与清除缓存通过；边界矩阵未逐项记录 |
| 热键冲突提示卡 + 白名单关闭重试 | ✅ 已通过（12:14 E2E） | `conflict.rs` 2 单测；提示卡 + 白名单确认关闭 + 重试通过 |
| UIA/热键取词 + 剪贴板恢复（逐应用矩阵：记事本/Chrome/VS Code/Word/Terminal 等） | ✅ 已通过（12:14 E2E，取词与剪贴板恢复） | `uia.rs` 10 单测（sanitize）+ `capture.rs` 13 单测（回退策略）；逐应用矩阵未逐项回填 |
| CI / Release workflow（v0.2.0） | ✅ 已通过 | runner 实跑成功：CI run 50580646101；Release run 50580631828，已发布 zip 5,518,950 B + sha256 97 B |
| CI / Release workflow（v0.3.0） | ✅ 已通过 | CI run 50589684566 / Release run 50589698117 成功；Release 已发布（14:15）；资产 zip 5,550,054 B、setup 4,088,154 B、`.sha256` 97 B/103 B、`SHA256SUMS.txt` 203 B，lead 核对哈希匹配 |
| 代码签名 / 自动更新 | ❌ 未验证/未实现 | 签名证书未配置 → runner 走未配置分支、发布未签名产物；签名逻辑未用真实证书验证；自动更新未实现；见 §8.8、§9.3 |

### 9.3 已知限制与残余问题

**提示词、流式与查询**

1. 后端错误（网络/超时/HTTP/解析等）与校验文案来自 `llm.rs`/`settings.rs`，为中文；英文界面下仍显示中文（`i18n` 无 key 表）。托盘菜单、窗口标题、热键冲突底层描述也保持中文。
2. 输出依赖模型遵守 Markdown 约定，没有 JSON schema/`response_format`/结构化校验；渲染器只支持 `#`/`##`/`###` 标题、无序 `-`/`*`/`•` 列表、行内 `**bold**`/`` `code` ``（§7.6）；模型输出表格/代码块/链接等会按纯文本显示；未配对标记会导致该行后续样式翻转。
3. 截断提示只在 `finish_reason == "length"` 时追加（“⚠️ 输出达到 max_tokens 上限…”）；模型以其它方式提前结束不提示；流式缺少 `finish_reason` 时按 `stop` 处理。被截断的结果不写查询缓存，但 `auto_save` 开启且为非文本时仍会把带警告后缀的内容写入生词本。
4. `max_tokens` 滑杆 200–4000、默认 800；简洁词条实际被 `clamp(1, 600)` 封顶（设置值 <600 时按设置值）；过小会空内容或截断；界面“简洁目标是 180–250 token”是提示而非硬目标。
5. 流式限制见 §8.7：查询线程不可取消（过期流只丢弃输出、仍占后台直到结束或 120s 总超时）；无增量取消；`stream_options` 重试依赖错误体关键字；SSE 只支持单行 `data:` JSON 与 `[DONE]`；usage 依赖网关返回；部分内容保留时不写缓存/统计/生词本；`Delta` 不落库；超长流式输出仍受总超时限制。
6. 查询缓存无 TTL/容量上限/LRU 淘汰/逐条命中展示（`hit_count` 入库但界面只显示总条数）；只能整体清除；“重新解释”会覆盖同键缓存并把 `hit_count` 清零；`PROMPT_VERSION` 变化会令全部旧缓存失效。缓存键不含 `temperature`（固定参数变更不会自动失效，改了需手动清或递增版本）。
7. 生词本命中要求解释非空；空解释占位词条（TXT/CSV 导入的纯词表）会继续走缓存/LLM。`upsert` 会覆盖已有解释（自动保存/手动保存/导入都如此）；没有历史版本/撤销。
8. 整句/文本模式：不写生词本、不读写查询缓存、不参与 `auto_save`、不占拆分 chips；`max_tokens` 用设置值；`llm` 上限 4000 字符、app 输入校验 2000 字符；热键/“从剪贴板取词”入口先 `clean_captured`（首行 + 200 字符），因此长段落需手动输入/粘贴到输入框；`looks_like_text` 是启发式，含中文句读或多段空白即按文本，短英文句子（如 “hello world”）会按文本，含空格的中文词/短语可能被当文本。
9. `lookups` 只增不删、无清理/归档/导出；今日统计按本地时间前缀 `YYYY-MM-DD`；失败查询不记；缓存命中记 0 token；`record_lookup` 错误被忽略；`cache_hit_tokens` 仅入库不在统计接口返回。`lookup_cache` 清了不影响 `lookups` 与生词本。
10. 查询状态机的窄竞态（源码层面）：`start_lookup` 在 `pending` 检查前就写 `self.input`；若 A 查询在途时用户提交 B 被 `pending` 拒绝（未递增 `lookup_seq`），A 的 `Explained` 回来时 `seq` 仍匹配，但 `term != 归一化(input)=B` 会被丢弃，用户看不到 A 的结果且需重新提交。`lookup_seq` 已修复“过期结果覆盖当前词条/提前清 pending”，上述 `input` 先写边界仍在。
11. `clean_captured` 截断 200 字符后才判断 `looks_like_text`；从剪贴板/热键来的一段带空格文本也会被截为 200 字符并进入文本模式（非整段）；文本模式不缓存，重复翻译同一句每次都请求模型（除非手动不重发）。

**取词、热键与 UIA**

12. 热键只在启动时注册；管理器初始化失败后本次会话无法重试（`try_switch_hotkey` 提示重启）；注册失败可重试/换键；没有自动重试/定时重试。
13. 冲突白名单只按 exe 文件名（小写补 `.exe`）匹配正在运行的进程，不校验完整路径/签名/发布者；`find_running` 仅快照当前进程；`terminate` 只按 PID 结束、可能因权限不足失败；空列表/未确认绝不结束进程；不会自动关闭占用热键的非白名单程序。
14. UIA：只取 `GetSelection` 的首个 range（多选区/多 range 忽略其它）；只查焦点元素及最多 6 层祖先（不向下/全树搜索）；不配置 `IUIAutomation2` 的 provider 超时，只靠 500ms 预算 + in-flight 跳过；卡住的 worker 线程可能滞留到 provider 返回；UIA 成功路径不使用剪贴板、不发键，但 `Captured` 来源不区分 UIA/Ctrl+C（UI 只区分 Selection/Clipboard）；逐应用兼容矩阵未在真机逐一覆盖。
15. Ctrl+C 回退：等待修饰键释放最多 800ms + 30ms；序列变化后 400ms / 未变化 120ms 读取；剪贴板还原只支持纯文本（图片/富文本/文件列表不还原），且仅当序列变化且原文本非空；剪贴板历史/云同步仍可能留下记录；无选区但旧剪贴板非空 → 沿用旧剪贴板并标注 `Clipboard`（产品取舍）；管理员/提权窗口、安全桌面、UIPI 场景失败；终端无选区时 Ctrl+C 可能误中断前台命令；慢应用/大选区可能超出预算失败。
16. 取词与 UIA 的边界：UIA 清洗拒绝 ≥3 行或 >2000 字符的选区（回退 Ctrl+C 后再被 `clean_captured` 取首行 + 200 字符）；`sanitize_selection` 对含非空白控制字符的选区直接拒绝；`SendInput`/`GetAsyncKeyState` 仅在 Windows 实现，非 Windows 取词不可用。
17. 多行选区/整句通过热键取词不可得（只取首行），与文本翻译的输入框路径不同；这是热键入口的已知取舍。

**数据、设置与集成**

18. 单实例：`Local\` 互斥量按登录会话；同一用户多会话/不同用户可各开一个；`activate_existing` 最多等 5s，优先 Post 托盘窗口、兜底按标题 `LexiCode` 找窗（标题被改/本地化时兜底失效）；互斥量创建失败时继续启动（可能多开）；无跨会话激活。
19. 数据目录：`LEXICODE_DATA_DIR` 与 `settings.data_dir` 必须是绝对路径；非法时设置页红字报错、运行入口回退默认；`settings.json` 固定在 `%APPDATA%\LexiCode`；迁移不删旧目录、目标已有 `wordbook.db` 直接沿用不合并、`audio/` 复制失败不阻断、迁移在 UI 线程同步执行（大库会卡）；迁移成功后若写 settings 失败，设置文件与运行中状态可能暂不一致（状态栏报错）。`audio_cache_dir()` 每次按磁盘上的 `Settings::load()` 解析，因此在“保存设置”落盘后才切到新目录。
20. SQLite：`COLLATE NOCASE` 仅 ASCII；无 schema 版本/迁移、无显式 WAL/同步配置、无导入事务（失败可能部分写入）；单连接仅在 UI 线程；时间戳本地秒级；迁移前 `wal_checkpoint(TRUNCATE)` 只是尽力；`lookup_cache` 无清理策略；`lookups` 无清理。
21. CSV/Anki/TXT 的启发式边界见 §5.4–§5.6：`is_own_export_row` 可能误判外部 4+ 列 CSV；Anki 仅识别 6 个元信息前缀、`<br>` 字面量往返会变换行、其它 HTML 不解析；TXT 纯词表无多行解释、`trim` 丢失首尾空白；导入均无事务。
22. 主题/i18n：`Theme::Auto` 依赖 egui `ThemePreference::System` 与系统主题检测（检测不到时回退深色）；主题/语言保存后立即生效，但未保存的 draft 不会预览；英文界面未覆盖后端错误、托盘菜单/窗口标题、`describe_register_error`，TTS 音色/引擎标签有中英两套但部分提示仍为中文；无 key 表/翻译工作流，新增文案要手工补齐中英。
23. 托盘/自启：未处理 `WM_TASKBARCREATED`（Explorer 重启后图标不自动恢复）；托盘创建失败则无托盘（关闭即退出、`--minimized` 不隐藏）；`EmptyWorkingSet` 只是提示系统回收，不保证内存立即下降；自启只写 HKCU Run（无计划任务/服务/提权），`is_enabled` 是只读检查，不自动修复被手工删掉的值；`sync` 只在保存设置时调用。
24. TTS：在线音色依赖百度/有道公开接口（非正式 API，可能限流/变更/失效；失败回退 SAPI，但不会自动重试下一轮）；在线请求 + MCI 启动在 UI 线程同步执行，首次播放/网络慢时界面等待；无 Edge TTS、无 `tts_voice`/`tts_rate`/试听/音量/字幕同步；`tts_engine` 仅对 `speak_with_options` 生效，`tts_cache=false` 或 `Sapi` 直接离线；MP3 缓存按 >1 KiB + 粗检有效，WAV 按 >44 字节，坏文件播放失败后删除重建；缓存键含全文、无容量上限/TTL；SAPI 回退时音色与旧版一致；SAPI 生成异常时最多 10s 阻塞。
25. 安装包/签名/发布：NSIS 仅当前用户安装（`%LOCALAPPDATA%`），无 MSI/ARM64/32 位/自动更新/差分更新；卸载保留 `%APPDATA%\LexiCode`；**v0.3.0 发布流水线已在 runner 实跑成功（Release run 50589698117），但未配置签名证书，发布产物未签名**，SmartScreen 可能拦截/提示未知发布者；PFX 签名/时间戳/verify 路径仅 workflow 代码、**未用真实证书验证**，硬件令牌/云签名不支持；`release.yml` 依赖 runner 安装 `makensis` 与 GitHub 权限；本地安装包 4,086,729 B 与 runner 4,088,154 B 略有差异（环境/NSIS 版本差异）。
26. 后续项（未实现）：UIA 能力缓存/`IUIAutomation2` 超时、`WM_TASKBARCREATED` 托盘重建、Edge TTS、语音/语速/试听、自动更新、MSI/ARM64、按 exe 路径/签名的冲突白名单、配置版本迁移、查询缓存 TTL、`lookups` 清理、后端错误全量 i18n、迁移进度/取消。
27. 构建/发布：`Cargo.toml` 版本 0.3.0，VERSIONINFO 读取 `CARGO_PKG_VERSION`（当前 0.3.0）；v0.2.0 已发布（`7e8f80f`、CI 50580646101 / Release 50580631828）；**v0.3.0 已发布**（`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117、Release 2026-12-20 14:15）；开发机 release exe 12,187,648 B（13:47:52）与本地 setup 4,086,729 B 是开发机产物，Release 资产为 runner 构建的 zip 5,550,054 B 与 setup 4,088,154 B，均未签名。

### 9.4 文档同步范围与待同步项

- 本轮（发布结果回写，14:1x）只更新：`docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/roadmap-v0.2.md`、`docs/issues-from-dsh.md`、`docs/uia-research.md`、`docs/SIGNING.md`；未改 `README.md`/`CHANGELOG.md`/`CONTRIBUTING.md`/`docs/分工详情单.md`/`AGENTS.md`/`src/**`/`tests/**`/`Cargo.toml`/`build.rs`/`installer/**`/`.github/**`（此前 v0.3 文档同步轮次更新前五份，见 Git 历史与 `35841e6` 提交）。
- **已回写**：v0.3.0 提交 `35841e6`、tag `v0.3.0`、CI/Release run、Release 资产与哈希、未签名状态见 §9.1/§9.2。`README.md`/`CHANGELOG.md`/`CONTRIBUTING.md` 由 readme-docs 同步，`AGENTS.md` 顶部“当前进度”与变更记录、`docs/分工详情单.md` 由 lead 维护。**待同步**：签名证书配置后的签名产物与 SmartScreen 验证；发布后补测项见 §9.3；若 `src/**` 再变需同步行号。
- **待同步/不确定**：真机项以 lead 13:5x 报告与 AGENTS 记录为准（长回答/断网/超时、在线失败回退、8 语言矩阵、UIA 应用矩阵等未逐项回填）；若 lead/Codex 在本文件同步后继续改 `src/**`，行号与行为描述需再同步；`docs/uia-research.md` 的 §1–§4 仍是 0.1 基线调研，只有 §0.2/§3.5 追加落地说明。
- 测试计数口径：`tts.rs` 共 25 个 `#[test]`，其中 1 个为 `#[cfg(not(windows))]`，Windows 上实际运行 24 个；`#[test]` 标记总数 173 = Windows 实际运行单元 132 + 该非 Windows 测试 1 + 集成 40；跨平台口径以 `cargo test` 输出为准。
- 行号来自 2026-12-20 13:5x 的源码读取（`app.rs` 3215 行、`llm.rs` 869 行等）；此后 `src/**` 若再变以最新源码为准。

---

*本文件由 arch-docs 维护；修改 `src/**` 后请同步更新本文件、`docs/roadmap-v0.2.md`、`docs/PROMPT.md` 与 `CHANGELOG.md`。*
