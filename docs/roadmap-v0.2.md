# LexiCode v0.2 路线图与设计

> 记录用户 2026-12-19 22:32 的新要求（`m01003`）以及 Codex / dsh 商量后的实现方案。
> **状态（按 2026-12-20 00:16 源码与 lead 00:16–00:18 同步更新；00:27 复核）**：本文已不是「全部未实现」的设计稿——C-续2（置顶/固定大小）、C-续3（热键可配置）、§6.3 A-续3（GitHub 推送）、D-续4（TXT 导入导出）、托盘常驻/关闭到托盘/开机自启/图标（lead，23:50–23:57）均已落地，且不少实现细节与设计稿不同（各节以「状态」引用标明）；**C-续4 单实例部分已完成**（lead 2026-12-20 00:15–00:16：命名互斥量 + 托盘 `WM_APP+2` 激活旧窗口；真机双开/托盘/最小化/`--minimized` 均通过）；**未实现/待做**：C-续4 剩余（启动注册失败提示卡 + 「重试注册」/换键、可选冲突白名单）、C-续1（UI/theme）、C-续5（档位/usage/max_tokens）、C-续6（查询缓存）、D-续2（解释语言）、D-续1（数据目录）、C-续7（音频）、D-续3（i18n）、C-续8（发布），以及 UIA 取词。测试 **92 passed = 52 单元 + 40 集成**，release exe **11,807,744 B、mtime 2026-12-20 00:16:36**（lead 00:16 实测）。实现由 Codex/lead 负责，dsh 负责测试与文档同步；源码与本文冲突时以源码与 `docs/ARCHITECTURE.md` 为准。
> 相关文件：`src/main.rs`、`src/app.rs`、`src/settings.rs`、`src/llm.rs`、`src/tts.rs`、`src/wordbook.rs`、`src/capture.rs`、`src/hotkey.rs`、`src/tray.rs`、`src/autostart.rs`、`src/single_instance.rs`、`docs/分工详情单.md` §13/§13.1、`docs/ARCHITECTURE.md`、`docs/PROMPT.md`。

## 0. 用户要求（原话要点）

1. 之前商量的方向（省 token、音频、发布）继续推进；
2. **UI 界面简洁好看一些**；
3. **窗口可以固定**；
4. **热键可以自己设置**；
5. **热键如果和别的软件冲突，要首先关闭这个软件**；
6. 其余由 Codex 与 dsh 自行决定。

## 1. 总体决策

- 先做「用户点名」的三件事（置顶/固定窗口、热键可配置、热键冲突处理），再做 UI 美化，再做省 token（简洁/详解、usage、查询缓存），最后做音频与发布。
- 所有新增设置字段**必须向后兼容**旧 `settings.json`：`#[serde(default)]` / `#[serde(default = "...")]`，缺字段用默认值，不能报错。
- 行为类策略尽量做成纯函数（方便 dsh 写单测/集成测试），不把逻辑埋在 Win32 调用里。
- 不新增重型依赖；新增 crate 需优先 MIT/Apache 许可，并控制 exe 体积增量（目标 < 2 MB）。
- **不自动杀第三方进程**：Windows `RegisterHotKey` 失败时系统不会告诉我们占用者是谁；「先关闭这个软件」拆成「先关旧版 LexiCode」+「提示用户关闭占用程序」+「可选白名单进程，确认后结束」，默认白名单为空。
- 界面文案、注释、文档一律简体中文；代码/命令/库名保持英文。

## 2. 详细设计

### 2.1 UI 简洁好看（任务 C-续1）

状态（2026-12-19 23:57 源码）：**未实现（C-续1 待做）**。`configure_style()`（`app.rs:1289-1302`）仍只设 `item_spacing`、`button_padding` 与圆角 6，其余用 egui 默认样式；顶栏/底栏是普通面板，查词结果、生词本列表没有卡片层次；无 `Settings.theme`、无 `src/theme.rs`。顶栏现有「置顶 / 已置顶」按钮与三页签；托盘/自启相关 UI 已落地（见 §2.9）。

设计目标（不改变任何业务流程、不换 GUI 框架）：

- **主题**：新增 `Settings.theme`（`"auto" | "light" | "dark"`，默认 `auto`）。`auto` 跟随系统明暗（egui 0.38 可用 `ctx.input(|i| i.viewport().system_theme)` 或等效 API，实现时以实际 API 为准）；设置页提供「自动/浅色/深色」三选一，切换立即生效并保存。
- **配色**：统一定义在一处（可新建 `src/theme.rs` 并从 `src/lib.rs` 导出，便于单测颜色/常量）：
  - 深色：窗口底 `#14161B`，面板 `#1B1F27`，卡片 `#232833`，描边 `#2E3643`，正文 `#E6EAF0`，次要文字 `#8A93A3`，强调色 `#5B8CFF`，成功 `#3DD68C`，错误 `#FF6B6B`。
  - 浅色：窗口底 `#F5F6F8`，面板 `#FFFFFF`，卡片 `#FFFFFF`，描边 `#E2E6EC`，正文 `#1D2128`，次要文字 `#6B7382`，强调色 `#3D6DFF`，成功 `#1F9D62`，错误 `#D64545`。
- **布局**：
  - 顶栏高度约 48，左侧品牌「LexiCode」（可加一个小圆角方块 + 字母 L 的图标），中间/右侧是**分段式页签**（查词 / 生词本 / 设置，胶囊底 + 选中强调色），最右是**置顶图钉按钮**（见 §2.2）与主题切换按钮。
  - 内容区左右留白 16–20，控件之间 8–12；卡片圆角 12、内边距 16、1px 描边；按钮统一圆角（主按钮强调色填充、次按钮描边/透明底）。
  - 查词页：全宽圆角输入框 + 右侧「查词」主按钮；下方一行次要按钮（从剪贴板取词 / 停止朗读 / 加入生词本）+「简洁｜详解」切换（§2.5）；结果区域卡片化，顶部一行显示词条 chip（等宽字体）+ 来源/缓存/耗时/token 徽标；拆分结果做成小圆角 chip；Markdown 标题、列表、行内代码、代码块统一配色。
  - 生词本页：搜索框 + 数量徽标；列表条目用卡片/分隔线；空状态有一句引导文案；「朗读」「停止朗读」「查看」「删除」按钮保持可用。
  - 设置页：按「模型」「回答与缓存」「外观与热键」「数据」分区卡片；两列 Grid 对齐；滑块与开关左右对齐；危险操作（清缓存）给说明。
  - 状态栏：左侧状态小圆点（进行中/成功/错误）+ 文案；右侧热键 chip、置顶状态、缓存/token 信息（§2.5/§2.6）。
  - 字体：不引入额外字体文件（控制包体），只统一字号：正文 14、小字 12、标题 16–18、品牌 18–20；中文字体能正常显示即可。
- **验收**：三个页签在深色/浅色下各截图一张（`target/shot-*.png`）；窗口 560×720 与最小 460×560、125% DPI 下无文字截断、无控件重叠；所有原有功能（查词、生词本、设置、朗读、热键、导入导出）仍可用；无编译警告。

### 2.2 固定窗口 / 置顶（任务 C-续2）

