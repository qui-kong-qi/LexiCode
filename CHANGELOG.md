# Changelog

本文件记录 LexiCode 的显著变更。

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。当前仓库尚未发布正式版本（没有已发布的 GitHub Release，也没有预编译安装包）；下面 `0.1.0` 小节为**未发布**的开发中版本，内容可能随开发继续调整。

## [0.1.0] - 未发布

> 对应状态：`main` 分支源码；本地开发记录 2026-12-20 00:16：`cargo test` **92 passed**（52 单元 + 40 集成）、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 与 `cargo build --release` 通过（release exe 11,807,744 字节，当前产物文件时间 2026-12-20 00:16:36）。最新一批功能（TXT 导入导出、应用图标、系统托盘与开机自启动、单实例与重复启动激活）已在本机真机验证：TXT 解析/往返用真实 `wordbook.txt` 验证（原生文件对话框未逐一点击）、图标已嵌入 exe 与快捷方式、关闭到托盘/`--minimized`/隐藏态热键恢复与开机自启动注册表往返通过；单实例在可见窗、托盘隐藏、最小化与 `--minimized` 四种状态下重复启动均能恢复已有窗口并置前，第二个进程退出、进程数保持 1（2026-12-20 00:17–00:18）；详见 [README.md](README.md) 的「项目状态」。CI 在最近一次已推送提交 `1d804da` 上运行成功，本地新改动提交后结果待核实；Release 工作流已配置但尚未发布，仓库尚无已发布的 Release。

### 新增

