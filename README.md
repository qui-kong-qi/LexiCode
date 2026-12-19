# LexiCode

> Windows 桌面 AI 编程词典：选中一个词，按 `Ctrl+Alt+D`，先拆词根，再让大模型用程序员视角讲清楚。

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-10%2F11-0078D6)

LexiCode 是一个在本地运行的 Windows 桌面词典 + 编程术语解释器，使用 Rust 与 eframe/egui 编写。它面向读代码、看文档时遇到的英文单词和代码标识符：先在本地把 `getUserById` 拆成 `get / User / By / Id`，再把词条和拆分提示一起交给大模型，用简体中文按固定结构解释它的词义、词根、编程语境、使用场景与易混示例。

> **项目状态（0.1.0，开发中）**
>
> - 已完成：`cargo check`、`cargo test`（68 passed：34 单元 + 34 集成）、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build` 与 `cargo build --release --locked`；release 可执行文件已启动验证（进程存活、窗口标题 `LexiCode`）。上述结果来自 2026-12-19 的本地开发记录（集成：term 10 / wordbook 12 / settings 6 / regression 6）。
> - 真机冒烟测试（A3）已通过：查词、生词本、朗读与停止朗读、`Ctrl+Alt+D` 热键取词（含窗口最小化后恢复）、设置保存与连接测试、CSV/Anki 往返均有本机验证记录；CI 与 Release 工作流已添加但尚未在 GitHub runner 实跑，v0.1.0 尚无已发布的预编译包或安装包。
> - 代码仓库：<https://github.com/qui-kong-qi/LexiCode>（2026-12-19 首次推送）；本文档按当前 `src/` 源码整理，最新行为以代码与实测为准。<!-- 状态更新于 2026-12-19 23:04；CI/Release 在 runner 实跑与 v0.2 功能完成后继续同步 -->

## 目录

- [为什么不用普通翻译插件或聊天框](#为什么不用普通翻译插件或聊天框)
- [功能](#功能)
- [截图](#截图)
- [快速开始](#快速开始)
- [配置](#配置)
- [数据位置](#数据位置)
- [使用说明](#使用说明)
- [导入导出格式](#导入导出格式)
- [已知限制与后续方向](#已知限制与后续方向)
- [开发](#开发)
- [贡献](#贡献)
- [License](#license)

## 为什么不用普通翻译插件或聊天框

普通翻译插件和词典以整词、整句翻译为目标，面对 `getUserById` 这类代码标识符时，通常不会按命名规则主动拆词根，也不解释它在代码里的角色；大模型聊天框虽然能讲清楚，但每次都要切窗口、选中复制、粘贴、再写一句"解释一下"，输出格式也不固定。

LexiCode 把"取词 + 词根拆分 + 固定提示词 + 结构化输出 + 生词本"固化成一个桌面工具：

- **编程语境下的词根拆分**：本地先按 camelCase、snake_case、kebab-case 与缩写边界拆出词根（`getUserById` → `get / User / By / Id`），界面直接展示拆分结果，并把拆分推测作为提示的一部分发给模型，由模型逐段解释词根含义和它在工程里的作用。
- **固定输出结构**：系统提示词要求模型用简体中文按 `一句话`、`词义`、`拆分`、`编程语境`、`作用与场景`、`易混与示例` 六节输出，信息密度要求在 200–400 字。
- **随手取词**：在任意应用选中文本后按 `Ctrl+Alt+D`，程序模拟 `Ctrl+C` 取词并查询；也可以手动复制后用「从剪贴板取词」。
- **本地沉淀**：解释可存入本地 SQLite 生词本，支持 CSV / Anki 导入导出与 Windows TTS 朗读。

它不面向整段文本翻译，也不能替代聊天式问答；目标是把"读代码时遇到的词和标识符"这一件事做顺手。

## 功能

- **标识符拆分**（`src/term.rs`）：按非字母数字分隔符、camelCase 边界与连续大写缩写边界拆分，例如：
  - `getUserById` → `get` / `User` / `By` / `Id`
  - `XMLHttpRequest` → `XML` / `Http` / `Request`
  - `HTTPServer` → `HTTP` / `Server`
  - `snake_case_name` → `snake` / `case` / `name`
  - `kebab-case-name` → `kebab` / `case` / `name`
  - 输入框下方会显示拆分结果；查询时拆分会作为「标识符拆分推测」发给模型。
- **LLM 解释**（`src/llm.rs`）：调用任意 OpenAI 兼容的 `/chat/completions` 接口，默认 DeepSeek。请求**非流式**（`stream: false`），一次性返回；输出要求为固定 Markdown 结构：`一句话`、`词义`、`拆分`、`编程语境`、`作用与场景`、`易混与示例`。词条可以是英文单词、短语、代码标识符或中文（提示词要求输入中文时给出对应英文表达与用法）；词条长度上限 200 字符。若返回内容非空但 `finish_reason` 为 `length`（达到 `max_tokens` 上限），会保留已生成内容并在解释末尾追加一条 ⚠️ 截断提醒。
- **深度思考（可选，默认关闭）**：可让 DeepSeek 官方接口开启 `thinking` 模式；**仅官方接口**会收到 `thinking` 字段，其它 OpenAI 兼容端点完全不带；兼容网关若因 `thinking` 报 400/422，会自动去掉该字段重试一次。查词建议保持关闭，详见「[深度思考（thinking）](#深度思考thinking)」。
- **SQLite 生词本**（`src/wordbook.rs`）：本地保存词条、解释、创建/更新时间；同词条（大小写不敏感）再次保存会更新解释；按最近更新时间倒序展示。
- **CSV / Anki 导入导出**：CSV 导出带表头 `term,explanation,created_at,updated_at`；Anki 文本为制表符分隔的纯文本，可直接用于 Anki 的 "Notes in Plain Text" 导入。导入时相同词条更新解释，不重复新增。导入兼容本程序导出的 CSV（自动识别时间列，不会把时间戳并入解释）与简单的两列清单；Anki 导入只跳过已知元信息行，`#define`、`#include` 等 `#` 开头的词条会保留。
- **Windows TTS 朗读**（`src/tts.rs`）：通过 PowerShell 调用系统自带的 `System.Speech`（SAPI）朗读，无需额外语音 SDK；启动 PowerShell 时使用 `CREATE_NO_WINDOW`，不会闪出控制台窗口。朗读的是**当前词条**，标识符按拆分后的单词读出（`getUserById` → `get User By Id`）；不含中文的文本会优先尝试 `en-US` 语音。开始新朗读会打断上一次；程序退出时会终止仍在朗读的子进程。
- **全局热键 `Ctrl+Alt+D` 取词**（`src/capture.rs`）：在任意应用选中文本后按热键，程序先等待修饰键（Ctrl/Alt/Shift/Win）全部松开（最多 800 毫秒），再模拟 `Ctrl+C` 并等待剪贴板更新后读取文本；只取第一行非空文本，最多 200 字符。取词在热键监听线程内完成，随后把 LexiCode 窗口恢复显示并聚焦到前台（在模拟 `Ctrl+C` 发出之后执行，避免抢走当前应用的焦点；这是唯一的窗口恢复调用点）；Windows 上通过 Win32 API（`FindWindowW` + `ShowWindow` + `SetForegroundWindow`）恢复已最小化的窗口，非 Windows 不自动恢复窗口（需手动切回）。
- **从剪贴板取词**：不发送按键，直接读取当前剪贴板文本（第一行非空内容）并查询。
- **设置**：API Key、Base URL、模型名、`max_tokens`、`temperature`、自动加入生词本、思考模式（默认关闭）；支持保存并测试连接；API Key 默认以密码框显示，可勾选"显示"。
- **其他**：复制解释（Markdown 原文）到剪贴板；生词本按词条搜索；同时只处理一个查词请求。

