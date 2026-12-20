# LexiCode —— 协作说明（给其他 coding agent）

> 本文件给同时参与本项目的其他 AI 工具（如 dsh）看。请先读完再动手。

## 项目是什么

Windows 桌面词典 + 编程术语解释器，Rust + eframe/egui。

- 每次查词直接调 OpenAI 兼容接口的大模型（默认 DeepSeek `deepseek-flash`）。
- 解释：词义、拆分（camelCase / snake_case / XMLHttpRequest）、编程语境、作用场景、易混示例。
- SQLite 生词本 + CSV / Anki 导入导出；Windows TTS 朗读；全局热键 `Ctrl+Alt+D` 取词（模拟 Ctrl+C 读剪贴板）。
- 目标：做成 GitHub 开源项目（MIT）。

## 当前进度（v0.2.0 已完成，157 passed，可发布）

| 文件 | 状态 |
| --- | --- |
| `Cargo.toml` | 版本 `0.2.0`；依赖 eframe 0.38、reqwest、rusqlite、global-hotkey、arboard、rfd、csv、chrono、windows 0.101（含 UIA/媒体/注册表等 features） |
| `build.rs` | MSVC 下用 `rc.exe` 把 `assets/lexicode.ico` + VERSIONINFO 嵌入 EXE；版本从 `CARGO_PKG_VERSION` 自动读取（当前 0.2.0） |
| `src/main.rs` | 入口：单实例互斥量 → 注册热键 → eframe；窗口图标/置顶/固定大小/`--minimized` |
| `src/lib.rs` | 导出库模块：app、autostart、capture、conflict、hotkey、i18n、llm、settings、single_instance、term、theme、tray、tts、uia、wordbook |
| `src/app.rs` | egui 界面：查词 / 生词本 / 设置三页签；简洁/详解、回答语言、主题、中英界面、热键冲突提示卡、数据目录、统计/缓存；托盘与关闭到托盘 |
| `src/llm.rs` | OpenAI 兼容 `/chat/completions`：`explain(term, style)` / `explain_text` / `ping`，usage 解析、thinking 兼容、`PROMPT_VERSION` |
| `src/wordbook.rs` | SQLite 生词本 + `lookup_cache` + `lookups`；CSV / Anki / TXT 导入导出、缓存与统计、checkpoint |
| `src/capture.rs` | UIA 优先取词（500ms 预算，`src/uia.rs`）+ 失败回退模拟 Ctrl+C + 剪贴板还原 |
| `src/settings.rs` | `%APPDATA%\LexiCode\settings.json`（18 个字段：Key/模型/档位/语言/主题/热键/数据目录/托盘/自启/缓存等，旧 JSON 兼容） |
| `src/term.rs` | 标识符拆分、规范化（泛型 `Vec<T>` 保留）、`looks_like_text`、TTS 朗读形式 |
| `src/tts.rs` | SAPI WAV 缓存（`<数据目录>/audio/<hash>.wav`）+ `PlaySoundW` 异步播放/停止、失败回退 PowerShell |
| `src/tray.rs` / `src/autostart.rs` / `src/single_instance.rs` | 托盘常驻、关闭到托盘、HKCU Run 开机自启、单实例激活旧窗口 |
| `src/theme.rs` / `src/i18n.rs` / `src/conflict.rs` | 主题（auto/light/dark）、界面语言（zh-CN/en-US）、热键冲突白名单（ToolHelp32/TerminateProcess） |

## 下一步（按顺序）