- **查词与 AI 解释**：OpenAI 兼容 `/chat/completions` 客户端（非流式，`stream: false`；默认 Base URL `https://api.deepseek.com`，默认模型 `deepseek-flash`），支持任意 OpenAI 兼容端点；系统提示词要求简体中文、严格六节 Markdown 结构（一句话、词义、拆分、编程语境、作用与场景、易混与示例）；词条最长 200 字符；支持「保存并测试连接」（`max_tokens: 1` 的最小请求）；接口错误信息解析为可读中文提示。
- **标识符拆分与词条规范化**：按分隔符、camelCase 与连续大写缩写边界拆分（`getUserById`、`XMLHttpRequest`、`HTTPServer`、`snake_case_name`、`kebab-case-name` 等），结果以标签展示并作为「拆分推测」随提示词发给模型；输入与取词会去掉首尾空白与常见标点，并保留泛型尖括号（`Vec<T>`、`Option<Vec<T>>`、`HashMap<String, Vec<u8>>`、`a < b`、`x >= y` 保持原样；`<Vec<T>>` → `Vec<T>`、`<div>` → `div`）；TTS 朗读形式按拆分结果拼接（`getUserById` → `get User By Id`）。
- **深度思考（thinking）开关**：设置页「思考模式」，默认关闭；可对 DeepSeek 官方接口发送 `thinking` 字段（开启 `{"type":"enabled"}`、关闭 `{"type":"disabled"}`），其它兼容端点完全不带；官方接口以 400/422 拒绝该字段且错误提到 `thinking` 时自动去掉并重试一次；`ping` 测试请求同样遵循该开关。
- **输出截断保护**：当 `finish_reason` 为 `length` 时保留已生成内容并在解释末尾追加 ⚠️ 提醒，建议调大 `max_tokens` 后「重新解释」；成功返回但内容为空时给出带 `finish_reason` 的错误提示。
- **本地配置**：`%APPDATA%\LexiCode\settings.json`，字段包括 `api_key`、`base_url`、`model`、`max_tokens`、`temperature`、`auto_save`、`thinking`、`pinned`、`fixed_size`、`hotkey`、`start_with_windows`；`base_url` 末尾带不带 `/chat/completions` 均可；缺少字段按默认值补齐、未知字段忽略；空 `base_url`/`model` 自动回填默认值；非法 `hotkey` 回退 `Ctrl+Alt+D`；旧版 `settings.json` 无新字段时可直接加载。
- **API Key 环境变量兜底**：`settings.json` 的 `api_key` 为空时读取 `DEEPSEEK_API_KEY`；该兜底 Key 只在本次运行使用、保存设置时不会写入 `settings.json`，设置页会显示对应提示；用户手填的 Key 照常明文保存。
- **SQLite 生词本**：本地 `%APPDATA%\LexiCode\wordbook.db`，字段 `term`（唯一、大小写不敏感，主要覆盖 ASCII）、`explanation`、`created_at`、`updated_at`；同一词条再次保存更新解释并刷新更新时间；按更新时间倒序列表；支持按词条搜索、查看、朗读、删除；自动加入生词本（`auto_save`）可选；数据库打开失败时回退内存临时库并在状态栏提示。
- **CSV 导入导出**：导出带表头 `term,explanation,created_at,updated_at`；导入识别本程序导出的 4 列格式（时间列不并入解释），也兼容简单的两列清单；表头仅在第一行识别，`word`/`term` 等数据行照常导入。
- **Anki 文本导入导出**：制表符分隔的纯文本（`#separator:tab`、`#html:true`、`#columns:Word<TAB>Explanation`），可直接用于 Anki 的 "Notes in Plain Text" 导入；导出时转义词条与解释中的制表符/换行（词条替换为空格、解释换行转 `<br>`）；导入只跳过 6 种已知元信息头（`#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:`），保留 `#define`、`#include` 等 `#` 词条，并把 `<br>`/`<br/>`/`<br />` 还原为换行。
- **TXT 导入导出**：可读、可手工编辑的块格式（`=== 词条 ===` 分块 + Markdown 解释，文件头两行 `#` 注释，块内以 `\` 或似块标题行自动转义），默认文件名 `lexicode-wordbook.txt`；导入自动识别 block、`词条<TAB>解释`（含桌面 `词条<TAB><TAB>解释` 写法）与每行一个词三种格式，兼容 CRLF 与 BOM；相同词条更新解释、不重复新增；生词本页新增「导入 TXT」「导出 TXT」按钮。
- **Windows TTS 朗读**：通过 PowerShell 调用系统 `System.Speech`（SAPI）朗读当前词条，不依赖额外语音 SDK；使用 `CREATE_NO_WINDOW` 启动子进程，不闪控制台；非中文文本优先尝试 `en-US` 语音；开始新朗读会打断上一次；查词页与生词本页均提供「停止朗读」按钮；朗读成功给出「正在朗读「…」」状态反馈；程序退出（`Speaker` 释放）时终止仍在朗读的子进程。
- **全局热键取词**：默认 `Ctrl+Alt+D`，等待修饰键松开（最多 800 毫秒）后模拟 `Ctrl+C`、等待剪贴板更新并读取，只取第一行非空文本并截断到 200 字符；`--minimized`/托盘隐藏/最小化状态下仍可用；取词完成后恢复并置前主窗口（Windows 上通过 Win32 API：按标题 `LexiCode` 查找窗口、`IsIconic`/`ShowWindow`/`SetForegroundWindow`，非 Windows 不自动恢复）；取到选区后把操作前的剪贴板**纯文本**写回，没选到内容时沿用原剪贴板并在状态栏提示「没有取到选区，已沿用剪贴板内容「…」」。
- **全局热键可配置**：设置页「数据与热键」支持输入组合并「应用」立即切换（失败回滚旧键并提示），也支持保存时切换；规则：修饰键 `Ctrl`/`Alt`/`Shift`/`Win`（兼容 `Control`/`Option`/`Super`/`Meta`/`Cmd`/`Windows`），主键 `A–Z`、`0–9`、`F1–F12`，至少一个修饰键且恰好一个主键；大小写/空格/修饰键顺序无关，显示顺序固定 `Ctrl → Alt → Shift → Win`；注册失败、管理器初始化失败或配置非法（回退默认后仍失败）时窗口照常打开，并在状态栏/设置页提示，可在设置页换组合重试。
- **从剪贴板取词**：直接读取当前剪贴板第一行非空文本并查询，不发送按键；剪贴板为空时给出提示。
- **系统托盘与后台驻留**（Windows）：关闭主窗口不退出而是隐藏到托盘（不占任务栏）；单击/双击托盘图标或右键菜单「打开 LexiCode」恢复窗口，右键「退出」真正结束进程；隐藏时调用 `EmptyWorkingSet` 把工作集换出物理内存以降低后台占用；隐藏期间 eframe 不跑界面帧，热键与托盘操作通过事件循环恢复；托盘创建失败（或非 Windows）时降级为关闭窗口即退出。
- **开机自动启动**（Windows）：设置页「启动」行「开机自动启动（静默到托盘）」（默认关闭），保存时写入/删除当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值（`"<exe>" --minimized`，无需管理员权限）；`--minimized` 启动时首帧后隐藏主窗口、只驻留托盘；注册表操作失败会在状态栏提示；旧配置无该字段按 `false` 处理。
- **窗口置顶与固定大小**：设置项 `pinned`、`fixed_size`（默认关闭，缺字段走默认）；顶栏「置顶 / 已置顶」按钮可立即切换并写盘；固定大小会禁用缩放边框与最大化按钮（固定时若窗口已最大化会先还原）；启动时与运行中都会应用，并用 Win32 样式位兜底。
- **应用图标**：`assets/make_icon.py`（Pillow，蓝紫→天蓝渐变圆角方块 + 白色「A 文」）生成 1024 母版，输出 `assets/lexicode.ico`（16–256 多尺寸）、`assets/lexicode-256.png` 与 `assets/icon-64.rgba`；窗口/任务栏图标使用 `icon-64.rgba`（`with_icon`）；`build.rs` 调用 Windows SDK 的 `rc.exe` 把 `lexicode.ico` 与 VERSIONINFO（0.1.0）编译进 exe，使桌面快捷方式、任务栏与托盘显示应用图标；找不到 `rc.exe` 或非 MSVC 工具链时仅打印 `cargo:warning` 并跳过。
- **界面与窗口行为**：顶部「设置 / 生词本 / 查词」页签；后台线程 + channel 执行查词，同时只处理一个查询；Markdown 渲染支持三至一级标题、无序列表、行内粗体与行内代码；复制解释（Markdown 原文）；状态栏显示最近状态/错误与当前热键（未生效时注明）；空状态引导；窗口标题 `LexiCode`，默认 560×720、最小 460×560、居中；支持以 `--minimized` 静默启动。
- **项目工程与文档**：新增 `src/lib.rs` 供集成测试复用；`src/main.rs` 改为调用 `lexicode` 库，`src/main.rs` release 构建隐藏控制台（`windows_subsystem`）；`.gitignore` 覆盖 `settings.json`、`*.db`、`.lexicode/`、`audio/` 等本地数据；`LICENSE`（MIT，Copyright (c) 2026 LexiCode contributors）；`README.md`（简体中文，含配置、导入导出格式、已知限制与开发说明）；`CONTRIBUTING.md`；`.github/ISSUE_TEMPLATE/`（bug_report、feature_request）；`docs/`（ARCHITECTURE、PROMPT、uia-research、roadmap-v0.2 等）；`.github/workflows/ci.yml`（fmt/clippy/test/build）与 `.github/workflows/release.yml`（`v*` tag 触发，打包 `lexicode-v<version>-windows-x64.zip` + `.sha256` 并创建 GitHub Release）；仓库推送至 GitHub（`main` 分支）。
- **测试**：单元测试 52 个（`app` 4、`autostart` 2、`capture` 6、`hotkey` 9、`llm` 7、`settings` 3、`single_instance` 1、`term` 6、`wordbook` 14）与集成测试 40 个（`tests/term_integration.rs` 10、`tests/wordbook_integration.rs` 12、`tests/settings_integration.rs` 6、`tests/regression_integration.rs` 6、`tests/txt_integration.rs` 6），合计 **92 passed**；全部离线运行（内存 SQLite 或临时目录），不调用真实 LLM。

### 修复

- 修复可以同时启动多个 LexiCode 实例的问题：新增 `src/single_instance.rs`，用命名互斥量 `Local\LexiCode.SingleInstance`（`CreateMutexW` + `GetLastError() == ERROR_ALREADY_EXISTS`，`InstanceGuard` 在 `Drop` 时 `CloseHandle`）保证同一登录会话只运行一个实例；`main()` 最先调用 `single_instance::acquire()`，已有实例时先 `activate_existing()` 再直接退出（不建窗口、不占托盘、不注册热键）；激活优先向托盘窗口类 `LexiCodeTray` 发送私有消息 `WM_APP + 2`（`SHOW_REQUEST_MESSAGE`，复用托盘单击的显示流程，最多重试 5 秒），托盘窗口尚未建好时按窗口标题 `LexiCode` 兜底 `ShowWindow`（`SW_RESTORE`/`SW_SHOW`）+ `SetForegroundWindow`。`Cargo.toml` 增加 `Win32_Security` feature；新增 Windows 单元测试 `single_instance::tests::same_mutex_is_exclusive_until_first_guard_drops`（单元 51→52，合计 92）。真机验证（2026-12-20 00:17–00:18，release exe）：首实例可见、关闭到托盘后、最小化后、`--minimized` 托盘启动时再次启动都会把已有窗口恢复可见并置前，第二进程 exit code 0，进程数始终 1。
- 修复热键取词后窗口没有恢复/置前的问题：把取词与恢复窗口移入全局热键线程，窗口最小化或隐藏在托盘时也能恢复并前置（此前窗口最小化后 egui `update()` 不再运行，恢复逻辑永远等不到）。
- 修复热键触发时 `Ctrl+C` 被目标程序识别为 `Ctrl+Alt+C` 的问题：发送前先等待 Ctrl/Alt/Shift/Win 全部松开（最多 800 毫秒）。
- 修复自身导出的 CSV 再导入时 `created_at`/`updated_at` 时间列被拼进解释的问题：识别 4 列导出格式，只取第 2 列作为解释；并修复表头只在第一行识别、`word`/`term` 数据行被误当表头跳过的问题。
- 修复 Anki 导入把 `#define`、`#include` 等 `#` 开头词条当成注释/元信息丢弃的问题：只跳过已知的 6 种元信息头；修复 Anki 导出只转义解释、词条中的制表符/换行导致列错位的问题。
- 修复词条规范化会剥掉泛型尖括号或误伤比较运算符的问题：`Vec<T>`、`Option<Vec<T>>`、`HashMap<String, Vec<u8>>`、`a < b`、`x >= y` 保持原样，只对最外层成对且中途没有提前闭合的 `<...>` 剥一层（`<Vec<T>>` → `Vec<T>`、`<div>` → `div`）。
- 修复模型输出达到 `max_tokens` 上限时没有任何提示的问题：`finish_reason` 为 `length` 时保留内容并追加截断提醒；内容为空时给出带 `finish_reason` 的错误；调大 `max_tokens` 后可「重新解释」。
- 修复 `auto_save` 失败会中断本轮消息处理的问题：记录错误后继续处理队列里的其它消息。
- 修复切换词条后迟到的旧查询结果覆盖当前词条的问题：返回结果按当前输入校验，不一致则丢弃；「重新解释」改为对当前显示结果对应的词条执行，而不是输入框里尚未提交的新文本。
- 修复配置加载的边界：`load()` 对空/空白的 `base_url`、`model` 回填默认值；旧版 `settings.json` 缺少新字段时使用默认值。
- 修复全局热键管理器初始化失败时程序直接退出的问题：改为窗口照常打开并提示；热键注册失败给出可读的占用/失败原因并保留旧键；设置页应用失败的修改会回滚旧热键。
- 修复 TTS 每次朗读都闪出 PowerShell 控制台窗口的问题（`CREATE_NO_WINDOW`）；修复退出/重新朗读后残留 `powershell.exe` 朗读进程的问题（`Drop` 时结束子进程；开始新朗读会终止上一次）。
- 修复取词后用户原剪贴板内容被覆盖且无法找回的问题：取到选区后写回操作前的纯文本剪贴板（图片/富文本无法还原）；未取到选区时写回并区分提示；剪贴板恢复与新提示在真机验证。
- 修复通过 `DEEPSEEK_API_KEY` 兜底读入的 Key 会在点「保存设置」后落盘成明文的问题：保存时检测并剔除等于当前环境变量的 Key，设置页给出提示。

