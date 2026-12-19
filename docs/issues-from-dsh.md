# dsh 测试 / CI 过程中发现的问题与交接（给 Codex）

> 编写：dsh（lead）；时间：2026-12-19 21:15，21:18/21:22 按 Codex 的「深度思考（thinking）」与 21:19–21:20 修复批次复核更新，21:35 按 Codex 21:33 的窗口恢复原生实现（`app.rs` 1114 行）复核更新，21:41 按 Codex 21:38–21:39 的取词/热键线程改动（`capture.rs` 137 行、`app.rs` 1104 行，release exe 11,608,064 B）复核更新，21:45 按 Codex 21:43 的精简重构（`app.rs` 1087 行：移除 `show_window` 与非 Windows `ViewportCommand` 回退，恢复只在热键线程做一次）复核更新，21:49 按 Codex 21:46 给生词本页「朗读」补状态提示（`app.rs` 1090 行，release exe 11,608,576 B 于 21:46:55 重建、PID 26972 于 21:48:46 启动）与 lead 21:49 复跑复核更新；基于当前 `src/**` 源码与 B7/B3/B4 实测。
> 本文**只记录**发现、核对与实测结论，**不修改** `src/**`、`Cargo.toml`、`AGENTS.md`。是否修复、怎么修由 Codex 决定。
> 源码行号以 2026-12-19 21:46 的 `src/**` 为准（含 Codex 21:15 thinking、21:19–21:20 修复、21:33 `restore_window_native`、21:38–21:39 热键线程取词/修饰键等待、21:43 精简重构：移除 `show_window` 与非 Windows `ViewportCommand` 回退、`status_bar`/`test_connection` 拆出、单测直接调 `clean_captured`，与 21:46 生词本页朗读补状态提示；`app.rs` 1090 行）。

## 0. 已实测结论（供避免误判）

- `cargo test --locked`：**58 passed**（exit 0；2026-12-19 21:26 首次实测，21:34/21:40/21:44/21:49 按最新源码复跑均 58 passed；含 B-续3 新增的 `tests/regression_integration.rs` 6 例）
  - 单元 24：`app` 4、`llm` 7、`term` 5、`wordbook` 8
  - 集成 34：`tests/term_integration.rs` 10、`tests/wordbook_integration.rs` 12、`tests/settings_integration.rs` 6、`tests/regression_integration.rs` 6
  - （历史：21:20 为 52 passed = 24 单元 + 28 集成；21:16 为 49 passed = 21 单元 + 28 集成；B7 首次落地时 46 passed = 18 单元 + 28 集成。）
  - `tests/regression_integration.rs` 覆盖：CSV 导出再导入 `explanation` 精确相等（`==`）、多次导出→导入往返稳定、`word`/`term` 数据行保留、Anki 跳过 6 个元信息头并保留 `#define`/`#include`、`Settings` 序列化含 `thinking` 且默认 `false`、旧 `settings.json`（无 `thinking`）反序列化为 `false`。
- `cargo fmt --all -- --check`：exit 0；`cargo clippy --locked --all-targets -- -D warnings`：exit 0；`cargo build --release --locked`：exit 0（2026-12-19 21:21；release exe 11,614,720 B，21:20:34 由 Codex 构建）。21:33 Codex 修改 `app.rs`（窗口恢复改为 Win32 原生实现，`Cargo.toml` 新增 `Win32_UI_WindowsAndMessaging`）后，21:34 lead 复跑 `cargo test --locked`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 均 exit 0；21:38–21:39 Codex 又改 `capture.rs`/`app.rs`（取词移入热键线程、发送 Ctrl+C 前等修饰键松开、去掉临时调试代码），21:39:59 重建 release exe（11,608,064 B）；21:40 lead 复跑 `cargo test --locked`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 均 exit 0（未重做 release 构建，exe 正被 PID 31648 占用）。21:43 Codex 再做精简重构（`app.rs` 1104→1087 行，行为不变：移除 `show_window`/非 Windows `ViewportCommand` 回退、窗口恢复只在热键线程做一次、拆出 `status_bar`/`test_connection`、单测改为直接调用 `clean_captured`），21:43:51 重建 release exe（11,608,064 B）并启动 PID 23460；21:44 lead 复跑 `cargo test --locked`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 均 exit 0。21:46 Codex 给生词本页「朗读」补「正在朗读「…」」状态提示（`app.rs` 1090 行）并重建 release exe（11,608,576 B，21:46:55；PID 26972 于 21:48:46 启动）；21:49 lead 复跑 `cargo test --locked`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 均 exit 0。
- 集成测试全部走 `lexicode` 库公开接口，不启动 GUI、不调用真实 LLM、不读写真实 `%APPDATA%\LexiCode`（只测纯函数 `app_data_dir` 等）。
- 注意：本机 `cargo` 输出写入 stderr，用 `2>&1 |` 管道时会显示 `NativeCommandError` 噪声；结果以 `$LASTEXITCODE` 为准，必要时重跑确认 exit 0。
- 2026-12-19 21:20:41 起有 Codex 启动的 `lexicode.exe`（PID 31464）在运行；21:34:12 起的 PID 35584、21:37–21:38 的调试实例与 21:40:04 起的 PID 31648、21:43:54 起的 PID 23460（release exe）均属 Codex 的真机验证，dsh 未干预；窗口标题/真实交互结果由 Codex 记录。