1. ~~真机冒烟测试（A3）~~ ✅ 已通过（12:14 全量真机 E2E：整句翻译、简洁/详解+usage、缓存命中 0 token、解释语言 en-US、TTS WAV 缓存/停止、主题与界面语言即时切换、数据目录迁移与清缓存、热键冲突提示卡+白名单+重试、UIA/热键取词+剪贴板还原、单实例四项）。
2. 文档：`README.md` / `CHANGELOG.md` / `CONTRIBUTING.md` / `docs/**` 已按 v0.2 与 12:14 E2E 同步并由 lead 复核（B-续4/B-续6 完成）。
3. v0.2 功能已全部落地（C-续1/4/5/6/7/8、D-续1/2/3、D-续4、UIA 取词、托盘/自启、图标、单实例）；**v0.2.0 已发布**：`main` = `7e8f80f`，tag `v0.2.0`，CI run 50580646101 成功、Release run 50580631828 成功，Release 资产 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B + `.sha256` 97 B。
4. 后续 P2/打磨项见 `docs/roadmap-v0.2.md`（Edge TTS、UIA 多应用矩阵、`WM_TASKBARCREATED` 托盘重建、提示卡文案细节等）；推送继续走 `git push` 系统 credential.helper。
## 协作规则（重要）

- **不要同时改同一个文件**：优先级上由主 agent（Codex）改 `src/*.rs` 与 `Cargo.toml`；其他 agent 先做 `README.md`、`LICENSE`、`.github/`、`docs/`。
- **不要同时跑 `cargo build/check`**：会抢 `target/` 的锁，命令会卡住等对方。要跑之前先看有没有别的 cargo 在跑（`Get-Process cargo`）。
- 共用同一个目录 `D:\FY`，不做 `git worktree`；改动直接用 git 提交，小步提交，避免互相覆盖。
- 改了文件之后，在下面「变更记录」里加一行，写清改了哪些文件。
- **谁先做完，谁就被分配下一件事**（`docs/分工详情单.md` §4.8）：一方交付完后不要停下来等指令，由另一方从 §13「接续任务池」指派下一项，经用户中继发出；池子空了才汇报等待。