## 截图

<!-- screenshot -->

## 快速开始

### 环境要求

- Windows 10 / 11（x64；本项目面向 Windows，其他平台未适配、未验证）
- Rust stable + MSVC 工具链（`x86_64-pc-windows-msvc`）及 Visual Studio C++ Build Tools
  - 如尚未安装：通过 [rustup](https://rustup.rs/) 安装，host 选择 MSVC 即可。
- 一个可用的 OpenAI 兼容接口 API Key（默认 DeepSeek）
  - 运行时不依赖外部 SQLite（`rusqlite` 使用 bundled SQLite）、Node.js 或 Python；TTS 使用 Windows 自带 PowerShell。

### 从源码运行

```powershell
# 在仓库根目录
cargo run --release
```

- `--release` 构建会隐藏控制台窗口（`src/main.rs` 中的 `windows_subsystem` 属性）；`cargo run`（debug）会显示控制台，便于查看启动错误。
- 首次运行需要下载并编译依赖，耗时取决于网络与机器。
- 也可以 `cargo build --release` 后直接运行 `target/release/lexicode.exe`（release 可执行文件已启动验证过；0.1.0 尚未发布预编译的 GitHub Release 包；Release 工作流已配置，见「持续集成与发布」）。

### 第一次使用

1. 打开程序，切到顶部「设置」页。
2. 填入 API Key（默认 Base URL 为 `https://api.deepseek.com`，默认模型为 `deepseek-flash`）。
3. 点击「保存并测试连接」。程序会发送一个 1 token 的最小请求验证 Key / Base URL / 模型；状态栏显示"连接成功：API Key、Base URL 与模型都可用"即配置正确。
4. 切回「查词」页，输入 `getUserById` 回车，或在任意应用选中文本后按 `Ctrl+Alt+D`。

## 配置

### 配置文件

设置保存在：

```text
%APPDATA%\LexiCode\settings.json
```

- `%APPDATA%` 指向当前用户的 Roaming 应用数据目录；在资源管理器地址栏输入 `%APPDATA%\LexiCode` 可直接打开该目录，PowerShell 中写作 `$env:APPDATA\LexiCode`。
- 如果环境变量 `APPDATA` 不存在，程序会依次回退到 `%USERPROFILE%\.lexicode`、`$HOME/.lexicode` 或当前目录下的 `.lexicode`（源码 `settings::app_data_dir()`）。
- 文件不存在或不是合法 JSON 时，程序按默认值启动；缺少的字段按默认值补齐，未知字段会被忽略；手动把 `base_url` 或 `model` 写成空字符串/空白时，启动加载会自动回填默认值；下次在设置页保存时会覆盖写回。
- 手动编辑该文件后需重启程序生效；运行中在设置页点保存会用界面里的值覆盖文件。

### 字段说明

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `api_key` | string | `""` | API Key。请求时作为 `Authorization: Bearer <api_key>` 发送；保存时会去掉首尾空白。 |
| `base_url` | string | `https://api.deepseek.com` | OpenAI 兼容接口的根地址；末尾带不带 `/chat/completions` 均可，见下方说明。启动加载与保存时若为空或空白都会回填默认值。 |
| `model` | string | `deepseek-flash` | 模型名。默认值来自 `src/settings.rs`；**以实际账号可用的模型名为准**，不可用时请在设置页改成服务商提供的模型名。启动加载与保存时若为空或空白都会回填默认值。 |
| `max_tokens` | number | `1200` | 解释的最大输出 token 数；设置页滑块范围 200–4000。若输出因达到上限被截断（`finish_reason` 为 `length`），解释末尾会追加 ⚠️ 提醒，调大该值后点「重新解释」即可。 |
| `temperature` | number | `0.2` | 采样温度；设置页滑块范围 0.0–1.5。 |
| `auto_save` | boolean | `false` | 为 `true` 时，每次解释成功都会自动写入生词本（同词条更新解释）。 |
| `thinking` | boolean | `false` | 是否开启深度思考（默认关闭）。**仅当 Base URL 指向 DeepSeek 官方接口时才发送** `thinking` 字段：开启发送 `{"type": "enabled"}`，关闭发送 `{"type": "disabled"}`；其它 OpenAI 兼容端点完全不带该字段。若接口返回 400/422 且错误提到 `thinking`，会自动去掉该字段重试一次。查词建议保持关闭，详见「[深度思考（thinking）](#深度思考thinking)」。 |

示例（`api_key` 为占位符，请勿提交真实 Key）：

```json
{
  "api_key": "sk-your-api-key-here",
  "base_url": "https://api.deepseek.com",
  "model": "deepseek-flash",
  "max_tokens": 1200,
  "temperature": 0.2,
  "auto_save": false,
  "thinking": false
}
```

### Base URL 的写法

请求前程序会去掉 `base_url` 首尾空白与末尾的 `/`，然后：

- 如果已经以 `/chat/completions` 结尾，直接使用；
- 否则在末尾补上 `/chat/completions`。

| `base_url` | 实际请求地址 |
| --- | --- |
| `https://api.deepseek.com` | `https://api.deepseek.com/chat/completions` |
| `https://api.deepseek.com/chat/completions` | `https://api.deepseek.com/chat/completions` |
| `https://api.deepseek.com/v1` | `https://api.deepseek.com/v1/chat/completions` |
| `https://api.deepseek.com/v1/` | `https://api.deepseek.com/v1/chat/completions` |

### 环境变量兜底

- 如果 `settings.json` 里的 `api_key` 为空或只有空白，程序启动时会读取环境变量 `DEEPSEEK_API_KEY`；该变量非空时作为 API Key 使用。
- **只有配置文件里的 `api_key` 为空时才会读取环境变量**；配置文件里已经写了 Key 时环境变量不生效。
- 注意：被环境变量兜底读入的 Key 会出现在设置页的 API Key 输入框里；此时如果点击「保存设置」或「保存并测试连接」，该 Key 会被写入 `settings.json`。如果不希望落盘，请不要在设置页点保存，或之后清空文件中的 `api_key`。
- PowerShell 临时设置示例（仅当前会话有效）：

```powershell
$env:DEEPSEEK_API_KEY = "sk-your-api-key-here"
cargo run --release
```

### 请求细节

- `POST <endpoint>`，请求头 `Authorization: Bearer <api_key>`、`Content-Type: application/json`。
- 请求体包含 `model`、`messages`、`temperature`、`max_tokens`、`stream: false`；`messages` 由固定系统提示词和用户词条组成（标识符会附带拆分推测）。当 Base URL 指向 DeepSeek 官方接口时，请求体还会额外包含 `thinking` 字段（见「[深度思考（thinking）](#深度思考thinking)」）；其它兼容端点不带该字段。
- 超时：连接超时 15 秒，总超时 120 秒。「保存并测试连接」使用 `max_tokens: 1`、消息内容为 `ping` 的最小请求，同样按当前配置构造请求体（官方接口会带 `thinking`）。
- 接口返回非 2xx 时，状态栏显示 `接口返回 <状态码>：<错误信息>`；错误信息会尝试解析常见 JSON 错误字段，取前 300 字符。
- 接口返回成功、内容非空且 `finish_reason` 为 `length` 时，已生成的内容照常显示，末尾追加提示：「⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。」若内容为空，则显示错误「模型没有返回解释（finish_reason = …），可以尝试调大 max_tokens」。
- API Key 以明文保存在本机 `settings.json`，只会作为 Bearer Token 发送到你在设置里配置的 Base URL；请勿分享 `settings.json`。

### 深度思考（thinking）

- `thinking` 是 DeepSeek 官方接口的扩展字段，**默认关闭**（`false`）。设置页对应「思考模式」一行：复选框「开启深度思考」，旁边的灰色提示为「仅对 DeepSeek 官方接口生效；查词建议保持关闭」。
- **仅对 DeepSeek 官方接口发送**：程序先把 `base_url` 去掉首尾空白并转为小写；当它包含 `://api.deepseek.com` 或以 `api.deepseek.com` 开头时，请求体才会带 `thinking` 字段——开启时发送 `"thinking": {"type": "enabled"}`，关闭时发送 `"thinking": {"type": "disabled"}`。其它 OpenAI 兼容端点完全不会收到该字段（即使勾选了「开启深度思考」也不生效）。
- 「保存并测试连接」的最小请求同样经过 `build_payload`：对官方接口会按当前开关带上 `thinking`（`max_tokens: 1`）。
- **兼容兜底**：如果接口返回 400 或 422，且响应体（按小写比较）包含 `thinking`、并且本次请求带了该字段，程序会自动去掉 `thinking` 再重试一次（仅官方接口会触发此重试）；重试仍失败则照常显示接口错误。
- 建议：日常查词保持关闭。官方接口开启深度思考后会明显变慢、消耗更多 token，且本程序请求为非流式，需要等完整响应返回后才显示结果。

## 数据位置

- 生词本数据库：`%APPDATA%\LexiCode\wordbook.db`（SQLite）。
  - 与配置文件使用同一目录（`%APPDATA%` 不可用时同样回退到 `.lexicode`）。
  - 表结构：`words(id, term, explanation, created_at, updated_at)`；`term` 唯一且大小写不敏感（`UNIQUE COLLATE NOCASE`，按 SQLite 规则主要覆盖 ASCII 大小写）。
  - `created_at` / `updated_at` 使用本机时间，格式 `YYYY-MM-DD HH:MM:SS`。
  - 若数据库无法打开，本次会话会退回内存临时库并在状态栏提示，关闭后数据不保留。
- 备份/迁移：退出程序后复制 `wordbook.db` 即可；也可以在生词本页导出 CSV 或 Anki 文本。
- 仓库中不应出现 `settings.json`、`wordbook.db` 或任何 API Key。

## 使用说明

### 全局热键取词（`Ctrl+Alt+D`）

1. 在任意应用（编辑器、浏览器、终端、Office 等）中选中一个词或代码标识符；
2. 按 `Ctrl+Alt+D`；
3. LexiCode 模拟一次 `Ctrl+C`，等待剪贴板更新后读取文本；
4. 取第一行非空文本，去掉首尾空白与常见标点，超过 200 字符会截断到 200 字符；
5. 取词完成后，程序自动把 LexiCode 窗口从最小化/后台恢复、显示并聚焦到前台（在 `Ctrl+C` 发送完之后才执行，避免抢走当前应用的焦点）；
6. 在「查词」页查询：若生词本里已有该词条且解释非空，直接显示生词本内容；否则请求模型解释；结果显示在「查词」页。

注意：

- 取词依赖模拟 `Ctrl+C`，**会覆盖系统剪贴板，且不会恢复原来的剪贴板内容**。
- 如果当前应用没有选中文本，或应用未在 500 毫秒内响应 `Ctrl+C`，程序会读取剪贴板里原来的内容并尝试查询（源码中的设计是"先复制再按热键"也能用）；如果剪贴板为空则提示"没有取到文本"。
- 取词完成后程序会自动把 LexiCode 窗口拉到前台并聚焦；若窗口被其他程序遮挡或系统限制前台切换，可手动切回窗口查看。
- 如果启动时 `Ctrl+Alt+D` 已被其他程序占用，或全局热键管理器初始化失败，程序仍会正常打开窗口，并在状态栏提示「全局热键 Ctrl+Alt+D 注册失败…」；此时仍可手动复制后用「从剪贴板取词」查询，或关闭占用热键的程序后重启 LexiCode。
- 热键固定为 `Ctrl+Alt+D`，暂时不可配置。

### 查词页

- **输入框**：输入单词、短语或代码标识符，回车或点「解释」开始查询；输入框下方会显示标识符拆分结果（拆出多个词时显示为标签）。词条最长 200 字符。
- **生词本缓存**：非强制查询时，如果生词本里已有该词条且解释不为空，会直接显示生词本里的解释，不请求模型（状态栏提示"已从生词本读取"）。
- **切换词条与迟到结果**：请求进行中如果把输入框改成别的词条或发起了新的查询，旧请求返回后会按当前输入丢弃，不会覆盖当前显示。
- **查询按钮**：显示「解释」；查询进行中变为「查询中…」并禁用，底部显示"模型思考中…"。同一时间只处理一个查询，查询进行中再次发起会提示"上一个查询还没结束，请稍候…"。
- **结果区按钮**：
  - **朗读**：有结果时可用。用 Windows TTS 朗读当前词条（标识符按拆分后的单词读出，如 `get User By Id`），**不是朗读整段解释**；开始新的朗读会打断上一次朗读。
  - **加入生词本**：有结果且尚未加入时可用；将当前词条与解释写入生词本。已在生词本时显示"已在生词本"。
  - **重新解释**：跳过生词本缓存，对当前显示结果对应的词条重新请求模型（不是输入框里尚未提交的新文本）。重新解释后若未开启「自动加入生词本」，生词本里已有的旧解释不会自动被覆盖，需要再点一次「加入生词本」。
  - **复制解释**：把模型返回的 Markdown 原文复制到剪贴板。
  - **从剪贴板取词**：读取当前剪贴板第一行非空文本（同样去首尾标点、最多 200 字符）并查询。
- **输出截断提醒**：若模型输出达到 `max_tokens` 上限，已生成的内容照常显示，末尾追加一条 ⚠️ 提示，建议调大 `max_tokens` 后点「重新解释」。
- **空状态**：未查询时显示使用提示；查询失败时状态栏显示错误原因（如未配置 Key、连接失败、接口返回错误等）。
- **状态栏**：底部显示最近一次状态/错误，以及当前热键 `Ctrl+Alt+D`。
- **结果渲染**：支持 Markdown 的一级至三级标题（`#`、`##`、`###`）、无序列表（`-`、`*`、`•`）以及行内 `**粗体**` 和 `` `行内代码` ``；不支持代码块、表格、链接、有序列表等，会按纯文本显示。

### 生词本页

- **搜索**：按词条子串筛选（大小写不敏感，只匹配词条，不搜索解释内容）；右侧显示总条数。
- **每条记录**：显示词条、最近更新时间、解释预览（去掉 Markdown 标题符号后截取约 90 字）；操作按钮：
  - **查看**：切到「查词」页并显示该词条的解释（标记为已在生词本）。
  - **朗读**：朗读该词条（按拆分后的读法）。
  - **删除**：立即从数据库删除（没有二次确认）。
- **导入/导出**：通过文件选择对话框操作，格式见下一节。导入时相同词条（大小写不敏感）会更新解释，不会新增重复项。
  - 导入 CSV：筛选 `csv`、`txt` 文件。
  - 导入 Anki：筛选 `txt`、`tsv` 文件。
  - 导出 CSV：默认文件名 `lexicode-wordbook.csv`。
  - 导出 Anki：默认文件名 `lexicode-anki.txt`。

### 设置页

- **API Key**：密码框显示，勾选「显示」可查看明文。
- **Base URL** 与 **模型**：留空保存时分别回填默认值 `https://api.deepseek.com` 和 `deepseek-flash`；若在 `settings.json` 里被手动改成空/空白，启动时也会回填默认值。
- **max_tokens**（200–4000，默认 1200）与 **temperature**（0.0–1.5，默认 0.2）。
- **自动加入生词本**：解释成功后自动保存（默认关闭）。
- **思考模式**：复选框「开启深度思考」（默认关闭），灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」；对非官方端点不生效，详见「[深度思考（thinking）](#深度思考thinking)」。
- **保存设置**：把当前表单写入 `settings.json`。
- **恢复默认**：把表单恢复为默认值，但**不会自动保存**，需要再点「保存设置」。
- **保存并测试连接**：先保存，再发送一个最小请求测试 Key / Base URL / 模型是否可用；测试中按钮显示"测试中…"并禁用。成功时状态栏显示"连接成功：API Key、Base URL 与模型都可用"。
- 页面下方显示当前热键以及设置文件、生词本的实际路径，并提示 API Key 只保存在本机 `settings.json`。

## 导入导出格式

### CSV

文件为 UTF-8 编码，带表头：

```csv
term,explanation,created_at,updated_at
getUserById,获取指定 id 的用户,2026-12-19 12:00:00,2026-12-19 12:00:00
```

- 导出按最近更新时间倒序写入；解释里的换行由 CSV 规则自动加引号。
- 导入：
  - 第一列作为词条。
  - **本程序导出的 4 列格式**（至少 4 列，且第 3、4 列都是 `YYYY-MM-DD HH:MM:SS` 时间戳）：只取第 2 列作为解释，`created_at` / `updated_at` 时间列不会并入解释，导出后再导入不会追加时间戳。时间列只用于识别格式，不会写回数据库：已存在的词条保留原 `created_at`、`updated_at` 刷新为导入时刻，新词条按导入时刻记录。
  - 其它格式：第一列之外的所有非空列按换行合并为解释；也兼容简单的 `word,meaning` 两列清单。
  - 空行与首列为空的行跳过。
  - 表头只在**第一行**识别：第一行首列为 `term` / `word` / `单词` / `词条`（英文不区分大小写）时跳过；后续数据行即使词条恰好是 `word` 或 `term` 也按普通词条导入。

### Anki 文本

- 导出为 Anki 的 "Notes in Plain Text" 风格：制表符分隔，带三行以 `#` 开头的头部：

```text
#separator:tab
#html:true
#columns:Word<TAB>Explanation
serde<TAB>序列化库<br>带换行
```

> 上面示例中的 `<TAB>` 表示一个制表符（Tab）；实际文件里是真实的制表符。

- 导出时解释中的制表符替换为空格，换行替换为 `<br>`；词条作为第一列，解释作为第二列。
- 在 Anki 中作为纯文本笔记（Notes in Plain Text）导入即可，文件头部已声明 `separator:tab`、`html:true` 与列名。
- 导入：
  - 跳过空行，以及以 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 开头的元信息行（忽略前导空白与英文大小写）；
  - 其它以 `#` 开头的行按普通词条导入，`#define`、`#include` 这类 C/C++ 词条不会丢失；
  - 每行按第一个制表符拆成"词条"和"解释"；没有制表符的行只有词条，解释为空；
  - 解释中的 `<br>`、`<br/>`、`<br />` 会被还原为换行（小写形式）。

## 已知限制与后续方向

### 已知限制

- **取词方式**：依赖模拟 `Ctrl+C` + 剪贴板，**会覆盖系统剪贴板，且不会恢复原剪贴板内容**；没有实现 Windows UI Automation 取词。按热键后需先松开 Ctrl/Alt 等修饰键（程序最多等 800 毫秒），再发送 `Ctrl+C`；如果应用响应 `Ctrl+C` 较慢、没有选中文本或剪贴板本身非空，可能读到剪贴板原有内容（剪贴板为空且无选区时会提示「没有取到文本」）。极少数不接受 `Ctrl+C` 的应用/终端可能取不到词，可手动复制后用「从剪贴板取词」。UI Automation 取词目前只在后续规划中，尚未实现。
- **词条清理**：输入与取词都会去掉词条首尾的空白与常见标点（引号、反引号、`()`、`[]`、`{}`、`<`、`>`、逗号、句号、分号、冒号、问号、叹号及对应全角标点等），例如 `Vec<T>` 会变成 `Vec<T`（结尾的 `>` 被去掉）；目前不保留首尾尖括号。
- **热键**：固定 `Ctrl+Alt+D`，不可配置；被其他程序占用或热键管理器初始化失败时该功能不可用，但程序仍会正常启动并在状态栏提示。
- **窗口行为**：热键取词在监听线程内先完成取词再恢复窗口（在模拟 `Ctrl+C` 之后执行，窗口最小化时也能恢复，且只恢复这一次）；Windows 上用 Win32 原生 API 恢复最小化窗口并置前，但按标题 `LexiCode` 查找主窗口且受系统前台锁定策略影响，多实例、窗口标题变化或其它程序全屏/占用前台时可能恢复失败或抢不到焦点；通过输入框、剪贴板取词或生词本操作时不会主动弹出窗口。没有系统托盘图标、开机自启，也没有单实例限制（可以同时启动多个窗口）。
- **发布形态**：没有安装包与自动更新；`.github/workflows/release.yml` 已配置为推送 `v*` tag 时构建 Windows x64 的 zip（`lexicode-v<version>-windows-x64.zip`，含 `lexicode.exe`、`LICENSE`、`README.md`，另附 `.sha256`），但工作流尚未在 GitHub runner 实跑，也尚未真正发布过 Release，因此目前没有可直接下载的预编译包（需要从源码构建）。
- **请求方式**：非流式，模型返回完整内容后才显示，期间只显示"模型思考中…"；总超时 120 秒。同一时间只处理一个查询；切换词条后迟到的旧结果会被丢弃，不会覆盖当前词条的解释。开启深度思考仅对 DeepSeek 官方接口生效，可能明显变慢并消耗更多 token；输出达到 `max_tokens` 上限时末尾会追加 ⚠️ 截断提醒。
- **生词本缓存**：已保存在生词本里的词在普通查词/热键取词时会直接返回旧解释，不会自动请求模型刷新，需要点「重新解释」。重新解释也不会自动覆盖已有解释，除非开启「自动加入生词本」或手动再点「加入生词本」。
- **删除**：生词本删除立即生效，没有二次确认。
- **Markdown 渲染**：仅支持标题、无序列表、行内粗体和行内代码；代码块、表格、链接、有序列表等按纯文本显示，且不会自动高亮。解释内容与格式最终取决于模型是否遵循系统提示词。
- **TTS**：依赖 Windows PowerShell、`System.Speech`（SAPI）与系统已安装的语音包；英文文本会尝试选择 `en-US` 语音，找不到时由系统默认语音读出；启动 PowerShell 时使用 `CREATE_NO_WINDOW`，不会闪出控制台窗口；查词页与生词本页均有「停止朗读」按钮（开始新朗读会打断上一次，程序退出时也会终止正在朗读的子进程）；朗读的是词条而不是整段解释。
- **平台**：面向 Windows；非 Windows 平台未适配、未验证（`capture.rs`、`tts.rs` 依赖 Windows 能力；窗口也不会自动恢复）。
- **默认模型名**：`deepseek-flash` 只是当前源码默认值，**以实际账号可用的模型名为准**；如果不可用，请在设置页改成你的账号可用的模型名。
- **词条长度**：上限 200 字符；热键取词与「从剪贴板取词」只取第一行非空文本并截断到 200 字符。
- **配置与安全**：API Key 以明文保存在 `settings.json`；请不要把该文件提交到仓库或发给他人；通过 `DEEPSEEK_API_KEY` 兜底的 Key 只在本次运行使用，在设置页点击「保存设置」时不会写入 `settings.json`（见「环境变量兜底」），但手动填入的 Key 仍会明文保存。
- **仓库卫生**：`.gitignore` 已忽略 `settings.json`、`*.db`、`.lexicode/`、`audio/` 等本地运行数据；它们默认位于 `%APPDATA%\LexiCode`，仍请勿强行把副本或 API Key 提交进仓库（见 [CONTRIBUTING.md](CONTRIBUTING.md)）。
- **验证状态**：编译、测试（2026-12-19 最新本地记录 68 passed：34 单元 + 34 集成）与 release 构建已通过，A3 真机冒烟测试已通过；CI 与 Release 工作流尚未在 GitHub runner 实跑；部分边界交互与 v0.2 新增功能仍在开发/验证中，以实际运行结果为准。

### 后续方向（尚未实现）

以下只是规划中的想法，**当前版本都没有实现**；v0.2 的详细设计见 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md)：

- 窗口置顶 / 固定大小，界面主题与配色美化
- 全局热键可自定义；热键冲突时先关闭旧实例、提示关闭占用程序
- 简洁 / 详解两档输出、展示 token 用量、查询缓存（省 token）
- 音频改进：Edge TTS 可选 + 本地 WAV 缓存
- Windows UI Automation 取词（作为模拟 `Ctrl+C` 的替代或兜底）
- 托盘常驻、开机自启

## 开发

### 项目结构

| 路径 | 说明 |
| --- | --- |
| `src/main.rs` | 程序入口：注册全局热键 `Ctrl+Alt+D`（注册失败不退出，窗口照常打开并提示），启动 eframe 窗口（调用 `lexicode` 库） |
| `src/lib.rs` | 导出库模块，供 `main.rs` 与集成测试复用 |
| `src/app.rs` | egui 界面：查词 / 生词本 / 设置三个页签；后台线程与 `mpsc` channel；热键监听线程内取词并把窗口拉到前台（Windows 走 Win32 原生恢复，只恢复一次）；Markdown 渲染 |
| `src/llm.rs` | OpenAI 兼容 `/chat/completions` 客户端：`explain()` 与 `ping()`，系统提示词，`thinking` 开关与输出截断提醒 |
| `src/term.rs` | 词条规范化、标识符拆分、TTS 朗读形式 |
| `src/capture.rs` | 等待修饰键松开后模拟 `Ctrl+C`、读取剪贴板 |
| `src/tts.rs` | PowerShell + `System.Speech` 朗读（无控制台窗口；最后一个 `Speaker` 释放时结束朗读子进程） |
| `src/wordbook.rs` | SQLite 生词本与 CSV / Anki 导入导出（识别导出 CSV 的时间列；Anki 仅跳过元信息行） |
| `src/settings.rs` | `settings.json` 读写与数据目录 |
| `tests/*.rs` | 集成测试（4 个文件共 34 个用例）：通过 `lexicode` 库公开接口覆盖配置、标识符处理、生词本与导入导出、回归场景（离线） |
| `.github/workflows/ci.yml` | GitHub Actions CI：在 `windows-latest` 上执行 `fmt --check`、`clippy -D warnings`、`test`、`build`（均带 `--locked`）；尚未在 GitHub runner 实跑 |
| `.github/workflows/release.yml` | 发布工作流：推送 `v*` tag 时构建 release、打包 `lexicode-v<version>-windows-x64.zip` 与 `.sha256` 并创建 GitHub Release；尚未在 GitHub runner 实跑 |

### 常用命令

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release
```

- `cargo fmt --all -- --check` 只检查格式，不改文件（适合 CI）。
- 当前基线（2026-12-19 本地实测）已通过 `cargo check`、`cargo test`（58 passed：24 单元 + 34 集成）、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build` 与 `cargo build --release --locked`；21:33 将窗口恢复改为 Win32 原生实现后，21:34 复跑 `cargo test`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 仍全部通过，未重做 release 构建；21:39 将取词移入热键线程并新增修饰键等待（`capture.rs` 137 行、`app.rs` 1104 行）后，21:40 复跑 `cargo test`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 仍全部通过（21:39:59 Codex 已重建 release exe 11,608,064 B，lead 21:40 未重做 release 构建）；21:43 精简重构（移除 `show_window` 与非 Windows `ViewportCommand` 回退、恢复只在热键线程做一次、拆分 `status_bar`/`test_connection`，`app.rs` 1087 行）后，21:44 复跑仍为 58 passed / fmt / clippy 全通过（21:43:51 Codex 重建 release exe 11,608,064 B 并启动 PID 23460）；21:46 Codex 给生词本页「朗读」补「正在朗读「…」」状态提示（`app.rs` 1090 行）、21:46:55 重建 release exe 11,608,576 B 并启动 PID 26972 后，21:49 复跑 `cargo test --locked`（仍 58 passed）、`fmt --check`、`clippy -D warnings` 仍全通过；真机冒烟（A3）尚未完成。上述记录来自开发过程，**本文档撰写时未运行 `cargo`**，复核请以本机实际输出为准。
- 首次 `cargo run --release` 需要下载依赖并编译，耗时较长。

### 持续集成与发布

- **CI**（`.github/workflows/ci.yml`）：在 push 到 `main`、Pull Request 或手动触发时，于 `windows-latest` 依次执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`；不读取任何 secrets，不调用真实 LLM。该工作流已添加，但**尚未在 GitHub Actions runner 上实跑**，首次推送后请以 CI 结果为准。
- **Release**（`.github/workflows/release.yml`）：推送 `v*` tag 时构建 release，并校验 tag 版本（`v0.1.0` → `0.1.0`）与 `Cargo.toml` 的 `package.version` 一致；随后生成 `lexicode-v<version>-windows-x64.zip`（根目录包含 `lexicode.exe`、`LICENSE`、`README.md`）及同名 `.sha256`，并创建 GitHub Release。打包逻辑已在本地用 release exe 实测，**工作流本身尚未在 runner 实跑，项目也尚未真正发布过 Release**（当前没有可下载的预编译包）。

### 测试

- 单元测试位于 `src/` 各模块的 `#[cfg(test)]` 中，共 24 个：`app` 4、`llm` 7、`term` 5、`wordbook` 8，覆盖标识符拆分、提示词构造、错误解析、`thinking` 请求体构造与端点判断、SQLite upsert、CSV/Anki 往返（含导出 CSV 时间列识别与 `#define` 等 `#` 词条保留）、捕获文本清理与 Markdown 预览等。
- 集成测试位于 `tests/`，共 34 个：`term_integration.rs`（10）、`wordbook_integration.rs`（12）、`settings_integration.rs`（6）、`regression_integration.rs`（6），通过 `lexicode` 库的公开接口覆盖配置默认值与 `endpoint()`、标识符处理、SQLite 持久化、导入导出与回归场景；其中 `regression_integration.rs` 覆盖 CSV 导出再导入解释完全相等（`==`）与多次往返稳定、`word`/`term` 数据行保留、Anki 保留 `#define`/`#include` 并跳过 6 个元信息头、`Settings.thinking` 序列化与默认 `false`、旧 `settings.json`（无 `thinking` 字段）反序列化。集成测试约定只新增 `tests/*.rs`，不改 `src/` 去迁就测试。
- 2026-12-19 本地 `cargo test` 实测：**58 passed**（24 单元 + 34 集成），exit=0（回归集成测试加入后重新实测）。上述结果来自本地开发记录，本文档作者未运行 `cargo`，重新运行请以实际输出为准。
- 测试**离线**运行：不调用真实 LLM 或需要 API Key 的外部接口；需要数据库的测试使用内存 SQLite（`Wordbook::open_in_memory()`）或临时目录下的独立文件，需要文件的测试在结束时清理。
- 修复 bug 或新增功能时请补充对应测试；不要用真实 Key 写测试。

## 贡献

欢迎提交 Issue 和 PR。参与方式、开发环境、提交信息规范与测试要求见 [CONTRIBUTING.md](CONTRIBUTING.md)。

- 提 Bug 或功能建议请使用 Issue 模板：[Bug 报告](.github/ISSUE_TEMPLATE/bug_report.md) / [功能建议](.github/ISSUE_TEMPLATE/feature_request.md)。
- 请不要在 Issue、PR、截图或日志中贴出 API Key、`settings.json` 内容、`wordbook.db` 或私人文本。
- 任何贡献默认按 MIT License 授权。

## License

[MIT](LICENSE) © 2026 LexiCode contributors
