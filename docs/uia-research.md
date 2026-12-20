# LexiCode 取词方案调研：模拟 Ctrl+C 与 UI Automation TextPattern

> 文档性质：调研与方案建议，不包含实现代码，不改变 0.1 的现有行为。
>
> 适用基线：LexiCode 0.1 当前实现（`src/main.rs`、`src/app.rs`、`src/capture.rs`、`Cargo.toml`）。
>
> 日期：2026-12-19　｜　任务：B8 / task-3
>
> 快照说明：本文基于 2026-12-19 21:15 的 0.1 基线撰写；此后 A-续1/2/4/5/6/7、C-续2/3 等已完成（剪贴板还原、无选区区分、修饰键等待、热键可配置等），文中「现状」与部分 P1 风险已过时。v0.2 已于 2026-12-20 实现 UIA-first 取词（`src/uia.rs` + `src/capture.rs` 的 UIA 优先 / 500ms 预算 / Ctrl+C 回退），最新状态见 §0.2、§3.5 与 docs/ARCHITECTURE.md；v0.3（2026-12-20 13:5x）的流式输出、在线 TTS 与安装包不改变 UIA 取词实现（`src/uia.rs` 仍 10 个单测、`src/capture.rs` 仍 13 个单测；全仓 172 passed = 132 单元 + 40 集成）；**v0.3.0 已发布**（2026-12-20 14:15，`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功），UIA 实现未变；§1–§3.4 保留为 0.1 调研快照，不再逐条改写。lead 12:14 E2E 已通过 UIA/热键取词 + 剪贴板恢复；逐应用矩阵未逐项回填。

## 0. 结论摘要

- 0.1 的取词链路是「全局热键 `Ctrl+Alt+D` → 模拟 `Ctrl+C` → 等剪贴板序列号变化 → 读剪贴板」。它实现简单、对「会响应 Ctrl+C 的应用」覆盖广，但有剪贴板副作用、无选区语义歧义、依赖前台窗口响应、UIPI/管理员窗口限制、终端误中断等固有问题。
- UI Automation（UIA）的 TextPattern 可以直接读取焦点/文本控件的选区，不触碰剪贴板，在支持 UIA 的应用上体验更好；但兼容性受应用、控件类型、浏览器/Electron 版本影响很大，且同样受完整性级别与安全桌面限制，仍然必须保留回退。
- 推荐的目标管道：**UIA TextPattern 取选区 → 失败回退模拟 `Ctrl+C`（仅接受剪贴板序列变化）→ 再失败改为显式「从剪贴板取词」或提示手动输入**。
- 0.1 继续以 Ctrl+C 为主：它是已实现的可用基线，UIA 需要新增依赖与实机矩阵，且无论是否做 UIA，Ctrl+C 回退都需要保留。P1 先修 0.1 的语义与风险（无选区不返回旧剪贴板、热键修饰键、自窗口、终端误中断、错误文案），P2 再引入 UIA-first。
- 本文中标注「需实机验证」的兼容性、时序与失败形态结论均未在本机实测；CI 没有交互桌面，发布前必须按第 4 节的清单在真机跑矩阵。

### 0.2 v0.2 落地状态（2026-12-20）

> 以下按 2026-12-20 12:06 源码与 lead 11:59/12:14 的测试与 E2E 结果整理（v0.3 状态见本节末尾说明）；本节取代 §0 中「0.1 继续以 Ctrl+C 为主」「P1/P2 尚未做」等阶段性判断。

- **UIA 优先**：`src/capture.rs:184` 的 `copy_selection(timeout)` 先调用 `probe_with_budget(uia_budget, uia::selection_text)`（`UIA_PROBE_TIMEOUT = 500ms`，`uia_budget = timeout.min(500ms)`，进程级 `UIA_PROBE_IN_FLIGHT` 防重入；`src/capture.rs:93–150、184–197`）。UIA 取到非空清洗结果即返回选区文本，不触碰剪贴板。
- **Ctrl+C 回退**：UIA 未取到（无 TextPattern、空选区、权限不足、超时或已有探测在途）时，`src/capture.rs:199` 的 `copy_selection_via_ctrl_c(timeout)` 执行原有链路：等待修饰键松开 → `SendInput` Ctrl+C → 轮询剪贴板序列号 → 读剪贴板 → 按 `decide` 判定选区/旧剪贴板；无选区时沿用旧剪贴板并在状态栏区分提示，有选区时尽量还原原纯文本剪贴板。
- **UIA 读取与清洗**：`src/uia.rs`（约 308 行）用 COM（MTA）取焦点元素并向上最多 6 层祖先，取 `IUIAutomationTextPattern` 的 `GetSelection` 首个 range 后 `GetText(-1)`；文本经 `sanitize_selection`（`src/uia.rs:35`）限制 ≤2000 字符、≤2 行，拒绝含非空白控制字符的结果并折叠空白；取不到/为空返回 `None`；非 Windows 返回 `None`。
- **测试**：`src/uia.rs` 10 个单测、`src/capture.rs` 13 个单测；总计 172 passed = 132 单元（Windows）+ 40 集成（lead 13:5x 实测；v0.3 新增测试集中在 llm 流式与 tts 在线音色，未改动 UIA 测试）。
- **仍未完成/待验证**：逐应用 UIA 兼容矩阵（VS Code、记事本、浏览器/Electron、Office、终端、提权窗口等）与边界用例未逐项回填（12:14 E2E 已通过 UIA/热键取词 + 剪贴板恢复）；无 IUIAutomation2 超时、只取首个 range、来源不区分 UIA/Ctrl+C、无逐进程能力缓存等限制见 `docs/ARCHITECTURE.md` §9.2/§9.3。
- **v0.3 范围说明（2026-12-20 13:5x；发布结果 14:15）**：流式输出、在线 TTS 与安装包未改动 `src/uia.rs` / `src/capture.rs` 的取词逻辑；`src/uia.rs` 308 行、`src/capture.rs` 583 行（行号与本篇 §0.2/§3.5 基本一致）；v0.3.0 已发布（2026-12-20 14:15，`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功），UIA 实现未变；UIA 逐应用矩阵仍未逐项回填。

## 1. 现状：0.1 的取词链路

### 1.1 触发与执行链路

1. **热键注册（`src/main.rs`）**：主线程创建 `GlobalHotKeyManager`，向系统注册 `Ctrl+Alt+D`（`HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD)`）。注册失败只向 stderr 打印，并把 `hotkey_ok = false` 传给 `app::LexiCodeApp::new`；界面会提示用户改用「从剪贴板取词」。
2. **事件监听（`src/app.rs`）**：后台监听线程通过 `GlobalHotKeyEvent::receiver()` 接收事件；状态为 `HotKeyState::Pressed` 时向 UI 线程发送 `WorkerMsg::HotkeyPressed` 并请求重绘。
3. **启动取词（`src/app.rs` 的 `start_capture`）**：`capture_running` 置位防重入，状态栏显示「正在读取选中的文本…」，然后**新开线程**调用 `capture::copy_selection(Duration::from_millis(500))`；结果以 `WorkerMsg::Captured { outcome }` 回传。
4. **结果处理（`src/app.rs` 的 `poll_worker`、`clean_captured`）**：`Ok(raw)` 先经 `clean_captured` 清洗：取第一个非空行、`trim`、`normalize_term`，超过 `MAX_TERM_CHARS = 200` 字符则截断；清洗后为空提示「没有取到可查询的词条」，否则进入查词。`Err(e)` 直接把错误显示在状态栏。
5. **模拟复制与读取（`src/capture.rs` 的 `copy_selection`）**：
   - 记录 `GetClipboardSequenceNumber()`；
   - `send_ctrl_c()` 用 `SendInput` 注入 4 个事件：Ctrl 按下、C 按下、C 抬起、Ctrl 抬起；
   - 每 15ms 轮询序列号，最多等 500ms；
   - 序列号变化后最多再等 400ms 读剪贴板；若 500ms 内未变化，则最多等 120ms；
   - 循环调用 `read_clipboard_text()`，读到 `trim` 后非空的文本立即返回；
   - 超时返回「没有取到文本：请先在任意应用里选中一个词，再按热键」。
