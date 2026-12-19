# LexiCode

> Windows 桌面 AI 编程词典：选中一个词，按 `Ctrl+Alt+D`，先拆词根，再让大模型用程序员视角讲清楚。

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-10%2F11-0078D6)

LexiCode 是一个在本地运行的 Windows 桌面词典 + 编程术语解释器，使用 Rust 与 eframe/egui 编写。它面向读代码、看文档时遇到的英文单词和代码标识符：先在本地把 `getUserById` 拆成 `get / User / By / Id`，再把词条和拆分提示一起交给大模型，用简体中文按固定结构解释它的词义、词根、编程语境、使用场景与易混示例。

> **项目状态（0.1.0，开发中）**
>
> - 已完成：`cargo test`（92 passed：52 单元 + 40 集成）、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check`、`cargo build --release` 全部通过（2026-12-20 00:16 本地记录；集成：term 10 / wordbook 12 / settings 6 / regression 6 / txt 6）；release 产物 `lexicode.exe` 11,807,744 字节（当前产物文件时间 2026-12-20 00:16:36）。
> - 真机冒烟测试（A3）已通过：查词、生词本、朗读与停止朗读、`Ctrl+Alt+D` 热键取词（含窗口最小化/托盘隐藏后恢复）、设置保存与连接测试、CSV/Anki 往返均有本机验证记录；新增功能亦已在本机验证：TXT 解析与往返（用真实 82 行 `wordbook.txt` 与导出再导入，原生文件对话框未逐一点击）、应用图标（exe 资源嵌入 + 桌面快捷方式新图标）、关闭到托盘（工作集 71 MB → 11.6 MB，托盘左键恢复，菜单「退出」结束进程）、`--minimized` 静默启动、隐藏态热键恢复、开机自启动注册表写入/查询/删除往返（临时测试键已清理）、单实例与重复启动激活（可见窗、托盘隐藏、最小化、`--minimized` 四种状态下再次启动都恢复已有窗口并置前，第二个进程退出、进程数保持 1，2026-12-20 00:17–00:18）。CI 在最近一次已推送提交 `1d804da` 上运行成功；本地新增改动提交后结果待核实；Release 工作流已配置但尚未发布，v0.1.0 尚无预编译包或安装包。
> - 代码仓库：<https://github.com/qui-kong-qi/LexiCode>（2026-12-19 首次推送）；本文档按当前 `src/` 源码整理，最新行为以代码与实测为准。<!-- 状态更新于 2026-12-20 00:19 -->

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
- **随手取词**：在任意应用选中文本后按 `Ctrl+Alt+D`，程序模拟 `Ctrl+C` 取词并查询（取完后会把原来的剪贴板纯文本还回去）；也可以手动复制后用「从剪贴板取词」。关闭窗口后程序留在系统托盘，热键随时可用。
- **本地沉淀**：解释可存入本地 SQLite 生词本，支持 CSV / Anki / TXT 导入导出与 Windows TTS 朗读。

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
- **SQLite 生词本**（`src/wordbook.rs`）：本地保存词条、解释、创建/更新时间；同词条（大小写不敏感）再次保存会更新解释；按最近更新时间倒序展示；支持按词条搜索、查看、朗读、删除。
- **CSV / Anki / TXT 导入导出**：
  - CSV 导出带表头 `term,explanation,created_at,updated_at`；导入时自动识别本程序导出的 4 列格式（时间列不会并入解释），也兼容简单的两列清单。
  - Anki 文本为制表符分隔的纯文本，可直接用于 Anki 的 "Notes in Plain Text" 导入；导入只跳过已知元信息行，`#define`、`#include` 等 `#` 开头的词条会保留。
  - **TXT**（`Wordbook::export_txt` / `import_txt`）：导出为可读、可手工编辑的 `lexicode-wordbook.txt`（`=== 词条 ===` 分块 + Markdown 解释，块内特殊行自动转义）；导入支持 block、`词条<TAB>解释`、每行一个词三种写法，详见「[TXT](#txt)」。
  - 导入时相同词条更新解释、不重复新增，并保留原 `created_at`。
- **Windows TTS 朗读**（`src/tts.rs`）：通过 PowerShell 调用系统自带的 `System.Speech`（SAPI）朗读，无需额外语音 SDK；启动 PowerShell 时使用 `CREATE_NO_WINDOW`，不会闪出控制台窗口。朗读的是**当前词条**，标识符按拆分后的单词读出（`getUserById` → `get User By Id`）；不含中文的文本会优先尝试 `en-US` 语音。开始新朗读会打断上一次；查词页与生词本页都提供「停止朗读」按钮；程序退出时会终止仍在朗读的子进程。
- **全局热键取词（默认 `Ctrl+Alt+D`，可配置）**（`src/capture.rs`、`src/hotkey.rs`）：在任意应用选中文本后按热键，程序先等待修饰键（Ctrl/Alt/Shift/Win）全部松开（最多 800 毫秒），再模拟 `Ctrl+C` 并等待剪贴板更新后读取文本；只取第一行非空文本，最多 200 字符。**取到选区后会把操作前的剪贴板纯文本写回**（只支持纯文本，图片/富文本还原不了）；没选到内容时沿用原剪贴板并在状态栏提示「没有取到选区…」。取词在热键监听线程内完成，随后把 LexiCode 窗口恢复显示并聚焦到前台（窗口最小化或隐藏在托盘时都能恢复；Windows 上通过 Win32 API `FindWindowW` + `ShowWindow` + `SetForegroundWindow`，非 Windows 不自动恢复窗口）。
- **从剪贴板取词**：不发送按键，直接读取当前剪贴板文本（第一行非空内容）并查询。
- **后台驻留与系统托盘**（`src/tray.rs`，仅 Windows）：关闭主窗口不再退出，而是隐藏到托盘（不占任务栏）；单击/双击托盘图标打开窗口，右键菜单「打开 LexiCode」「退出」；隐藏时把工作集换出物理内存（`EmptyWorkingSet`）以降低后台占用；全局热键在隐藏/最小化时仍可取词并恢复窗口。托盘创建失败（或非 Windows）时降级为「关闭窗口即退出」。
- **单实例运行**（`src/single_instance.rs`，仅 Windows）：同一登录会话内只允许运行一个 LexiCode；重复启动时不会打开第二个窗口，而是请求已有实例把主窗口恢复到前台并聚焦（优先向托盘窗口发送 `WM_APP + 2` 私有消息，复用托盘单击的显示流程；托盘窗口尚未建好时按窗口标题 `LexiCode` 兜底恢复），第二个进程随即退出，不建窗口、不占托盘、不注册热键。
- **开机自动启动**（`src/autostart.rs`）：设置页「启动」行可勾选「开机自动启动（静默到托盘）」，写入当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，内容为 `"<当前 exe 路径>" --minimized`；无需管理员权限。带 `--minimized` 启动时首帧后隐藏主窗口、只驻留托盘。
- **应用图标**：窗口/任务栏图标使用 `assets/icon-64.rgba`；exe 内嵌图标由 `build.rs` 调用 Windows SDK 的 `rc.exe` 编译 `assets/lexicode.ico`（多尺寸 ico，桌面快捷方式与资源管理器图标随之生效）；找不到 `rc.exe` 时只打印 `cargo:warning` 并跳过，构建不受影响。图标资源由 `assets/make_icon.py`（Pillow）生成。
- **设置**：API Key、Base URL、模型名、`max_tokens`、`temperature`、自动加入生词本、思考模式（默认关闭）、窗口置顶、固定窗口大小、全局热键（默认 `Ctrl+Alt+D`）、开机自动启动；支持保存并测试连接、恢复默认；API Key 默认以密码框显示，可勾选"显示"。
- **窗口与界面**：顶部「设置 / 生词本 / 查词」页签；顶栏右侧「置顶 / 已置顶」按钮；查词 / 生词本 / 设置三个页面 + 状态栏；复制解释（Markdown 原文）；生词本按词条搜索；同时只处理一个查词请求。

## 截图

<!-- screenshot -->

## 快速开始

### 环境要求

- Windows 10 / 11（x64；本项目面向 Windows，其他平台未适配、未验证）
- Rust stable + MSVC 工具链（`x86_64-pc-windows-msvc`）及 Visual Studio C++ Build Tools
  - 如尚未安装：通过 [rustup](https://rustup.rs/) 安装，host 选择 MSVC 即可。
- 一个可用的 OpenAI 兼容接口 API Key（默认 DeepSeek）
  - 运行时不依赖外部 SQLite（`rusqlite` 使用 bundled SQLite）、Node.js 或 Python；TTS 使用 Windows 自带 PowerShell。
  - 构建时若检测到 Windows SDK 的 `rc.exe`，会把 `assets/lexicode.ico` 编译进 exe 作为应用图标；缺失时只是没有 exe 图标，不影响运行。
  - 只有重新生成图标（`assets/make_icon.py`）才需要 Python + Pillow，普通构建/运行不需要 Python。

### 从源码运行

```powershell
# 在仓库根目录
cargo run --release
```

- `--release` 构建会隐藏控制台窗口（`src/main.rs` 中的 `windows_subsystem` 属性）；`cargo run`（debug）会显示控制台，便于查看启动错误。
- 首次运行需要下载并编译依赖，耗时取决于网络与机器。
- 也可以 `cargo build --release` 后直接运行 `target/release/lexicode.exe`（release 可执行文件此前已启动验证过；最新构建与真机验证见「项目状态」；0.1.0 尚未发布预编译的 GitHub Release 包；Release 工作流已配置，见「持续集成与发布」）。
- 需要静默启动到托盘时，可运行 `lexicode.exe --minimized`（开机自启动项用的就是这个参数）；若托盘创建失败，该参数会被忽略并正常显示窗口。
- exe 已内嵌应用图标，可以自行为其创建桌面快捷方式，图标会取自 exe。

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
- 文件不存在或不是合法 JSON 时，程序按默认值启动；缺少的字段按默认值补齐，未知字段会被忽略；手动把 `base_url` 或 `model` 写成空字符串/空白时，启动加载会自动回填默认值；`hotkey` 写成非法值时启动会回退到默认 `Ctrl+Alt+D`；下次在设置页保存时会覆盖写回。
- 手动编辑该文件后需重启程序生效；运行中在设置页点保存会用界面里的值覆盖文件。
- 通过 `DEEPSEEK_API_KEY` 环境变量兜底读入的 Key **不会**被写入 `settings.json`（见「环境变量兜底」）。

### 字段说明

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `api_key` | string | `""` | API Key。请求时作为 `Authorization: Bearer <api_key>` 发送；保存时会去掉首尾空白。以明文保存在本机 `settings.json`。 |
| `base_url` | string | `https://api.deepseek.com` | OpenAI 兼容接口的根地址；末尾带不带 `/chat/completions` 均可，见下方说明。启动加载与保存时若为空或空白都会回填默认值。 |
| `model` | string | `deepseek-flash` | 模型名。默认值来自 `src/settings.rs`；**以实际账号可用的模型名为准**，不可用时请在设置页改成服务商提供的模型名。启动加载与保存时若为空或空白都会回填默认值。 |
| `max_tokens` | number | `1200` | 解释的最大输出 token 数；设置页滑块范围 200–4000。若输出因达到上限被截断（`finish_reason` 为 `length`），解释末尾会追加 ⚠️ 提醒，调大该值后点「重新解释」即可。 |
| `temperature` | number | `0.2` | 采样温度；设置页滑块范围 0.0–1.5。 |
| `auto_save` | boolean | `false` | 为 `true` 时，每次解释成功都会自动写入生词本（同词条更新解释）。 |
| `thinking` | boolean | `false` | 是否开启深度思考（默认关闭）。**仅当 Base URL 指向 DeepSeek 官方接口时才发送** `thinking` 字段：开启发送 `{"type": "enabled"}`，关闭发送 `{"type": "disabled"}`；其它 OpenAI 兼容端点完全不带该字段。若接口返回 400/422 且错误提到 `thinking`，会自动去掉该字段重试一次。查词建议保持关闭，详见「[深度思考（thinking）](#深度思考thinking)」。 |
| `pinned` | boolean | `false` | 窗口置顶（始终显示在其他窗口之上）。顶栏「置顶」按钮可立即切换并写盘；设置页保存后生效。 |
| `fixed_size` | boolean | `false` | 固定窗口大小（禁用缩放边框与最大化按钮）。设置页保存后生效。 |
| `hotkey` | string | `Ctrl+Alt+D` | 全局热键的可读写法（如 `Ctrl+Alt+D`、`Ctrl+Shift+F9`）。启动时规范化，非法值回退默认。规则见「[全局热键取词](#全局热键取词默认-ctrlaltd可配置)」。 |
| `start_with_windows` | boolean | `false` | 开机自动启动（静默到托盘）。保存设置时同步写入当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值；仅 Windows 生效。 |

示例（`api_key` 为占位符，请勿提交真实 Key）：

```json
{
  "api_key": "sk-your-api-key-here",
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
- 被环境变量兜底读入的 Key 只用于本次运行：设置页会显示提示「当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。」此时点击「保存设置」或「保存并测试连接」不会把该 Key 写入 `settings.json`；如果你手动改填了别的 Key，保存时照常明文写入。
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
- 备份/迁移：退出程序后复制 `wordbook.db` 即可；也可以在生词本页导出 CSV、Anki 文本或 TXT。
- 仓库中不应出现 `settings.json`、`wordbook.db` 或任何 API Key。
- TXT/CSV/Anki 导出文件的位置由文件对话框中选择，默认文件名分别为 `lexicode-wordbook.txt`、`lexicode-wordbook.csv`、`lexicode-anki.txt`。

## 使用说明

### 全局热键取词（默认 `Ctrl+Alt+D`，可配置）

1. 在任意应用（编辑器、浏览器、终端、Office 等）中选中一个词或代码标识符；
2. 按热键（默认 `Ctrl+Alt+D`）；
3. 程序先等待修饰键松开，再模拟一次 `Ctrl+C`，等待剪贴板更新后读取文本；
4. 取第一行非空文本，去掉首尾空白与常见标点，超过 200 字符会截断到 200 字符；
5. 如果确实复制到了选区，程序会把操作前的剪贴板**纯文本**写回；取词完成后，自动把 LexiCode 窗口从最小化/托盘隐藏/后台恢复、显示并聚焦到前台（在 `Ctrl+C` 发送完之后才执行，避免抢走当前应用的焦点）；
6. 在「查词」页查询：若生词本里已有该词条且解释非空，直接显示生词本内容；否则请求模型解释；结果显示在「查词」页。

注意：

- 取词依赖模拟 `Ctrl+C`。**取到选区后只会还原操作前的纯文本剪贴板**；如果原剪贴板是图片、富文本等非纯文本内容，无法还原（被纯文本覆盖）。
- 如果当前应用没有选中文本，或应用未在 500 毫秒内响应 `Ctrl+C`，程序会读取剪贴板里原来的内容并尝试查询，状态栏会提示「没有取到选区，已沿用剪贴板内容「…」」（"先复制再按热键"仍可用）；若剪贴板也为空则提示「没有取到文本：请先在任意应用里选中一个词，再按热键」。
- 取词完成后程序会把 LexiCode 窗口拉到前台并聚焦（即使窗口已最小化或隐藏在托盘）；若窗口被其他程序遮挡或系统限制前台切换，可手动切回窗口查看。
- 热键可配置：在「设置」页「数据与热键」处输入修饰键 + 主键（如 `Ctrl+Alt+D`、`Ctrl+Shift+F9`），点「应用」立即生效并写盘；「保存设置」时若热键输入框有变化也会尝试切换（失败会保留旧热键并提示）。规则：修饰键支持 `Ctrl` / `Alt` / `Shift` / `Win`（也认 `Control` / `Option` / `Super` / `Meta` / `Cmd` / `Windows`），主键支持 `A–Z`、`0–9`、`F1–F12`，至少一个修饰键且恰好一个主键；大小写、空格和修饰键顺序无关，显示时固定按 `Ctrl → Alt → Shift → Win` 排序。
- 如果启动时热键已被其他程序占用、热键配置非法（回退默认后仍失败）或全局热键管理器初始化失败，程序仍会正常打开窗口，并在状态栏/设置页提示错误；此时仍可手动复制后用「从剪贴板取词」查询，或在设置页换一个组合重试。

### 后台驻留、托盘与开机自动启动

- **关闭窗口 = 隐藏到托盘**：Windows 上且托盘图标创建成功时，点窗口右上角关闭按钮不会退出程序，而是隐藏主窗口（不占任务栏），后台继续响应全局热键和托盘操作。
- **托盘图标**：图标取自 exe 内嵌应用图标；**单击/双击**打开主窗口；**右键**弹出菜单「打开 LexiCode」「退出」。只有菜单里的「退出」才会真正结束进程。
- **后台占用**：隐藏到托盘后 eframe 不跑 UI 帧，且程序会调用 `EmptyWorkingSet` 把工作集换出物理内存（按需换回），尽量降低后台占用。
- **隐藏时的热键**：全局热键监听线程独立运行；按热键取词后会恢复并置前主窗口，结果正常显示。
- **降级行为**：托盘创建失败时（或非 Windows 平台），关闭窗口即退出；此时 `--minimized` 会被忽略，窗口正常显示。
- **开机自动启动**：在「设置」页「启动」行勾选「开机自动启动（静默到托盘）」并保存设置，程序会写入当前用户注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，内容为 `"<当前 exe 路径>" --minimized`；不需要管理员权限。之后登录 Windows 会自动以 `--minimized` 启动：首帧后隐藏主窗口，只驻留托盘。保存设置时如果注册表操作失败，状态栏会提示「设置已保存到 …；但开机启动设置失败：…」。取消勾选并保存会删除该注册表值。旧版 `settings.json` 没有该字段时按 `false` 处理。
- **单实例**：Windows 上同一登录会话只允许运行一个实例。再次启动（包括 `--minimized` 或托盘已驻留时）不会打开第二个窗口，而是把已有主窗口恢复到前台并聚焦，第二个进程直接退出，不注册热键、不占托盘。单实例检查本身失败（系统 API 报错）时程序会记录错误并继续启动。

### 查词页

- **输入框**：输入单词、短语或代码标识符，回车或点「解释」开始查询；输入框下方会显示标识符拆分结果（拆出多个词时显示为标签）。词条最长 200 字符。
- **生词本缓存**：非强制查询时，如果生词本里已有该词条且解释不为空，会直接显示生词本里的解释，不请求模型（状态栏提示"已从生词本读取"）。
- **切换词条与迟到结果**：请求进行中如果把输入框改成别的词条或发起了新的查询，旧请求返回后会按当前输入丢弃，不会覆盖当前显示。
- **查询按钮**：显示「解释」；查询进行中变为「查询中…」并禁用，底部显示"模型思考中…"。同一时间只处理一个查询，查询进行中再次发起会提示"上一个查询还没结束，请稍候…"。
- **结果区按钮**：
  - **朗读**：有结果时可用。用 Windows TTS 朗读当前词条（标识符按拆分后的单词读出，如 `get User By Id`），**不是朗读整段解释**；开始新的朗读会打断上一次朗读。
  - **停止朗读**：停止当前朗读（查词页与生词本页都有），状态栏提示「已停止朗读」。
  - **加入生词本**：有结果且尚未加入时可用；将当前词条与解释写入生词本。已在生词本时显示"已在生词本"。
  - **重新解释**：跳过生词本缓存，对当前显示结果对应的词条重新请求模型（不是输入框里尚未提交的新文本）。重新解释后若未开启「自动加入生词本」，生词本里已有的旧解释不会自动被覆盖，需要再点一次「加入生词本」。
  - **复制解释**：把模型返回的 Markdown 原文复制到剪贴板，提示「解释已复制到剪贴板」。
  - **从剪贴板取词**：读取当前剪贴板第一行非空文本（同样去首尾标点、最多 200 字符）并查询；剪贴板没有文本时提示「剪贴板里没有可查询的文本」。
- **输出截断提醒**：若模型输出达到 `max_tokens` 上限，已生成的内容照常显示，末尾追加一条 ⚠️ 提示，建议调大 `max_tokens` 后点「重新解释」。
- **空状态**：未查询时显示使用提示；查询失败时状态栏显示错误原因（如未配置 Key、连接失败、接口返回错误等）。
- **状态栏**：底部显示最近一次状态/错误；右侧显示当前生效的全局热键（未生效时显示「热键 …（未生效）」）。
- **结果渲染**：支持 Markdown 的一级至三级标题（`#`、`##`、`###`）、无序列表（`-`、`*`、`•`）以及行内 `**粗体**` 和 `` `行内代码` ``；不支持代码块、表格、链接、有序列表等，会按纯文本显示。
- **顶栏「置顶 / 已置顶」**：直接切换窗口置顶并立即保存设置。

### 生词本页

- **搜索**：按词条子串筛选（大小写不敏感，只匹配词条，不搜索解释内容）；右侧显示总条数。
- **每条记录**：显示词条、最近更新时间、解释预览（去掉 Markdown 标题符号后截取约 90 字）；操作按钮：
  - **查看**：切到「查词」页并显示该词条的解释（标记为已在生词本）。
  - **朗读**：朗读该词条（按拆分后的读法），状态栏提示「正在朗读「…」」。
  - **删除**：立即从数据库删除（没有二次确认）。
- **按钮行**（从左到右）：**导入 CSV、导入 Anki、导入 TXT、导出 CSV、导出 Anki、导出 TXT、停止朗读**。导入/导出通过文件选择对话框操作，格式见下一节；导入时相同词条（大小写不敏感）会更新解释，不会新增重复项。
  - 导入 CSV：筛选 `.csv` 文件；成功提示「已从 CSV 导入 N 条」。
  - 导入 Anki：筛选 `.txt`、`.tsv` 文件；成功提示「已从 Anki 文本导入 N 条」。
  - 导入 TXT：筛选 `.txt`、`.tsv` 文件；成功提示「已从 TXT 导入 N 条」。
  - 导出 CSV：默认文件名 `lexicode-wordbook.csv`；成功提示「已导出 N 条到 CSV」。
  - 导出 Anki：默认文件名 `lexicode-anki.txt`；成功提示「已导出 N 条到 Anki 文本」。
  - 导出 TXT：默认文件名 `lexicode-wordbook.txt`；成功提示「已导出 N 条到 TXT」。
  - 停止朗读：停止当前朗读。
- **空状态**：生词本为空时提示查词后点「加入生词本」或开启自动保存；搜索无结果时提示无匹配词条。

### 设置页

- **API Key**：密码框显示，勾选「显示」可查看明文；若 Key 来自环境变量 `DEEPSEEK_API_KEY`，会额外显示提示（见「环境变量兜底」）。
- **Base URL** 与 **模型**：留空保存时分别回填默认值 `https://api.deepseek.com` 和 `deepseek-flash`；若在 `settings.json` 里被手动改成空/空白，启动时也会回填默认值。
- **max_tokens**（200–4000，默认 1200）与 **temperature**（0.0–1.5，默认 0.2）。
- **自动加入生词本**：解释成功后自动保存（默认关闭）。
- **思考模式**：复选框「开启深度思考」（默认关闭），灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」；对非官方端点不生效，详见「[深度思考（thinking）](#深度思考thinking)」。
- **窗口**：复选框「窗口置顶」「固定窗口大小」；保存后立即生效；顶栏右上角「置顶」按钮也可直接切换并立即保存。
- **启动**：复选框「开机自动启动（静默到托盘）」（默认关闭）；保存设置时同步写入/删除当前用户注册表 Run 项；失败会在状态栏提示。
- **数据与热键**：
  - 「全局热键」输入框 + 「应用」按钮：立即注销旧键、注册新键并写盘；旁边显示「当前生效：…」或红字「当前没有生效的全局热键」。输入非法或新键被占用时会提示错误，并保留/回滚旧热键。
  - 输入规则说明：修饰键 `Ctrl / Alt / Shift / Win`，主键 `A–Z、0–9、F1–F12`，至少要有一个修饰键。
- **保存设置**：把当前表单写入 `settings.json`；若热键输入框有变化会尝试切换热键；同时同步开机启动注册表项。
- **恢复默认**：把表单恢复为默认值，但**不会自动保存**，需要再点「保存设置」。
- **保存并测试连接**：先保存，再发送一个最小请求测试 Key / Base URL / 模型是否可用；测试中按钮显示"测试中…"并禁用。成功时状态栏显示"连接成功：API Key、Base URL 与模型都可用"。
- 页面下方显示当前热键（「当前生效：…」）与设置文件、生词本的实际路径，并提示 API Key 只保存在本机 `settings.json`。

## 导入导出格式

### CSV

文件为 UTF-8 编码，带表头：

```csv
term,explanation,created_at,updated_at
getUserById,获取指定 id 的用户,2026-12-19 12:00:00,2026-12-19 12:00:00
```

- 导出按最近更新时间倒序写入；解释里的换行由 CSV 规则自动加引号。
- 导入（文件对话框只选 `.csv`）：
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

- 导出时词条里的制表符、换行、回车替换为空格；解释中的制表符替换为空格，换行替换为 `<br>`；词条作为第一列，解释作为第二列。
- 在 Anki 中作为纯文本笔记（Notes in Plain Text）导入即可，文件头部已声明 `separator:tab`、`html:true` 与列名。
- 导入：
  - 跳过空行，以及以 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 开头的元信息行（忽略前导空白与英文大小写）；
  - 其它以 `#` 开头的行按普通词条导入，`#define`、`#include` 这类 C/C++ 词条不会丢失；
  - 每行按第一个制表符拆成"词条"和"解释"；没有制表符的行只有词条，解释为空；
  - 解释中的 `<br>`、`<br/>`、`<br />` 会被还原为换行（小写形式）；字面量 `<br>` 也会被当作换行还原。

### TXT

面向"人能直接读、能手工编辑"的生词本备份格式，也兼容桌面常见的 `词条<TAB>解释` 文本。

**导出**（`Wordbook::export_txt`，默认文件名 `lexicode-wordbook.txt`）：

- 文件以两行 `#` 注释开头：

```text
# LexiCode 生词本 TXT v1
# 格式：每个词条以「=== 词条 ===」开头，其后到下一个标记之前是解释（Markdown），可直接编辑后再导入。
```

- 之后每个词条一块：

```text
=== getUserById ===
### 一句话
按 id 查询用户的方法名
...

=== serde ===
序列化库
```

- 块标题行为 `=== 词条 ===`（等号、空格、词条、空格、等号）；解释从标题下一行开始，到下一个块标题之前结束；块之间用一个空行分隔。
- 解释中的 Markdown、代码块、空行、以 `#` 开头的行原样保留；解释首尾的空行会被去掉，空解释不写正文。
- 块内如果某一行本身以 `\` 开头，或看起来像另一个块标题（`=== 任意词条 ===`），导出时会在行首加一个 `\` 转义；导入时去掉这一层转义，因此可以精确还原。
- 词条本身不能包含制表符或换行：导出时会把词条里的制表符、换行、回车替换为空格（数据库主键本来也是单行文本）。

**导入**（`Wordbook::import_txt` / `import_txt_str`，文件对话框可选 `.txt`、`.tsv`）：

- 读取 UTF-8 文本（自动去掉 BOM），兼容 CRLF 行尾；每个非空行先去掉首尾空白再判断。
- 整份文件只要有一行是块标题（`=== 词条 ===`），就按 **block 格式** 解析；否则按 **行 / TSV 格式** 解析。
- **block 格式**：
  - 第一个块标题之前的内容（注释、空行等）忽略；
  - 块正文保留所有行（含空行、`# ` 开头的行、Markdown、代码块，以及被 `\` 转义的伪块标题行）；每行若以 `\` 开头则去掉一个 `\`；正文首尾的空行去掉后按 `\n` 连接还原为解释；
  - 空解释（块下没有正文）导入为空字符串。
- **行 / TSV 格式**：
  - 空行忽略；以 `# `（`#` 后跟空格）开头的行是注释，忽略；`#define`、`#include` 等 `#` 后不带空格的词条会保留；
  - 含制表符的行按第一个制表符拆成「词条」和「解释」：词条取左侧并 trim，解释取右侧并去掉前导制表符后 trim（所以 `remove\t\t移除…` 这种中间有空列的桌面文本也能正确导入）；没有制表符的行整行作为词条，解释为空；
  - **不做转义序列还原**：解释里的字面量 `\n`、`\t` 会按原样保留，不会变成换行或制表符；解释只能是单行（导出统一用 block 格式，不受此限制）。
  - 每行一个词（无制表符）时，解释为空。
- 导入按词条 upsert：同一词条（大小写不敏感）再次导入会更新解释、不重复新增，并保留原 `created_at`；返回实际导入的条数。
- 文件不存在/无法读取时报错「无法读取…」；空文件或没有可导入的行时返回 0 条。

## 已知限制与后续方向

### 已知限制

- **取词方式**：依赖模拟 `Ctrl+C` + 剪贴板，没有实现 Windows UI Automation 取词。**取到选区后只还原操作前的纯文本剪贴板**；图片、富文本等非纯文本内容无法还原；无选区/响应慢时沿用原剪贴板（状态栏会提示「没有取到选区…」），剪贴板也为空时提示「没有取到文本」。按热键后需先松开 Ctrl/Alt 等修饰键（程序最多等 800 毫秒），再发送 `Ctrl+C`；极少数不接受 `Ctrl+C` 的应用/终端可能取不到词，可手动复制后用「从剪贴板取词」。
- **词条清理**：输入与取词都会去掉词条首尾的空白与常见标点（引号、反引号、`()`、`[]`、`{}`、逗号、句号、分号、冒号、问号、叹号及对应全角标点等）。尖括号按成对最外层处理：`Vec<T>`、`Option<Vec<T>>`、`HashMap<String, Vec<u8>>` 保持原样；只有最外层成对且中途没有提前闭合的 `<...>` 才会剥掉一层（`<Vec<T>>` → `Vec<T>`、`<div>` → `div`、`(Vec<T>)` → `Vec<T>`）。
- **热键**：可通过设置页配置（规则见上），但仅程序运行期间有效；启动时热键非法会回退默认，被占用或管理器初始化失败时该功能不可用（窗口照常打开并提示），可在设置页换组合重试。
- **窗口行为**：热键取词在监听线程内完成取词并恢复窗口（模拟 `Ctrl+C` 之后执行，窗口最小化或隐藏在托盘时也能恢复）；Windows 上用 Win32 原生 API 恢复并置前，按标题 `LexiCode` 查找主窗口，受窗口标题变化、系统前台锁定策略或其它程序全屏/占用前台影响，可能恢复失败或抢不到焦点。通过输入框、剪贴板取词或生词本操作不会主动弹出窗口。窗口置顶/固定大小可配置；固定大小会禁用缩放边框与最大化按钮，若固定时窗口已最大化会先还原。
- **托盘与后台**：系统托盘仅 Windows 实现；非 Windows 平台没有托盘，关闭窗口即退出。Windows 上托盘创建失败时同样降级为关闭即退出，`--minimized` 被忽略。隐藏到托盘后不占任务栏，`EmptyWorkingSet` 只是尽量把工作集换出物理内存（效果取决于系统）。没有安装包、自动更新或其他常驻系统服务。
- **开机自动启动**：仅 Windows；写入当前用户 `HKCU\...\Run` 的 `LexiCode` 值（需要能写当前用户注册表）；值内容指向"保存设置时"的当前 exe 路径，移动 exe 或更换构建目录后需要重新保存设置；失败时只在状态栏提示，不会自动重试。
- **应用图标**：exe 图标由 `build.rs` 调用 Windows SDK 的 `rc.exe` 编译 `assets/lexicode.ico` 得到；非 MSVC 工具链或找不到 `rc.exe` 时会打印 `cargo:warning` 并跳过，此时 exe 没有内嵌图标（窗口图标仍由 `assets/icon-64.rgba` 提供，托盘图标回退为系统默认图标）。`assets/make_icon.py` 仅面向 Windows（使用系统字体），重新生成图标需要 Python + Pillow。
- **发布形态**：仓库已推送到 GitHub；`.github/workflows/ci.yml` 与 `release.yml` 已配置；CI 在最近一次已推送提交 `1d804da` 上运行成功（本地新改动提交后待核实），Release 工作流尚未实跑；没有安装包与自动更新；`release.yml` 在推送 `v*` tag 时构建 `lexicode-v<version>-windows-x64.zip`（含 `lexicode.exe`、`LICENSE`、`README.md`，另附 `.sha256`），尚未真正发布过 Release，因此目前没有可直接下载的预编译包（需要从源码构建）。
- **请求方式**：非流式，模型返回完整内容后才显示，期间只显示"模型思考中…"；总超时 120 秒。同一时间只处理一个查询；切换词条后迟到的旧结果会被丢弃，不会覆盖当前词条的解释。开启深度思考仅对 DeepSeek 官方接口生效，可能明显变慢并消耗更多 token；输出达到 `max_tokens` 上限时末尾会追加 ⚠️ 截断提醒。
- **生词本缓存**：已保存在生词本里的词在普通查词/热键取词时会直接返回旧解释，不会自动请求模型刷新，需要点「重新解释」。重新解释也不会自动覆盖已有解释，除非开启「自动加入生词本」或手动再点「加入生词本」。
- **删除**：生词本删除立即生效，没有二次确认。
- **Markdown 渲染**：仅支持标题、无序列表、行内粗体和行内代码；代码块、表格、链接、有序列表等按纯文本显示，且不会自动高亮。解释内容与格式最终取决于模型是否遵循系统提示词。
- **TTS**：依赖 Windows PowerShell、`System.Speech`（SAPI）与系统已安装的语音包；英文文本会尝试选择 `en-US` 语音，找不到时由系统默认语音读出；启动 PowerShell 时使用 `CREATE_NO_WINDOW`，不会闪出控制台窗口；查词页与生词本页均有「停止朗读」按钮（开始新朗读会打断上一次，程序退出时也会终止正在朗读的子进程）；朗读的是词条而不是整段解释。
- **导入导出**：
  - 数据库目前没有事务封装与 schema 迁移；`COLLATE NOCASE` 仅覆盖 ASCII 大小写；删除立即生效、没有二次确认。
  - CSV 的 4 列识别依赖后两列为 `%Y-%m-%d %H:%M:%S` 时间戳（手动改过时间戳时会退回「合并列」语义），时间列不会写回数据库。
  - Anki 导出会把词条与解释中的制表符/换行替换掉；解释里的字面量 `<br>` 在再次导入时会被还原为换行（HTML 格式的固有限制）。
  - TXT：block 格式要求词条为单行（导出会把词条中的制表符/换行替换为空格）；整份文件只要出现一行 `=== 词条 ===` 就会按 block 格式解析；行/TSV 格式不支持多行解释，也不做 `\n`/`\t` 转义还原；`# ` 开头的行在行/TSV 模式下是注释。
- **平台**：面向 Windows；非 Windows 平台未适配、未验证（`capture.rs`、`tts.rs`、`tray.rs`、`autostart.rs` 依赖 Windows 能力；窗口也不会自动恢复；没有托盘与开机自启）。
- **默认模型名**：`deepseek-flash` 只是当前源码默认值，**以实际账号可用的模型名为准**；如果不可用，请在设置页改成你的账号可用的模型名。
- **词条长度**：上限 200 字符；热键取词与「从剪贴板取词」只取第一行非空文本并截断到 200 字符。
- **配置与安全**：API Key 以明文保存在 `settings.json`；请不要把该文件提交到仓库或发给他人；通过 `DEEPSEEK_API_KEY` 兜底的 Key 只在本次运行使用，保存设置时不会写入 `settings.json`（见「环境变量兜底」），但手动填入的 Key 仍会明文保存。
- **仓库卫生**：`.gitignore` 已忽略 `settings.json`、`*.db`、`.lexicode/`、`audio/` 等本地运行数据；它们默认位于 `%APPDATA%\LexiCode`，仍请勿强行把副本或 API Key 提交进仓库（见 [CONTRIBUTING.md](CONTRIBUTING.md)）。
- **验证状态**：2026-12-20 00:16 本地记录：`cargo test` 92 passed（52 单元 + 40 集成）、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 与 `cargo build --release` 通过（当前 exe 11,807,744 字节，文件时间 2026-12-20 00:16:36）；A3 真机冒烟测试已通过（针对当时的功能）；最新一批功能（TXT 导入导出、图标、托盘后台、开机自启动、单实例与重复启动激活）的 release 构建与真机验证均已通过（2026-12-19 23:48–2026-12-20 00:18 本地记录）；C-续4 的单实例部分已完成（2026-12-20 00:16），热键注册失败的提示卡/「重试注册」按钮与冲突白名单进程尚未实现（当前热键冲突需在设置页手动换键）；CI 在最近一次已推送提交 `1d804da` 上成功，本地新改动推送后结果待核实；Release 工作流已配置但尚未发布。

### 后续方向（尚未实现）

以下只是规划中的想法，**当前版本都没有实现**；v0.2 的详细设计见 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md)：

- 热键注册失败提示卡 /「重试注册」按钮 / 冲突白名单进程（C-续4 剩余部分；单实例与重复启动激活已有窗口已实现，当前热键冲突需在设置页手动换键）
- 界面主题与配色美化
- 简洁 / 详解两档输出、展示 token 用量、查询缓存（省 token）
- 音频改进：Edge TTS 可选 + 本地 WAV 缓存
- Windows UI Automation 取词（作为模拟 `Ctrl+C` 的替代或兜底）
- 界面国际化（i18n）

## 开发

### 项目结构

| 路径 | 说明 |
| --- | --- |
| `src/main.rs` | 程序入口：最先做单实例检查（已有实例则激活其窗口后退出）；读取设置、按 `--minimized` 决定是否静默启动；注册全局热键（可配置，失败不退出并在窗口内提示）；设置窗口图标、置顶/固定大小与初始可见性；启动 eframe |
| `src/lib.rs` | 导出库模块（含 `single_instance`），供 `main.rs` 与集成测试复用 |
| `src/single_instance.rs` | 单实例保护（仅 Windows 真正生效）：命名互斥量 `Local\LexiCode.SingleInstance`；重复启动时向托盘窗口发送私有消息 `WM_APP + 2`（托盘未就绪时按窗口标题兜底）激活已有窗口后退出 |
| `src/app.rs` | egui 界面：查词 / 生词本 / 设置三个页签；后台线程与 `mpsc` channel；热键监听线程内取词并恢复窗口；托盘消息轮询、关闭拦截（隐藏到托盘）与退出；Markdown 渲染 |
| `src/hotkey.rs` | 全局热键的解析、格式化与注册错误中文文案（默认 `Ctrl+Alt+D`） |
| `src/tray.rs` | 系统托盘（仅 Windows）：托盘图标、左键/双击打开、右键菜单「打开 LexiCode / 退出」、隐藏时 `EmptyWorkingSet` 降低后台占用；托盘窗口接收单实例的显示请求（`WM_APP + 2`）；非 Windows 为空实现 |
| `src/autostart.rs` | 开机自启动：读写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值（`"<exe>" --minimized`） |
| `src/llm.rs` | OpenAI 兼容 `/chat/completions` 客户端：`explain()` 与 `ping()`，系统提示词，`thinking` 开关与输出截断提醒 |
| `src/term.rs` | 词条规范化（保留泛型尖括号）、标识符拆分、TTS 朗读形式 |
| `src/capture.rs` | 等待修饰键松开后模拟 `Ctrl+C`、读取剪贴板、还原原剪贴板纯文本与来源判定 |
| `src/tts.rs` | PowerShell + `System.Speech` 朗读（无控制台窗口；支持停止；最后一个 `Speaker` 释放时结束朗读子进程） |
| `src/wordbook.rs` | SQLite 生词本与 CSV / Anki / TXT 导入导出（识别导出 CSV 的时间列；Anki 仅跳过元信息行；TXT 支持 block/TSV/词表三种导入） |
| `src/settings.rs` | `settings.json` 读写（含 `thinking`、`pinned`、`fixed_size`、`hotkey`、`start_with_windows`）与数据目录 |
| `assets/make_icon.py` | 生成应用图标（Pillow；输出 `lexicode.ico`、`lexicode-256.png`、`icon-64.rgba`） |
| `assets/lexicode.ico`、`assets/lexicode-256.png`、`assets/icon-64.rgba` | 应用图标资源：多尺寸 ico（exe/快捷方式/托盘）、README 预览图、窗口图标原始 RGBA |
| `build.rs` | 构建脚本：调用 Windows SDK `rc.exe` 把 `assets/lexicode.ico` 编译进 exe（缺失时 warning 并跳过） |
| `tests/*.rs` | 集成测试（5 个文件共 40 个用例）：通过 `lexicode` 库公开接口覆盖配置、标识符处理、生词本与导入导出、TXT、回归场景（离线） |
| `CHANGELOG.md` | 未发布版本的变更记录（Keep a Changelog 风格） |
| `.github/workflows/ci.yml` | GitHub Actions CI：在 `windows-latest` 上执行 `fmt --check`、`clippy -D warnings`、`test`、`build`（均带 `--locked`）；已随仓库推送，运行结果未在本文档中核实 |
| `.github/workflows/release.yml` | 发布工作流：推送 `v*` tag 时构建 release、打包 `lexicode-v<version>-windows-x64.zip` 与 `.sha256` 并创建 GitHub Release；尚未发布过 Release |

### 常用命令

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release
```

- `cargo fmt --all -- --check` 只检查格式，不改文件（适合 CI）。
- 当前基线（2026-12-20 00:16 本地实测）：`cargo test` **92 passed**（52 单元 + 40 集成）、`cargo fmt --all -- --check` 与 `cargo clippy --all-targets -- -D warnings` 通过；`cargo build --release` 通过（当前 exe 11,807,744 B，文件时间 2026-12-20 00:16:36），最新功能真机验证见「项目状态」。上述记录来自本地开发过程，**本文档撰写时未运行 `cargo`**，复核请以本机实际输出为准。
- 首次 `cargo run --release` 需要下载依赖并编译，耗时较长。
- 重新生成图标（可选，需要 Python + Pillow）：

```powershell
py -3 assets/make_icon.py
```

  脚本会覆盖 `assets/lexicode.ico`、`assets/lexicode-256.png` 与 `assets/icon-64.rgba`；字体取自系统 `segoeuib.ttf` 与 `msyhbd.ttc`，仅面向 Windows。

### 持续集成与发布

- **CI**（`.github/workflows/ci.yml`）：在 push 到 `main`、Pull Request 或手动触发时，于 `windows-latest` 依次执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`；不读取任何 secrets，不调用真实 LLM。仓库已推送，**CI 运行结果未在本文档中核实**，请以 GitHub Actions 页面为准。
- **Release**（`.github/workflows/release.yml`）：推送 `v*` tag 时构建 release，并校验 tag 版本（`v0.1.0` → `0.1.0`）与 `Cargo.toml` 的 `package.version` 一致；随后生成 `lexicode-v<version>-windows-x64.zip`（根目录包含 `lexicode.exe`、`LICENSE`、`README.md`）及同名 `.sha256`，并创建 GitHub Release。打包逻辑已在本地用 release exe 实测，**工作流尚未实跑，项目也尚未真正发布过 Release**（当前没有可下载的预编译包）。

### 测试

- 单元测试位于 `src/` 各模块的 `#[cfg(test)]` 中，共 52 个：`app` 4、`autostart` 2、`capture` 6、`hotkey` 9、`llm` 7、`settings` 3、`single_instance` 1、`term` 6、`wordbook` 14，覆盖标识符拆分与泛型尖括号保留、提示词构造、错误解析、`thinking` 请求体构造与端点判断、SQLite upsert、CSV/Anki/TXT 往返与转义、剪贴板取词判定与来源、热键解析/错误文案、自启动命令、环境变量 Key 不落盘、窗口与热键设置兼容、单实例互斥量独占与释放后可重新获取、捕获文本清理与 Markdown 预览等。
- 集成测试位于 `tests/`，共 40 个：`term_integration.rs`（10）、`wordbook_integration.rs`（12）、`settings_integration.rs`（6）、`regression_integration.rs`（6）、`txt_integration.rs`（6），通过 `lexicode` 库的公开接口覆盖配置默认值与 `endpoint()`、标识符处理、SQLite 持久化、导入导出与回归场景；其中 `txt_integration.rs` 覆盖桌面风格 TSV、block 往返保留 Markdown/标记行/转义行、纯词列表、重复导入更新不重复、词条中制表符/换行转义、缺失文件报错；`regression_integration.rs` 覆盖 CSV 导出再导入解释完全相等（`==`）与多次往返稳定、`word`/`term` 数据行保留、Anki 保留 `#define`/`#include` 并跳过 6 个元信息头、`Settings.thinking` 序列化与默认 `false`、旧 `settings.json`（无 `thinking` 字段）反序列化。集成测试约定只新增 `tests/*.rs`，不改 `src/` 去迁就测试。
- 2026-12-20 00:16 本地 `cargo test` 记录：**92 passed**（52 单元 + 40 集成），exit=0；`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 与 `cargo build --release` 通过。上述结果来自本地开发记录，本文档作者未运行 `cargo`，重新运行请以实际输出为准。
- 测试**离线**运行：不调用真实 LLM 或需要 API Key 的外部接口；需要数据库的测试使用内存 SQLite（`Wordbook::open_in_memory()`）或临时目录下的独立文件，需要文件的测试在结束时清理。
- 修复 bug 或新增功能时请补充对应测试；不要用真实 Key 写测试。

## 贡献

欢迎提交 Issue 和 PR。参与方式、开发环境、提交信息规范与测试要求见 [CONTRIBUTING.md](CONTRIBUTING.md)。未发布版本的变更记录见 [CHANGELOG.md](CHANGELOG.md)。

- 提 Bug 或功能建议请使用 Issue 模板：[Bug 报告](.github/ISSUE_TEMPLATE/bug_report.md) / [功能建议](.github/ISSUE_TEMPLATE/feature_request.md)。
- 请不要在 Issue、PR、截图或日志中贴出 API Key、`settings.json` 内容、`wordbook.db` 或私人文本。
- 任何贡献默认按 MIT License 授权。

## License

[MIT](LICENSE) © 2026 LexiCode contributors