## 常用命令（PowerShell）

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo check
cargo test
cargo run
```

## 约定

- 代码、命令、路径、报错信息、库名保留英文；界面与文档用简体中文。
- 代码注释可用英文，用户可见文案一律简体中文。
- 不要把用户 API Key 写进仓库、日志或提交信息。

## 变更记录

- 2026-12-19：`cargo check` / `cargo test`（18 passed）/ `cargo fmt` / `cargo clippy -D warnings` / `cargo build` 全部通过；适配 eframe 0.38 API；拆出 `src/lib.rs`。
- 2026-12-19：新增 `Settings.thinking`（设置页「思考模式」，默认关；只对 `api.deepseek.com` 发送 `"thinking":{"type":...}`，被 400/422 拒绝时去掉重试一次）——`src/settings.rs`、`src/llm.rs`、`src/app.rs`；`tests/settings_integration.rs` 补了一行 `thinking: false`。
- 2026-12-19：按 `docs/issues-from-dsh.md` 修第一轮：热键取词后自动置前聚焦、TTS 不闪控制台且退出即停、CSV 往返不再拼时间戳、CSV 表头只认第一行、Anki 保留 `#define` 词条、`finish_reason="length"` 追加截断提示、`auto_save` 失败不中断消息循环、过期结果不覆盖当前词条、`load()` 补空 base_url/model、热键管理器初始化失败仍开窗口。单元测试 18→24，总计 52 passed，clippy/build release 全绿。
- 2026-12-19：`docs/分工详情单.md` 新增 §4.8 自动接续规则与 §13 接续任务池；dsh 下一项 `B-续1`（文档同步）。
- 2026-12-19：**修复热键在窗口最小化时卡死**：窗口最小化后 Windows 不发 `WM_PAINT`，egui 的 `update()`（也就是 `poll_worker`）不再运行，原来的「取词完成后再恢复窗口」逻辑永远等不到。现在把取词和恢复窗口都搬进全局热键线程：`capture::copy_selection` 完成后立刻 `restore_window_now()`（Win32 `FindWindowW` + `IsIconic` + `ShowWindow(SW_RESTORE/SW_SHOW)` + `SetForegroundWindow`），再 `tx.send(Captured)` + `request_repaint()`；删掉 `WorkerMsg::HotkeyPressed`、`capture_running`、`start_capture()` 与 `poll_worker` 里重复的 `show_window()`。`Cargo.toml` 的 `windows` features 增加 `Win32_UI_WindowsAndMessaging`。
- 2026-12-19：**修复热键触发时 Ctrl+C 被识别成 Ctrl+Alt+C**：`src/capture.rs` 新增 `wait_modifiers_released()`（`GetAsyncKeyState` 轮询 Ctrl/Alt/Shift/Win，最多等 800ms）后再发 `SendInput`。
- 2026-12-19：朗读成功后状态栏给出「正在朗读「…」」反馈（查词页与生词本页都加）。
- 2026-12-19：**A3 真机冒烟通过**：设置页「思考模式」可见；「保存并测试连接」返回「连接成功：API Key、Base URL 与模型都可用」；朗读子进程存在且 `MainWindowHandle=0`（不闪控制台），退出后无残留 `powershell.exe`；「加入生词本」→ 生词本页出现词条 → 重启后仍在；导出 CSV / 导出 Anki / 导入 CSV / 导入 Anki 走原生文件对话框全部成功；「删除」生效；最小化窗口 + `Ctrl+Alt+D` 能恢复并取到选区文本（`target/restore-test.log`：`iconic=False fgText=[LexiCode] clip=[getUserById]`）。
- 2026-12-19：验证结果：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（**58 passed** = 24 单元 + 6 regression_integration + 6 settings_integration + 10 term_integration + 12 wordbook_integration）、`cargo build --release` 全绿；release exe 11,608,576 B。
- 2026-12-19：下一步（§13 接续任务池）：A-续1 取词后恢复用户原剪贴板 → A-续2 无选区时区分「取到选区」/「沿用剪贴板」的状态提示；dsh 侧要按最新源码重新同步文档（`CHANGELOG.md` 已存在）。
- 2026-12-19：**A-续1 取词后恢复用户原剪贴板**：`src/capture.rs` 的 `copy_selection` 现在会在模拟 Ctrl+C 之前记下原剪贴板文本，取到选区后写回（`restore_clipboard`，只支持纯文本，图片/富文本还原不了，已在文档写清）；没选到东西时不写回，「先复制再按热键」的用法不受影响。
- 2026-12-19：**A-续2 区分选区 / 旧剪贴板**：`capture.rs` 新增 `CaptureSource { Selection, Clipboard }` 与 `Captured { text, source }`，`copy_selection` 返回 `Result<Captured, String>`；`app.rs` 在沿用旧剪贴板时状态栏显示「没有取到选区，已沿用剪贴板内容「xxx」（正在请求模型解释…）」。
- 2026-12-19：A-续1/A-续2 真机验证：有选区时 `clip=[SENTINEL-CLIP]`（原剪贴板已还原）且查到 `getUserById`；无选区时回落到剪贴板内容，状态栏显示「没有取到选区…」。`cargo test` 仍 58 passed，`clippy -D warnings` / `fmt` / `cargo build --release` 全绿，release exe 11,611,136 B。
- 2026-12-19：**A-续1/A-续2 补单元测试**：`src/capture.rs` 把取词判定抽成纯函数 `decide(previous, changed, text) -> CaptureOutcome`（`Selection { text, restore }` / `Clipboard { text }` / `Empty { restore }`），`copy_selection` 只负责调 Win32 + 调 `decide`，行为不变；新增 6 个单元测试（选区→还原、无原剪贴板→不还原、无选区→沿用旧剪贴板且不还原、剪贴板被改但没读到文本→仍还原、剪贴板没动也没文本→不还原、`Captured` 字段）。`cargo test` **64 passed** = 30 单元 + 34 集成；`clippy -D warnings` / `fmt --check` 全绿；`cargo build --release` → 11,611,648 B（21:58:59）；真机复测：最小化 + `Ctrl+Alt+D` → `iconic=False fgText=[LexiCode] clip=[SENTINEL-CLIP]`（`target/cap-test.log`），界面查到 `getUserById`（`target/shot-41.png`）。
- 2026-12-19：**A-续4 泛型尖括号 / A-续5 停止朗读按钮**：`src/term.rs` 的 `normalize_term` 拆成 `trim_outer_punctuation`（标点表去掉 `<` `>`）+ `strip_wrapping_angle_brackets`（只有最外层配对且中途没提前闭合的 `<...>` 才剥一层），`Vec<T>` / `Option<Vec<T>>` / `HashMap<String, Vec<u8>>` / `a < b` / `x >= y` 保持原样，`<Vec<T>>`→`Vec<T>`、`(Vec<T>)`→`Vec<T>`、`<div>`→`div`；`src/app.rs` 新增 `LookupAction::StopSpeak` / `WordbookAction::StopSpeak`，查词页与生词本页各加一个「停止朗读」按钮。`cargo test` **65 passed** = 31 单元 + 34 集成（新增 `keeps_generic_angle_brackets` 11 条断言）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release` 全绿，release exe 11,615,232 B（22:25:42）。真机验证：生词本页朗读后 `powershell` 朗读子进程=1 → 点「停止朗读」后=0、状态栏「已停止朗读」（`target/shot-44.png`→`shot-45.png`），查词页同样通过（`target/shot-47.png`）；剪贴板放 `Vec<T>` 点「从剪贴板取词」→ 输入框 `Vec<T>`、状态栏「已解释「Vec<T>」」、拆分 chip 为 `Vec` / `T`（`target/shot-46.png`）。
- 2026-12-19：**A-续6 环境变量兜底的 API Key 不再落盘**：`src/settings.rs` 新增 `env_api_key()`（trim + 滤空）与 `Settings::for_disk(env_key: Option<&str>)`，`load()` 用它填兜底 Key，`save()` 写的是 `for_disk` 的副本——「等于当前 `DEEPSEEK_API_KEY`」的 Key 会被抹掉，因此保存设置不会把临时兜底 Key 变成长久明文；用户手填的 Key 照常写盘。`src/app.rs` 设置页在 Key 来自环境变量时多一行提示「当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。」新增单元测试 `settings::tests::for_disk_drops_only_the_env_fallback_key`（31→32 单元），`cargo test` **66 passed = 32 单元 + 34 集成**；`fmt --check`、`clippy --all-targets -- -D warnings`、`cargo build --release` 全绿，release exe 11,617,792 B（22:30:02）。真机：把 `APPDATA` 指到 `%TEMP%\lc-envtest-223010` 并设 `DEEPSEEK_API_KEY=sk-env-fallback-test` 启动 → 设置页出现该提示（`target/shot-48.png`）→ 点「保存设置」→ 落盘的 `settings.json` 里 `api_key` 为空而 `model`/`max_tokens` 正常（`target/shot-49.png`）→ 重启后 Key 仍从环境变量取到（`target/shot-50.png`）。该临时目录沙箱不让删，可手动删。
- 2026-12-19：**A-续7 Anki 导出转义 term**：`src/wordbook.rs` 的 `export_anki` 之前只转义 `explanation`，词条里含 `\t`/`\n` 会让导出的数据多出一列/多出一行、再导入变形；现在 `let term = entry.term.replace(['\t', '\n', '\r'], " ")`（clippy 要求合并 replace）。新增单元测试 `anki_export_escapes_tabs_and_newlines_in_terms`（33 单元）。`cargo test` **67 passed = 33 单元 + 34 集成**；`fmt --check` / `clippy -D warnings` / `cargo build --release` 全绿，release exe 11,618,816 B（22:36:44）。另：dsh 写了 `docs/roadmap-v0.2.md`（v0.2 路线图与设计稿），Codex 的审阅意见在 `docs/分工详情单.md` §14，v0.2 任务池在 §13.1（C-续2 置顶/固定大小 为下一项）。

- 2026-12-19：**C-续2 窗口置顶 + 固定大小**：`src/settings.rs` 新增 `pinned` / `fixed_size`（默认 `false`，缺字段走默认）；`src/main.rs` 启动时按设置给 `ViewportBuilder` 加 `with_resizable(!fixed_size)` / `with_maximize_button(!fixed_size)` / `with_window_level(...)`；`src/app.rs` 新增 `applied_pinned` / `applied_fixed_size` + `apply_window_prefs`（`ViewportCommand::WindowLevel` / `Resizable` / `EnableButtons`）、顶栏「置顶 / 已置顶」按钮、设置页「窗口」行两个复选框，并每帧调 Win32 `sync_window_frame` 兜底（winit 的 `resizable(false)` 只清 `WS_SIZEBOX` 不清 `WS_MAXIMIZEBOX`，所以还要 `EnableButtons` + 直接改样式位；固定大小且已最大化时 `ShowWindow(SW_RESTORE)`）。`tests/settings_integration.rs` 补 `pinned` / `fixed_size` 字段与断言。`cargo test` **68 passed = 34 单元 + 34 集成**；`fmt --check` / `clippy --all-targets -- -D warnings` / `cargo build --release` 全绿，release exe 11,653,120 B（23:00:15）。真机：启动 `pinned=false fixed_size=false` → `thickframe=True maximizebox=True topmost=False` → 点顶栏「置顶」`topmost=True`（`target/shot-73.png`）→ 勾「固定窗口大小」+ 保存 `thickframe=False maximizebox=False`（`target/shot-68.png`）→ 重启后 `pinned=true fixed_size=true` 启动即 `topmost=True thickframe=False maximizebox=False`（`target/shot-74.png`）→ 取消固定 + 保存 `thickframe=True maximizebox=True`（`target/shot-77.png`、`shot-78.png`）。测完已把 `%APPDATA%\LexiCode\settings.json` 还原为用户原配置（`%TEMP%\settings.backup.json`，无 `pinned` / `fixed_size` 字段，正好验证旧配置兼容）。另：lead 已 `git init -b main` 并把首提交 `d8eaead` 推到 `https://github.com/qui-kong-qi/LexiCode`；`docs/分工详情单.md` 新增 §15（对 roadmap §6 数据目录 / 语言 / Git 的审阅意见），§13.1 登记 D-续1~D-续3。