6. **剪贴板读取（`src/capture.rs` 的 `read_clipboard_text`）**：用 `arboard` 打开剪贴板并 `get_text()`；`ContentNotAvailable` 视为空字符串；其他错误返回「读取剪贴板失败：…」。`send_ctrl_c()` 只在 `SendInput` 返回 0 时返回「无法模拟 Ctrl+C（SendInput 被系统拒绝）」。
7. **手动入口**：界面上的「从剪贴板取词」走 `LookupAction::PasteClipboard` → `capture::read_clipboard_text()` → `clean_captured`；空时提示「剪贴板里没有可查询的文本」。
8. **现状约束**：取词过程不改变前台窗口（不调用 `SetForegroundWindow`，也不主动抢焦点），不保存/恢复剪贴板；`Cargo.toml` 中 `windows` 只启用了 `Win32_Foundation`、`Win32_System_DataExchange`、`Win32_UI_Input_KeyboardAndMouse`，不包含 UI Automation；0.1 尚未完成真机冒烟测试。

### 1.2 取词成功的隐含前提

- 前台是普通完整性级别（medium IL）的桌面窗口，且该窗口响应 `Ctrl+C`、把文本写入剪贴板；注入期间用户没有用其他程序同时改写剪贴板。
- 若前台是 LexiCode 自身，模拟的 Ctrl+C 发给自己；egui 界面为自绘控件，通常没有可复制的选中文本，结果是报错或读到旧剪贴板内容。
- 是否返回「旧剪贴板」取决于序列号在 500ms 内有没有变化（见 1.3 P2）。

### 1.3 已知问题

| 编号 | 问题 | 原因与触发条件 | 用户影响 |
| --- | --- | --- | --- |
| P1 | **覆盖用户剪贴板** | 每次热键都发送 Ctrl+C，且 0.1 不保存/恢复剪贴板 | 原剪贴板文本、富文本、图片、文件列表等被替换；新内容可能进入剪贴板历史或云同步 |
| P2 | **无选区时返回旧剪贴板内容** | 序列号 500ms 内未变化 → 进入 120ms 读取窗口；若旧剪贴板有非空文本，就被当作本次选区返回（代码注释把「先复制再按热键」视为预期用法） | 用户以为在查询选中词，实际查询的是旧内容，结果与当前屏幕无关 |
| P3 | **无选区/读不到时文案笼统** | 旧剪贴板为空或非文本时最终只报「没有取到文本」；无法区分无选区、目标不响应 Ctrl+C、权限被拒、超时、剪贴板被占用 | 用户不知道下一步该做什么，问题也难以定位 |
| P4 | **依赖前台应用响应 Ctrl+C** | 取词成立的前提是前台应用把选区复制到剪贴板；若应用未绑定 Ctrl+C、Ctrl+C 是别的作用、只支持菜单复制、或忽略合成输入，则会失败 | 部分游戏、自绘工具、特殊应用不可用；失败时可能读旧内容或报错 |
| P5 | **终端/控制台可能误发中断** | 终端在无选区时通常把 Ctrl+C 交给前台进程作为中断信号（是否如此取决于终端与配置） | 在终端里跑着构建/服务时按热键，可能打断正在运行的命令；同时未必取到词。**需实机验证** |
| P6 | **管理员窗口/提权目标失败** | `SendInput` 受 UIPI 限制；按文档，中等完整性级别进程不能向更高完整性级别的窗口注入输入；当前仅以返回值 0 判断失败，且 UIPI 拦截的原因无法从 `GetLastError`/返回值识别 | 以管理员身份运行的应用（如提权终端、编辑器）取词失败，提示无法说明原因。**具体失败表现需实机验证** |
| P7 | **热键修饰键可能污染注入** | 热键是 Ctrl+Alt+D；事件到达后立即在后台线程注入 Ctrl+C；`SendInput` 不会重置键盘状态，用户此时可能仍按着 Alt/Ctrl | 目标应用可能收到 Ctrl+Alt+C、状态异常或触发别的快捷键；**需实机验证** |
| P8 | **固定超时与检测窗口** | 500ms 等序列变化，400ms/120ms 等可读；大选区复制超过 500ms、序列变化后数据延迟超过 400ms、目标在截止后才复制，都会失败或读旧内容；15ms 轮询也带来小幅延迟 | 大文本/慢应用成功率下降；失败路径总耗时约 0.6–0.9 秒 |
| P9 | **可能读到与选区无关的内容** | 等待期间其他程序或剪贴板管理器改写剪贴板也会让序列号变化；剪贴板被占用时 `arboard` 打开失败，错误在循环中被吞掉 | 可能把无关文本送入查询；失败原因不可见 |
| P10 | **多行/长文本被截断** | `clean_captured` 只取第一个非空行，且最多 200 字符 | 多行代码或长段落只查询第一行开头；单词/标识符场景通常无影响，这是当前的产品取舍 |
| P11 | **热键注册可能失败** | `Ctrl+Alt+D` 被其他程序注册占用时注册失败，仅 stderr 与界面提示 | 热键不可用，只能手动按钮；属于系统级限制 |

**小结**：0.1 的取词在「普通权限桌面 + 会响应 Ctrl+C 的前台应用 + 选区会改变剪贴板」时可用；它的主要问题不是「取不到」，而是**副作用与语义不可控**：剪贴板被覆盖、无选区时结果可能是旧内容、失败原因不可辨、管理员窗口与终端场景存在额外风险。

## 2. 方案对比：模拟 Ctrl+C 与 UIA TextPattern

### 2.1 两种机制的取词流程

**模拟 Ctrl+C（当前实现）**：记录剪贴板序列号 → 注入 Ctrl+C → 等序列号变化 → 读剪贴板文本 → 清洗。取词结果等价于「前台应用复制出来的文本」。

**UI Automation TextPattern**（能力级别，不涉及代码）：

1. 在专用线程上初始化 COM 并创建 `IUIAutomation`（`CoCreateInstance`，`CUIAutomation`，`CLSCTX_INPROC_SERVER`，获取 `IUIAutomation`；[IUIAutomation 文档](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomation)）。
2. 用 `GetFocusedElement()` 获取当前键盘焦点元素（[GetFocusedElement](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-getfocusedelement)）。
3. 用 `GetCurrentPatternAs(UIA_TextPatternId, IID_IUIAutomationTextPattern)` 请求 Text 控件模式（[GetCurrentPatternAs](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getcurrentpatternas)）；失败说明该元素不暴露 TextPattern。
   - 焦点元素不一定是持有选区的元素：必要时沿 UIA 树向上（祖先）查找带 TextPattern 且选区非空的元素；是否需要向下查找，视实测而定。
4. 读取 `SupportedTextSelection`（`None` / `Single` / `Multiple`；[枚举文档](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-supportedtextselection)）。
5. 用 `GetSelection()` 取选区（[GetSelection](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextpattern-getselection)），返回 `IUIAutomationTextRangeArray`；用 `get_Length`、`GetElement` 遍历（[TextRangeArray](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomationtextrangearray)）。单个连续选区返回 1 个 range；不连续多选区每段 1 个 range；**只有插入点、没有选区时，可能返回位于插入点的零宽（退化）range**；没有插入点或不支持选区时可能返回 NULL。
6. 对每个 range 调用 `GetText(maxLength)` 读取文本（[GetText](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextrange-gettext)），限制最大长度，避免拉取整篇文档；多 range 拼接。
7. 清洗（沿用 `clean_captured` 的规则或做适配）；空文本/零宽视为未取到选区，转回退。
8. 全程只读：不调用 `Select`、`SetValue` 等会改动选区的接口；**不要用 `get_DocumentRange()` 或 `GetVisibleRanges()` 作为「没选区时抓全文」的兜底**，否则会把整篇文档发给模型，既慢又泄露内容，也超出查词场景。

### 2.2 总览对比