## 0.1 Codex 21:19–21:20 修复批次（已核对，对应下方原问题编号）

| 原问题 | 现状 | 位置 |
| --- | --- | --- |
| 热键取词后不自动弹出/聚焦 | **已修**：21:33 起 Windows 上走 Win32 原生 `restore_window_native()`（`FindWindowW`+`ShowWindow(SW_RESTORE/SW_SHOW)`+`SetForegroundWindow`），21:43 起非 Windows 不再自动恢复（`restore_window_now` 为空操作）；21:38–21:39 把取词移入热键监听线程，**先取词（Ctrl+C 等修饰键松开后发送）→ `restore_window_now()` → 发送 `Captured`**，因为窗口最小化时 UI 不重绘、`poll_worker` 不运行；21:43 移除 `show_window` 后这是唯一的窗口恢复调用点，`poll_worker` 的 `Captured` 分支只处理取词结果 | `app.rs:130-151`、`app.rs:282-297`、`restore_window_now` `app.rs:876-881`、`restore_window_native` `app.rs:884-906` |
| `normalize_term` 之外：缓存命中/在途结果竞态 | **已修**：`Explained` 先 `pending=false`，`term != normalize_term(&self.input)` 时丢弃过期结果 | `app.rs:299-303` |
| `auto_save` 失败跳过本轮剩余消息 | **已修**：失败时置错误状态后 `continue` | `app.rs:310-319` |
| CSV 导出再导入把时间戳拼进解释 | **已修**：识别 4 列导出格式（后两列为 `%Y-%m-%d %H:%M:%S` 时间戳）只取第 2 列作解释 | `wordbook.rs:163-175`、`is_own_export_row` `wordbook.rs:253-259` |
| CSV 表头误判（`word`/`term` 行被丢） | **已修**：仅第一行（`line == 0`）匹配表头词才跳过 | `wordbook.rs:242-250` |
| Anki 导入丢弃 `#define`/`#include` 等 `#` 词条 | **已修**：只跳过 `#separator:`/`#html:`/`#columns:`/`#notetype:`/`#deck:`/`#tags:` 元信息行 | `wordbook.rs:261-273` |
| 输出 `finish_reason=length` 无提示 | **已修**：内容非空但被截断时追加 `⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。` | `llm.rs:70-76` |
| 手改配置 `base_url`/`model` 为空串 | **已修**：`load()` 把空/空白字段回填默认值 | `settings.rs:46-53` |
| TTS 无 `CREATE_NO_WINDOW`、退出不杀子进程 | **已修**：`creation_flags(0x0800_0000)`；`Speaker` 内部 `Arc<SpeechHandle>` + `Drop` kill+wait | `tts.rs:9-10,16-37,104-105` |
| release 下热键管理器初始化失败静默退出 | **已修**：失败不再 `exit(1)`，窗口照常打开并显示热键不可用提示 | `main.rs:17-23` |
| `start_lookup` 需要「重新解释」绕过缓存 | **已修**：`start_lookup(ctx, raw, force)`，重新解释传 `true` | `app.rs:215,229`、`app.rs:497` |

## 0.2 仍待处理 / 需 A3 真机确认