- 2026-12-19：**C-续3 全局热键可配置**：新增 `src/hotkey.rs`（`DEFAULT_HOTKEY`、`HotkeySpec`、`normalize_hotkey`、`format_hotkey` / `format_hotkey_of`、`describe_register_error`，9 个单元测试）；`src/settings.rs` 新增 `hotkey: String`（默认 `Ctrl+Alt+D`，`load()` 规范化、非法回退默认，旧 JSON 兼容，+1 单元测试）；`src/lib.rs` 导出 `hotkey`；`src/main.rs` 先读设置再注册热键并传 `app::HotkeyStartup`；`src/app.rs` 新增 `HotkeyStartup`、`switch_hotkey` / `apply_hotkey` / `try_switch_hotkey`（失败回滚旧键）、热键监听线程无条件启动、设置页「数据与热键」输入 + 「应用」+「当前生效：X」、状态栏/文案改用 `hotkey_label`；`tests/settings_integration.rs` 只补 `hotkey` 字段与默认值断言。`cargo test` **78 passed = 44 单元 + 34 集成**；`fmt --check` / `clippy --all-targets -- -D warnings` / `cargo check --all-targets` / `cargo build --release` 全绿，release exe 11,677,696 B（23:17:36）。真机（隔离 `%APPDATA%`）：默认键生效、改 `Ctrl+Shift+F9` 立即生效并写盘、重启保持、旧键失效、非法输入红字提示且旧键仍可用、被占用组合报错并回滚、旧 JSON 兼容（`target/shot-hk-1..22.png`）。另：`docs/分工详情单.md` 新增 §15（对 dsh `roadmap-v0.2.md` §6 的审阅意见），§13.1 已登记 C-续3 ✅、下一项 C-续4。