| 维度 | 模拟 Ctrl+C（0.1 现状） | UI Automation TextPattern |
| --- | --- | --- |
| 基本原理 | 合成键盘输入，让前台应用复制选区，再从剪贴板读文本 | COM 客户端向焦点/文本元素查询 TextPattern 的选区范围并读文本 |
| 兼容范围 | 只要应用响应 Ctrl+C 即可；不要求无障碍支持 | 只对实现了 UIA TextPattern 的控件有效；受应用/框架/版本影响大 |
| 剪贴板副作用 | **有**：覆盖原剪贴板、无恢复；可能影响剪贴板历史/云同步 | **无**：不读写剪贴板 |
| 管理员窗口/提权目标 | 普通权限下被 UIPI 拦截，按文档会失败；原因不可从返回值/`GetLastError` 识别 | 普通权限下无 UIAccess 不能访问提权（elevated）进程的 UI；具体失败形态需实测 |
| UAC 提示/锁屏 | 不可用（安全桌面/权限边界） | 不可用（不能访问 system IL/安全桌面） |
| 无选区行为 | 可能返回旧剪贴板；旧剪贴板为空则报错；终端可能误发中断 | 零宽/空选区或不支持选区 → 判定为未取到，回退；不会读旧剪贴板 |
| 性能/延迟 | 成功路径通常几十毫秒（取决于目标应用）；失败路径约 0.6–0.9 秒；受固定超时影响 | 预期数十毫秒量级，但跨进程、无缓存；大文本/慢 provider 可能更慢；首次 UIA/COM 初始化可能较慢。**需实测** |
| 权限要求 | 普通桌面权限即可（同 IL 目标）；管理员（提权）目标需以管理员身份运行 LexiCode；UIAccess 本身不足以保证跨 IL | 普通桌面权限即可（同 IL 目标）；管理员目标需 UIAccess（且由管理员启动）或提权；读取普通应用不需要改 manifest |
| 实现复杂度 | 低：`SendInput` + 剪贴板 + 序列号，已实现 | 中高：COM 初始化与线程模型、多个接口、元素查找、超时、逐应用差异与回退 |
| 失败模式 | 静默旧内容、终端误中断、超时、剪贴板竞争、UIPI 不可诊断 | 无 TextPattern、空选区、焦点元素不含选区、权限不足、provider 卡顿、元素失效 |
| 隐私影响 | 选区文本进入系统剪贴板（可能被历史/云同步/剪贴板管理器记录） | 仅读取选区文本；仍需遵守 UIA 权限边界；不污染剪贴板 |
| 对前台焦点的依赖 | 依赖前台窗口的键盘焦点和复制行为 | 依赖 UIA 焦点元素及其 TextPattern；不发送键盘输入，不会误触发应用快捷键 |

### 2.3 分应用兼容性矩阵（预期，均需实机验证）

| 应用/场景 | UIA TextPattern 预期 | 模拟 Ctrl+C 预期 | 验证要点 |
| --- | --- | --- | --- |
| 记事本（Win10 经典 / Win11 新版） | 经典记事本的 Edit 控件是 TextPattern 的常见示例（微软示例以记事本作 provider，但不保证所有属性）；Win11 新版记事本待测 | 支持复制；无选区时按 1.3 的规则处理 | 选区、无选区、多行、空白 |
| 浏览器（Chrome / Edge） | 据 Chrome for Developers 博客（2025-08-14），**Chrome 138 起 Chromium 系浏览器在 Windows 默认启用原生 UIA**；旧版本、企业策略或开关不同，行为可能不同 | 通常支持；网页选中文本可复制 | 网页正文、输入框、地址栏；旧版本对比 |
| 浏览器（Firefox） | Mozilla 的 Intent to ship（2025-08）计划**自 Firefox 143 起默认启用 Windows UIA**；偏好 `accessibility.uia.enable` 为 0/1/2（2 表示检测到不兼容客户端时不启用）；最终随版本/渠道变化，需实测 | 通常支持 | 网页正文、输入框；UIA 开启/关闭对比 |
| Electron 应用（如 VS Code） | 取决于打包的 Electron/Chromium 版本与无障碍设置；VS Code 编辑器选区是否通过 TextPattern 暴露**需实测** | 通常支持；编辑器内复制可用 | 编辑器选区、内置终端、扩展面板 |
| Office（Word / Excel 等） | Office 应用通常具备 UIA 支持，但 Word 正文、Excel 单元格/公式栏是否以 TextPattern 暴露选区需分别实测 | 通常支持选区复制 | 正文、表格、单元格、多选区 |
| 终端（Windows Terminal / cmd / PowerShell） | 社区讨论称 Windows Terminal 不支持 `IUIAutomationTextPattern2`，但无选区时 `GetSelection` 应返回光标处的零宽范围；实际选区读取与 conhost 行为**需实测** | 有选区时多数终端可复制；**无选区时 Ctrl+C 可能作为中断信号**，存在误中断风险 | 选中文本、无选区、运行长命令时按热键 |
| 自绘 UI（游戏、Canvas、部分 Java/Qt/跨平台应用） | 多数不提供 TextPattern 或选区信息；不排除个别应用自行实现，**需实测** | 仅当应用实现复制快捷键时有效；部分应用/游戏忽略合成输入 | 取词是否失败并回退；是否可复制 |
| 管理员窗口（以管理员身份运行的目标应用） | 普通权限（无 UIAccess）不能访问提权 UI；提权后的 LexiCode 可能可访问，**需实测** | 普通权限下 `SendInput` 受 UIPI 拦截而失败；提权后的 LexiCode 通常可向低/同级目标注入 | 普通权限 LexiCode + 提权记事本/终端；可选：提权 LexiCode 对比 |
| UAC 提示 / 锁屏（安全桌面） | 不可访问（安全桌面/系统 IL；UIAccess 也不能访问 system IL） | 不可用（独立桌面/UIPI） | 不应崩溃；给出明确提示 |
| LexiCode 自身为前台 | egui 自绘控件预计没有 TextPattern（**待测**） | Ctrl+C 发给自己；通常没有可复制选区 | 应跳过自动取词或提示手动输入 |

### 2.4 分维度说明

**兼容性**