> 状态（2026-12-19 23:57 源码）：**已实现（23:00 真机批次）**。`Settings.pinned` / `fixed_size` 默认 `false`；启动时 `main.rs` 用 `ViewportBuilder::with_window_level` / `with_resizable(!fixed_size)` / `with_maximize_button(!fixed_size)`；`app.rs` 用 `applied_pinned` / `applied_fixed_size` + `apply_window_prefs`（`app.rs:262-289`）发 `WindowLevel` / `Resizable` / `EnableButtons`；顶栏「置顶 / 已置顶」按钮（`toggle_pinned`，`app.rs:307-321`）切换后立即写盘；设置页「窗口」行两个复选框；每帧 `sync_window_frame`（`app.rs:1350`）用 Win32 改样式位兜底（固定大小且最大化时 `SW_RESTORE`）。真机验证（置顶、固定大小、重启保持、旧配置兼容）见 `AGENTS.md` 23:00 记录。残余边界见 `docs/ARCHITECTURE.md` 9.2 第 17 条。

用户说的「固定窗口」两种理解都实现：

1. **置顶**：`Settings.pinned: bool`，默认 `false`，持久化。顶栏图钉按钮切换；启动时按设置应用。实现：`ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if pinned { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }))`；状态栏显示「📌 已置顶」。
2. **固定大小**：`Settings.fixed_size: bool`，默认 `false`。设置页「外观与热键」区加复选框「固定窗口大小（不可拖动边框）」，实现：`ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(!fixed_size))`。

- 两个开关都即时生效、写入 `settings.json`，重启后保持；不改变热键取词后 `restore_window_now()` 的置前逻辑。
- 验收：开启置顶后切到别的窗口，LexiCode 仍浮在上面；重启保持；关闭置顶恢复普通窗口；固定大小后鼠标拖边框不能改大小；`cargo test` 全绿。

### 2.3 热键可自定义（任务 C-续3）

> 状态（2026-12-19 23:57 源码）：**已实现（23:17 交付）**。实际落地与原始设计的差异：`src/hotkey.rs` 提供 `HotkeySpec` / `HotkeySpec::new/to_hotkey/display`、`normalize_hotkey`、`format_hotkey` / `format_hotkey_of`、`describe_register_error`（9 个单测）；只支持修饰键 + A–Z、0–9、F1–F12，**不支持** Space/Tab/Enter/Esc/方向键；**未做**按键录制按钮，也未把管理器搬进独立热键线程/命令通道——`main` 创建 manager 后交给 `LexiCodeApp` 持有，运行期在 UI 线程用 `switch_hotkey` / `apply_hotkey` / `try_switch_hotkey`（`app.rs:371-417, 1248-1287`）先 `unregister` 旧键再 `register` 新键，失败回滚旧键、不写盘；热键监听线程改为**无条件启动**；启动时 `Settings::load()` 把非法/空热键回退默认；设置页「数据与热键」输入 + 「应用」+「当前生效：X」+ 错误红字；状态栏 `hotkey_label` 动态显示（未生效标「（未生效）」）。真机验证（默认键、改 `Ctrl+Shift+F9`、重启保持、旧键失效、非法与占用回滚、旧 JSON 兼容）见 `AGENTS.md` 23:17 记录；残余边界见 `docs/ARCHITECTURE.md` 9.2 第 1 条。

- 新增 `Settings.hotkey: String`，默认 `"Ctrl+Alt+D"`（与现有 `HOTKEY_LABEL` 一致）；旧配置文件缺该字段时用默认值。
- 新增 `src/hotkey.rs`（`src/lib.rs` 导出），提供纯函数便于测试：
  - `fn normalize_hotkey(input: &str) -> Result<HotKey, String>`：trim、按 `+` 拆分、大小写不敏感；只接受 `Ctrl/Control`、`Alt`、`Shift`、`Win/Cmd/Super/Meta` 组合 + 一个主键；支持 A–Z、0–9、F1–F12、Space、Tab、Enter、Esc、方向键等 `global-hotkey` 0.11 `Code` 认识的名称；**必须至少带一个修饰键**（防止单键全局热键误触）；错误时返回中文提示（如「热键至少需要一个修饰键，例如 Ctrl+Alt+D」「无法识别的按键：Foo」）。
  - `fn format_hotkey(&HotKey) -> String`：统一显示成 `Ctrl+Alt+D` / `Ctrl+Shift+F9` / `Win+Alt+Space` 这种形式（修饰键按 Ctrl、Alt、Shift、Win 顺序）。
  - `fn parse_hotkey_str(&str) -> Result<HotKey, String>`：供注册用。
  - 已确认 `global-hotkey 0.11.0` 的 `HotKey: FromStr` 接受 `"Ctrl+Alt+D"`、`"shift+alt+KeyQ"` 等写法（`CTRL/CONTROL`、`ALT`、`SHIFT`、`META/CMD/SUPER`、字母 `A`、`KeyA`、数字 `0`/`Digit0` 等），内部会自动把 modifiers 放在前面。
- **注册切换流程**（关键）：
  - 现在 `GlobalHotKeyManager` 在 `src/main.rs` 创建、硬编码 `KeyD` 注册（L14-27 附近）。改为：
    - `main.rs` 启动时从 `Settings::load()` 读 `hotkey`，解析并注册；解析失败回退 `Ctrl+Alt+D` 并在窗口状态栏提示。
    - 把管理器 + 事件循环放进**热键线程**（`std::thread::spawn`），线程内轮询两个通道：`HotkeyCmd`（`Register(HotKey)` / `Unregister(HotKey)` / `Retry`）与 `GlobalHotKeyEvent::receiver()`（每 30–50ms `try_recv` 一次，或阻塞在事件接收上并用带超时的命令通道）；线程通过 `WorkerMsg::HotkeyRegistered { display, ok, error }` 把结果发回 UI 线程。`app.rs` 的状态栏根据结果提示（「热键 Ctrl+Alt+D 已生效」/「注册失败：…」）。
    - 修改热键时：先 `unregister` 旧热键 → `register` 新热键；若新热键失败，立刻尝试恢复注册旧热键，并保留旧热键设置、状态栏报错，不写入 `settings.json`；成功后再写盘并更新 `HOTKEY_LABEL`（改为运行时字段，不再用常量）。
  - UI（设置页「外观与热键」）：
    - 一行「全局热键」输入框（当前值）+「应用」按钮（先做文本输入 + 校验，简单稳妥）；
    - P1 增强：「录制」按钮 —— 点击后进入录制态（先注销当前热键），用 `ctx.input(|i| i.events)` 抓下一个带修饰键的 `Event::Key { pressed: true, .. }` 组合，`Esc` 取消；录制中在界面上显示「请按下新的热键组合…」；录到后自动校验并注册；
    - 显示当前注册状态（已生效 / 注册失败原因）；
    - 一行说明：「热键与其它软件冲突时，请先关闭占用该热键的程序，或换一个组合」。
  - 验收：默认仍为 `Ctrl+Alt+D`；改成 `Ctrl+Shift+F9` 后立即生效、重启后仍生效；非法输入（无修饰键、乱写名字）被拒绝并提示；改键失败时旧热键仍可用；`Settings` 旧 JSON 兼容。

### 2.4 热键冲突处理（任务 C-续4）

