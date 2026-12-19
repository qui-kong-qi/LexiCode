# Changelog

本文档记录 LexiCode 的重要变更。

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。项目当前尚未发布首个正式版本；本文件不虚构发布日期与版本号，正式发布时再把「未发布」替换为实际版本与日期。

## [0.1.0] - 未发布（Unreleased）

首个开发版本，对应 `Cargo.toml` 中的 `package.version = "0.1.0"`。尚未打 tag、未创建 GitHub Release，也没有已发布的预编译包或安装包；目前需要从源码构建（见 [README.md](README.md)）。

本节的「修复」记录的是 0.1.0 开发期间发现并已落地的缺陷修复，不代表已发布版本之间的差异；尚未处理的问题列在「已知限制」。

### 新增

- **产品形态**：面向 Windows 10/11 的桌面词典 + 编程术语解释器，使用 Rust 与 eframe/egui（0.38）编写，采用 MIT License（见 [LICENSE](LICENSE)）。
- **标识符拆分**：本地按 camelCase、snake_case、kebab-case 与连续大写缩写边界拆分标识符，例如 `getUserById` → `get / User / By / Id`、`XMLHttpRequest` → `XML / Http / Request`、`HTTPServer` → `HTTP / Server`；输入框下方展示拆分结果，查词时把「标识符拆分推测」随词条一起发给模型。
- **词条规范化与长度限制**：去掉词条首尾空白与常见标点（含全角标点），热键取词与剪贴板取词只取第一行非空文本；词条上限 200 字符。
- **LLM 解释**：调用 OpenAI 兼容的 `/chat/completions`，请求**非流式**（`stream: false`）；默认 `base_url = https://api.deepseek.com`、`model = deepseek-flash`，可以是 DeepSeek 或任意兼容服务；固定系统提示词要求用简体中文按「一句话、词义、拆分、编程语境、作用与场景、易混与示例」六节 Markdown 输出；`base_url` 末尾带不带 `/chat/completions` 均可；连接超时 15 秒、总超时 120 秒；接口返回非 2xx 时显示 `接口返回 <状态码>：<错误信息>`（错误信息尝试解析常见 JSON 字段并截取前 300 字符）。
- **深度思考（thinking）可选开关**：新增设置项 `thinking`（默认 `false`）与设置页「思考模式」复选框。仅当 Base URL 去掉首尾空白并转小写后包含 `://api.deepseek.com` 或以 `api.deepseek.com` 开头时，请求体才发送 `thinking: {"type": "enabled" | "disabled"}`；其它 OpenAI 兼容端点完全不发送该字段。若接口返回 400/422 且响应体提到 `thinking`，会自动去掉该字段重试一次；「保存并测试连接」的最小请求同样遵循该逻辑。
- **输出截断提示**：`finish_reason` 为 `length` 时，若内容非空，照常显示已生成内容并在解释末尾追加「⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。」；若内容为空，则报错并提示 `finish_reason` 与调大 `max_tokens`。
- **配置**：设置保存在 `%APPDATA%\LexiCode\settings.json`（`APPDATA` 缺失时依次回退到 `%USERPROFILE%\.lexicode`、`$HOME/.lexicode`、当前目录下 `.lexicode`）；字段包括 `api_key`、`base_url`、`model`、`max_tokens`（默认 1200，滑块 200–4000）、`temperature`（默认 0.2，滑块 0.0–1.5）、`auto_save`（默认 `false`）、`thinking`（默认 `false`）。环境变量 `DEEPSEEK_API_KEY` 仅在 `settings.json` 的 `api_key` 为空或空白时兜底。`base_url`、`model` 为空或空白时，启动加载与保存都会回填默认值。设置页支持保存、恢复默认（不自动保存）与「保存并测试连接」（发送 `max_tokens: 1`、内容为 `ping` 的最小请求）。
- **SQLite 生词本**：数据库位于 `%APPDATA%\LexiCode\wordbook.db`；表结构为 `words(id, term, explanation, created_at, updated_at)`，`term` 唯一且大小写不敏感（`COLLATE NOCASE`，按 SQLite 规则主要覆盖 ASCII）；时间戳为本地时间 `YYYY-MM-DD HH:MM:SS`；同词条再次保存会更新解释、不重复新增；按最近更新时间倒序展示；支持按词条搜索、查看、朗读、删除。数据库无法打开时，本次会话回退到内存库并在状态栏提示。
- **CSV / Anki 导入导出**：CSV 为 UTF-8、带表头 `term,explanation,created_at,updated_at`；Anki 为制表符分隔的纯文本（导出含 `#separator:tab`、`#html:true`、`#columns:Word<TAB>Explanation`，解释中的换行转为 `<br>`），可用于 Anki 的「Notes in Plain Text」导入。导入/导出通过文件选择对话框操作，默认文件名 `lexicode-wordbook.csv`、`lexicode-anki.txt`；导入时相同词条更新解释、不新增重复项。
- **Windows TTS 朗读**：通过 PowerShell 调用系统自带的 `System.Speech`（SAPI），不依赖额外语音 SDK；以 `CREATE_NO_WINDOW` 启动 PowerShell，不闪控制台窗口。仅朗读当前词条，标识符按拆分后的单词读出（`getUserById` → `get User By Id`）；不含中文的文本优先尝试 `en-US` 语音，找不到时由系统默认语音读出；开始新朗读会打断上一次；程序退出时会终止仍在朗读的子进程。
- **全局热键 `Ctrl+Alt+D` 取词**：在任意应用选中文本后按热键，程序模拟 `Ctrl+C` 并等待剪贴板更新（500 毫秒超时）后读取文本；取词完成后自动把 LexiCode 窗口从最小化/后台恢复、显示并聚焦到前台（在 `Ctrl+C` 发出之后执行，避免抢走当前应用的焦点）。也支持不发送按键、直接读取剪贴板的「从剪贴板取词」。热键管理器初始化或注册失败时，程序仍会正常打开窗口并在状态栏提示。
- **界面与交互**：查词 / 生词本 / 设置三个页签；后台线程 + `mpsc` channel，查询期间界面不阻塞；查词页提供「解释 / 查询中…」、朗读、加入生词本、重新解释（强制跳过生词本缓存）、复制解释（Markdown 原文）、从剪贴板取词与状态栏；生词本页每条记录提供查看、朗读、删除；Markdown 渲染支持 `#`/`##`/`###` 标题、无序列表、行内粗体与行内代码；默认窗口 560×720、最小 460×560，release 构建隐藏控制台窗口。
- **测试与工程**：单元测试 24 个（`app` 4、`llm` 7、`term` 5、`wordbook` 8）与集成测试 34 个（`tests/term_integration.rs` 10、`tests/wordbook_integration.rs` 12、`tests/settings_integration.rs` 6、`tests/regression_integration.rs` 6），全部离线、不调用真实 LLM 或读取真实 `%APPDATA%` 数据。回归集成测试覆盖：CSV 导出再导入解释完全相等（`==`）与多次往返稳定、`word`/`term` 数据行保留、Anki 保留 `#define`/`#include` 并跳过 6 个元信息头、`Settings.thinking` 序列化与默认 `false`、旧 `settings.json`（无 `thinking` 字段）反序列化。本地 `cargo test --locked` 实测 58 passed，`cargo fmt --all -- --check` 与 `cargo clippy --locked --all-targets -- -D warnings` 通过。
- **CI 与发布工作流**：新增 `.github/workflows/ci.yml`（`windows-latest` 上执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`，不读取 secrets）与 `.github/workflows/release.yml`（推送 `v*` tag 时校验版本并打包 `lexicode-v<version>-windows-x64.zip` 与同名 `.sha256`）。**两个工作流尚未在 GitHub runner 实跑。**
- **开源与文档**：新增中文 [README.md](README.md)（定位、功能、配置、使用说明与已知限制）、[CONTRIBUTING.md](CONTRIBUTING.md)、GitHub Issue 模板（Bug 报告 / 功能建议）、`docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/uia-research.md`（Windows UI Automation 取词调研，仅调研未实现）与 `docs/issues-from-dsh.md`（问题核对与交接记录）。

### 修复

以下问题在 0.1.0 开发期间发现并已修复：

- **热键取词后窗口不置前**：取词完成后原先只更新窗口内容，不会自动弹出或聚焦；现会在模拟 `Ctrl+C` 发出之后自动恢复显示并聚焦窗口。Windows 上改用 Win32 原生 API（`FindWindowW` + `ShowWindow` + `SetForegroundWindow`）恢复已最小化的窗口（原先仅用 `ViewportCommand::Minimized(false)`，对已最小化窗口不生效）；非 Windows 不再自动恢复窗口（21:43 移除了 `ViewportCommand` 回退）。21:38–21:39 进一步把取词移入热键监听线程（窗口最小化时 Windows 不重绘、先通知 UI 会卡住），并在发送 `Ctrl+C` 前等待 Ctrl/Alt/Shift/Win 松开（最多 800 ms），避免热键修饰键把 `Ctrl+C` 变成 `Ctrl+Alt+C`；`app.rs` 的 `HotkeyPressed`/`start_capture`/`capture_running` 随之移除。21:43 又移除了 `show_window` 二次恢复，窗口恢复只在热键线程做一次，并拆出 `status_bar`/`test_connection` 两个方法（行为不变）。
- **切换词条后的过期结果与缓存绕过**：请求进行中切换词条时，迟到的旧结果原先可能覆盖当前显示；现按规范化后的当前输入判断，旧结果会被丢弃。「重新解释」显式传入 `force`，跳过生词本缓存（普通查词仍优先使用生词本缓存）。
- **`auto_save` 失败中断消息处理**：自动保存失败时原先会跳出本轮后台消息处理；现改为记录错误状态后继续处理本轮剩余消息。
- **CSV 导出再导入把时间戳拼进解释**：现识别本程序导出的 4 列格式（至少 4 列，且第 3、4 列均为 `%Y-%m-%d %H:%M:%S` 时间戳），只取第 2 列作为解释；`created_at`、`updated_at` 不再并入解释，也不写回数据库（时间列仅用于识别格式）。
- **CSV 表头误判**：表头词仅在**第一行**匹配 `term` / `word` / `单词` / `词条`（英文不区分大小写）时跳过；后续数据行即使词条恰好是 `word` 或 `term` 也会正常导入。
- **Anki 导入丢失 `#` 词条**：现只跳过 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 元信息行（忽略前导空白与英文大小写）；`#define`、`#include` 等以 `#` 开头的词条会保留。
- **`finish_reason = "length"` 无提示**：内容非空但被截断时，现在会在解释末尾追加上述 ⚠️ 截断提示，而不是静默显示半截内容。
- **手改配置为空串**：`settings.json` 中的 `base_url` 或 `model` 被手动改成空串/空白时，加载阶段原先不会回填，可能拼出错误的请求地址；现在 `load()` 会自动回填默认值。
- **TTS 控制台闪窗与残留子进程**：启动 PowerShell 时添加 `CREATE_NO_WINDOW`，不再闪出控制台窗口；`Speaker` 内部改用共享引用计数，最后一个 `Speaker` 释放（应用退出）时会终止仍在朗读的子进程。
- **生词本页朗读无状态提示**：在生词本里点「朗读」原先不显示任何状态；现与查词页一致，成功后状态栏显示「正在朗读「…」」，失败显示错误。
- **热键管理器初始化失败静默退出**：release 构建没有控制台，原先初始化失败会直接退出；现在不再退出，窗口照常打开并在状态栏提示热键不可用，仍可用「从剪贴板取词」。
- **旧配置兼容与 `thinking` 字段**：`Settings` 对缺失字段按默认值反序列化，旧版 `settings.json`（无 `thinking` 字段）可正常加载且 `thinking` 为 `false`；序列化时始终写出 `thinking` 字段（由回归集成测试覆盖）。