1. **剪贴板不恢复（P2）**：`capture.rs:21-64` 模拟 Ctrl+C 覆盖用户剪贴板且不写回；21:38 已改为发送 Ctrl+C 前先等修饰键松开（最多 800 ms，`capture.rs:66-87`），并在剪贴板为空且无文本时返回「没有取到文本：请先在任意应用里选中一个词，再按热键」；但无选区且旧剪贴板非空时，读取循环未检查序列号是否变化（`capture.rs:50-62`），仍会把旧内容当结果（旧注释已删，行为仍在）。取词完成后再聚焦窗口的修复降低了抢焦点风险，且 21:33 起窗口恢复改为 Win32 原生实现（21:40 起 Codex 真机验证中），但剪贴板恢复仍未做。建议按 `docs/uia-research.md`：UIA 优先、Ctrl+C 兜底并保存/恢复文本；或在 UI 提示「未检测到选中文本，已使用剪贴板内容」。
2. **热键只在本进程运行、事件循环已启动时有效**：`main.rs:44-48` 启动 GUI 后热键监听线程才工作（`app.rs::new` 内启动），没有托盘/后台驻留；与 `docs/分工详情单.md` A3「热键取词自动弹出解释」的其余部分（常驻后台）不同。属产品范围，需用户确认是否做托盘。
3. **TTS `stop()` 未接入 UI**：`Speaker::stop` 存在（`tts.rs:118-125`），但 `app.rs` 只调用 `speaker.speak`（`app.rs:486`、`app.rs:651`；生词本页朗读成功时显示「正在朗读「…」」），没有「停止朗读」按钮；只能靠下一次朗读/退出打断。
4. **`DEEPSEEK_API_KEY` 兜底会落盘**：`settings.rs:55-61` 在文件 Key 为空时读环境变量填入 `settings.api_key`，随后设置页保存（`app.rs:193-213`）会把它写进 `settings.json`。README 已提示注意；如需避免可标记来源、保存时仅在用户修改时写回。
5. **`.gitignore` 仍 58 B**（`/target/`、`*.pdb`、`*.rs.bk`、`.DS_Store`、`/lexicode-wordbook.csv`），未忽略 `/.lexicode/`（`APPDATA` 缺失时的回退数据目录）；`settings.json`/`wordbook.db` 默认在 `%APPDATA%`，风险较低但建议补 `/.lexicode/`。
6. **`normalize_term` 会吃掉泛型尾括号（P3）**：`term.rs:6-35`（`trim_matches` 含 `'<'`/`'>'`）；`normalize_term("(Vec<T>)") == "Vec<T"`。B7 集成测试未固化该行为；若认为应保留，请在 README/PROMPT 说明。
7. **较低优先级（见 `docs/ARCHITECTURE.md` §9.2 剩余条目）**：无事务/无 schema 迁移；`COLLATE NOCASE` 仅 ASCII；Markdown 渲染器不支持围栏代码块/表格/链接且不要求标记配对；`export_anki` 对 `term` 不转义（含 `\t`/字面量 `<br>` 的词条往返会变形）；`import_csv` 的 4 列识别依赖时间戳格式（用户改过时间戳则退回合并列语义）。
8. **文档跟进**：README/CONTRIBUTING/CHANGELOG/ARCHITECTURE/PROMPT 已在 21:24–21:45 同步到 58 passed（24 单元 + 34 集成）、21:33 窗口恢复原生实现、21:38–21:39 热键线程取词/修饰键等待与 21:43 精简重构（ARCHITECTURE 状态头/§2/§3/§4/§9.2/§9.3、README、CHANGELOG、本文 21:45 复核；`docs/PROMPT.md` 不含 app/capture 细节，仍为 21:32 版且内容未受 21:43 重构影响）；`docs/分工详情单.md` 正文由 Codex 维护（dsh 只在 §11 追加行，已追加 B-续1/B-续2/B-续3 行及 21:33、21:39、21:43 同步行）；`AGENTS.md` 变更记录由 Codex 维护（当前写 52 passed 与第一轮修复，属 Codex 专属文件，dsh 未改），请在 A3 后补到 58 passed、21:33/21:38–21:39/21:43 的改动。
9. **窗口恢复的残余边界（P3，待 A3 真机）**：`restore_window_native()` 按标题 `LexiCode` 查主窗口（`app.rs:893`），多实例或标题变化时会命中错误/找不到窗口；`SetForegroundWindow` 受 Windows 前台锁定策略影响，后台进程可能抢不到前台（`app.rs:903`）；未用 `SetWindowPos(HWND_TOPMOST)` 或 `ShowWindowAsync`；`restore_window_now()` 现在只在热键线程调用一次（`app.rs:143`），连续两次按热键时第二次排在前一次取词（含最多 800 ms 修饰键等待）之后；非 Windows 下窗口不会自动恢复（`restore_window_now` 为空操作，需手动切回）。21:43 已移除 `show_window` 并把说明注释并入热键线程（`app.rs:137-141`），`clean_captured` 的文档注释在 `app.rs:907`。需真机验证最小化后按热键、其它程序全屏/前台时按热键、多实例、连续两次取词。