> 状态（2026-12-20 00:16 源码与 lead 00:16–00:18 同步）：**部分完成（C-续4）**。**单实例已由 lead 于 2026-12-20 00:15–00:16 实现**：命名互斥量 `Local\LexiCode.SingleInstance`（`src/single_instance.rs`，`CreateMutexW` + `GetLastError()==ERROR_ALREADY_EXISTS`；`InstanceGuard` 存活期间持锁、`Drop` 时 `CloseHandle`）；第二实例不建窗口/不注册热键/不建托盘，`activate_existing()` 最多等约 5 秒（50×100ms），优先 `FindWindowW("LexiCodeTray", null)` + `PostMessageW(WM_APP+2)`（旧实例托盘窗口的 `SHOW_REQUEST_MESSAGE` 分支 → `request_show()` → `show_window` 正常显示流程），托盘窗口还没建好时兜底 `FindWindowW(null, "LexiCode")` 恢复（`IsIconic?SW_RESTORE:SW_SHOW`）+ `SetForegroundWindow`，随后第二实例 `exit 0`；`main` 开头取锁、`guard` 活到 `main` 结束；`tray.rs` 新增 `TRAY_WINDOW_CLASS`/`SHOW_REQUEST_MESSAGE`，`Cargo.toml` 增加 `Win32_Security`。真机（00:17–00:18）双开/关闭到托盘/最小化/`--minimized` 四种场景均保持进程数 1 且旧窗口恢复前台。**仍待做**：启动注册失败只把中文错误放状态栏/设置页（`main.rs` manager 初始化/注册失败均不退出），可手动换键（「应用」会先注销旧键再注册新键并回滚）；没有「重试注册」提示卡、没有冲突白名单/结束占用进程，当前热键冲突仍只能设置页手动换键（`try_switch_hotkey` 逻辑未变，见 §2.3）。托盘/关闭到托盘/开机自启已在 23:50–23:57 落地（见 §2.9）。

设计稿写作时的现状：`main.rs` 里 `GlobalHotKeyManager::new()` 失败只 `eprintln` 后置 `None`；`register` 失败只是 `hotkey_ok=false`，状态栏提示「注册失败（可能被其他程序占用），请手动复制后用『从剪贴板取词』」。

按用户要求拆成三层：

1. **单实例（已实现，2026-12-20 00:15–00:16，lead）—— 实际实现与修订设计**
   - 启动时在 `main.rs` 最开头用命名互斥量 `Local\LexiCode.SingleInstance`（`src/single_instance.rs`，`CreateMutexW` + `GetLastError() == ERROR_ALREADY_EXISTS`；`InstanceGuard` 持有句柄，`Drop` 时 `CloseHandle`）。
   - 若已有实例（`Ok(None)`）：第二实例**不创建窗口、不注册热键、不占托盘**，调用 `activate_existing()` 请旧实例把主窗口恢复到前台，然后自己 `return Ok(())` 退出；旧实例继续运行、保留原状态与热键，不重新装热键、不杀旧实例。多开 exe 或旧实例最小化/隐藏到托盘时再次启动，效果都是旧窗口恢复前台，任务管理器始终一个 `lexicode.exe`。
   - 激活方式（`activate_existing_native(50, 100ms)`，最多约 5 秒）：优先 `FindWindowW("LexiCodeTray", null)` 找到旧实例托盘窗口并 `PostMessageW(hwnd, WM_APP+2, 0, 0)`（`tray::SHOW_REQUEST_MESSAGE`），旧实例 `tray_wnd_proc` 命中后走与托盘单击相同的 `request_show()` → `show_window` 流程（`Visible(true)` + `Focus` + `restore_window_now`）；托盘窗口还没建好（如旧实例刚启动）或托盘不可用时，兜底 `FindWindowW(null, "LexiCode")` 按 `IsIconic` 选 `SW_RESTORE`/`SW_SHOW` 再 `SetForegroundWindow`。
   - 与早期设计稿的差异：原方案是「旧实例收到 `WM_CLOSE` 后关闭、新实例创建窗口并注册热键」（需要等旧窗口消失、可能重装热键、状态重建）；实际实现改为**激活旧窗口、不杀旧实例、不重新装热键**（用户原意「不要同时开两个一样的软件」，且热键不被自己占用、已保存状态不丢）。`main` 只有 `acquire()` 返回 `Err`（互斥量 API 失败，少见）时才打印后继续启动（放行，极端情况可能双开）；`Ok(None)` 时即使找不到旧窗口也只 `eprintln!` 一句并退出。
   - 说明：单实例判断在 `main.rs` 开头、创建任何窗口/热键/托盘之前做；第二实例不会进入设置加载与 `LexiCodeApp::new`。

2. **第三方软件占用：先提示关闭，再重试/换键**
   - `register` 失败（`Error::FailedToRegister` 或 `AlreadyRegistered`，注意 `global-hotkey` 的 `AlreadyRegistered` 只代表本进程内已注册，`FailedToRegister` 通常是系统拒绝/被占用）时：
     - 顶部弹出一张提示卡片（或模态窗）：「热键 `Ctrl+Alt+D` 已被其它程序占用。请先关闭占用该热键的程序，然后点『重试』；也可以换一个热键。」
     - 按钮：「重试注册」（再次尝试当前组合）、「更换热键」（跳到设置页热键输入框）、「关闭提示」。
     - 状态栏持续显示错误，降级方案「从剪贴板取词」仍可用。
   - 原因是 Windows 不暴露占用者；所以「先关闭这个软件」的主路径是让用户关掉它，再点重试。

3. **可选白名单进程（默认空，需用户显式确认）**
   - `Settings.conflict_processes: Vec<String>`，默认空数组；设置页「外观与热键」区加输入框「热键被占用时可关闭的程序（逗号分隔，如 YoudaoDict.exe）」，附警告文案：「只会关闭你在这里列出的进程，且每次都会先弹确认」。
   - 注册失败时：若白名单非空，用 Win32（`CreateToolhelp32Snapshot`/`Process32FirstW`/`Process32NextW`，`windows` crate `Win32_System_Diagnostics_ToolHelp` + `Win32_System_Threading`）枚举进程，找出正在运行的白名单进程（按 exe 名不区分大小写匹配）；弹确认框列出「进程名（PID）」，用户点「关闭它们并重试」才 `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`，随后重新注册热键；用户取消则什么都不做。
   - **默认不结束任何进程**；不猜「哪个软件抢了热键」；不杀系统进程/自身进程。
   - 验收：
     - 双开 LexiCode：第二个实例让第一个正常退出、自己起来、热键可用，任务管理器只有一个 `lexicode.exe`；
     - 用一个临时占用脚本（例如另写一个小 PowerShell/C# `RegisterHotKey(Ctrl+Alt+D)` 程序）占用热键后启动 LexiCode：出现提示、点「更换热键」改 `Ctrl+Shift+F9` 成功；关闭占用程序后点「重试注册」成功；
     - 白名单填对进程名后，点确认能结束该测试进程并注册成功；不填白名单时绝不结束任何进程；`cargo test` 与真机截图记录。

### 2.5 回答档位（简洁/详解）+ usage + max_tokens（任务 C-续5）

> 状态（2026-12-19 23:57 源码）：**未实现**。`src/llm.rs` 仍为 281 行；`SYSTEM_PROMPT`（`llm.rs:9-39`）固定六段、约 553 字符；输出 200–400 字；`max_tokens` 默认仍为 **1200**（不是本设计稿中的 800）；响应 `usage` 被忽略；无 `AnswerStyle` / `Explanation` / `lookups` 表；设置页无「简洁｜详解」切换。以下为设计稿，实现时再由 Codex 按此调整并同步文档/测试。

设计稿写作时的现状：`src/llm.rs` 的 `SYSTEM_PROMPT` 固定 553 字符，输出 200–400 字结构化解释；`max_tokens` 默认 1200；响应里的 `usage` 被忽略；没有回答档位。