### 已知限制

- **取词方式**：仍依赖模拟 `Ctrl+C` + 剪贴板，**没有实现 Windows UI Automation 取词**；只还原操作前的纯文本剪贴板，图片/富文本无法还原；无选区或目标应用响应慢（超过 500 毫秒）时会沿用原剪贴板并在状态栏提示，剪贴板也为空则提示「没有取到文本」；按热键后需等待修饰键松开；个别不接受 `Ctrl+C` 的应用/终端可能取不到词（可手动复制后用「从剪贴板取词」）。
- **单实例**：Windows 上已实现（同一登录会话，`Local\LexiCode.SingleInstance` 互斥量）——重复启动不会开第二个窗口，而是激活已有主窗口并置前（优先托盘窗口私有消息，托盘未就绪时按标题 `LexiCode` 兜底），第二个进程退出；单实例检查的互斥量 API 失败时会记录错误并继续启动（此时仍可能出现多实例）。C-续4 剩余的热键注册失败提示卡/「重试注册」按钮与冲突白名单进程尚未实现，当前热键冲突需在设置页手动换键。
- **热键**：仅在程序运行期间有效；启动时热键非法回退默认，被占用/管理器失败时功能不可用（窗口仍打开并提示，可在设置页换组合重试）。
- **窗口恢复**：热键取词、托盘「打开 LexiCode」与单实例重复启动激活都会尝试恢复并置前主窗口；热键恢复按窗口标题 `LexiCode` 查找，受窗口标题变化、托盘不可用以及 Windows 前台锁定策略影响，可能恢复失败或抢不到焦点；通过输入框、剪贴板取词或生词本操作不会主动弹出窗口。
- **托盘与后台**：系统托盘仅 Windows 实现；非 Windows 或托盘创建失败时关闭窗口即退出、`--minimized` 被忽略；隐藏后不占任务栏，`EmptyWorkingSet` 仅尽量把工作集换出物理内存，效果取决于系统；没有安装包、自动更新或其他常驻系统服务。
- **开机自启动**：仅 Windows；写入当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，需要能写当前用户注册表；登记的是"保存设置时"的 exe 路径，移动 exe 或更换构建目录后需重新保存；失败只提示不重试。
- **应用图标**：exe 内嵌图标依赖 MSVC 工具链与 Windows SDK 的 `rc.exe`，缺失时构建只 warning 跳过（此时 exe 无图标，托盘图标回退系统默认，窗口图标仍由 `icon-64.rgba` 提供）；重新生成图标需要 Python + Pillow 与 Windows 系统字体。
- **请求方式**：非流式，需等模型完整返回后才显示，期间只显示"模型思考中…"；总超时 120 秒、连接超时 15 秒；同一时间只处理一个查询；切换词条后旧结果会被丢弃；开启深度思考仅对 DeepSeek 官方接口生效，可能明显变慢并消耗更多 token；`finish_reason=length` 时只能给出截断提醒，不会自动续写。
- **生词本缓存**：已保存在生词本里的词在普通查词/热键取词时直接返回旧解释，不自动刷新；点「重新解释」也不会自动覆盖已有解释（除非开启「自动加入生词本」或手动点「加入生词本」）；删除立即生效、没有二次确认。
- **Markdown 渲染**：仅支持标题、无序列表、行内粗体与行内代码；代码块、表格、链接、有序列表等按纯文本显示且没有语法高亮；输出格式最终取决于模型是否遵循系统提示词。
- **TTS**：依赖 Windows PowerShell、`System.Speech`（SAPI）与系统已安装的语音包；不含中文的文本会尝试 `en-US` 语音，找不到时由系统默认语音读出；朗读的是词条（按拆分后的读法）而不是整段解释；音频不会导出为文件。
- **导入导出**：数据库没有事务封装与 schema 迁移；`COLLATE NOCASE` 仅覆盖 ASCII 大小写；CSV 的 4 列识别依赖后两列为 `%Y-%m-%d %H:%M:%S` 时间戳（手动改过时间戳会退回"合并列"语义），时间列不会写回数据库；Anki 导出会替换词条与解释中的制表符/换行，解释里的字面量 `<br>` 再次导入时会被还原为换行；TXT block 格式要求词条为单行（导出把词条中的制表符/换行替换为空格），整份文件只要出现一行 `=== 词条 ===` 就按 block 格式解析，行/TSV 格式不支持多行解释也不做 `\n`/`\t` 转义还原，`# `（`#` 后带空格）开头的行为注释；导入不解析 CSV/Anki/TXT 之外的格式；TXT/TSV 等文件编码仅支持 UTF-8。
- **平台与发布**：面向 Windows 10/11 x64；非 Windows 平台未适配、未验证（取词、TTS、托盘、自启动、窗口恢复均依赖 Windows 能力）；`.github/workflows/` 的 CI 与 Release 已配置但运行结果尚未在文档中核实，仓库尚无已发布 Release、安装包或预编译包，需从源码构建；默认模型名 `deepseek-flash` 以实际账号可用性为准。
- **配置与安全**：`settings.json` 中的 API Key 为明文（仅本机），请勿提交或分享；`DEEPSEEK_API_KEY` 兜底的 Key 不会落盘，但用户手动填写的 Key 会明文保存；`settings.json`/`wordbook.db` 的默认位置为 `%APPDATA%\LexiCode`，仓库已忽略本地运行数据，仍请勿强行把副本提交进仓库。
- **尚未实现的规划项**：启动时热键注册失败的提示卡/「重试注册」按钮/冲突白名单进程（C-续4 剩余部分；当前冲突需在设置页手动换键）、界面主题与配色、简洁/详解档位与 token 用量展示、查询缓存、Edge TTS 与 WAV 缓存、UI Automation 取词、界面国际化、正式发布流程等（v0.2 规划见 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md)，均未实现）。