## 1. 已核实且仍有效的源码事实

- `settings.rs`（104 行）：`Settings` 字段 `api_key/base_url/model/max_tokens/temperature/auto_save/thinking`（`thinking` 默认 false，`settings.rs:12-22,33`）；`load()` 39-63（含空字段回填、`DEEPSEEK_API_KEY` 兜底）；`endpoint()` 78-85；`app_data_dir()` 88-96（`APPDATA` → `USERPROFILE`/`HOME`/`.lexicode` → `./.lexicode`）；`settings_path()` 98-100；`wordbook_path()` 102-104。
- `llm.rs`（281 行）：`SYSTEM_PROMPT` 9-39；`explain` 42-79；`ping` 82-87；`validate` 89-97；`sends_thinking_flag` 101-104（`base_url` trim+小写后含 `://api.deepseek.com` 或以 `api.deepseek.com` 开头）；`build_payload` 106-123（基础字段 `model/messages/temperature/max_tokens/stream:false`；仅官方端点加 `thinking: {"type": "enabled"|"disabled"}`）；`request` 125-158（120s 总超时/15s 连接超时；400/422 且响应体小写含 `thinking` 且 payload 带该字段时去字段重试一次）；`post` 160-187；`build_user_prompt` 189-196；`extract_error_message` 198-205；`truncate` 207-214；7 个单测 216-281。
- `wordbook.rs`（414 行，单测 8 个）：DDL `words(id, term UNIQUE COLLATE NOCASE, explanation, created_at, updated_at)` + `idx_words_updated`（40-51）；时间戳 `%Y-%m-%d %H:%M:%S` 本地时间（275-277）；`import_csv` 147-180；`import_anki_str` 191-213（`<br>`/`<br/>`/`<br />` → 换行）；`export_anki` 216-229；`is_own_export_row`/`is_timestamp`/`is_header_row`/`is_anki_header` 252-273；新增单测（CSV 往返 373、数据行表头词 392、Anki `#` 词条 404）。
- `tts.rs`（132 行）：`CREATE_NO_WINDOW` 9-10；`SpeechHandle` + `Drop` 16-37；`speak` 48-116（空文本直接返回；无 CJK 时优先 `en-US`；优先系统绝对路径 powershell；新朗读前 kill 上一个子进程；`stdin` 写入文本）；`stop` 118-125；`Default` 128-132。
- `app.rs`（1090 行，21:43 精简重构、21:46 生词本朗读补状态提示后；`HotkeyPressed`/`start_capture`/`capture_running`/`show_window` 已删）：`new` 106；热键线程 130-151（等修饰键 → `copy_selection` → `restore_window_now` → `send(Captured)`，唯一恢复点）；`start_lookup(ctx, raw, force)` 215-262（缓存 229-241、`pending` 检查 243-246）；`save_current` 264；`poll_worker` 279-339（`Captured` 282-296、`Explained` 297-327、`Pinged` 328-338）；`status_bar` 374；思考模式 UI 776-785；`test_connection` 829；`ui` 844-856；`restore_window_now` 876-881（非 Windows 空操作）；`restore_window_native` 884-906（`FindWindowW` 893、`SetForegroundWindow` 903）；`clean_captured` 908；`render_markdown` 1012；生词本页朗读状态 649-655；4 个单测 1060/1069/1075/1086（直接调 `clean_captured`）。
- `capture.rs`（137 行）：`read_clipboard_text` 12-19；`copy_selection` 25-64；`wait_modifiers_released` 66-87（800 ms 内等 Ctrl/Alt/Shift/左右 Win 松开）；`clipboard_sequence` 89-96；`send_ctrl_c` 99-132；非 Windows 桩 134-137。
- `term.rs`（147 行）：`normalize_term` 6-35；`split_identifier` 38-98；`spoken_form` 101-124；`has_cjk` 127-144；未变（21:09）。
- `main.rs`（53 行）：`windows_subsystem` 1；热键管理器失败不退出 17-23；注册失败 25-33；`eframe::run_native` 44-48；`drop(manager)` 51。
- `src/lib.rs` 导出 7 个模块（`app,capture,llm,settings,term,tts,wordbook`）。