- 新增 `Settings.answer_style`：枚举 `AnswerStyle { Compact, Detailed }`，serde 用 `"compact" | "detailed"`，默认 `compact`；旧配置缺字段为 `compact`。
- `llm.rs`：
  - 两套系统提示词（常量 + `PROMPT_VERSION` 常量，版本变化会让查询缓存失效，配合 §2.6）：
    - `Compact`：目标 150–250 字 / 约 180–250 输出 token；只输出「词义（1–2 句）+ 拆分/词根（若适用）+ 编程语境（1–2 句）」；明确要求「不要客套、不要复述词条、不写代码块与易混示例、与代码无关的百科内容不要写」；纯英文常见词可省略拆分。
    - `Detailed`：保持现有结构（词义、拆分、编程语境、作用场景、易混示例）。
  - `build_user_prompt(term, style)`（名字以现实现为准，目前是内部函数，dsh 测试只通过公共接口）把档位信息传给模型；`explain(...)` 增加档位参数或 `ExplainRequest`；`ping()` 不变（`max_tokens=1`）。
  - `max_tokens` 默认从 1200 改为 **800**（设置页滑块范围保持 200–4000，帮助文字说明「简洁档实际最多 600」）；实际请求值：`Compact => min(设置值, 600)`，`Detailed => 设置值`。
  - 新增 `Usage` 结构（`prompt_tokens`、`completion_tokens`、`total_tokens`、`prompt_cache_hit_tokens`、`prompt_cache_miss_tokens`，均可选/默认 0）与 `Explanation { markdown, finish_reason, usage: Option<Usage> }`；`request()` 解析响应 JSON 的 `usage`；`usage` 缺失不影响解释展示。
- 查词页：输入框旁加「简洁｜详解」分段切换（默认跟设置一致；用户临时点「详解」→ 以 `force=true` + Detailed 重新请求并缓存；不改变默认设置，除非在设置页改默认档位）；结果卡片顶部显示「简洁 · 本次输入 X / 输出 Y tokens（缓存命中 Z）」（有 usage 时）。
- 新增 SQLite 表 `lookups`（放在 `src/wordbook.rs` 或新的 `src/cache.rs`）：
  ```sql
  CREATE TABLE IF NOT EXISTS lookups (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      term TEXT NOT NULL,
      style TEXT NOT NULL,
      model TEXT NOT NULL,
      prompt_tokens INTEGER NOT NULL DEFAULT 0,
      completion_tokens INTEGER NOT NULL DEFAULT 0,
      cache_hit_tokens INTEGER NOT NULL DEFAULT 0,
      created_at TEXT NOT NULL
  );
  ```
  每次解释成功（含缓存命中标记？缓存命中无 usage，可不记或记 0）写一条；设置页「数据」区显示「今日/累计查询次数与输出 token 合计」（查询用 SQL 聚合）。
- 验收：同一个词在真实 API 下 Compact 输出明显短于 Detailed（用 `completion_tokens` 对比，目标输入合计 ≤ 300 tokens、输出 ≤ 300 tokens）；`usage` 数值与界面一致；`finish_reason="length"` 仍显示截断提示并保持 `max_tokens` 生效；旧 `settings.json` 可加载；`thinking` 仍默认关；`cargo test`（新增旧 JSON 兼容用例）全绿。

### 2.6 查询缓存（任务 C-续6）

> 状态（2026-12-19 23:57 源码）：**未实现**。数据库只有 `words` 表（`docs/ARCHITECTURE.md` 5.1）；无 `lookups` / `lookup_cache` 表、无命中统计、无「清除查询缓存」；当前只有生词本命中路径（`start_lookup` 的 `wordbook.find`）。设计与实现要求见下。

目标：生词本之外的常用词也能 0 token 复用；配合档位/模型/prompt 版本失效。

- 新增表（`src/wordbook.rs` 或 `src/cache.rs`）：
  ```sql
  CREATE TABLE IF NOT EXISTS lookup_cache (
      term TEXT NOT NULL,
      style TEXT NOT NULL,
      model TEXT NOT NULL,
      prompt_version TEXT NOT NULL,
      markdown TEXT NOT NULL,
      finish_reason TEXT,
      created_at TEXT NOT NULL,
      last_used_at TEXT NOT NULL,
      hit_count INTEGER NOT NULL DEFAULT 0,
      PRIMARY KEY (term, style, model, prompt_version)
  );
  ```
- 查词流程：
  1. `normalize_term` 后查生词本：命中则沿用现有「生词本命中」逻辑（不消耗 token，展示已存解释）；**保持现状不变**。
  2. 未命中生词本：若 `!force` 且 `Compact`（或任何档位，只要 key 匹配？建议同样缓存 Detailed，key 含 style），查 `lookup_cache`（`term + style + model + PROMPT_VERSION`），命中则展示、`hit_count+1`、状态「缓存命中（0 token）」，不调 LLM。
  3. 未命中：调 LLM；成功后写 `lookup_cache`（`INSERT ... ON CONFLICT DO UPDATE`），并写 `lookups` 统计；`force=true` 时跳过缓存读取但成功后覆盖缓存。
- 设置页「回答与缓存」区：显示「查询缓存：N 条」+「清除查询缓存」按钮（确认后 `DELETE FROM lookup_cache`，不影响生词本）。
- 缓存失效：`model`、`style`、`prompt_version` 变化自然落到新 key；`thinking` / `max_tokens` 变化不使缓存失效（可接受；`force` 可强制刷新）；不缓存错误/截断? **截断（`length`）结果不写缓存**，避免把半截解释长期缓存。
- 验收：同词同档同模型连续查两次，第二次 0 token 且状态栏/徽标显示「缓存命中」；切换到详解后再查会重新请求并各自缓存；清空缓存后重新请求；`lookups` 与 `lookup_cache` 行数正确；测试覆盖新增表与查询逻辑（dsh）。

### 2.7 音频：更好听、更快、可配置（任务 C-续7）

> 状态（2026-12-19 23:57 源码）：**未实现**。`src/tts.rs` 仍为 132 行：每次朗读 spawn `powershell.exe` + `System.Speech`（`CREATE_NO_WINDOW` 不闪控制台；`Speaker::stop` 已接 UI；`Speaker` 内部为 `Arc<SpeechHandle>`，退出时 `Drop` 杀并等待子进程）；`has_cjk` 决定是否选 en-US 语音；无 `Settings.tts_*`、无 WAV/MP3 缓存、无 Edge TTS、无设置页「朗读」分区。以下为设计稿。

设计稿写作时的现状：[`src/tts.rs`](../src/tts.rs) 每次朗读 spawn `powershell.exe` + `System.Speech`（冷启动 0.3–0.8s、只能用本机 SAPI 语音、`Speaker::stop` 已接 UI、`has_cjk` 决定是否选 en-US 语音）；本机只有 SAPI `Microsoft Huihui Desktop`(zh-CN)/`Microsoft Zira Desktop`(en-US)，没有自然语音包。

- **P1 SAPI 音频缓存（先做，零网络依赖）**：
  - 首次朗读某词：PowerShell `SpeechSynthesizer.SetOutputToWaveFile(path)` 生成 WAV 到 `%APPDATA%\LexiCode\audio\<hash>.wav`，随后播放（同一线程/子线程均可）；再次朗读直接播 WAV，不再启动 PowerShell。
  - 播放用 Win32 `PlaySoundW`（`Win32_Media_Audio` feature，`SND_FILENAME | SND_ASYNC`），停止用 `PlaySoundW(null, 0)`；注意 `PlaySound` 不能同时播两个音，正好替代当前「先杀旧进程」。
  - 缓存 key：`voice + rate + 文本 + 引擎` 的 hash；`Settings.tts_cache: bool` 默认 `true`；设置页「清除音频缓存」按钮。
  - WAV 缓存后仍保留 PowerShell 兜底（首次生成失败/权限问题）。