- 2026-12-19：**D-续4 TXT 导入导出（lead 按用户 `m01263`「都你来做」直接实现）**：`src/wordbook.rs` 新增 `export_txt` / `import_txt` / `import_txt_str` 与辅助 `txt_block_term` / `is_txt_comment` / `parse_txt_rows` / `parse_txt_blocks` / `join_txt_block_body` / `parse_txt_lines`；导出为可往返块格式（`=== 词条 ===` + 解释，行首 `\` 与块头样行转义）；导入自动识别块格式 / TSV（`词条\t…\t解释`，兼容桌面 `wordbook.txt` 的 `词条\t\t释义`）/ 纯词表；`#` 注释跳过、外层空行裁剪、CRLF 兼容。`src/app.rs` 新增 `WordbookAction::ImportTxt` / `ExportTxt` 与生词本页「导入 TXT」「导出 TXT」按钮，「导入 CSV」过滤器改回只认 `csv`。新增 `tests/txt_integration.rs` 6 例 + wordbook 单元测试 6 例；`cargo test` **89 passed = 49 单元 + 40 集成**；`fmt --check` / `clippy --all-targets -- -D warnings` / `cargo build --release` 全绿。
- 2026-12-19：**桌面 / 应用图标重做（lead 按用户 `m01263`「桌面图标太丑」）**：`assets/make_icon.py`（Pillow 生成 1024 母版：蓝紫→天蓝渐变圆角方块 + 白色「A 文」）；产物 `assets/lexicode.ico`（16–256 多尺寸）、`assets/lexicode-256.png`、`assets/icon-64.rgba`；`build.rs` 调 `rc.exe` 编译图标 + VERSIONINFO 资源嵌入 EXE；`src/main.rs` 加 `.with_icon(IconData)` 作为窗口图标；桌面快捷方式 `LexiCode.lnk` 图标指向 `lexicode.exe,0`，exe 重建后自动显示新图标（已提取 32×32 确认）。`assets/icon-variants.png` 已删除。
- 2026-12-19：**系统托盘 + 关闭到托盘 + 低占用 + 开机自启（lead 按用户 `m02641` 后台运行要求）**：新增 `src/tray.rs`（Win32 隐藏窗口类 `LexiCodeTray`，`Shell_NotifyIconW`，左键/双击打开 LexiCode，右键菜单「打开 LexiCode」「退出」，（任务栏重建消息 `WM_TASKBARCREATED` 尚未实现，Explorer 重启后托盘图标不自动恢复，见 `docs/ARCHITECTURE.md` 9.2），退出移除图标）；新增 `src/autostart.rs`（HKCU Run 写 `"<exe>" --minimized`，`is_enabled`/`enable`/`disable`/`sync`）；`Settings.start_with_windows`（默认 false）；`src/main.rs` 识别 `--minimized` 并 `with_visible(!start_minimized)`；`src/app.rs` 拦截关闭请求（点 X → 隐藏到托盘 + `EmptyWorkingSet` 降内存、保存设置时同步注册表、托盘「打开 LexiCode」走 `restore_window_now`、托盘「退出」真正退出、每帧处理托盘消息）；`src/lib.rs` 导出 `tray`/`autostart`；`tests/settings_integration.rs` 补 `start_with_windows` 字段。`cargo test` **91 passed = 51 单元 + 40 集成**；`fmt --check` / `clippy --all-targets -- -D warnings` / `cargo build --release` 全绿，release exe 11,804,160 B（23:57:45 当前产物）。真机：关闭到托盘（进程存活、主窗隐藏、WS 71,216KB→11,612KB；托盘左键恢复 19,572KB）、托盘「退出」进程退出、`--minimized` 启动主窗隐藏托盘存在（WS 25,260KB）、热键 `Ctrl+Alt+D` 从托盘隐藏态恢复窗口、HKCU Run 临时集成测试写入/查询/删除通过（测试文件已删）；用户真实 `settings.json` 未被改动。
- 2026-12-19：`docs/分工详情单.md` §11/§13.1 已登记 D-续4、图标、C-续9（托盘/自启）与文档同步；`README.md` / `CHANGELOG.md` / `CONTRIBUTING.md` / `docs/` / `docs/ARCHITECTURE.md` / `docs/PROMPT.md` / `docs/uia-research.md` / `docs/roadmap-v0.2.md` / `docs/issues-from-dsh.md` 已由 readme-docs / arch-docs 同步、lead 复核，并入本次提交推送。
- 2026-12-20：**B-续4 文档同步完成并复核**：`README.md` / `CHANGELOG.md` / `CONTRIBUTING.md`（readme-docs）与 `docs/ARCHITECTURE.md` / `docs/PROMPT.md` / `docs/roadmap-v0.2.md`（arch-docs）按 23:57 源码与 00:01–00:03 实测同步；lead 修正真机/CI 状态、exe 当前产物时间（11,804,160 B，mtime 23:57:45）、`WM_TASKBARCREATED` 文案（未实现，见 `docs/ARCHITECTURE.md` 9.2）、`docs/uia-research.md` 快照说明与旧测试数/菜单名；全部改动已提交并推送。
- 2026-12-20：**单实例修复（lead，按用户「能同时启动两个一模一样的软件」反馈）**：新增 `src/single_instance.rs`（命名互斥量 `Local\LexiCode.SingleInstance`；`acquire()`；`activate_existing()` 最多等 5s，优先给已有实例托盘窗口 Post `WM_APP+2` 走正常显示流程，兜底按标题 `LexiCode` 恢复并置前）；`src/tray.rs` 新增 `TRAY_WINDOW_CLASS` / `SHOW_REQUEST_MESSAGE` 并在 `tray_wnd_proc` 处理；`src/main.rs` 开头先取互斥量，已有实例则激活旧窗口后直接退出（不开窗/不占托盘/不注册热键），guard 活到 main 结束；`src/lib.rs` 导出 `single_instance`；`Cargo.toml` 的 windows features 加 `Win32_Security`。`cargo test` **92 passed = 52 单元 + 40 集成**（新增 `single_instance::tests::same_mutex_is_exclusive_until_first_guard_drops`，Windows-only）；`fmt` / `clippy --all-targets -- -D warnings` / `cargo build --release` 全绿，release exe 11,807,744 B（00:16:36）。真机（00:17–00:18）：首实例可见前台；重复启动第二进程 exit 0、进程数 1、首实例保持前台；关闭到托盘隐藏后重复启动 → 窗口恢复可见+前台 `LexiCode`；最小化后重复启动 → 恢复非最小化+前台；`--minimized` 托盘启动后重复启动 → 主窗显示+前台；全程进程数始终 1。文档（README/CHANGELOG/CONTRIBUTING/ARCHITECTURE/PROMPT/roadmap/issues）同步中。
- 2026-12-20：**v0.2 全部功能落地（lead + 并行子 agent）**：修整句输入被当作标识符拆分/布局爆炸的 bug（`term::looks_like_text`、`llm::explain_text`、chip 自绘换行、`clean_captured` 保留整句，提交 `f300ffd` 已推送）；新增主题/界面语言（`src/theme.rs`、`src/i18n.rs`、设置页「外观」，保存即时切换）、简洁/详解档位 + usage 行 + `max_tokens` 默认 800 + `lookups` 统计、`lookup_cache` 查询缓存（命中 0 token、可清除）、解释语言 8 种（D-续2）、数据目录 `data_dir`/`LEXICODE_DATA_DIR` + 复制迁移（D-续1）、SAPI WAV 音频缓存（C-续7，`tts.rs` clone `PlaySoundW`）、热键冲突提示卡/重试/更换热键 + `conflict_processes` 白名单确认关闭（`src/conflict.rs`）、UIA 取词（`src/uia.rs` 10 单测 + `capture.rs` UIA-first 500ms 预算、回退 Ctrl+C，13 单测）、`Cargo.toml` 0.2.0 与 `.gitignore` 补 txt、`build.rs` VERSIONINFO 从 `CARGO_PKG_VERSION` 读取（0.2.0）。修复设置页无滚动/数据目录行撑宽导致的文案截断与英文设置页 Grid 长提示裁剪（`ScrollArea` + `horizontal_wrapped` + 缩短文案）。`cargo test` **157 passed = 117 单元 + 40 集成**（app 5、autostart 2、capture 13、conflict 2、hotkey 9、i18n 6、llm 13、settings 5、single_instance 1、term 8、theme 13、tts 13、uia 10、wordbook 17；集成 regression 6、settings 6、term 10、txt 6、wordbook 12）；`fmt --check` / `clippy --all-targets -- -D warnings` / `build --release --locked` 全绿，exe **12,114,944 B**（2026-12-20 12:13:20，SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6`，VERSIONINFO 0.2.0）。
- 2026-12-20：**v0.2 真机 E2E 全部通过**（隔离 `%APPDATA%` + 真实 API）：简洁（输入 399 / 输出 141 tokens）/详解（406/245）usage 行、缓存命中 0 token 提示、en-US 英文解释、TTS 首次生成 70,354 B WAV、二次命中、停止朗读、主题深/浅与界面语言中/英切换并落盘、数据目录迁移（checkpoint+复制+清缓存+重启沿用）、热键冲突提示卡→白名单确认关闭→重试成功、UIA/热键取词+剪贴板恢复；`Cargo.toml` 0.2.0。**安全事件**：UIA 真机脚本误命中用户已打开的记事本窗口，将其选区中的 `oc_sk_` 样式 token 发送到 DeepSeek（截图仅在 `target/`，未入库），已提醒用户轮换该 token；`docs/分工详情单.md` §11/§13.1 与 AGENTS 本行已登记。
- 2026-12-20：**B-续6 文档同步完成并复核**：readme-docs（README/CHANGELOG/CONTRIBUTING）与 arch-docs（ARCHITECTURE/PROMPT/roadmap/issues/uia-research）按 12:13 exe（12,114,944 B、12:13:20、SHA-256 `F9F68C9F…`）、157 passed、build.rs 自动版本、12:14 E2E 全通过更新；lead 修正 3 份文档中截断的 SHA-256（补 `CE`）、复核链接与旧数字 0 残留；随后提交 `main`、打 `v0.2.0` tag 并推送。
- 2026-12-20：**v0.2.0 发布完成**：`7e8f80f` 推到 `main`，`v0.2.0` tag 推送；GitHub Actions **CI（50580646101）与 Release（50580631828）均成功**；GitHub Release `v0.2.0` 已发布（`lexicode-v0.2.0-windows-x64.zip` 5,518,950 B、`.sha256` 97 B）；README/CHANGELOG/CONTRIBUTING/docs/分工单/AGENTS 已记录实跑结果；发布推流期间遇到 GitHub 连接超时，重试后推送成功。
- 2026-12-20：**截图入库**：从 `target/` 选 9 张脱敏截图拷入 `docs/images/`（`main-dark`、`compact`、`detailed`、`cache-hit`、`light-en-result`、`settings-top/mid/bottom`、`hotkey-conflict`）；`README.md`「截图」章节改为图片表格并引用稳定路径；`docs/roadmap-v0.2.md` 对应待办标记完成；含用户 `oc_sk_` token 的 `e2e-uia-result.png` 未入库。
- 2026-12-20：**GitHub 曝光优化**：新增英文 README（`README.en.md`）、README 顶部加徽章 / 宣传图 `docs/images/social-preview.png` / 演示 GIF `docs/images/demo.gif` / 下载引导 / 「适合谁」「常见问题（FAQ）」「支持这个项目」章节；新增 `assets/make_preview.py` 生成宣传图与 GIF；GitHub 仓库描述与 Topics 更新（见 GitHub 页面）。`git push origin main` 推送。