### 已知限制

- **取词与剪贴板**：取词依赖模拟 `Ctrl+C` + 剪贴板，**会覆盖系统剪贴板且不会恢复原内容**；没有实现 Windows UI Automation 取词（`docs/uia-research.md` 仅调研）。按热键后先等待修饰键（Ctrl/Alt/Shift/Win）松开（最多 800 毫秒）再发送 `Ctrl+C`。当前应用没有选中文本且剪贴板为空时，会提示「没有取到文本：请先在任意应用里选中一个词，再按热键」；无选区但旧剪贴板非空，或应用未在 500 毫秒内响应 `Ctrl+C` 时，仍会读取剪贴板原有内容并尝试查询（"先复制再按热键"是有意设计），且不会区分「取到选区」还是「沿用旧剪贴板」；极少数不接受 `Ctrl+C` 的应用/终端可能取不到词，可手动复制后使用「从剪贴板取词」。剪贴板恢复与无选区提示属于后续任务，尚未实现。
- **热键与窗口**：热键固定为 `Ctrl+Alt+D`，不可配置；仅程序运行且事件循环已启动时有效。没有系统托盘、后台常驻、开机自启或单实例限制（可以同时启动多个窗口）；只有热键取词会主动把窗口置前聚焦，通过输入框、剪贴板取词或生词本操作不会主动弹出窗口。取词在热键监听线程内同步执行并恢复窗口（窗口最小化时也能恢复，且只恢复这一次）；连续两次按热键时第二次排在前一次取词之后；非 Windows 下不会自动恢复窗口。窗口恢复在 Windows 上按标题 `LexiCode` 查找主窗口并调用 `SetForegroundWindow`，受系统前台锁定策略影响；多实例、窗口标题变化或其它程序全屏/占用前台时可能恢复失败或抢不到焦点。
- **请求与模型**：请求为非流式，模型返回完整内容后才显示结果，期间只显示「模型思考中…」；同一时间只处理一个查询；总超时 120 秒。默认模型名 `deepseek-flash` 以实际账号可用性为准，不可用时请在设置页改用账号可用的模型名。深度思考仅对 DeepSeek 官方接口生效，开启后可能明显变慢并消耗更多 token；输出达到 `max_tokens` 上限时仅追加截断提醒，不会自动重试。
- **生词本缓存**：已保存在生词本里的词在普通查词/热键取词时直接返回旧解释，不自动请求模型刷新，需点「重新解释」；重新解释不会自动覆盖已有解释，除非开启「自动加入生词本」或手动再点一次「加入生词本」。
- **TTS**：依赖 Windows PowerShell、`System.Speech`（SAPI）与系统已安装的语音包；朗读的是词条而不是整段解释；**没有单独的「停止朗读」按钮**（`Speaker::stop` 尚未接入界面，只能靠开始新朗读或退出程序打断）。
- **平台与渲染**：仅面向 Windows 10/11；其它平台未适配、未验证（`capture.rs`、`tts.rs` 依赖 Windows 能力；窗口也不会自动恢复）。Markdown 渲染仅支持标题、无序列表、行内粗体与行内代码，不支持围栏代码块、表格、链接、有序列表等，也不会自动高亮；解释内容与格式最终取决于模型是否遵循系统提示词。
- **词条清理**：输入与取词都会去掉词条首尾的空白与常见标点（引号、反引号、`()`、`[]`、`{}`、`<`、`>`、逗号、句号、分号、冒号、问号、叹号及对应全角标点等），例如 `Vec<T>` 会变成 `Vec<T`（结尾的 `>` 被去掉）；目前不保留首尾尖括号。
- **生词本与导入导出**：数据库目前没有事务封装与 schema 迁移；`COLLATE NOCASE` 仅覆盖 ASCII 大小写；删除立即生效、没有二次确认；CSV 的 4 列识别依赖后两列为 `%Y-%m-%d %H:%M:%S` 时间戳（手动改过时间戳时会退回「合并列」语义），时间列不会写回数据库；Anki 导出不对词条中的制表符或字面量 `<br>` 转义，含这类字符的词条往返会变形。
- **发布与仓库**：尚未 `git init`，没有提交历史与远程仓库；CI 与 Release 工作流已添加但未在 GitHub runner 实跑；尚无已发布 Release、预编译包、安装包或自动更新，当前只能从源码构建。`.gitignore` 尚未忽略 `settings.json`、`wordbook.db`（以及 `APPDATA` 不可用时的回退目录 `.lexicode/`），提交前需自行确认；API Key 以明文保存在 `settings.json`，通过 `DEEPSEEK_API_KEY` 兜底读入的 Key 在设置页点击保存时会写入该文件（见 [README.md](README.md)「环境变量兜底」）。
- **验证状态**：本地已通过 `cargo test --locked`（58 passed：24 单元 + 34 集成）、`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`；release 构建（`cargo build --release --locked`）此前已通过并启动验证；21:33 窗口恢复原生实现、21:38–21:39 取词/热键线程改动后，21:34 与 21:40 复跑测试/格式/clippy 均通过（21:39:59 Codex 重建 release exe 11,608,064 B 并启动真机验证，lead 未重做 release 构建）；21:43 精简重构（移除 `show_window` 与非 Windows `ViewportCommand` 回退、恢复只在热键线程做一次、拆分 `status_bar`/`test_connection`，`app.rs` 1087 行）后，21:44 复跑仍为 58 passed / fmt / clippy 全通过（21:43:51 Codex 重建 release exe 11,608,064 B 并启动 PID 23460）；21:46 Codex 给生词本页「朗读」补「正在朗读「…」」状态提示（`app.rs` 1090 行），21:46:55 重建 release exe 11,608,576 B 并启动 PID 26972，21:49 lead 复跑 `cargo test --locked`（58 passed）、`fmt --check`、`clippy -D warnings` 全通过；真机冒烟测试（实际查词、生词本读写、TTS 朗读、热键取词与窗口恢复、设置保存与连接测试）尚未全部完成，部分交互行为依据源码编写，以实际运行结果为准。