- **P1 Edge TTS（可选在线神经语音，推荐默认体验增强）**：
  - `Settings.tts_engine: "sapi" | "edge"`，默认 **先 `sapi`（稳妥）**；用户可在设置页切到 `edge`。`edge` 失败（断网/接口变更）自动回退 SAPI 并在状态栏提示「在线语音失败，已用本机语音」。
  - 实现路径：先调研 `msedge-tts` / `edge-tts` crate（MIT/Apache，检查维护状态与依赖体积）；若都不可用，则用 `reqwest` + WebSocket crate 直接对接 `wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1?TrustedClientToken=...`（微软 Edge 朗读接口；**非官方、可能随时失效**，需可关闭）。音频（MP3）缓存到 `%APPDATA%\LexiCode\audio\edge-<hash>.mp3`；播放用 `mciSendStringW`（`Win32_Media_Multimedia`，Windows 自带，`open "<path>" type mpegvideo alias lexi` / `play` / `stop` / `close`）或现成音频 crate。
  - 语音/语速：`Settings.tts_voice: String`（空 = 自动；Edge 固定列表：`en-US-AriaNeural`、`en-US-GuyNeural`、`en-US-JennyNeural`、`zh-CN-XiaoxiaoNeural`、`zh-CN-YunxiNeural`、`zh-CN-YunyangNeural`；SAPI 用 PowerShell 枚举本机语音，异步加载进下拉）；`Settings.tts_rate: i32`（SAPI 范围 -10..10，Edge 映射为 -50%..+100%，默认 0）；设置页提供「试听」按钮。
  - 设置页新增「朗读」分区：引擎单选、语音下拉、语速滑块、试听、缓存开关、清除音频缓存。
- **P2（后续）**：WinRT 进程内 SAPI（去 PowerShell）、Piper 离线神经语音。
- 验收（真机）：Edge 模式下首次某词 ~1–2s 起播、同词二次 <300ms（缓存）；断网时自动回退 SAPI 且提示；SAPI 模式下二次播放不再 spawn PowerShell（进程数/耗时验证）；「停止朗读」立刻停且无残留进程/临时文件；中英文音色正确；`cargo test` 与截图记录。

### 2.8 发布准备（任务 C-续8 / A-续3）

> 状态（2026-12-19 23:57 源码）：**部分完成**。`.gitignore` 已补 `/.lexicode/`、`/audio/`、`/settings.json`、`*.db`、`*.db-shm`、`*.db-wal`（`/lexicode-anki.txt`、`/lexicode-wordbook.txt` 尚未忽略）；仓库已 `git init -b main` 并推送到 `https://github.com/qui-kong-qi/LexiCode`（A-续3 完成；后续有小步提交推送）；`Cargo.toml` 版本仍为 `0.1.0`，`CHANGELOG.md` 已存在；桌面快捷方式 `LexiCode.lnk` 已创建（图标指向稳定路径的 `lexicode.ico`，见 lead 00:03 补充）；**未完成**：`v0.2.0` 版本号、正式 GitHub Release/发布包、安装器、自动更新、签名。CI/Release 工作流已落地但未在 runner 实跑。以下为设计稿。

- `.gitignore` 补：`settings.json`、`*.db`、`.lexicode/`、`audio/`（以及回退目录）；确认 `target/` 已忽略。
- `Cargo.toml` 版本 `0.1.0`（若继续做就是 `0.2.0`）；`CHANGELOG.md` 的 0.1.0/0.2.0 小节与真实变更一致。
- A-续3（`git init` + push）仍需用户给仓库名与 GitHub 账号；dsh 不执行 git init。
- 托盘常驻、开机自启、安装包为后续独立任务（P2）。

### 2.9 托盘 / 开机自启 / UIA（P2，暂缓）

> 状态（2026-12-19 23:57 源码）：**托盘常驻 + 关闭到托盘 + 开机自启已实现（2026-12-19 23:50–23:57，lead）**；**UIA 取词仍未实现**。实际实现与设计不同：
> - 托盘用 Win32 原生 `src/tray.rs`（非 `tray-icon` crate）：隐藏窗口类 `LexiCodeTray` + `Shell_NotifyIconW`；左键/双击显示，右键菜单只有「打开 LexiCode」「退出」（无「置顶开关」）；关闭按钮在有托盘时固定隐藏到托盘并 `EmptyWorkingSet`（无「关闭到托盘」设置项，也无「关闭即退出」选项）；`Drop` 移除图标；**未处理 `WM_TASKBARCREATED`**（Explorer 重启后图标不会自动重建，见 `docs/ARCHITECTURE.md` 9.2 第 2 条）。
> - 开机自启用原生 HKCU Run（`src/autostart.rs`）：写 `"<exe>" --minimized`；设置页「启动」行复选框（`Settings.start_with_windows`，默认 `false`）；`--minimized` 仅在托盘创建成功时让窗口初始隐藏（首帧 `logic()` 调 `hide_to_tray`）。
> - 图标：`assets/make_icon.py` + `build.rs` 嵌 EXE 图标与 VERSIONINFO + `main.rs` 窗口图标；桌面快捷方式 `LexiCode.lnk` 已创建并指向 `target\release\lexicode.exe`，快捷方式图标已改指向 `%LOCALAPPDATA%\LexiCode\lexicode.ico`（lead 00:03）。
> - UIA 取词：未实现（仍为模拟 Ctrl+C + 读剪贴板；A-续1/2 的原剪贴板还原与来源提示已落地）。
> - 单实例已完成（2026-12-20 00:15–00:16，lead；见 §2.4）；冲突提示卡/重试/换键与白名单仍归 C-续4 剩余；托盘/自启/图标真机记录见 `AGENTS.md` 23:50–23:57 与 00:17–00:18。

设计稿原文：

- 托盘：`tray-icon` crate（与 global-hotkey 同生态），菜单：显示主窗口 / 置顶开关 / 退出；关闭窗口是否最小化到托盘做成设置。
- 开机自启：写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，设置页开关。
- UIA 取词：按 `docs/uia-research.md` 的 P2 路径（UIA `TextPattern` 优先，Ctrl+C 兜底，失败转手动），本阶段不做。

## 3. 任务拆分（同步登记进 `docs/分工详情单.md` §13）

Codex（实现）与 dsh（测试/文档）交替进行；一次只派 1 项，见 §4.8。详见 `docs/分工详情单.md` §13/§13.1：`C-续1` … `C-续9`（Codex/lead），`B-续4` … `B-续6`（dsh）。截至 2026-12-20 00:16：已完成 C-续2（置顶/固定大小）、C-续3（热键可配置）、C-续9（托盘/关闭到托盘/开机自启 + 图标，lead）、D-续4（TXT 导入导出，lead）、**C-续4 单实例部分（lead 00:15–00:16）**；待做顺序：C-续4 剩余（启动注册失败提示卡 + 「重试注册」/换键、可选冲突白名单）→ C-续1（UI/theme）→ C-续5（档位/usage/max_tokens）→ D-续2（解释语言）→ C-续6（查询缓存）→ D-续1（数据目录）→ C-续7（音频）→ D-续3（界面 i18n）→ C-续8（发布）；v0.1 老池剩余 UIA 取词。

优先级顺序建议：

