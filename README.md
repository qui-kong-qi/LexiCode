# LexiCode

**AI 编程词典 · Windows 桌面取词翻译** —— 在任意应用里选中标识符、单词或整句，按一下 `Ctrl+Alt+D`，拆解 `camelCase` / `snake_case`，按「编程语境」解释、翻译、朗读、收藏。

[![CI](https://github.com/qui-kong-qi/LexiCode/actions/workflows/ci.yml/badge.svg)](https://github.com/qui-kong-qi/LexiCode/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/qui-kong-qi/LexiCode?color=2563eb)](https://github.com/qui-kong-qi/LexiCode/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/qui-kong-qi/LexiCode/total?color=0ea5e9)](https://github.com/qui-kong-qi/LexiCode/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-22c55e.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078d4)](https://github.com/qui-kong-qi/LexiCode/releases)

简体中文 | [English](README.en.md)

<a href="https://github.com/qui-kong-qi/LexiCode/releases/latest"><img src="docs/images/social-preview.png" alt="LexiCode — AI 编程词典 · Windows 桌面取词翻译" width="880"></a>

[![demo](docs/images/demo.gif)](docs/images/demo.gif)

> **TL;DR（English）**：LexiCode is a Windows desktop AI dictionary & translator for developers — press a global hotkey over any selected identifier, word, or sentence to split `camelCase`/`snake_case`, explain it in coding context, translate, speak with TTS, and save to a SQLite wordbook. Works with DeepSeek (default) or any OpenAI-compatible API. Rust + egui, MIT.

**下载**：从 [Releases](https://github.com/qui-kong-qi/LexiCode/releases/latest) 下载 `lexicode-v0.2.0-windows-x64.zip`，解压后运行 `lexicode.exe`；首次使用在「设置」页填入 API Key（也支持 `DEEPSEEK_API_KEY` 环境变量）。需要 Windows 10/11 x64。

**LexiCode 是一个 Windows 桌面 AI 编程词典**：在任意应用里选中代码标识符、英文单词、报错或一段中英文，按一下全局热键（默认 `Ctrl+Alt+D`），它会把 `getUserById`、`XMLHttpRequest`、`Vec<T>` 这样的词先拆开再按**编程语境**解释、翻译并支持朗读，还能收进 SQLite 生词本。

## 为什么不用普通翻译插件或聊天框

普通翻译插件通常把整个 `getUserById` 当成一个陌生词直译，大模型聊天框则要切窗口、复制粘贴、每次重新交代背景。LexiCode 把「取词 → 拆分 → 编程语境解释 → 收藏/朗读」串成一次热键操作：

| 场景 | 普通翻译插件 / 聊天框 | LexiCode |
| --- | --- | --- |
| `getUserById` | 整词直译，看不出 `get` / `User` / `By` / `Id` | 拆分词根后再解释，符合代码语义 |
| `XMLHttpRequest`、`HTTPServer` | 容易把缩写切碎或译错 | 保留缩写边界：`XML` / `Http` / `Request`、`HTTP` / `Server` |
| `Vec<T>`、`Option<Vec<T>>` | 泛型尖括号常被当成标点剥掉 | 保留泛型；只剥最外层配对的 `<...>`（`<Vec<T>>` → `Vec<T>`） |
| 取词动作 | 复制 → 切窗口 → 粘贴 | 选中后按热键；优先用 UI Automation 读取选区，失败才模拟 `Ctrl+C` 并恢复原剪贴板文本 |
| 结果沉淀 | 看完即丢 | 可自动/手动加入生词本，支持 CSV / Anki / TXT 导入导出与 TTS 朗读 |

## 适合谁

- 读英文代码库、报错、文档时想快速确认术语含义的开发者；
- 刚接触编程、想弄懂 `camelCase`、`snake_case`、缩写词根与「为什么这么命名」的学习者；
- 想要一个不离开当前应用、不复制粘贴、按热键就能查词 / 翻译的 Windows 桌面工具的用户。

常见搜索词：Windows 翻译插件替代、AI 词典、编程词典、全局热键取词、划词翻译、camelCase 拆分、snake_case 命名解释、代码术语解释、报错翻译、DeepSeek 翻译工具、OpenAI 兼容词典、生词本、Anki 导出、TTS 朗读、UI Automation 取词。

## 功能

### 标识符拆分与编程语境解释

- 按 `camelCase` / `PascalCase` / `snake_case` / `kebab-case`、数字边界与缩写边界拆分：`getUserById` → `get` / `User` / `By` / `Id`，`XMLHttpRequest` → `XML` / `Http` / `Request`，`HTTPServer` → `HTTP` / `Server`。
- 规范化输入：去掉首尾空白、引号、常见中英文标点；保留泛型（`Vec<T>`、`Option<Vec<T>>` 不拆坏，`<Vec<T>>` → `Vec<T>`，`<div>` → `div`）。
- 解释走 OpenAI 兼容的 `/chat/completions` 接口（**非流式**），默认 DeepSeek（`https://api.deepseek.com` 的 `deepseek-flash`），也可改 Base URL / 模型接入任意兼容服务。
- 回答分「简洁 / 详解」两档：简洁档目标是 150–250 字并自动把实际 `max_tokens` 压到不超过 600；详解档给完整六段（一句话、词义、拆分、编程语境、作用与场景、易混与示例）。
- 「思考模式」：仅当 Base URL 指向 `api.deepseek.com` 时发送 `thinking` 字段（默认关闭）；接口若以 400/422 拒绝该字段，会去掉后重试一次。
- 解释语言可选 8 种：简体中文、English、日本語、한국어、Français、Deutsch、Español、Русский；词条、标识符与代码保持原文，只切换输出语言。
- 解释结果用内置 Markdown 渲染（标题、无序列表、行内粗体与行内代码；不渲染表格、代码块、链接、有序列表）。

### 整句 / 文本翻译

- 输入是一段文本（含中文句读 `。！？；，、`，或按空白分词 ≥ 2 项）时自动进入**文本模式**：查词页按钮变为「解释 / 翻译」「重新解释 / 重新翻译」，输出「翻译 + 要点 + 术语说明」三段。
- 文本上限 2000 字符；文本翻译**不**拆词、**不**写入生词本、**不**自动保存、**不**进入查询缓存。
- 非文本的词条上限 200 字符。

### 查询缓存与用量统计

- 成功的词条解释会按 `词条 + 回答档位 + 模型 + 解释语言 + 提示词版本` 缓存到 SQLite（`PROMPT_VERSION = "v3-2026-12-20"`）。
- 查词顺序：先查生词本（有解释就直接显示），再查查询缓存，最后才请求模型；缓存命中时状态栏显示「缓存命中（0 token）」，用量行显示「缓存命中（0 token）」。
- 被 `max_tokens` 截断（`finish_reason = length`）的回答仍可显示，但会在末尾追加截断提醒，且**不写入缓存**；输出为空时直接报错并提示调大 `max_tokens`。
- 「重新解释 / 重新翻译」会绕过生词本和缓存，强制重新请求模型；点击「加入生词本」时使用当前显示的结果。
- 「查询与缓存」统计展示今日/累计查询次数与输出 token；缓存的命中计数单独保存在 `lookup_cache` 表。生词本直接命中的词条不计入查询次数；缓存命中和整句翻译会记入查询统计（缓存命中按 0 token 记）。
- 设置页可「清除查询缓存」（不影响生词本与查词统计）和「清除音频缓存」。

### 生词本与导入导出

- 生词本与查询缓存、查词统计共用数据目录下的 `wordbook.db`（SQLite，内置 `rusqlite` bundled）。
- 词条以 `term` 唯一（大小写不敏感，ASCII `NOCASE`），重复导入/upsert 只更新解释与更新时间，不重复新增。
- 生词本页支持：按词条搜索（不搜解释）、查看、朗读、停止朗读、删除；导入 CSV / Anki / TXT；导出 CSV / Anki / TXT。
- CSV、Anki、TXT 的格式与转义规则见[导入导出格式](#导入导出格式)；三种格式都可以往返导入导出。

### 朗读

- 使用 Windows 自带的 PowerShell + `System.Speech`（SAPI）朗读；子进程带 `CREATE_NO_WINDOW`，不闪控制台窗口；界面关闭或切换朗读时自动终止朗读子进程（`Drop` 也会清理）。
- 多词标识符按拆分结果用空格连接后朗读（`getUserById` → “get User By Id”）；中文按默认语音，纯英文尽量选 en-US 语音。
- 「缓存朗读音频」（`tts_cache`，默认开启）：首次把朗读生成 WAV 存到 `<数据目录>\audio\<哈希>.wav`，之后用 `PlaySound` 异步播放，更快且可离线重播；关闭后每次都用 PowerShell 即时朗读、不写缓存。
- 查词页与生词本页都有「停止朗读」按钮；设置页可「清除音频缓存」（只删缓存目录顶层的 `.wav` / `.mp3`，不影响生词本）。

### 取词：全局热键、UIA 与剪贴板

- 默认全局热键 `Ctrl+Alt+D`，可在设置页「数据与热键」改键（格式：`Ctrl` / `Alt` / `Shift` / `Win` + 主键 `A–Z` / `0–9` / `F1–F12`，至少一个修饰键，如 `Ctrl+Shift+F9`）；点「应用」立即切换并写盘，保存设置时若热键框有变化也会先切换。
- 取词顺序：
  1. 先尝试 **UI Automation** 读取焦点元素（及其最多 6 层父元素）的文本选区（TextPattern）；命中就直接用，不读写剪贴板、不发送 `Ctrl+C`。
  2. UIA 未命中或超过预算（最多等 500ms）时，回退到模拟 `Ctrl+C`：先等 Ctrl/Alt/Shift/Win 松开（最多 800ms），记录剪贴板原文，发送复制，读取新选区文本，再把**纯文本**剪贴板原文写回。
  3. 没取到选区但剪贴板里已有文本时，沿用旧剪贴板内容，并在状态栏提示「没有取到选区，已沿用剪贴板内容「…」」。
- 热键在窗口隐藏到托盘或最小化时也可用：取词完成后会恢复/显示窗口并置前。
- 查词页另有「从剪贴板取词」按钮，不依赖热键；取到文本后同样会做规范化/文本判定。
- **热键冲突提示卡**：热键被占用或热键管理器初始化失败时，窗口顶部会出现提示卡，提供「重试注册」「更换热键」「关闭提示」，并列出可能占用的进程（来自你的白名单）；默认不结束任何进程，只有你填写了白名单、点「关闭它们并重试」并再次确认后，才会结束名单里正在运行的进程。
- 热键冲突白名单（`conflict_processes`）：逗号/分号/换行分隔的 exe 名，可写 `YoudaoDict`、`YoudaoDict.exe` 或完整路径，保存时统一成小写 basename 并自动补 `.exe`；核对与结束进程时会跳过 LexiCode 自身。

### 托盘、单实例、开机自启与图标

- 点窗口关闭按钮时隐藏到系统托盘并尽量释放工作集内存（`EmptyWorkingSet`）；托盘图标左键/双击「打开 LexiCode」，右键菜单「打开 LexiCode」「退出」；只有托盘「退出」才真正结束进程。托盘创建失败时关闭窗口会直接退出。
- `--minimized` 启动时只驻留托盘不显示主窗口（开机自启即用此参数）。
- 开机自启（`start_with_windows`，默认关闭）写当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `LexiCode` 值，命令为 `"<exe 完整路径>" --minimized`，不需要管理员权限。
- 单实例：用命名互斥量 `Local\LexiCode.SingleInstance` 保证只有一个实例；重复启动会激活已有窗口（优先给托盘窗口发显示消息，兜底按窗口标题恢复）后直接退出，不会再开窗口、注册热键或占托盘。
- `assets/lexicode.ico` 是多尺寸图标，`build.rs` 在 Windows 上用 Windows SDK 的 `rc.exe` 把图标与 VERSIONINFO 资源编进 exe；找不到 `rc.exe` 时只给出警告并跳过图标资源。`assets/make_icon.py` 是图标生成脚本（Pillow）。

### 外观、界面语言与窗口

- 主题 `auto` / `light` / `dark`（默认 `auto`，跟随 Windows 深浅色）；保存设置后立即生效，页面使用自绘配色（深色/浅色两套）。
- 界面语言 `zh-CN` / `en-US`（默认简体中文）；主要界面文案（页签、按钮、状态栏、设置页、提示卡、空态等）支持中英双语，保存后立即切换。
- 顶栏「置顶 / 已置顶」按钮切换窗口置顶并立即写盘；设置页可勾选「窗口置顶」「固定窗口大小」（保存后生效，固定大小时禁用缩放与最大化）。
- 图标、主题、界面语言与窗口设置都在设置页「外观」「窗口」「启动」区完成。

### 数据目录

- 默认数据目录 `%APPDATA%\LexiCode`；可在设置页「数据目录」选择其他绝对路径，或设环境变量 `LEXICODE_DATA_DIR`（优先级：`LEXICODE_DATA_DIR` > `settings.data_dir` > 默认目录）。`settings.json` 本身永远留在 `%APPDATA%\LexiCode`。
- 保存设置时若数据目录变了：创建目标目录并探测可写；目标已有 `wordbook.db` 就沿用目标现有数据（覆盖式切换，不合并）；否则把当前 `wordbook.db`（含 `-wal` / `-shm`）与 `audio` 缓存复制到新目录。**旧目录保留不删**；切换失败（打不开新库）会回到旧目录并提示。

## 截图

以下截图来自 v0.2.0 真机 E2E（Windows 11；测试使用隔离配置与测试数据，界面文案为简体中文，另附英文界面一例；不含 API Key 或真实用户数据）：

| 查词 · 简洁档（含 usage 行） | 查词 · 详解档 | 查询缓存命中（0 token） |
| --- | --- | --- |
| ![查词 · 简洁档](docs/images/compact.png) | ![查词 · 详解档](docs/images/detailed.png) | ![查询缓存命中](docs/images/cache-hit.png) |

| 主界面（深色） | 英文界面（浅色） | 热键冲突提示卡 |
| --- | --- | --- |
| ![主界面](docs/images/main-dark.png) | ![英文界面](docs/images/light-en-result.png) | ![热键冲突提示卡](docs/images/hotkey-conflict.png) |

设置页（顶部 / 中部 / 底部）：

![设置页 · 顶部](docs/images/settings-top.png)
![设置页 · 中部](docs/images/settings-mid.png)
![设置页 · 底部](docs/images/settings-bottom.png)

## 快速开始

### 环境要求

- Windows 10 / 11（x64 为主；热键、UIA、SAPI 朗读、托盘、自启、单实例等均依赖 Windows）。
- Rust stable 与 **MSVC** 工具链（`rustup` 安装；需要 Visual Studio Build Tools 的 C++ 组件）。
- 运行与朗读需要系统自带的 `powershell.exe` 与 SAPI 语音；Windows 10/11 默认具备。
- `rc.exe`（Windows SDK）可选：只在构建时嵌入 exe 图标与版本信息，缺失时仅警告。
- 不需要 Node.js、Python 或额外运行时；构建依赖由 Cargo 拉取（`rusqlite` bundled 会编译 SQLite）。

### 运行

```powershell
# 在仓库根目录
cargo run --release --locked
```

- 首次构建会下载并编译依赖，耗时数分钟；产物为 `target/release/lexicode.exe`。
- 也可以用 `cargo run --release`（不锁定依赖版本）；`--minimized` 可让程序启动后直接驻留托盘：`cargo run --release -- --minimized`。
- 当前仓库为 Windows 桌面应用，无安装包；直接运行 exe 即可。不要与 `cargo build` / `cargo test` 同时跑多个 Cargo，以免抢 `target/` 锁（见 [CONTRIBUTING.md](CONTRIBUTING.md)）。

### 第一次使用

1. 启动后切到「设置」，在「模型接口」填 API Key（以 `sk-` 开头的占位示例，不要在聊天或 issue 里贴真实 Key），默认 Base URL 与模型保持不变。
2. 点「保存并测试连接」；成功时状态栏显示「连接成功：API Key、Base URL 与模型都可用」，失败会给出接口错误。
3. 切到「查词」：输入 `getUserById` 回车，或到任意应用选中文本后按 `Ctrl+Alt+D`。
4. 想自动收录就打开「自动加入生词本」，或在结果下方点「加入生词本」。

## 配置

### 配置文件字段

`settings.json` 位于 `%APPDATA%\LexiCode\settings.json`（当前用户的 Roaming 应用数据目录；下文统一用 `%APPDATA%` 表示）。所有字段都有默认值，**旧配置缺字段或多出未知字段都能正常读取**，JSON 损坏或读不到时回退为默认配置。

| 字段 | 默认值 | 说明 |
| --- | --- | --- |
| `api_key` | `""` | OpenAI 兼容接口的 API Key；为空时尝试环境变量 `DEEPSEEK_API_KEY` 兜底 |
| `base_url` | `https://api.deepseek.com` | 接口 Base URL；末尾带不带 `/chat/completions` 都可以（见下） |
| `model` | `deepseek-flash` | 请求里使用的模型名；以你的账号/服务商实际可用模型为准 |
| `max_tokens` | `800` | 单次最大输出 token（设置页滑块范围 200–4000；简洁档实际发送值不超过 600；整句翻译与详解档用设置值） |
| `temperature` | `0.2` | 采样温度（设置页滑块 0.0–1.5） |
| `auto_save` | `false` | 解释成功后自动写入生词本（文本翻译不会自动保存） |
| `thinking` | `false` | 思考模式；仅对 `api.deepseek.com` 发送 `thinking` 字段，被 400/422 拒绝时去掉重试一次 |
| `pinned` | `false` | 窗口置顶（顶栏按钮切换后立即写盘） |
| `fixed_size` | `false` | 固定窗口大小（禁用缩放与最大化） |
| `hotkey` | `Ctrl+Alt+D` | 全局热键文本；读取时会规范化，非法值回退默认 |
| `start_with_windows` | `false` | 开机自启（HKCU Run，带 `--minimized`） |
| `answer_style` | `compact` | 默认回答档位：`compact`（简洁）/ `detailed`（详解）；非法值回退 `compact` |
| `explain_language` | `zh-CN` | 解释输出语言：`zh-CN` / `en-US` / `ja-JP` / `ko-KR` / `fr-FR` / `de-DE` / `es-ES` / `ru-RU` |
| `data_dir` | `""` | 数据目录；空 = 默认 `%APPDATA%\LexiCode`，非空必须是绝对路径 |
| `tts_cache` | `true` | 是否缓存朗读音频（WAV 到 `<数据目录>\audio`） |
| `conflict_processes` | `[]` | 热键冲突白名单（exe 名或路径；逗号/分号/换行分隔；默认空 = 绝不结束任何进程） |
| `theme` | `auto` | 界面主题：`auto` / `light` / `dark`；非法值回退 `auto` |
| `ui_language` | `zh-CN` | 界面语言：`zh-CN` / `en-US`；非法值回退 `zh-CN` |

### JSON 示例

```json
{
  "api_key": "sk-your-key-here",
  "base_url": "https://api.deepseek.com",
  "model": "deepseek-flash",
  "max_tokens": 800,
  "temperature": 0.2,
  "auto_save": false,
  "thinking": false,
  "pinned": false,
  "fixed_size": false,
  "hotkey": "Ctrl+Alt+D",
  "start_with_windows": false,
  "answer_style": "compact",
  "explain_language": "zh-CN",
  "data_dir": "",
  "tts_cache": true,
  "conflict_processes": [],
  "theme": "auto",
  "ui_language": "zh-CN"
}
```

### 环境变量

- **`DEEPSEEK_API_KEY`**：只在 `settings.json` 的 `api_key` 为空（或全是空白）时兜底使用。这样**保存设置时不会把临时环境变量里的 Key 落盘**：如果待保存的 Key 与当前 `DEEPSEEK_API_KEY` 相同，写盘前会被清空；设置页会显示提示「当前 API Key 来自环境变量 DEEPSEEK_API_KEY：只在本次运行使用，保存设置时不会写进 settings.json。」用户手填的 Key 照常保存。
- **`LEXICODE_DATA_DIR`**：非空时覆盖 `data_dir` 和默认数据目录；必须是绝对路径。非法（相对路径等）时回退默认数据目录，并在设置页显示错误提示。`settings.json` 仍然固定在 `%APPDATA%\LexiCode`。

### Base URL 与 endpoint

- `endpoint()` 会先去掉 `base_url` 末尾的 `/`：若已以 `/chat/completions` 结尾就原样使用，否则追加 `/chat/completions`。
- 例：`https://api.deepseek.com` → `https://api.deepseek.com/chat/completions`；`https://api.deepseek.com/chat/completions` 保持不变；`https://api.openai.com/v1` → `https://api.openai.com/v1/chat/completions`。
- 请求为同步阻塞 HTTP（`reqwest` blocking），连接超时 15 秒、总超时 120 秒；请求体含 `stream: false`，即**非流式**。

### 兼容性

- 读取时自动补全空白的 `base_url` / `model` 为默认值；`max_tokens` 过小（如 0）实际发送时会兜底为至少 1（设置页滑块范围 200–4000）；JSON 字段类型写错导致整份配置解析失败时，会整体回退为默认配置。
- 不认识的字段会被忽略；缺失的新字段用默认值（例如没有 `thinking` 的旧配置按关闭处理）。

## 数据位置

| 路径 | 内容 |
| --- | --- |
| `%APPDATA%\LexiCode\settings.json` | 配置；**无论数据目录怎么改都固定在这里** |
| `<数据目录>\wordbook.db` | SQLite：生词本（`words`）、查询缓存（`lookup_cache`）、查词统计（`lookups`） |
| `<数据目录>\audio\*.wav` | 朗读音频缓存（`tts_cache = true` 时生成） |
| `<数据目录>` | 默认等于 `%APPDATA%\LexiCode`；可被 `data_dir` 或 `LEXICODE_DATA_DIR` 覆盖 |

- `%APPDATA%` 不存在时，默认目录会回退到 `%USERPROFILE%\.lexicode`（再退到 `$HOME/.lexicode` 或当前目录 `./.lexicode`）。
- 数据目录迁移（保存设置时）只复制数据库与 `audio` 缓存，不删除旧目录；目标已有 `wordbook.db` 则直接使用目标现有数据，不做合并。
- 查询缓存与查词统计都在 `wordbook.db` 里，所以「清除查询缓存」只清 `lookup_cache` 表，不影响生词本与 `lookups` 统计。

## 使用说明

### 热键取词流程

1. 在浏览器、编辑器、终端等任意应用里选中一个词、标识符、报错或一段文本。
2. 按 `Ctrl+Alt+D`（若你改过键，按新的组合）。
3. 程序优先用 UI Automation 读取当前焦点元素的选区；取不到则回退到模拟 `Ctrl+C`，读取新复制的内容后恢复剪贴板里的纯文本原文；若没取到选区，则沿用剪贴板原有文本并在状态栏提示。
4. 窗口自动恢复/显示并置前（窗口在托盘或最小化时也可用），按规则进入词条解释或整句翻译；结果区顶部显示本次档位与 token 用量（或缓存命中 0 token）。
5. 取词结果若是词条，可点「加入生词本」；开启 `auto_save` 时成功的词条解释会自动入库。

说明：界面不会告诉你本次是 UIA 还是 `Ctrl+C` 取的词；两者都不会主动把选区文本写进剪贴板（`Ctrl+C` 回退路径只做「读、还原」）。在管理员权限窗口、禁止复制的应用、远程桌面等场景中 `Ctrl+C` 可能失败或拿到旧剪贴板内容。

### 热键冲突提示卡与白名单

- 启动或改键时若注册失败，窗口顶部会出现提示卡：显示失败原因（被占用 / 初始化失败），并列出「白名单里检测到正在运行的进程：xxx（PID n）」或说明白名单里没有正在运行的进程。
- 卡片按钮：「重试注册」（再注册一次当前热键）、「更换热键」（跳到设置页「数据与热键」）、「关闭提示」（仅隐藏本次提示）。
- 填写了白名单且检测到对应进程时，可点「关闭它们并重试」→ 二次确认「确认结束这些进程并重试注册？」→「确认关闭」/「取消」；确认后只结束白名单中正在运行且匹配的进程（跳过自身与 PID 0/4），随后重试注册。默认白名单为空时**绝不会结束任何程序**。
- 关闭提示卡后，热键仍未生效时状态栏右侧会显示「热键 Ctrl+Alt+D（未生效）」；「从剪贴板取词」仍可用。
- 在设置页「数据与热键」输入新组合后点「应用」（或保存设置时自动尝试切换）；非法/被占用会保留旧热键并给出错误。热键格式：修饰键 `Ctrl` / `Alt` / `Shift` / `Win` + 主键 `A–Z` / `0–9` / `F1–F12`，至少一个修饰键。

### 查词页

- 输入框：输入单词、标识符或一段文本，回车或点「解释 / 翻译」发起查询；查询中按钮显示「查询中…」并禁用重复提交。
- 当输入像代码标识符且能拆分出多个词时，输入框下方显示「拆分」与各词 chips。
- 「回答」分段（简洁 / 详解）只在词条模式下显示；文本模式不显示该切换（文本翻译按设置里的默认 `answer_style` 发送）。切换档位时，如果当前结果正是该词，会自动重新请求；否则在下次点「解释」时生效。
- 结果区按钮：
  - 「朗读」：把当前词条按拆分后的读法交给 TTS；文本模式朗读原文；有音频缓存时优先播放缓存。
  - 「停止朗读」：停止当前播放并结束朗读/生成子进程。
  - 「加入生词本」：把当前词条与解释写入生词本（文本模式禁用）；已收录时显示「已在生词本」。
  - 「重新解释 / 重新翻译」：绕过生词本与查询缓存，强制重新请求模型；使用当前显示的词条/文本。
  - 「复制解释」：把结果 Markdown 复制到剪贴板。
  - 「从剪贴板取词」：读取剪贴板文本（空则提示），再按词条/文本规则处理；不依赖热键是否可用。
- 首次查生词本里已有的词条时，直接显示生词本里的解释（不消耗 token）；点「重新解释」才会请求模型并刷新。
- 空态有「怎么用」三步提示；首次使用记得先去「设置」填 API Key。
- 用量行示例：`简洁 · 本次输入 312 / 输出 184 tokens（缓存命中 96）`、`详解 · 缓存命中（0 token）`、`整句翻译 · 本次输入 … / 输出 … tokens`。

### 生词本页

- 搜索框按词条（不区分大小写，只匹配 `term`，不搜解释）即时过滤；右上显示「共 N 条」。
- 每条词条卡片显示：词条、更新时间、解释前 90 字预览，以及「查看」「朗读」「删除」。
- 「查看」：切回查词页并显示该词条（标记为已在生词本），可再点「重新解释」刷新。
- 「朗读」：按拆分后的读法朗读该词条；页面同样有「停止朗读」。
- 「删除」：立即从数据库删除，**没有确认框**，当前也没有撤销/回收站。
- 导入：「导入 CSV」（筛选 `.csv`）、「导入 Anki」（筛选 `.txt` / `.tsv`）、「导入 TXT」（筛选 `.txt` / `.tsv`）；导入按词条 upsert，已有词条会被更新解释而不是重复新增；成功后状态栏显示导入条数。
- 导出：「导出 CSV」（默认文件名 `lexicode-wordbook.csv`）、「导出 Anki」（`lexicode-anki.txt`）、「导出 TXT」（`lexicode-wordbook.txt`），走系统文件对话框，导出后会提示条数。

### 设置页

从上到下依次为：

1. **外观**：主题（跟随系统 / 浅色 / 深色）与界面语言（简体中文 / English）；保存后立即切换，主题选「跟随系统」时会跟随 Windows 深浅色变化。
2. **模型接口**：API Key（密码框，可点「显示」查看）、Base URL、模型、`max_tokens` 滑块 200–4000、`temperature` 滑块 0.0–1.5、自动加入生词本、思考模式、默认回答档位（简洁 / 详解）、解释语言、窗口置顶、固定窗口大小、开机自动启动（静默到托盘）。
3. **朗读**：缓存朗读音频开关。
4. 按钮行：「保存设置」「恢复默认」「保存并测试连接」；「恢复默认」只重置当前编辑值（未保存），「保存并测试连接」会先保存再发一次 `ping`（`max_tokens=1`）。
5. **数据与热键**：数据目录（输入框 + 「更改目录…」+「恢复默认」+「打开目录」，下方显示当前生效目录及其来源）、全局热键（输入 + 「应用」+ 当前生效）、热键冲突白名单、设置文件与生词本的实际路径。
6. **查询与缓存**：查询/输出 token 统计、查询缓存条数、「清除查询缓存」「清除音频缓存」；以及 API Key 仅保存在本机 `settings.json`、环境变量 Key 不落盘的提示。

- 保存设置时的校验顺序：API Key/Base URL/模型先 trim（Base URL/模型为空回填默认）；主题、界面语言、解释语言必须合法；白名单规范化为小写 exe 名；数据目录若变化则先迁移（失败则不保存）；热键若改动则先尝试切换（失败/非法则其它设置也不保存）；随后写盘、应用主题与界面语言、同步开机启动项；成功后状态栏提示设置保存位置及迁移/自启备注。
- 进入设置页会刷新一次统计与缓存条数；置顶按钮和热键「应用」是立即生效并写盘的，其余大多在「保存设置」后生效（主题/界面语言在保存后立即切换）。

### 缓存、统计与朗读缓存

- 查询缓存的 key 包含词条、回答档位、模型、解释语言、`PROMPT_VERSION`；**不包含** `thinking`、`max_tokens`、`temperature`。如果改了这些参数或提示词却想立即看到新结果，点「重新解释」强制刷新；升级提示词时靠提升 `PROMPT_VERSION` 让旧缓存自然失效。
- 只有非文本模式下、成功且未被 `length` 截断的解释才会写缓存；缓存命中记 1 次查询、0 输出 token；生词本直接命中不计查询。
- 查询缓存命中同样会显示结果但**不会**自动写入生词本（`auto_save` 只在真正请求模型并成功后触发）。
- 清除查询缓存只删 `lookup_cache`；清除音频缓存只删缓存目录顶层 `.wav` / `.mp3`；两者都不影响生词本与 `lookups` 统计。

### 数据目录迁移

- 在设置页「数据目录」输入绝对路径或点「更改目录…」选目录后点「保存设置」触发迁移：
  - 目标目录已有 `wordbook.db` → 直接使用目标现有数据（不覆盖、不合并），状态栏提示「目标目录已有 wordbook.db，已沿用目标目录现有数据（旧目录保留）」。
  - 否则复制当前 `wordbook.db`（先 checkpoint；存在 `-wal` / `-shm` 也尽力复制）与 `audio` 下的文件（尽力），提示「已复制生词本与音频缓存到新目录（旧目录保留）」；当前没有数据库时只创建空库并提示「已在新目录创建生词本」。
  - 新目录创建/写入/打开数据库失败时不会切换，留在旧目录并报错。
- 旧目录不会被删除，需要你确认无误后自行清理；`settings.json` 始终留在 `%APPDATA%\LexiCode`，不随数据目录搬走。

## 导入导出格式

三种格式都按词条 `term` 唯一做 upsert（大小写不敏感）；导出顺序按 `updated_at` 倒序（最新在前）。

### CSV

- 导出：UTF-8，含表头 `term,explanation,created_at,updated_at`；每行一个词条，解释里的换行会按 CSV 规则加引号。
- 导入：**只有第一行**可能被当作表头——若首列是 `term` / `word` / `单词` / `词条`（不区分 ASCII 大小写）就跳过；第一行不是这些词时按数据导入。后续数据行即使词条名恰好是 `word` / `term` 也会保留（所以无表头文件的第一行若词条名正好叫 `word` 或 `term`，会被当成表头跳过；建议保留导出表头，或别让首行用这些名字）。首列是词条名；解释列的规则：
  - 若该行正好 4 列且第 3、4 列都是 `YYYY-MM-DD HH:MM:SS` 形式的时间戳（即 LexiCode 自己导出的格式），只取第 2 列作为解释，**不会**把时间列拼进解释。
  - 否则把第 2 列起所有非空列用换行拼成解释（兼容简单导出：`term,explanation`）。
- CSV 往返测试覆盖含逗号/引号/换行/中文的解释，以及多次往返稳定性。

### Anki

- 导出：Tab 分隔文本，头部三行：

```text
#separator:tab
#html:true
#columns:Word	Explanation
```

- 每条为 `词条<TAB>解释`。导出时词条里的制表符/换行/回车替换为空格；解释里的制表符替换为空格、换行替换为 `<br>`。
- 导入：逐行跳过空行与 Anki 元数据行（首列以 `#separator:`、`#html:`、`#columns:`、`#notetype:`、`#deck:`、`#tags:` 开头，忽略大小写与行首空白）；**其它 `#` 开头的词条（如 `#define`、`#include`）会保留**。每行按第一个制表符拆成「词条 / 解释」，解释里的 `<br>`、`<br/>`、`<br />`（不区分大小写）还原为换行。没有制表符的行视为只有词条、解释为空。

### TXT

- 导出格式为可往返的块格式：

```text
# LexiCode 生词本 TXT v1
# 格式：每个词条以「=== 词条 ===」开头，其后到下一个标记之前是解释（Markdown），可直接编辑后再导入。

=== getUserById ===
### 一句话
读取用户……

=== borrow ===
……
```

  - 词条里的制表符/换行/回车导出时替换为空格；每个块之间空一行。
  - 解释里若某行以 `\` 开头，或看起来像下一条块头（`=== 词条 ===`），导出时在行首加一个 `\` 转义。
- 导入支持三种形态，自动识别：
  1. **块格式**：文件任意一行是块头（`=== 词条 ===`，`===` 两侧各有一个空格、中间词条非空）时按块解析；第一个块头之前的行（包括两行 `#` 说明）忽略；块内解释保留 Markdown，行首一个 `\` 会被去掉（转义还原），首尾空行会裁剪。
  2. **TSV / 制表符文本**：没有块头时逐行解析；空行跳过；以 `# `（井号 + 空格）开头的行是注释（`#define`、`#include` 这类以 `#` 开头但没有空格的词条会保留）；按第一个制表符拆成词条与解释，解释开头多余的制表符会被清掉（兼容 `词条<TAB><TAB>释义` 这种桌面生词本写法）；解释按字面读取，不做 `\n` / `\t` 反转义。
  3. **纯词表**：没有制表符的行按「只有词条、解释为空」导入。
- 导入同样按词条 upsert；已有词条会被更新解释；只要文件里任意一行看起来像块头（`=== 词条 ===`），整个文件就按块格式解析；因此词条名恰好是这种形状时由导出时的 `\` 转义来保证往返。

## 项目状态（0.2.0）

> - **版本**：`Cargo.toml` 为 `0.2.0`；v0.2 的改动已提交到 `main`（`7e8f80f`），并已打 `v0.2.0` tag 发布 GitHub Release（预编译包 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256`，2026-12-20）。
> - **测试与构建**（2026-12-20，本地记录）：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release --locked` 全绿；**157 passed = 117 单元 + 40 集成**；release 产物 `target/release/lexicode.exe`（12,114,944 字节，2026-12-20 12:13:20 构建，SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6`）；exe 的 VERSIONINFO（FileVersion / ProductVersion）为 `0.2.0`，由 `build.rs` 从 `CARGO_PKG_VERSION` 读取。
> - **单实例（C-续4）**：已完成（2026-12-20 真机验证通过：重复启动会激活已有窗口；关闭到托盘、最小化、`--minimized` 场景均只保留一个进程）。C-续4 剩余的热键注册失败提示卡 / 重试 / 换键已在 v0.2 中实现（真机状态见下方「真机验证」）。
> - **真机验证**：已通过——设置页滚动与数据目录行换行、真实整句翻译与布局、主题/界面语言切换并持久化、English 界面、简洁/详解与 usage 行、缓存命中 0 token、解释语言 en-US、TTS 音频缓存与停止、数据目录迁移与清除缓存、热键冲突提示卡 + 白名单确认关闭 + 重试、UIA/热键取词与剪贴板恢复、单实例四项（详见 `CHANGELOG.md`）。
> - **CI / Release**：工作流已跑通：`7e8f80f` 的 CI 运行成功（fmt/clippy/test/build），`v0.2.0` tag 的 Release 运行成功并发布预编译包（Actions 运行 50580646101 / 50580631828）。

## 已知限制

以下均按当前实现如实列出，未实现的不会写成已实现：

- **面向 Windows，其它平台未支持/未验证**：热键、UI Automation、模拟 `Ctrl+C`、SAPI 朗读、托盘、开机自启、单实例都依赖 Windows API；非 Windows 上这些能力要么是空实现、要么返回错误提示，项目没有针对其它平台做适配或测试。
- **请求非流式**：要等模型完整返回才显示；慢模型或开启思考模式时等待较久（总超时 120 秒）。
- **UIA 取词只在开发机上做过验证，尚未在真实应用上逐一实测**：仅读取焦点元素及其最多 6 层父元素的 TextPattern 选区，超过 500ms 预算或任何失败都会回退 `Ctrl+C`；管理员权限窗口等场景可能无法读取。
- **`Ctrl+C` 回退会临时覆盖剪贴板，且只还原纯文本**：图片、富文本、文件列表等非文本剪贴板内容无法还原；取不到选区时会沿用旧剪贴板内容（状态栏有提示，但用户可能误以为取到了新选区）；在禁止复制/ Electron 自绘选区/远程桌面等场景可能失败或取到旧内容；`SendInput` 也可能被系统或安全软件拒绝。非 Windows 或未取到选区时行为同理。
- **热键**：只有一个全局热键；热键管理器初始化失败或注册被占用时热键不可用（提示卡/设置页可重试或换键）；提示卡白名单需要用户手动填写并二次确认，默认不会结束任何进程；热键组合保存在 `settings.json`，程序不会自动探测可用组合。
- **托盘**：未实现 `WM_TASKBARCREATED`，Explorer 重启后托盘图标不会自动恢复（见 `docs/ARCHITECTURE.md` 9.2）；托盘创建失败时关闭窗口即退出；托盘右键菜单与托盘提示保持中文，窗口标题固定为 `LexiCode`，不随界面语言切换。
- **界面本地化**：`ui_language = en-US` 覆盖主要界面文案，但后端模块返回的错误文本、托盘菜单、文件对话框标题/过滤器、部分内置文案仍为中文；不要在非中文系统上期待全英文体验。
- **整句翻译**：文本模式不拆词、不入生词本、不缓存、不自动保存；上限 2000 字符；文本模式不显示「简洁 / 详解」分段（沿用默认档位）。「加入生词本」在文本模式禁用。
- **查询缓存**：只缓存非截断的词条解释；缓存 key 不含 `thinking` / `max_tokens` / `temperature`，改这些参数不会自动失效；提示词变化需要靠提升 `PROMPT_VERSION` 失效；缓存命中不会触发 `auto_save`；从生词本直接读到的结果可能是旧解释，需要点「重新解释」刷新。
- **简洁档**：实际 `max_tokens` 上限 600，即使设置里调到 4000 也不会用满；被截断的结果不会写缓存并会在结果末尾提示。
- **生词本**：搜索只匹配词条不匹配解释；删除无确认、无撤销；不支持在界面直接编辑解释文本（可导出后编辑再导入）；`term` 唯一性按 ASCII 大小写不敏感（SQLite `NOCASE` 只折叠 ASCII），非 ASCII 大小写不视为相同；导入 CSV/Anki/TXT 无单独的合并策略，一律按词条 upsert。
- **朗读**：依赖本机 PowerShell + SAPI 语音；纯英文会尽量选 en-US 语音，没装对应语音时用默认语音；未实现 Edge TTS 或在线语音；音频缓存仅保存 SAPI 生成的 WAV，清除缓存只删顶层 `.wav` / `.mp3`；朗读与缓存生成使用同一套等待超时，极长文本可能较慢。
- **Markdown 渲染**：只支持 `#` / `##` / `###` 标题、`-` / `*` / `•` 无序列表、行内 `**粗体**` 与 `` `code` ``；有序列表、表格、代码块、链接、图片等原样按纯文本显示。
- **数据目录**：迁移不删除旧目录、不合并目标已有数据（目标有 `wordbook.db` 就直接用目标的）；`LEXICODE_DATA_DIR` 或 `data_dir` 相对路径会被拒绝并回退默认目录；`settings.json` 不随数据目录迁移；环境变量 `LEXICODE_DATA_DIR` 非法时不会自动清空，只是回退并报错。
- **环境变量 API Key**：`DEEPSEEK_API_KEY` 只在 `settings.json` 的 `api_key` 为空时生效；保存设置时与当前环境变量相同的 Key 不会被写入磁盘（这是有意的安全行为）；若环境变量被删除或改名，之前依赖它的启动会失去 Key。
- **思考模式**：只有 Base URL 指向 `api.deepseek.com` 时才会发送 `thinking` 字段；其它兼容接口即使开启该选项也不会发送；被 400/422 以包含 `thinking` 的错误拒绝时会去掉该字段重试一次。
- **打包与发布**：没有安装包/MSI、自动更新、代码签名；直接分发 exe；`v0.2.0` 已发布 GitHub Release（`lexicode-v0.2.0-windows-x64.zip` + `.sha256`），CI/Release 均为成功；没有安装包/MSI，首次运行可能触发 Windows SmartScreen 提示。
- **其他**：无崩溃上报、无遥测、无账号系统；单实例激活在托盘消息失败时按窗口标题 `LexiCode` 兜底，改窗口标题会让兜底失效；`max_tokens` 等数值只做 UI 范围限制，手改 JSON 的极端值可能触发接口错误。

## 开发

### 常用命令

```powershell
cargo fmt --all -- --check
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --release --locked
```

- 需要 Rust stable（MSVC）与 Windows；`cargo test` 全部离线运行，不访问网络、不调用真实 LLM、不需要 API Key；测试使用内存 SQLite 或系统临时目录。
- 不要同时跑多个 Cargo 命令（会抢 `target/` 锁，见 [CONTRIBUTING.md](CONTRIBUTING.md)）；Windows 上 `src/tts.rs` 还有一个 `#[cfg(not(windows))]` 的测试，源码静态 `#[test]` 共 118 个，Windows 上运行 117 个单元测试。

### 测试分布与当前状态

2026-12-20 本地记录：**157 passed = 117 单元 + 40 集成**。

- 单元测试 117（Windows）：`app` 5、`autostart` 2、`capture` 13、`conflict` 2、`hotkey` 9、`i18n` 6、`llm` 13、`settings` 5、`single_instance` 1、`term` 8、`theme` 13、`tts` 13、`uia` 10、`wordbook` 17。
- 集成测试 40：`tests/settings_integration.rs` 6、`tests/term_integration.rs` 10、`tests/regression_integration.rs` 6、`tests/txt_integration.rs` 6、`tests/wordbook_integration.rs` 12。
- 最近一次验证（2026-12-20，本地记录）：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release --locked` 全部通过；release exe 12,114,944 字节、12:13:20 构建、SHA-256 见「项目状态（0.2.0）」。v0.2 的改动已提交到 `main`，tag 与 CI 结果以 GitHub 页面为准。
- 测试覆盖：`term` 拆分/规范化、`llm` 提示词与错误/截断/token 上限、`wordbook` 增删查/CSV/Anki/TXT 往返、`capture` 剪贴板还原决策、`uia` 选区清洗、`hotkey` 规范化与错误、`conflict` 白名单、`i18n`、`theme`、`tts` 缓存 key 与清理、`single_instance` 互斥量、`app` 取词清洗与 Markdown 行内解析、以及回归测试（CSV/Anki/TXT、thinking 默认值、旧配置兼容）。

### CI / Release

- `.github/workflows/ci.yml`：在 `windows-latest` 上跑 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`（离线、不读 secrets）。
- `.github/workflows/release.yml`：推送 `v*` tag 时在 `windows-latest` 上 `cargo build --release --locked`，打包 `lexicode-v<version>-windows-x64.zip`（含 `lexicode.exe`、`LICENSE`、`README.md`）与同名 `.sha256`，并创建 GitHub Release；tag 版本必须与 `Cargo.toml` 的 `version` 一致。
- **状态说明**：CI（提交 `7e8f80f`，run 50580646101）与 Release（`v0.2.0`，run 50580631828）均已成功；`Cargo.toml` 为 `0.2.0`，`v0.2.0` tag 已推送并发布可下载 Release 资产（`lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256` 97 B）。

### 目录结构

```text
.
├── assets/                 # 图标源文件、生成脚本（make_icon.py / make_preview.py）与多尺寸 ico
├── build.rs                # Windows 下用 rc.exe 嵌入 exe 图标与 VERSIONINFO
├── src/
│   ├── main.rs             # 入口：单实例、设置加载、热键注册、eframe 启动
│   ├── lib.rs              # 库入口（导出各模块，供集成测试使用）
│   ├── app.rs              # egui 界面与状态：查词 / 生词本 / 设置、后台线程与缓存
│   ├── llm.rs              # OpenAI 兼容 /chat/completions 客户端、提示词与回答档位
│   ├── wordbook.rs         # SQLite 生词本 + CSV/Anki/TXT + 查询缓存/查词统计
│   ├── settings.rs         # settings.json 读写、默认值、endpoint、数据目录解析
│   ├── term.rs             # 标识符拆分、规范化、文本判定、朗读形式
│   ├── capture.rs          # 取词：UIA 优先，回退模拟 Ctrl+C + 剪贴板还原
│   ├── uia.rs              # Windows UI Automation 选区读取与清洗
│   ├── tts.rs              # PowerShell + System.Speech 朗读与音频缓存
│   ├── theme.rs            # 深/浅色主题、跟随系统、字体与控件样式
│   ├── i18n.rs             # 界面中英双语
│   ├── hotkey.rs           # 热键解析、格式化、注册错误说明
│   ├── conflict.rs         # 热键冲突白名单与进程结束
│   ├── tray.rs             # 系统托盘图标与菜单、窗口还原
│   ├── autostart.rs        # HKCU Run 开机自启
│   └── single_instance.rs  # 命名互斥量单实例与激活旧窗口
├── tests/                  # 集成测试（离线）
├── docs/                   # 架构、提示词、UIA 调研、v0.2 路线图与分工记录；docs/images/ 为截图与演示 GIF
├── .github/                # Issue 模板、CI 与 Release 工作流
├── README.md / README.en.md / CONTRIBUTING.md / CHANGELOG.md / LICENSE
└── Cargo.toml / Cargo.lock / .gitignore
```

### 文档

- `docs/ARCHITECTURE.md`：模块划分、数据流与设计记录（含托盘 `WM_TASKBARCREATED` 未实现的说明）。
- `docs/PROMPT.md`：提示词与输出格式；`docs/uia-research.md`：UI Automation 取词调研；`docs/roadmap-v0.2.md`：v0.2 路线图与设计稿。
- `CHANGELOG.md`：版本变更记录（当前为 0.2.0 条目，2026-12-20 已发布）；`docs/issues-from-dsh.md`：测试/审查中发现的问题与交接记录。

## 贡献

欢迎提 Issue 和 Pull Request：先看 [CONTRIBUTING.md](CONTRIBUTING.md)（开发环境、`cargo fmt` / `cargo clippy` / `cargo test`、提交信息前缀、离线测试与密钥红线）。Bug 与功能建议请使用 `.github/ISSUE_TEMPLATE/` 里的模板。

- 报告 Bug 时请附：LexiCode 版本/commit、Windows 版本、复现步骤、期望与实际结果、是否使用自定义 Base URL/模型；**不要贴 API Key、settings.json 或 wordbook.db**。
- 参与开发前请先跑一遍离线检查命令，确保不联网、不依赖真实 LLM 也能测试。

## 常见问题（FAQ）

- **需要联网吗？** 查词 / 翻译需要访问你配置的 OpenAI 兼容接口（默认 DeepSeek）；生词本、设置、TTS、热键、取词全部本地完成。项目本身不收集遥测，也不会把数据发往第三方（只发给你的模型服务商）。
- **API Key 怎么填？会在哪？** 在「设置」页填写，保存在 `%APPDATA%\LexiCode\settings.json`；也可以用环境变量 `DEEPSEEK_API_KEY` 临时提供（保存设置时不会把它写入磁盘）。不要把自己的 Key 提交进仓库或贴到 Issue。
- **支持哪些模型 / 中转？** 任何 OpenAI 兼容的 `/chat/completions` 接口：改 Base URL 和模型即可；DeepSeek 官方接口额外支持「思考模式」开关。协议细节与兼容性见「配置」一节。
- **支持 macOS / Linux 吗？** 不支持。热键、UI Automation、模拟 `Ctrl+C`、SAPI 朗读、托盘、自启、单实例都依赖 Windows API。
- **为什么打开时 Windows SmartScreen 会提示？** 目前没有代码签名和安装包，直接分发 exe；可在「更多信息 → 仍要运行」继续，或自行 `cargo build --release`。
- **怎么收费？** 软件本身 MIT 免费；只有你调用模型接口时按服务商价格计费（简洁档 + 查询缓存能明显省 token）。
- **数据在哪？怎么备份 / 迁移？** 默认 `%APPDATA%\LexiCode`（`settings.json`、`wordbook.db`、`audio/`）；可在设置页「数据目录」改路径或设 `LEXICODE_DATA_DIR`，保存时复制迁移、旧目录保留。
- **怎么卸载？** 在设置页关闭开机自启、退出程序，然后删除 exe 与 `%APPDATA%\LexiCode` 即可。

## 支持这个项目

如果 LexiCode 对你有帮助，欢迎点一个 ⭐ **Star**、在 [Issues](https://github.com/qui-kong-qi/LexiCode/issues) 反馈问题或建议，或者把它分享给需要查词 / 翻译的朋友。Star 与真实使用反馈会帮助项目被更多人发现。

## License

本项目采用 [MIT License](LICENSE) 授权。Copyright (c) 2026 LexiCode contributors。