- UIA TextPattern 是控件模式：按微软文档，**Edit 和 Document 控件类型必须支持 Text 控件模式**，ToolTip/Text 建议支持但非必须；支持选区的控件，provider 应实现 `GetSelection` 并用 `SupportedTextSelection` 声明（[TextPattern 概述](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-about-text-and-textrange-patterns)）。因此记事本、浏览器、Office、VS Code 这类标准/主流控件通常有机会可用，但**是否暴露选区、暴露在焦点元素还是祖先/文档节点上，因实现而异**。
- 浏览器是最典型的版本相关场景：Chromium 系（Chrome/Edge）与 Firefox 都在较新版本才默认启用原生 UIA；旧版本可能走兼容/代理层，TextPattern 选区未必可用。Electron 的 UIA 能力取决于 Electron/Chromium 版本与应用的无障碍实现，不能简单假设「Electron = 支持」。
- 终端是特殊场景：UIA 可能能读到选区，也可能只暴露零宽光标；而 Ctrl+C 在无选区时可能变成中断信号。查词工具在终端中的行为需要单独设计（UIA 优先；回退时谨慎）。
- 自绘 UI 是 UIA 的主要盲区：没有标准控件与 TextPattern 时，UIA 取不到；Ctrl+C 也不一定有效（可能只实现自己的复制快捷键，或完全忽略合成输入）。
- 管理员窗口是**两条路共同的上限**：普通权限的 LexiCode 对提权目标既发不进 `SendInput`，也读不到 UIA 文本。
- 特别注意：**焦点元素不一定是持有选区的元素**。例如网页中焦点可能在文档/容器节点上，选区在文档 TextPattern 中；因此实现时可能需要沿 UIA 树向上（必要时向下）查找带选区文本的 TextPattern 元素。社区实现（如 selection-hook）也提到「焦点元素不持有选区时检查祖先」这类做法（[参考](https://github.com/0xfullex/selection-hook/blob/768544dad803fbecf93b04f56ea9f763e0c47649/docs/WINDOWS.md)），但具体到各应用的可靠性**需实机验证**。

**性能/延迟**

- 模拟 Ctrl+C：成功路径的延迟由目标应用复制耗时、15ms 轮询粒度和剪贴板可读延迟决定，通常几十毫秒量级；**失败/无选区路径**约 0.5–0.9 秒（500ms 等序列变化 + 400/120ms 读窗口）。固定超时对大选区/慢应用不友好。
- UIA：TextPattern 依赖跨进程调用且没有缓存机制；微软建议用 `GetText` 分块读取，逐字符读取会带来大量跨进程调用，不指定最大长度虽然只调用一次但延迟可能很高（取决于范围大小）（[TextPattern 概述](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-about-text-and-textrange-patterns)）。本场景只读**选区**，范围通常很小，预期延迟低；但首次创建 `IUIAutomation`、冷启动 COM、慢 provider、跨 32/64 位边界都可能拉高延迟。
- 两种方案都应把取词放在后台线程，不能阻塞 egui 的 UI 线程。UIA 调用可能因 provider 不响应而长时间等待；Windows 8+ 的 `IUIAutomation2` 提供 `ConnectionTimeout`/`TransactionTimeout` 用于等待 provider 响应的超时控制（[IUIAutomation2](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomation2)），可以考虑设置；具体单位、默认值与实际效果**需实机验证**。
- 实测建议：分别统计 UIA 成功、UIA 失败后回退成功、全部失败三类路径的 p50/p95，以及首次调用/第 N 次调用的差异；同时记录取词是否改变了焦点或选区。

**权限与 UIPI/完整性级别**

- `SendInput`：微软文档明确说明它受 UIPI 约束——**应用只能向完整性级别相等或更低的应用注入输入**；并且被 UIPI 拦截时函数会失败，`GetLastError` 和返回值都不会说明失败原因是 UIPI（[SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)）。这意味着普通权限的 LexiCode 无法向以管理员身份运行的目标应用发送 Ctrl+C；当前 `send_ctrl_c()` 只在返回值 0 时报错，无法区分 UIPI 与其他失败。
- UIA：微软「辅助技术的安全考虑」说明，**没有 UIAccess 的应用以 medium IL 启动，不能访问提权（"medium+" IL）进程的 UI**；带 UIAccess 但由非管理员用户启动时是 "medium+" IL，仍不能访问 elevated UI；带 UIAccess 且由管理员启动时是 high IL，可访问 elevated UI；**UIAccess 不足以让进程跨越完整性级别边界**；任何上述场景都不能访问 system IL 的 UI（UAC 安全桌面/SYSTEM）（[Security Considerations for Assistive Technologies](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview)）。UIAccess 还要求 Authenticode 签名、安装在需要 UAC 提权的安全位置（如 Program Files）、manifest 带 `uiAccess` 标志，且不应被非辅助技术或仅为置顶而使用。
- UAC 策略文档同样指出：UIPI 阻止低特权应用向高特权进程发送消息/安装钩子；当所有应用都以标准用户（medium IL）运行时，UIA 模型不受 UIPI 影响；但如果 UIA 无法绕过 UIPI 限制，就无法在桌面上驱动提权应用的 UI；跨权限级别需要 UIAccess（[UAC 策略：UIAccess 与 UIPI](<https://learn.microsoft.com/zh-cn/previous-versions/mt634230(v=vs.85)>)）。
- 因此：**对普通权限目标，两种方案都不需要特殊权限；对提权目标，两者在普通权限下都失败**。区别在于失败形态：SendInput 被 UIPI 拦截但原因不可辨；UIA 可能取不到元素、拿不到 TextPattern 或返回空/拒绝，具体 HRESULT 与表现需实测。若 LexiCode 自身以管理员身份运行，可能同时改善两条路对提权目标的取词，但会带来 UAC 启动成本与更大的安全面，**不建议作为默认方案**；且仍无法访问 UAC/锁屏等安全桌面。
- 另一类边界是桌面/会话隔离：锁屏、UAC 安全桌面、其他登录会话中的 UI 不在当前桌面，UIA 与输入注入都无法正常访问（[UIPI 常见失败场景](https://learn.microsoft.com/en-us/troubleshoot/power-platform/power-automate/desktop-flows/ui-automation/uipi-issues) 也列出锁定桌面、UAC 对话框等常见原因）。具体表现（无元素/空选区/报错/无响应）**需实机验证**。
- 对 UIA 而言，读取普通应用不需要 UIAccess、也不需要修改 manifest；只有「读取提权应用」才需要 UIAccess 或提权。长期可考虑 UIAccess 签名方案，但对开源分发（无签名、用户自行下载、未必装到 Program Files）不现实，本文不推荐在 P1/P2 引入。

**剪贴板副作用**

- 模拟 Ctrl+C 每次都会覆盖剪贴板且 0.1 不恢复：原文本、富文本/图片/文件列表会被替换，可能进入剪贴板历史或云同步，也会与剪贴板管理器互相干扰。这是 0.1 最直接的用户可感知副作用。
- UIA 取词不触碰剪贴板，这是它相对 Ctrl+C 的核心优势；在成功路径上可以做到「查询后剪贴板不变」。
- 如果考虑给 Ctrl+C 回退加「保存/恢复剪贴板」：仅恢复文本会丢失图片/文件/富文本等格式；完整恢复需要处理 OLE/剪贴板多格式与延迟渲染，实现复杂；而且恢复动作可能覆盖等待期间用户新复制的内容，需要序列号守卫并接受「尽力而为」。建议只作为可选项，不作为 0.1 的必做项。
- 回退阶段「读剪贴板」也要避免把旧内容当成选区文本：建议只在用户显式点击「从剪贴板取词」时读取；热键取词失败时给提示，而不是静默返回旧内容。

**实现复杂度**

- 模拟 Ctrl+C：低。现有 `windows` 特性已覆盖 `SendInput` 与 `GetClipboardSequenceNumber`，`arboard` 已有；改进主要是语义、修饰键、自窗口、终端与文案层面。
- UIA：中高。需要新增 COM 依赖与 `Win32_UI_Accessibility`/`Win32_System_Com` 特性（或用封装 crate），处理 COM 初始化与 MTA 线程、`IUIAutomation`/`IUIAutomationElement`/`IUIAutomationTextPattern`/`IUIAutomationTextRangeArray`/`IUIAutomationTextRange` 等接口、焦点元素与祖先查找、零宽/空选区、多选区拼接、超时与元素失效、失败回退与结果来源标记；还要建立真机矩阵来验证各应用。整体属于「中等复杂度、需要较多实测」的功能。
- 可测试性：Ctrl+C 与 UIA 都依赖桌面会话，CI 跑不了真机场景；应把「取词结果判定/回退决策/清洗」做成纯逻辑，用单元测试覆盖，真机只验证集成部分。

**失败模式对比**

| 失败模式 | 模拟 Ctrl+C | UIA TextPattern |
| --- | --- | --- |
| 应用不响应复制 | 超时/旧剪贴板/报错 | 不适用：无 TextPattern 直接回退 |
| 无选区 | 旧剪贴板或报错；终端可能中断 | 零宽/空选区 → 回退 |
| 目标为管理员窗口 | UIPI 失败，原因不可辨 | 无 UIAccess 不能访问提权 UI |
| 安全桌面/锁屏 | 失败 | 失败 |
| 剪贴板被其他程序改写 | 可能读到无关内容 | 不受影响（但可能元素已失效） |
| 大选区/慢应用 | 超过固定超时即失败或读旧内容 | `GetText` 有延迟，需限长；慢 provider 可能卡住 |
| 自绘 UI | 仅当应用实现复制时有效 | 仅当应用实现 TextPattern 时有效 |
| 多选区 | 行为由应用复制逻辑决定（通常合并或只复制部分） | `GetSelection` 可返回多个 range，可拼接 |
| 错误可诊断性 | 低（UIPI/超时/无选区/读失败难以区分） | 中（是否有 TextPattern、是否为空选区可区分），但 HRESULT 与失败形态需实测 |

### 2.5 需实机验证的事项

- 各目标应用/版本是否暴露 TextPattern、选区在哪个元素（焦点元素、祖先、文档节点）上。
- Chrome/Edge 138+、Firefox 143+ 的实际默认行为；企业策略、flags、无障碍开关的影响；旧版本的表现。
- Electron 应用（尤其 VS Code）的 UIA 表现与无障碍设置关系。
- 记事本（Win10 经典 / Win11 新版）、终端（Windows Terminal、conhost/cmd/PowerShell）的实际选区读取与无选区行为。
- Office 的 Word/Excel 选区是否通过 TextPattern 返回，以及多选区处理。
- 管理员窗口下两种方案的实际失败形态与提示；UAC 提示/锁屏下是否安全失败。
- 热键 `Ctrl+Alt+D` 触发时，用户仍按住 Alt/Ctrl 对 `SendInput` 的影响。
- 终端无选区时 Ctrl+C 是否真的会中断前台进程（以及哪些终端/配置）。
- UIA 的延迟分布、provider 卡顿/超时设置效果、首次调用开销。
- 焦点元素不含选区时，祖先/后代查找的覆盖率与副作用（是否越界读到别的控件选区）。

## 3. 推荐方案与回退顺序

### 3.1 目标取词管道

推荐顺序：**UIA TextPattern → 模拟 Ctrl+C（仅接受剪贴板序列变化）→ 显式「从剪贴板取词」/手动输入**。

1. **首选 UIA**（P2 起）：在后台 MTA 线程查询焦点元素；若没有 TextPattern，可尝试沿 UIA 树查找持有选区的文本元素；用 `GetSelection` 取 range，`GetText` 限长读取；非空且非零宽则清洗并查询，**不触碰剪贴板**。成功后可在状态/提示中标注来源（如「已通过 UI Automation 取词」）。
2. **回退模拟 Ctrl+C**（0.1 已有，P1 加固）：仅在 UIA 失败/无 TextPattern/空选区/超时/权限不足时触发。发送前尽量等待热键修饰键释放或加短延时；记录序列号；注入 Ctrl+C；**必须观察到序列号变化**且读到非空文本才算成功；成功后清洗并查询（来源可标注「已通过 Ctrl+C 取词」）。
3. **再失败**：不把旧剪贴板内容自动当成选区文本；提示「未检测到选区或目标未响应；请手动复制后点「从剪贴板取词」，或直接输入」，并保留「从剪贴板取词」按钮/输入框。「从剪贴板取词」是显式用户动作，读取后按原规则清洗（空则提示）。
4. **特殊场景**：
   - 前台为 LexiCode 自身：跳过自动取词，提示手动输入/粘贴（UIA 对 egui 自绘控件大概率无 TextPattern；Ctrl+C 会发给自己）。
   - 目标为管理员窗口/安全桌面：UIA 与 Ctrl+C 预计都失败；给出明确提示（「目标窗口可能以管理员权限运行，请手动复制后使用「从剪贴板取词」」），不尝试提权，不崩溃。
   - 终端：UIA 可用时优先 UIA；若回退到 Ctrl+C，需评估无选区误中断风险（P1 可先做提示/规避策略，P2 由 UIA 覆盖支持良好的终端；无法确认选区的终端是否自动发送 Ctrl+C 需产品决策与实测）。
5. **兼容旧习惯**：若产品仍希望支持「先复制、再按热键」，把它定义为显式行为（按钮/设置或明确提示「未检测到新选区，使用当前剪贴板内容」），不要与「选区取词」混在一起静默返回旧内容。

**决策表（建议）**

| 情况 | 处理 | 用户可见结果（建议） |
| --- | --- | --- |
| UIA 取到非空选区文本 | 清洗并查询；来源 UIA；不动剪贴板 | 正常查询；可标注「UI Automation 取词」 |
| UIA 无 TextPattern / 空选区 / 零宽 / 超时 / 权限不足 | 进入 Ctrl+C 回退 | 无额外打扰（成功时）或注明回退来源 |
| Ctrl+C 后序列号变化且读到非空文本 | 清洗并查询；来源 Ctrl+C | 正常查询；可标注「Ctrl+C 取词」 |
| Ctrl+C 后序列号未变 | 不读旧剪贴板内容；提示未检测到选区 | 「未检测到选区或目标未响应 Ctrl+C；如已复制请点「从剪贴板取词」」 |
| Ctrl+C 后序列号变化但文本为空/非文本/读失败 | 提示未取到文本；不查询旧内容 | 「剪贴板中没有可用的文本，请手动复制或输入」 |
| 前台为 LexiCode 自身 | 跳过自动取词 | 「请先在其他应用中选中文本」 |
| 目标为管理员窗口/安全桌面 | 两条路都失败 | 提示手动复制；说明自动取词受限 |
| 用户点「从剪贴板取词」 | 读剪贴板 → 清洗 → 查询；空则提示 | 正常查询；来源为显式剪贴板 |
| 多选区 | UIA 拼接各 range（或取第一段，需产品决策）；Ctrl+C 由目标应用决定 | 结果中体现所选文本；清洗规则不变（当前只取第一行） |

### 3.2 为什么 0.1 先保留 Ctrl+C

- **可用基线优先**：0.1 的 Ctrl+C 链路已经实现、依赖最少，当前项目仍处于真机冒烟前的收尾阶段；直接切 UIA-first 会引入新依赖、线程模型与逐应用验证，推迟 MVP。
- **覆盖互补**：UIA 覆盖「实现了 TextPattern 的应用」，Ctrl+C 覆盖「响应复制但未暴露 UIA 的应用」；反过来也一样。无论是否做 UIA，Ctrl+C 回退都必须保留，因此不存在「用 UIA 彻底替换 Ctrl+C」的选项，只有「谁先谁后」。
- **失败面可控**：UIA 的兼容性受浏览器/Electron 版本、控件类型、焦点元素、provider 实现影响，且可能卡顿；先用 Ctrl+C 可以保持 0.1 行为稳定，再以 UIA 作为增强路径渐进上线（按应用/版本实测后决定默认顺序）。
- **不改权限模型**：0.1 不需要提权或 UIAccess；引入 UIA 也不需要（读取普通窗口），但 UIA 的管理员窗口限制与 Ctrl+C 相同，无法靠 UIA 解决提权场景。
- **代价明确**：Ctrl+C 的剪贴板覆盖与无选区歧义是已知债务，P1 通过语义加固（不返回旧内容、明确提示、修饰键等待、自窗口保护）降到可接受，再由 P2 的 UIA-first 在主流应用中消除剪贴板副作用。

### 3.3 若实现 UIA：Rust 侧路线（能力级别）

**路线 A：直接使用现有 `windows` crate（推荐优先评估）**

- 在 `Cargo.toml` 的 `windows` 特性中新增 `Win32_UI_Accessibility`、`Win32_System_Com`（保留现有 `Win32_Foundation`、`Win32_System_DataExchange`、`Win32_UI_Input_KeyboardAndMouse`）。当前依赖已是 `windows 0.101`，新增特性不会引入新的 crate 版本冲突。
- 能力步骤（不限定具体签名，以所用 `windows` 版本的文档为准）：
  - `CoInitializeEx` 初始化 COM（专用线程使用多线程公寓 `COINIT_MULTITHREADED`）；
  - `CoCreateInstance` 创建 `CUIAutomation` 的 `IUIAutomation`；
  - `GetFocusedElement` 取焦点元素；
  - `GetCurrentPatternAs` 以 TextPattern 模式 ID（`UIA_TextPatternId`）和 `IUIAutomationTextPattern` 的 IID 请求接口；不同 `windows` 版本对模式 ID 的封装类型可能不同，实现时核对；
  - `GetSelection` → `IUIAutomationTextRangeArray`（`get_Length`/`GetElement`）→ 每个 range 的 `GetText(maxLength)`；
  - 可选：`SupportedTextSelection` 判断、`IUIAutomation2` 超时设置、祖先/后代查找；
  - 线程退出时释放 COM 对象并 `CoUninitialize`。
- 风险/成本：需要自己写 COM 封装、错误码映射、线程生命周期与元素查找逻辑；但依赖最少、与现有 `windows` 版本一致、编译产物增量可控。

**路线 B：使用社区封装 crate（如 `uiautomation`）**

- crates.io 上的 `uiautomation` 是 windows UIA 的 Rust 封装（[crates.io](https://crates.io/crates/uiautomation)），可简化元素/模式/文本读取的样板代码；搜索时见到 0.24/0.25 等版本，选型时需核对最新版本、维护状态、许可证、默认特性（其特性包含 input/clipboard/control 等，注意按需裁剪）以及底层 `windows` 版本兼容性。
- 风险/成本：新增依赖与版本管理；封装层可能仍要求调用方自行处理 COM 线程模型与超时/回退；行为细节（如零宽 range、多 range、空选区）仍需按实际 crate 版本验证。若其 API/维护状态合适，可作为减少样板代码的选项；否则优先路线 A。

**线程模型与实现注意事项（两种路线都适用）**

- **不要从 egui 的 UI 线程调用 UIA**：微软文档指出，客户端若在 UI 线程上与自身 UI 交互，UIA 依赖 Windows 消息，可能冲突、很慢甚至无响应；访问整个桌面（包括自身 UI）的客户端应把 UIA 调用放在**不拥有窗口的独立线程**，并使用 COM MTA（`CoInitializeEx` + `COINIT_MULTITHREADED`）（[UIA 线程问题](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading)）。
- 当前 `start_capture` 每次热键新开线程；可以在该线程内做 `CoInitializeEx`/`CoUninitialize` 并创建本次 `IUIAutomation`，也可以引入长期存活的 UIA 工作线程（P2 实现时权衡）。关键是：**COM 接口在同一线程创建/使用/释放，不跨线程传递**；若线程已经以其他公寓模型初始化过，注意 `CoInitializeEx` 的失败/模式冲突（不要重复错误初始化）。
- 只做一次性查询即可，**不需要**注册焦点变化/结构变化事件处理器，避免事件线程与回调清理问题。
- 对 `UIA_E_ELEMENTNOTAVAILABLE`（焦点元素在方法返回前已被移除）要优雅处理，可重试一次后回退（[GetFocusedElement](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-getfocusedelement)）。
- 跨 32/64 位边界时，微软线程文档提到 64 位 COM 公寓亲和性：元素生命周期受创建它的公寓生命周期约束，跨线程封送可能失效；应妥善处理错误并回退。本工具单线程一次性查询通常问题不大，但**需实测**。
- 只读调用：不调用会改变焦点/选区的接口；若使用 `IUIAutomation2`，可考虑关闭 `AutoSetFocus`（避免控件模式调用自动把焦点设到目标元素），并实机确认取词不抢焦点、不改变选区（[IUIAutomation2](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomation2)）。
- 取词结果建议区分来源（UIA / Ctrl+C / 显式剪贴板 / 未取到）与原因（无 TextPattern / 空选区 / 权限 / 超时 / 读取失败），供 UI 提示与测试断言；这部分判定与清洗逻辑做成纯函数，便于单元测试。
- 不要改变现有 `copy_selection` 的调用方式给 UI 线程带来阻塞；UIA 与 Ctrl+C 回退都应在后台线程完成，并保留 `capture_running` 的防重入保护。

### 3.4 能力级别方案（不涉及实现细节）

| 能力级别 | 取词来源与顺序 | 无选区行为 | 剪贴板 | 管理员窗口/安全桌面 | 阶段 |
| --- | --- | --- | --- | --- | --- |
| L0（0.1 现状） | 仅 Ctrl+C | 旧剪贴板或报错 | 每次覆盖、不恢复 | 失败，原因不可辨 | 已实现（0.1；后由 A-续1/2 补剪贴板恢复与选区区分） |
| L1（P1 加固） | 仅 Ctrl+C，但语义收紧 | 不返回旧剪贴板；提示手动复制/输入 | 仍覆盖（可评估文本恢复，可选） | 失败并给出可理解提示 | 0.1.x |
| L2（P2） | UIA TextPattern → Ctrl+C（仅序列变化）→ 显式剪贴板/手动 | UIA 空选区转回退；Ctrl+C 未变化不读旧内容 | UIA 成功路径不触碰；Ctrl+C 路径仍覆盖 | 明确提示自动取词受限 | 0.2 / 下一阶段 |
| L3（P3 可选增强） | 按进程缓存 UIA 能力；提权目标识别与提示；可选剪贴板恢复；必要时 IAccessible 回退 | 同上，并细化提示 | 可选恢复（尽力而为） | 提示/可选提权方案（UIAccess 不优先） | 后续 |

**UI/UX 建议**：状态栏/提示区分「UI Automation 取词」「Ctrl+C 取词」「未检测到选区」「目标可能以管理员权限运行」「剪贴板里没有可查询的文本」；失败时保留输入框并提示可手动输入或使用「从剪贴板取词」；不要静默查询旧剪贴板内容。

### 3.5 v0.2 落地对照（目标管道 → 当前实现）

> 本节把 §3.1–§3.4 的设计与 v0.2 实际代码对齐；历史调研内容仍以 §1–§3.4 为准。实现细节与限制见 `docs/ARCHITECTURE.md` §4.5、§9.3。v0.3 未改动 UIA 取词实现，测试总数更新为 172 passed = 132 单元（Windows）+ 40 集成。

| 目标管道环节（调研） | v0.2 实际实现 | 与调研的差异 / 待办 |
| --- | --- | --- |
| 热键触发后后台取词 | 全局热键监听线程收到 `Pressed` → `copy_selection(500ms)` → `Visible(true)` + `restore_window_now()` → 发送 `Captured`（`src/app.rs:239–263`） | 取词与恢复窗口都在热键线程，避免窗口最小化时 egui 不跑 `update()` 导致卡死；窗口被恢复后由 UI 线程处理 `Captured` |
| UIA 探测焦点/选区 | `uia::selection_text()`（`src/uia.rs:198`），焦点元素 + 最多 6 层祖先，TextPattern 首个选区 range | 只取焦点控件及其祖先，不做整棵子树搜索；无 IUIAutomation2 超时设置，依赖 500ms 线程超时放弃 |
| 失败回退 Ctrl+C | `copy_selection_with` / `probe_with_budget` 失败后走 `copy_selection_via_ctrl_c`（`src/capture.rs:153、199`） | 回退仍用「序列号变化才算选区」；UIA 探测在途时跳过第二次探测避免叠加 |
| 取到文本后的清洗 | `sanitize_selection`（`uia.rs:35`）+ `decide`（`capture.rs:72`）+ 应用层 `clean_captured`（首行、200 字符） | UIA 侧额外限制 ≤2000 字符/≤2 行、拒绝非空白控制字符；应用层仍只取第一行，忽略多行选区后续行 |
| 来源与失败原因提示 | 状态栏区分「没有取到选区，已沿用剪贴板内容…」与选区成功；UIA 失败原因不细分 | `CaptureSource` 只有 Selection/Clipboard，未区分 UIA 与 Ctrl+C；无 TextPattern/权限/超时原因未上报 UI；逐进程能力缓存未做 |
| 验收矩阵 | 单元测试：`uia.rs` 10 个、`capture.rs` 13 个；lead 12:14 E2E 已通过 UIA/热键取词 + 剪贴板恢复 | 本文件 §4.4 的逐应用清单未逐项回填，仍需在真机逐项勾选 |

## 4. 落地计划与验收建议

### 4.1 优先级计划

**P1（0.1.x，不引入 UIA，仅加固 Ctrl+C 链路）**

| 项 | 目标 | 验收要点 |
| --- | --- | --- |
| P1-1 无选区语义 | 序列号未变化时不再把旧剪贴板当选中文本；保留显式「从剪贴板取词」承担「先复制再取词」 | 无选区 + 旧剪贴板非空时，热键给出「未检测到选区」类提示，**不发起查询**；「从剪贴板取词」仍可用 |
| P1-2 修饰键防护 | 注入 Ctrl+C 前等待 Ctrl/Alt 等物理键松开或增加短延时，避免变成 Ctrl+Alt+C | 触发热键后立即取词/按住修饰键不放的场景下，目标应用仍执行复制；**需实机验证** |
| P1-3 自窗口保护 | 前台为 LexiCode 时跳过自动取词并提示 | 焦点在 LexiCode 时按热键不误复制自身 UI、不读旧剪贴板 |
| P1-4 终端风险 | 评估终端/控制台无选区时 Ctrl+C 误中断；至少优化提示，必要时识别终端窗口类规避 | 在 PowerShell/Windows Terminal 运行长命令时按热键不会意外中断（或至少在文档/提示中说明限制） |
| P1-5 错误文案与超时 | 区分无选区、目标未响应、读取失败；失败路径总时长可控；不记录文本/API Key | 各失败场景提示准确；UI 线程不阻塞；日志无敏感内容 |
| P1-6（评估）剪贴板恢复 | 可选：文本剪贴板尽量保存/恢复；明确不支持非文本格式与并发覆盖 | 若实现：期间无新复制时恢复原文本；期间有新复制时不覆盖新内容；文档写明局限 |

**P2（下一阶段，UIA-first + 回退）**

| 项 | 目标 | 验收要点 |
| --- | --- | --- |
| P2-1 UIA 取词 | 新增 UIA 依赖/特性与独立 MTA 线程；`GetFocusedElement` → TextPattern → `GetSelection` → `GetText`（限长）；处理零宽/空选区/多选区/元素失效/超时 | 在 UIA 支持的应用中取到选区文本；不读取整篇文档；不修改选区/焦点 |
| P2-2 焦点元素查找 | 焦点元素无 TextPattern 时，评估沿 UIA 树查找持有选区的祖先/后代；避免越界读到其他控件内容 | 浏览器/Electron 等场景按实测结果覆盖；查不到时回退，不误取 |
| P2-3 回退与来源 | UIA 失败 → Ctrl+C（仅序列变化）→ 显式剪贴板/手动；结果带来源，状态提示可区分 | 所有回退路径可触发；失败提示明确；UIA 成功时剪贴板保持不变 |
| P2-4 管理员/安全桌面 | 失败时给可理解提示，不崩溃、不卡死；不默认提权 | 普通权限 LexiCode + 提权记事本/终端：提示手动复制；UAC/锁屏：安全失败 |
| P2-5 性能与超时 | 设置合理 provider 超时与总预算；统计延迟；首次调用不明显卡顿 | UIA 成功路径延迟满足团队目标（建议按实测设定，如 p50 ≤ 150ms、p95 ≤ 300ms，需确认）；失败回退总时长 ≤ 约 1.2s（以实测调整） |
| P2-6 测试 | 纯逻辑单测覆盖清洗、来源判定、回退决策；实机矩阵与回归记录；CI 不依赖 UIA | `cargo test` 通过；真机矩阵有记录；无回归 |

**P3（可选增强，按需）**

- 按进程缓存 UIA 能力（某进程连续失败后下次直接走 Ctrl+C，减少延迟）；需处理缓存失效与用户反馈。
- 识别前台提权进程并给出专属提示（涉及额外的 Win32 调用与特性，需评估）。
- 可选的剪贴板恢复设置；可配置热键/开机自启属于既有路线图，不阻塞本文。
- IAccessible 回退：UIA 一般可通过代理访问 MSAA 提供者（具体兼容性需实测），是否需要单独回退取决于实测中出现的传统应用缺口；如需要再评估。
- UIAccess 签名分发：对开源、免安装分发不现实，暂不纳入计划。

### 4.2 风险与缓解

| 风险 | 影响 | 缓解 | 验证 |
| --- | --- | --- | --- |
| UIA provider 卡顿/无响应 | 热键取词慢或看起来没反应 | 独立 MTA 线程；`IUIAutomation2` 超时；总预算到点回退；UI 不阻塞 | 慢应用/无响应应用实测 |
| 焦点元素不持有选区 | UIA 漏取，用户看到回退 | 祖先/后代查找；查不到就回退；不读取整篇文档 | 浏览器、VS Code、Word 实测 |
| 浏览器/Electron 版本变化 | UIA 行为随版本漂移 | 保留 Ctrl+C 回退；记录测试版本；发布前回归主流版本 | 版本矩阵 |
| 管理员窗口 | 两条路都失败，用户困惑 | 明确提示手动复制；不默认提权；文档说明 | 提权记事本/终端 |
| 热键修饰键污染 | 复制失败或触发其他快捷键 | 等待修饰键释放/短延时；实测不同按键速度 | 按住不放/快速松开 |
| 终端误中断 | 打断用户正在运行的命令 | UIA 优先；评估终端窗口类规避或提示；失败路径不静默 | PowerShell/Windows Terminal 长命令 |
| 剪贴板覆盖与隐私 | 用户不满；敏感文本进入历史/云同步 | UIA-first；P1 不读旧内容；可选恢复；提示来源 | 剪贴板管理器/历史场景 |
| COM 初始化/线程错误 | 崩溃、内存/公寓问题、偶发失败 | 专用 MTA 线程；同线程创建释放；检查初始化结果；不跨线程传接口 | 单测 + 反复热键压力测试 |
| 读取范围过大 | 延迟、隐私与模型费用 | 只取选区；`GetText` 限长；不使用 DocumentRange | 超大选区/长文档 |
| 依赖/编译变化 | 编译时间、体积、版本冲突 | 优先现有 `windows` crate 新增特性；评估封装 crate 的必要性 | 实现时由负责编译的 agent 验证 |
| 自动化测试缺口 | 回归遗漏 | 纯逻辑单测 + 真机清单 + 发布前矩阵；CI 只跑不依赖桌面的测试 | 发布检查表 |
| 多行/多选区截断 | 查询内容与用户预期不一致 | 明确取第一非空行/200 字符规则；必要时作为后续产品项调整 | 多行代码、多选区 |

### 4.3 实机测试清单

> 环境要求：真实交互式 Windows 桌面会话（非服务会话、非锁屏），Windows 10/11 目标版本；建议覆盖普通用户与管理员账户。测试时记录 Windows 版本、应用版本、LexiCode 是否提权、结果来源（UIA / Ctrl+C / 失败）、耗时、剪贴板是否被修改。

**应用矩阵**（每个应用至少覆盖「有选区 / 无选区 / 剪贴板有旧内容 / 剪贴板为空」）：

| 应用 | 版本/配置 | 重点 |
| --- | --- | --- |
| 记事本 | Win10 经典、Win11 新版 | 单词、多行、无选区 |
| Chrome 或 Edge | 138+ 与旧版本各一（如可获取） | 网页正文、输入框、地址栏、PDF 阅读器（待测） |
| Firefox | 143+（默认 UIA）与旧版本各一 | 网页正文、输入框；`accessibility.uia.enable` 开启/关闭 |
| VS Code（Electron） | 当前稳定版 | 编辑器选区、内置终端、扩展面板 |
| Word、Excel | 当前版本 | 正文、表格、单元格、公式栏、多选区 |
| Windows Terminal | 当前稳定版 | 有选区/无选区、长命令运行中按热键 |
| cmd / PowerShell（conhost） | 系统自带 | 同上；QuickEdit 选区 |
| 自绘 UI | 一个游戏或 Canvas 应用、一个 Java/Qt 应用 | 是否回退、是否可复制、是否崩溃 |
| 管理员窗口 | 以管理员身份运行的记事本/终端 | 普通权限 LexiCode 下提示是否合理；可选对比提权 LexiCode |
| UAC 提示 / 锁屏 | 触发 UAC 或 Win+L | 安全失败、无崩溃、无挂起 |
| LexiCode 自身 | 焦点在输入框/列表 | 跳过自动取词、不误复制 |

**场景用例**：

| 编号 | 操作 | 预期（P1 后） | 预期（P2 后） |
| --- | --- | --- | --- |
| T1 | 在文本编辑器中选中英文单词，按热键 | 取到该单词并查询 | 支持 UIA 时走 UIA，剪贴板不变；否则回退 Ctrl+C |
| T2 | 选中 `snake_case` / `camelCase` 标识符 | 清洗后查询完整标识符 | 同上 |
| T3 | 选中多行代码后按热键 | 取第一非空行（≤200 字符）并查询，文档说明该行为 | 同上（UIA 多 range/多行按约定处理） |
| T4 | 无选区，剪贴板里有旧文本，按热键 | 提示未检测到选区，**不查询旧内容** | 同左（UIA 空选区 → Ctrl+C 序列未变 → 提示） |
| T5 | 无选区，剪贴板为空/仅图片，按热键 | 提示未取到文本；不崩溃 | 同左 |
| T6 | 在终端无选区、命令运行中按热键 | 不误中断命令（或明确提示/规避；需实测确认） | UIA 可用时优先；否则仍要求不误中断 |
| T7 | 在终端选中文本后按热键 | 取到选中文本 | 同左（UIA 或 Ctrl+C） |
| T8 | 触发热键后暂时不松开 Ctrl/Alt | 仍复制正确文本（或至少不触发错误快捷键） | 同左 |
| T9 | 焦点在 LexiCode 自身，按热键 | 跳过并提示 | 同左 |
| T10 | 快速连续按热键 | 防重入，不并发写剪贴板；结果稳定 | 同左；UIA 调用串行 |
| T11 | 目标窗口为管理员身份运行 | 提示自动取词受限/手动复制；不崩溃 | 同左 |
| T12 | 触发 UAC 提示或锁屏后按热键 | 安全失败，无崩溃/挂起 | 同左 |
| T13 | 剪贴板管理器/云剪贴板同时运行 | 不把无关内容当选区；不异常 | 同左；UIA 路径不受影响 |
| T14 | 选中中文、Emoji、超长文本 | 清洗/截断符合规则，无乱码/崩溃 | 同左；UIA 读取编码正确 |
| T15 | 在慢/无响应应用中按热键 | 失败提示在预算内出现，UI 不卡死 | 同左；UIA 超时后回退或提示 |
| T16 | 首次启动后第一次取词、随后重复取词 | 首次可能较慢但可接受 | 同左；记录 UIA 首次/后续延迟 |

### 4.4 验收建议

- **功能验收**：
  - 热键与「从剪贴板取词」两条入口均可用；无选区时不再静默查询旧剪贴板内容；失败提示能指导用户下一步操作。
  - UIA 成功时不修改剪贴板、不改变焦点/选区、不读取整篇文档；UIA 失败时回退链路可观测（来源/原因）。
  - 管理员窗口、安全桌面、LexiCode 自身前台等边界不崩溃、不挂起，并给出合理提示。
- **兼容性验收**：以上 2.3 矩阵与 4.3 用例均有实测记录；建议至少让记事本、Chrome/Edge、VS Code、Word、Windows Terminal 五类中的多数（如 4/5，以团队确认为准）在目标版本上 UIA 能取到选区文本；不满足的应用必须能稳定回退到 Ctrl+C 或提示手动。
- **性能验收**：记录 p50/p95；建议目标（需团队确认）为 UIA 成功路径 p50 ≤ 150ms、p95 ≤ 300ms；UIA 失败后回退总耗时不超过约 1.2 秒；热键到 UI 状态更新的过程中 egui 界面保持可交互。以测试机实测基线调整数值。
- **质量验收**：清洗、来源判定、回退决策等纯逻辑有单元测试（`cargo test` 由负责编译的 agent 执行）；真机矩阵作为发布前检查项；日志/错误信息不包含选区文本与 API Key；README 中的取词说明更新（由负责文档/代码的 agent 协同，B8 不直接改 README）。
- **非目标**：本轮不要求默认提权、不要求 UIAccess 签名、不要求覆盖游戏反作弊等忽略合成输入的场景；这些在文档/提示中说明即可。

### 4.5 开放问题

- 项目正式支持的 Windows 最低版本（影响 UIA/`IUIAutomation2` 的可用性与测试范围；当前按 Windows 10/11 评估）。
- 是否保留「先复制、再按热键」作为热键的隐式行为，还是只通过「从剪贴板取词」显式触发。
- 多行选区/多选区的产品语义：取第一行、拼接多行，还是提示用户只选一个词。
- 是否愿意为剪贴板恢复付出实现复杂度；非文本格式如何取舍。
- 是否需要支持管理员窗口（决定是否评估提权或 UIAccess）。
- 路线 A（直接 `windows`）与路线 B（`uiautomation` 封装）的最终选型；需结合实际 API 稳定性、维护状态与许可证。
- 终端无误中断是否列为 P1 硬性验收项，以及可接受的规避方式（识别终端窗口类 vs 仅提示）。
- 性能目标数值与测试机器基线。

## 5. 参考资料

> 检索/访问日期：2026-12-19。以下链接均为公开资料；标「摘要/公告」的条目未直接抓取全文，结论以原文与目标机器实测为准。本文只引用核实过的 API 名称；文中标「需实机验证」的结论未在本机实测。

**Microsoft Learn（UIA 与输入/权限）**

1. [SendInput function (winuser.h)](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) —— UIPI 限制、键盘状态、返回值说明。
2. [Understanding Threading Issues (UI Automation)](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading) —— 独立线程与 MTA、事件处理器、32/64 位公寓说明。
3. [UI Automation Support for Textual Content](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-about-text-and-textrange-patterns) —— TextPattern/TextRange 的职责、必支持控件类型、性能建议。
4. [IUIAutomation interface](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomation) —— 创建 `CUIAutomation` → `IUIAutomation` 的说明。
5. [IUIAutomation2 interface](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomation2) —— `ConnectionTimeout`/`TransactionTimeout`/`AutoSetFocus`。
6. [IUIAutomation::GetFocusedElement](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-getfocusedelement) —— 焦点元素与 `UIA_E_ELEMENTNOTAVAILABLE`。
7. [IUIAutomationElement::GetCurrentPatternAs](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getcurrentpatternas) —— 按模式 ID + IID 取控件模式接口。
8. [IUIAutomationTextPattern interface](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomationtextpattern) —— `GetSelection`、`SupportedTextSelection`、`DocumentRange` 等。
9. [IUIAutomationTextPattern::GetSelection](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextpattern-getselection) —— 多选区、退化 range、NULL 的语义。
10. [IUIAutomationTextRange::GetText](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextrange-gettext) —— `maxLength` 与截断说明。
11. [IUIAutomationTextRangeArray interface](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomationtextrangearray) —— `get_Length`、`GetElement`。
12. [SupportedTextSelection enumeration](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-supportedtextselection) —— None/Single/Multiple。
13. [Security Considerations for Assistive Technologies](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview) —— 完整性级别、UIAccess 要求与限制。
14. [UAC 策略：UIAccess 与 UIPI（归档文档）](<https://learn.microsoft.com/zh-cn/previous-versions/mt634230(v=vs.85)>) —— UIPI 与 UIA 的关系、UIAccess 绕过条件。
15. [UI automation UIPI issues（Power Automate 排错）](https://learn.microsoft.com/en-us/troubleshoot/power-platform/power-automate/desktop-flows/ui-automation/uipi-issues) —— 锁定桌面、UAC 对话框、提权目标等常见失败场景。

**浏览器/终端/应用生态**

16. [Native UI Automation for Windows in Chromium](https://developer.chrome.com/blog/windows-uia-support-update) —— Chrome for Developers 博客（2025-08-14）：自 Chrome 138 起 Chromium 系浏览器在 Windows 默认启用原生 UIA（据检索摘要，原文未直接抓取；**需实机验证**）。
17. [Intent to ship: Windows UI Automation（Mozilla dev-platform，2025-08-25）](https://groups.google.com/a/mozilla.org/g/dev-platform/c/qljNUMTNtyA) —— 计划自 Firefox 143 起默认启用 Windows UIA；偏好 `accessibility.uia.enable` 0/1/2（2 = 检测到不兼容客户端时例外）。
18. [Firefox Bug 2050627](https://bugzilla.mozilla.org/show_bug.cgi?id=2050627) —— 记录 UIA 默认启用（`accessibility.uia.enable=2`）的相关讨论（2026-06）。
19. [Windows Terminal Discussion #14664](https://github.com/microsoft/terminal/discussions/14664) —— 关于 `IUIAutomationTextPattern2` 与 `GetSelection` 零宽光标范围的社区讨论（2023-01）。
20. [selection-hook: Windows Platform Details](https://github.com/0xfullex/selection-hook/blob/768544dad803fbecf93b04f56ea9f763e0c47649/docs/WINDOWS.md) —— 社区取词实现的分层回退（UIA → IAccessible）与「焦点元素不持有选区时检查祖先」经验；仅作参考，非官方结论。

**Rust 侧资料**

21. [windows crate 0.101.0（docs.rs）](https://docs.rs/windows/0.101.0/windows/) —— 现有依赖版本；UIA 类型需启用 `Win32_UI_Accessibility` 等特性（该版本模块文档按特性生成）。
22. [uiautomation crate（crates.io）](https://crates.io/crates/uiautomation) —— 社区 UIA 封装 crate；选型时核对最新版本、维护状态、许可证与默认特性。

**未核实/未采用说明**

- 各应用（记事本、Office、VS Code、终端、自绘 UI）在当前项目目标机器上的 UIA 实际表现未实测，均在正文标注「需实机验证」。
- Chrome 博客与 Firefox 公告的版本结论来自公开检索/公告；企业策略、flags、版本差异未逐一验证。
- 未在正文引用未核实来源的 API 名称；正文出现的 UIA/SendInput 接口均来自上述 Microsoft Learn 页面。