1. **C-续2 固定/置顶 + C-续3 热键可配置 + C-续4 热键冲突**（用户点名，先做）；
2. **C-续1 UI 简洁好看**（改 `app.rs`，与上面串行，避免同文件冲突）；
3. **C-续5 简洁/详解 + usage + max_tokens**、**C-续6 查询缓存**（省 token）；
4. **C-续7 音频**；
5. **C-续8 发布**；P2：托盘/开机自启/UIA。

每完成一批，dsh 执行 `B-续4` 文档同步 + `B-续5` 测试 + `B-续6` CHANGELOG/发布说明。

## 4. 兼容、测试与验收约定

- `Settings` 新字段全部 `#[serde(default)]`；必须有「旧 JSON（缺新字段）能反序列化」「新 JSON 往返相等」的集成测试。
- 新字段默认值（**设计目标**；截至 23:57 仅 `pinned=false`、`fixed_size=false`、`hotkey="Ctrl+Alt+D"`、`start_with_windows=false` 已落地，其余尚未实现）：`pinned=false`、`fixed_size=false`、`hotkey="Ctrl+Alt+D"`、`answer_style="compact"`、`max_tokens=800`、`tts_engine="sapi"`、`tts_voice=""`、`tts_rate=0`、`tts_cache=true`、`conflict_processes=[]`、`theme="auto"`、`data_dir=""`、`explain_language="zh-CN"`、`ui_language="zh-CN"`。**已落地字段**及默认值见 `docs/ARCHITECTURE.md` 6.2。
- 纯函数（热键解析/格式化、提示词按档位生成、缓存 key）优先暴露或单测覆盖；Win32 路径保留真机验证记录（`target/shot-*.png` / 日志）。
- 每次 Codex 交付一批：dsh 同步 `README.md`、`docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/issues-from-dsh.md`、`CHANGELOG.md`、`CONTRIBUTING.md` 中的功能描述、测试数、行号与 release 体积；随后更新 §11 变更记录。
- 不在文档/日志中写真实 API Key；新依赖需在 README 或 CHANGELOG 注明用途与许可兼容性。

## 5. 待用户确认 / 风险

- **GitHub 仓库**：✅ 已解决：仓库 `https://github.com/qui-kong-qi/LexiCode` 已创建并完成首次推送（`main`；A-续3，见 `AGENTS.md`）；后续小步提交推送由 Codex/lead 执行（推送走系统 credential.helper，无需交互；本 agent 未执行 git）。
- 「固定窗口」已按「置顶 + 固定大小」两种都做；若用户只想要其中一种，可在设置页各自关闭。
- Edge TTS 是非官方免费接口，可能因微软策略变化失效；已设计为可选引擎 + 自动回退 SAPI，可随时改回纯本机方案。
- 结束白名单进程不可逆（可能丢失对方未保存数据）：默认空、每次确认、不杀系统进程；若用户不放心，可只保留「提示 + 重试/换键」。
- 优先级已按「热键三件套 + 固定窗口」执行：C-续2、C-续3 已交付；**C-续4 单实例部分已于 2026-12-20 00:16 完成（真机通过）**，剩余提示卡/重试/换键与白名单待做，建议接着做；UI 美化与省 token 按 §3 顺序；全部完成后跑一次真机验收并同步文档。

## 6. 追加需求（2026-12-19 22:59）：可修改数据目录 + 基础语言 + GitHub 仓库

用户给出仓库 `https://github.com/qui-kong-qi/LexiCode.git`，并要求「我要可以修改文件目录，基础语言」，同时让我们给建议、与 Codex 合商。**状态（2026-12-19 23:57 源码）**：§6.3 的 Git/GitHub（A-续3）已完成并推送；§6.1 数据目录可修改（D-续1）与 §6.2 解释语言/界面 i18n（D-续2/D-续3）**均尚未实现**；当前仍为 `%APPDATA%\LexiCode` 固定目录、中文硬编码。以下为设计稿（Codex 认领后按 §3 方式执行，dsh 同步文档/测试）。

### 6.1 数据目录可修改（任务 D-续1，Codex，P1）

现状：`src/settings.rs` 的 `app_data_dir()` 固定为 `%APPDATA%\LexiCode`（回退 `%USERPROFILE%\.lexicode`、`\.lexicode`）；`settings_path()`、`wordbook_path()` 直接拼路径；`app.rs` 用 `settings::wordbook_path()` 打开 DB 并显示；后续音频缓存（§2.7）也会落在同一目录。

设计：

- `Settings.data_dir: String`，默认 `""`（空 = 用默认目录）。`resolve_data_dir(&Settings) -> PathBuf`：`data_dir` 非空时 trim 后必须是绝对路径（相对路径拒绝并转成中文错误，不做猜测）；否则用 `app_data_dir()`。
- 优先级：环境变量 `LEXICODE_DATA_DIR`（便携/多开/测试用） > `Settings.data_dir` > 默认目录。`settings.json` 仍固定在 `%APPDATA%\LexiCode\settings.json`（要先读到它才能知道 `data_dir`；文档写清「设置文件固定，数据目录可改」）。
- 统一入口：`wordbook_path(&Settings)`、`audio_dir(&Settings)`、日志/缓存目录都从 `resolve_data_dir` 派生；`Settings::load()` 后 `app.rs` 用同一份 Settings 计算路径，不再各处调无参 `wordbook_path()`。
- 设置页「数据」区：显示当前数据目录 +「更改目录…」（`rfd::FileDialog::pick_folder`）+「恢复默认」+「打开数据目录」（`explorer.exe <dir>`，可选）+ 显示设置文件路径与生词本路径；保存时校验：绝对路径、可创建、可写（试写临时文件）、不是已有文件；不合法 → 报错、不落盘、旧目录不变。
- 迁移（防丢数据）：切换前先对当前 DB 做 `PRAGMA wal_checkpoint(TRUNCATE)` 并关闭连接；目标为空 → 把当前 `wordbook.db`（及 `-wal`/`-shm`）与 `audio/` **复制**到新目录（旧目录保留，不删）；目标已有 `wordbook.db` → 弹确认二选一：「使用目标目录现有数据」/「用当前数据覆盖目标」（默认前者）；完成后用新路径重开 DB 并刷新界面；任何一步失败回退旧目录与旧设置。
- 生效：保存后即时生效（重开 DB）；若实现成本高，至少保证重启后按新目录加载并在界面提示，但需写进 §11。
- 验收：改到临时目录 → 生词本数据仍在、重启后仍指向新目录；恢复默认回到 `%APPDATA%\LexiCode`；不可写/无效路径报错且不丢数据；旧目录文件未删；`LEXICODE_DATA_DIR` 生效；`data_dir=""` 时行为与现在完全一致；纯函数单测 + 临时目录集成测试（dsh）。

### 6.2 基础语言（任务 D-续2 / D-续3）

「基础语言」按两个独立设置落地，拆开做避免一次改太多：