## 2. 文档与核验记录

- `docs/ARCHITECTURE.md`（§9.2 源码审阅观察，现 510 行/约 82 KB）与 `docs/PROMPT.md`（262 行）于 21:32 同步到 58 passed 与 21:21 修复批次；21:35 补 21:33 窗口恢复原生实现；21:41 再补 21:38–21:39 热键线程取词/修饰键等待；21:45 补 21:43 精简重构（移除 `show_window`/非 Windows `ViewportCommand` 回退、窗口恢复只在热键线程做一次、拆出 `status_bar`/`test_connection`、单测直接调 `clean_captured`，`app.rs` 1087 行；README/CHANGELOG/ARCHITECTURE/issues 同步）；21:50 补 21:46 生词本页朗读状态提示（`app.rs` 1090 行；同样四份文档同步）。uia-research.md（21:15:48，409 行）结论仍适用（0.1 保留 Ctrl+C + P1 加固；P2 UIA-first）。
- 请求体与 thinking 行为、`length` 警告、CSV/Anki 语义、热键后自动聚焦：以上文 §0.1/§1 为准；README/ARCHITECTURE/PROMPT 同步为参考。
- `tests/wordbook_integration.rs` 的 `csv_export_import_roundtrip_with_special_characters` 仍只断言 `contains`（保留原样未改，避免改动既有断言）；集成层的 `==` 精确往返断言已由 B-续3 的 `tests/regression_integration.rs` 覆盖（`csv_export_import_preserves_explanation_exactly` 等 6 例）。
- `.github/workflows/ci.yml`、`release.yml` 未在 GitHub runner 实跑；本地打包仿真用 21:17 版 exe（zip 5,085,864 B，SHA256 `b94d9403eff0b4004bad2b9e7a6b234ddd5c77fbda109c3e93b5c0e2dee4b00c`）。此后 exe 又多次重建（21:20 版 11,614,720 B → 21:39:59 版 11,608,064 B → 21:43:51 版 11,608,064 B → 21:46:55 版 11,608,576 B），均未重做 zip 仿真；打 tag 前需以最终 release exe 重做打包仿真。
- 仓库尚未 `git init`（无 `.git`）；`AGENTS.md` 变更记录由 Codex 维护，当前写 52 passed 与第一轮修复，待 Codex 更新到 58 passed、窗口恢复原生实现、热键线程取词、21:43 精简重构与 21:46 生词本朗读状态提示。

## 3. 建议 A3 真机冒烟清单（供 Codex/用户）

1. 查词：设置 API Key → 输入 `camelCase`/`snake_case`/`XMLHttpRequest` → 解释显示、错误信息（无 key、网络失败、余额不足、`length` 截断警告）。
2. 生词本：保存、重新打开、删除、CSV 导出/导入（验证时间戳未混入、`word`/`term` 词条保留）、Anki 导出/导入（验证 `#define` 保留、解释换行/`<br>` 往返）。
3. TTS：朗读单词与中文，观察是否闪控制台窗口、退出时是否残留朗读进程；确认仍无「停止朗读」按钮。
4. 热键取词：记事本/VS Code/浏览器/终端（含无选区、剪贴板为空/非空、管理员窗口、窗口已最小化、其它程序全屏/前台、多实例、连续两次按热键）按 `Ctrl+Alt+D`；确认修饰键松开后才发送 Ctrl+C、窗口自动到前台并聚焦（21:38–21:39 起热键线程内先取词再 `restore_window_native` 恢复，21:43 起只恢复一次）、剪贴板是否丢失内容。
5. 设置：保存、重启后保留、连接测试（`ping`）、base_url 末尾斜杠、`/chat/completions` 完整地址、手改空配置回填、`DEEPSEEK_API_KEY` 兜底保存行为。
6. 多屏/DPI：窗口位置与缩放。