- **D-续2 解释语言（先做，简单）**：`Settings.explain_language: String`，默认 `"zh-CN"`；可选 `"zh-CN"`（简体中文）、`"en-US"`（English）、`"ja-JP"`（日本語）、`"ko-KR"`（한국어）、`"fr-FR"`、`"de-DE"`、`"es-ES"`、`"ru-RU"`。下拉选择；`llm.rs` 的 prompt 里写明「请用<语言>解释」，词条/拆分/代码保持原文。与 §2.5 档位组合：`build_user_prompt(term, style, language)`（或等价结构）；`PROMPT_VERSION` 或缓存 key 需能区分语言（建议缓存 key 显式加 language 列，或在 prompt_version 里体现，实现时写进 §11）。默认值/旧配置行为与现在完全一致（中文提示词）；`ping()` 不变。
- **D-续3 界面语言（i18n，较大，P1/P2）**：`Settings.ui_language: String`，默认 `"zh-CN"`；可选 `"zh-CN"`、`"en-US"`。新增 `src/i18n.rs`（`Lang` 枚举 + `tr(key)`；`src/lib.rs` 导出），把 `app.rs` 的用户可见文案（顶栏/页签/三个页签按钮/设置项/状态栏/占位符/提示）全部换成 key；后端 `llm/capture/wordbook/settings` 的错误字符串可先保留中文（README「已知限制」写明「英文界面下底层错误提示可能仍为中文」）。切换即时重绘并写盘；旧配置缺字段默认中文。dsh 可测 `Lang` 解析/非法回退中文/默认中文/`tr` 关键 key 非空。
- 若用户心里的「基础语言」另有所指（如查词源/目标语言对、或项目编程语言），以用户补充为准；当前按「解释语言 + 界面语言」实现。

### 6.3 Git / GitHub（任务 A-续3，Codex，✅ 已完成）

> 状态（2026-12-19 23:57）：**已完成**。lead 已 `git init -b main` 并推送首提交 `d8eaead` 到 `https://github.com/qui-kong-qi/LexiCode`（`main`）；之后 Codex/lead 按批次小步提交推送（含 C-续2/3、D-续4、托盘/自启/图标等）；推送走系统 credential.helper，无需交互。`docs/images/` 截图进仓库、`v0.2.0` tag 与 Release 仍待 C-续8。

设计稿写作时的记录：

- 仓库 `https://github.com/qui-kong-qi/LexiCode.git` 已确认可访问且为空（22:59 `git ls-remote` exit 0、无 refs）；本机 git 身份已配置（`Xyjs <3313083790@qq.com>`），没有 credential.helper，`git push` 时可能需要用户完成 GitHub 认证。
- 建议：`git init -b main`（本机 `init.defaultBranch` 为空，需显式 `-b main`）→ 首提交（`chore: initial import of LexiCode` 或按进度 `feat: ...`）→ `git remote add origin https://github.com/qui-kong-qi/LexiCode.git` → `git push -u origin main`；`.gitignore` 先补 `.lexicode/`、`audio/`、`settings.json`、`*.db`（C-续8，Codex 负责）；不提交 `target/`、Key、数据库。
- 推送后：GitHub 仓库 Description/Topics（rust, egui, dictionary, programming, deepseek, windows, tts）；README 截图目前只在 `target/shot-*.png`，需拷到 `docs/images/`（脱敏：不露 Key/隐私词条）再引用；等 v0.2 功能完成再打 `v0.2.0` tag，由 Release 工作流出 zip。

### 6.4 给用户的建议（与 Codex 合商要点）

> 状态（23:57）：第 1 条（首次推送）已完成；第 4 条（截图进仓库）待 C-续8；第 2/3/5/6/7 条仍为后续方向。

1. **先首次推送**（✅ 已完成）：仓库已建好且为空，先 `git init` + push 让远端有代码，防本机丢失；v0.2 完成后再发 `v0.2.0` Release。
2. **数据目录**：默认 `%APPDATA%\LexiCode` 够用，可改到 D 盘/同步盘便于备份；迁移一律「复制不删」+ 提供「打开数据目录」「打开设置文件」按钮；`settings.json` 保持固定位置并写进文档；`LEXICODE_DATA_DIR` 支持绿色版/多开。
3. **语言**：先做解释语言（立刻有用，改动小），再做界面英文 i18n；prompt 里语言与档位正交，缓存 key 要含语言。
4. **截图进仓库**：README 有截图小节但 `target/` 不入库；把 3–5 张代表性截图放 `docs/images/` 并在 README 引用。
5. **发布后体验**：托盘常驻（关窗最小化到托盘，配合热键取词）、开机自启、安装包（NSIS/MSI）；单实例已于 2026-12-20 00:16 完成（重复启动激活旧窗口）；热键冲突处理的提示卡/重试/换键仍待 C-续4，后续可加托盘菜单换键。
6. **数据安全**：数据目录放同步盘时提醒 `settings.json` 里的 Key 是明文（DPAPI 加密可作 P3）；加「打开设置文件」便于手动编辑备份。
7. **工程**：每个 C-续/ D-续任务完成后 dsh 立即同步文档/测试，避免文档再次落后源码；CI 已配 fmt/clippy/test/release。

## 7. 追加需求（2026-12-19 23:36）：生词本 TXT 导入导出（任务 D-续4，Codex，P0 用户点名）

用户原话（`m01208`）：「我怎么启动，要有快捷方式，exe桌面文件，导入出新增txt，接着codex继续」。

- **启动 / 桌面快捷方式**：lead 已处理（记录见 `docs/分工详情单.md` §11）。桌面快捷方式 `LexiCode.lnk` 指向构建产物 `target\release\lexicode.exe`（工作目录为仓库根），已实际启动验证：窗口标题 `LexiCode`，正常关闭；**00:03 lead 补充**：快捷方式图标已改指向稳定路径 `%LOCALAPPDATA%\LexiCode\lexicode.ico`（`lexicode.ico` 69,883 B），exe 重建后图标不再随路径变化。exe 大小随构建变化（当前为 **11,807,744 B**、mtime 2026-12-20 00:16:36，含 C-续4 单实例），快捷方式自动指向新版，无需重建。
- **本任务（D-续4，✅ 已完成 2026-12-19 23:48）**：生词本页在现有 CSV / Anki 之外新增 **TXT 导入 / 导出**。用户桌面已有一份 `wordbook.txt`（82 行，`词条<TAB><TAB>中文释义`，创建于 2026-12-16，应是用户旧词典工具导出的生词表，见 §7.2），导入必须直接能读它（实测已导入 82 条且导出再导入无损，见 §7.4）。

### 7.1 目标与范围

只动生词本页与 `wordbook.rs`，不碰查词 / TTS / 热键 / 设置。

- `src/wordbook.rs`：`Wordbook::export_txt(&self, path: &Path) -> Result<usize>`、`import_txt(&self, path: &Path) -> Result<usize>`、`import_txt_str(&self, text: &str) -> Result<usize>`（与 `import_anki` / `import_anki_str` 同风格；`import_txt` 读 UTF-8 文本）。✅ 已按此落地，另含辅助 `txt_block_term` / `is_txt_comment` / `parse_txt_rows` / `parse_txt_blocks` / `join_txt_block_body` / `parse_txt_lines`；实际签名与行为见 `src/wordbook.rs` 与 `docs/ARCHITECTURE.md` 5.5。
- `src/app.rs`：`WordbookAction` 增加 `ImportTxt` / `ExportTxt`；生词本页按钮排成「导入 CSV」「导入 Anki」「导入 TXT」「导出 CSV」「导出 Anki」「导出 TXT」「停止朗读」（`horizontal_wrapped` 会自动换行，560×720 下不要溢出）。文件对话框：导入 `add_filter("文本文件", &["txt", "tsv"])`；导出 `add_filter("文本文件", &["txt"])` + `set_file_name("lexicode-wordbook.txt")`。状态栏：成功「已从 TXT 导入 {n} 条」「已导出 {n} 条到 TXT」；失败「导入 TXT 失败：{e}」「导出 TXT 失败：{e}」（与现有 CSV/Anki 文案风格一致）。✅ 已落地（按钮顺序一致，`app.rs:810-832`/`916-987`）。
- 顺带修一处误导：`src/app.rs:865` 的「导入 CSV」过滤器是 `add_filter("CSV 文件", &["csv", "txt"])`，用户选中 `wordbook.txt` 会走 CSV 解析（按逗号切，整行变成一个词条），应改为只 `&["csv"]`；`.txt` 归「导入 TXT」。「导入 Anki」保持 `&["txt", "tsv"]` 不动。✅ 已修正（现在导入 CSV 只认 `csv`，导入 Anki/TXT 为 `txt`/`tsv`）。
- 归一化：与 CSV/Anki 一致，只 `trim()`，不调用 `term::normalize_term`（保留词条原样）；空词条跳过；重复词条按 `upsert` 语义覆盖（后出现的赢）；返回成功条数。

### 7.2 TXT 导入：自动识别 3 种文本（按文件内容判断，不靠扩展名）

> 状态：**已实现**（`parse_txt_rows` 通过整份文件是否出现块标记决定模式；`import_txt_str` 去 BOM、按 `lines()` 去 `\r`）。以下规则与 23:57 源码一致；残余边界见 `docs/ARCHITECTURE.md` 9.2 第 9 条。

统一预处理：UTF-8（容忍 BOM）、按 `lines()` 切行、去掉行尾 `\r`。若文件里**至少有一行** trim 后匹配块标记 `^=== .+ ===$` → 按「块格式」解析；否则按「行格式」解析。

1. **块格式（本程序导出的 TXT，可无损往返）**：`=== 词条 ===` 单独一行开始一个词条，后面直到下一个块标记或文件末尾的所有行都是解释（保留行内空格与 Markdown），解释首尾空行忽略、内部空行保留；第一个块之前的行忽略（文件头注释）。
2. **TSV 行格式（用户桌面 `wordbook.txt` 就是这种）**：每行 `词条<TAB>…<TAB>解释`。按第一个 `\t` 切开，左边 trim 为词条；右边**去掉开头的连续 `\t`，再 trim 首尾空白**后作为解释（保留解释内部的 `\t` 与空格）。于是 `remove\t\t移除  动词: 删除; …` → 词条 `remove`、解释 `移除  动词: 删除; …`；`getUserById\t根据 ID 查询用户` → 词条 `getUserById`、解释 `根据 ID 查询用户`；`word\t\t\tmeaning` 也能正确取到 `meaning`。行首 `# `（`#` 后跟空格）当注释跳过；`#define\t宏定义`、`#include\t包含` 这类以 `#` 开头但无空格的词条照常导入（与 Anki 导入的处理一致）。
3. **纯词表（没有 `\t` 也没有块标记）**：每行 trim 后作为词条，解释为空字符串；空行与 `# ` 注释跳过。用于「一行一个词」的单词表；空解释词条入库后 `preview()` 显示为空，允许用户稍后打开重新解释或用带解释的文件再导入覆盖。可在 README 说明「纯词表导入的词条没有解释，可在生词本里打开后重新解释」。
   - 混合文件（有的行有 tab、有的没有）：按行格式时，有 tab 的行按 TSV 拆，没有 tab 的行整行当词条、解释为空。
   - 保留语法：块格式里 `=== ` 开头的普通文本行会被当成块标记；本程序导出时对解释里匹配 `^=== .+ ===$` 的行加一个前导 `\` 转义，导入时遇到 `\===` 开头的行去掉一个 `\`。

### 7.3 TXT 导出（块格式，人类可读 + 可重新导入）

> 状态：**已实现**（`export_txt`，`wordbook.rs:238-266`）。

- 文件头两行：`# LexiCode 生词本 TXT v1` 与 `# 格式：每个词条以「=== 词条 ===」开头，其后到下一个标记之前是解释（Markdown），可直接编辑后再导入。`（`# ` 注释在导入时忽略）。
- 词条顺序同 `self.list()`（`updated_at DESC`）；每个词条：`=== 词条 ===` 单独一行，下面紧跟 explanation 原文（去首尾空白；内部行保留；空解释则没有正文行），词条之间空一行。
- 转义（已实现）：解释里若某行（trim 后）匹配 `^=== .+ ===$` **或以 `\` 开头**，导出时行首加一个 `\`；导入时对应去掉一个 `\`。词条本身不会含换行；导出前仍把 `term` 里的 `\t`/`\n`/`\r` 替换为空格（与 `export_anki` 一致）。
- 行尾 LF，UTF-8 无 BOM；返回条数。TXT 不保存 `created_at`/`updated_at`（与 CSV 不同），重新导入会刷新 `updated_at`；文档写清。

### 7.4 验收

- 单元测试（`wordbook.rs` 内，✅ 已落地 5 个 TXT 单测，wordbook 合计 14 个）：块格式导出→导入解释 `==` 相等、解释含空行/标题/`===` 样行转义、TSV 双 tab（复用用户 `wordbook.txt` 样例）、`# ` 注释跳过但 `#define` 保留、纯词表、重复导入覆盖与 CRLF。
- 集成 / 真机（✅ 2026-12-19 23:48–00:03）：生词本页出现「导入 TXT」「导出 TXT」；真实桌面 `wordbook.txt`（82 行）经 `Wordbook::import_txt` 实测导入 82 条（`remove` 解释含「移除  动词: 删除; …」），`export_txt` 再 `import_txt` 后 `term+explanation` 一致（无损）；`tests/txt_integration.rs` 6 例（TSV / 块格式 / 纯词表 / 覆盖 / 转义 / 缺失文件）；`cargo test` 92 passed（52 单元 + 40 集成；新增 `single_instance` 1 个）、`fmt --check`、`clippy -D warnings`、`cargo build --release` 全绿（lead/Codex 报告；本 agent 未运行 cargo）；README / CHANGELOG / ARCHITECTURE 由 readme-docs / arch-docs 同步（B-续4，已完成）。注意：`tests/tmp_txt_real.rs` 是上述真机验证的临时测试文件，00:01 仍在 `tests/` 且未 `#[ignore]`，00:09 复核已不在 `tests/`（见 `docs/ARCHITECTURE.md` 9.1）。
- dsh 侧：Codex 在 §11 写清 API 名与格式后，dsh 在 `tests/` 补集成测试（B-续5）；`tests/txt_integration.rs`（6 例）已由 lead/Codex 落地，临时文件 `tests/tmp_txt_real.rs` 00:09 复核已不在 `tests/`。

### 7.5 任务登记

- 任务 **D-续4（TXT 导入导出，Codex，P0 用户点名；✅ 已完成 2026-12-19 23:48，lead/Codex 实现）**：写 `src/wordbook.rs`（`import_txt` / `export_txt`）、`src/app.rs`（`WordbookAction` 两个变体、按钮、对话框、状态文案、CSV 过滤器修正）；`src/lib.rs` 无需改（`Wordbook` 已导出）。原计划**优先于 C-续4**（用户说「接着 codex 继续」，先交付马上要用的导入功能；C-续4 紧随其后）；**D-续4 已完成；C-续4 单实例部分已于 2026-12-20 00:16 完成（lead），提示卡/重试/换键与白名单待做**。`docs/分工详情单.md` §13.1 已登记 D-续4；dsh 只追 §11 行，不改 §13 表。
- 用户桌面 `wordbook.txt` 共 82 行（每行恰好 2 个 tab：`词条\t\t释义`；无空行、无表头），2026-12-16 创建，按 §7.2 规则 2 应导入 82 条。**00:03 lead 确认已实测导入 82 条且 `export_txt` 再导入无损**；该验证用的临时测试 `tests/tmp_txt_real.rs` 00:01 仍在，00:09 复核已不在 `tests/`。
