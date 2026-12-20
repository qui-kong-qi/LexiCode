# Changelog

本文件记录 LexiCode 的显著变更。

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。`0.3.0` 是当前版本，已于 2026-12-20 发布：`main` `35841e6`、tag `v0.3.0`、GitHub Release 已发布（2026-12-20T06:15:25Z / 北京时间 14:15），预编译包 `lexicode-v0.3.0-windows-x64.zip` 5,550,054 B、`lexicode-v0.3.0-windows-x64-setup.exe` 4,088,154 B、各 `.sha256` 与 `SHA256SUMS.txt`，CI run 50589684566 / Release run 50589698117 成功。`0.2.0` 已于 2026-12-20 发布（`main` 曾为 `7e8f80f`、tag `v0.2.0`，预编译包 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256` 97 B，CI run 50580646101 / Release run 50580631828 成功）。`0.1.0` 只是开发阶段的内部版本号，从未打过 tag 或发布，不再单列。

## [0.3.0] - 2026-12-20

> 对应状态（2026-12-20 发布；构建、测试与真机记录）：`Cargo.toml` 版本 `0.3.0`；`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release --locked` 全绿；**172 passed = 132 单元 + 40 集成**；本地 release 产物 `target/release/lexicode.exe` 为 12,187,648 字节，2026-12-20 13:47:52 构建，SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`（开发机构建；Release zip 内的 `lexicode.exe` 由 CI runner 构建，以 Release 资产为准）；exe VERSIONINFO 的 FileVersion / ProductVersion 为 `0.3.0`（`build.rs` 从 `CARGO_PKG_VERSION` 读取）。
>
> 仓库与发布：v0.3 的改动已提交并推送，`main` = `35841e6`（`35841e6d76322939e37dc6bd92fa248ce0f80f3d`，「feat: v0.3.0 - streaming SSE output, online TTS voices, NSIS installer with optional code signing」）；tag `v0.3.0` 已推送到同一提交；**CI run 50589684566 与 Release run 50589698117 均成功**（https://github.com/qui-kong-qi/LexiCode/actions/runs/50589684566 、https://github.com/qui-kong-qi/LexiCode/actions/runs/50589698117 ），runner 上的 NSIS 构建、校验文件与 Release 发布步骤均实跑成功；**GitHub Release `v0.3.0` 已发布**（2026-12-20T06:15:25Z，北京时间 14:15，非 draft、非 prerelease：https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 ）。Release 资产（已下载并核对 SHA-256 全部匹配）：`lexicode-v0.3.0-windows-x64.zip` 5,550,054 B（SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`）、`lexicode-v0.3.0-windows-x64-setup.exe` 4,088,154 B（SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`）、`lexicode-v0.3.0-windows-x64.zip.sha256` 97 B、`lexicode-v0.3.0-windows-x64-setup.exe.sha256` 103 B、`SHA256SUMS.txt` 203 B。本地另用 `makensis` 实测安装包：`lexicode-v0.3.0-windows-x64-setup.exe` 4,086,729 B（2026-12-20 13:54:07），与 runner 产物 4,088,154 B 略有差异（环境/NSIS 版本差异，两者均成功）；静默安装/启动/卸载后文件、快捷方式、HKCU 卸载项（DisplayVersion 0.3.0）与 `%APPDATA%\LexiCode` 保留均符合预期。**未配置签名证书**：runner 走「未配置 → warning → 发布未签名产物」路径，发布产物未签名（SmartScreen 提示），签名路径未用真实证书验证（仅有 workflow 代码）。
>
> 真机验证（2026-12-20）：流式逐字输出（约 1.5s 时已显示半段内容 +「正在生成」spinner，4.9s 完成，usage 行与缓存照常）、重复查询缓存命中、`tts_engine=auto` 短英文 `getUserById` 使用「在线音色 · 有道」并写入 `*.mp3`（5,184 B）、`tts_engine=baidu` 中文「异步编程」使用「在线音色 · 百度」并写入 `*.mp3`（12,384 B）、停止朗读正常、设置页「朗读引擎」下拉切换并保存（`tts_engine=auto` 落盘）、zh/dark 设置页无裁剪。

### 新增

- **流式输出（SSE）**：`src/llm.rs` 保留非流式 `explain()` / `explain_text()`，新增 `explain_stream(settings, term, style, on_delta)` 与 `explain_text_stream(settings, text, on_delta)`；请求带 `stream: true` 与 `stream_options: { "include_usage": true }`，解析 `data:` 行、`[DONE]`、末尾只带 usage 的 chunk 与流内 error 对象。`src/app.rs` 后台线程逐段发送 `WorkerMsg::Delta { seq, term, text }`，结果区边收边渲染；`lookup_seq` 保证换词后丢弃旧流；等待首段时结果区显示 spinner 与「模型思考中… / 模型翻译中…」，收到首段后状态栏显示「正在生成「term」…」、结果区显示「正在生成…」；流式期间「加入生词本」「重新解释 / 重新翻译」禁用；中途出错保留已生成部分并提示「生成中断：{e}（已保留已生成的部分内容）」；完成后照常写 `lookups` / `lookup_cache` 并显示 usage 行。`PROMPT_VERSION` 仍为 `v3-2026-12-20`。
- **在线 TTS 音色（百度 / 有道）**：Edge TTS 端点在本机网络下 TLS 握手被重置（不可用），改用百度/有道公开 HTTP MP3 接口 + Windows MCI（`mciSendStringW`，feature `Win32_Media_Multimedia`）播放，全程不需要 API Key；失败自动回退 SAPI。`src/tts.rs` 新增 `TtsEngine { Auto, Baidu, Youdao, Sapi }`（`parse` 忽略大小写/空白，未知值回退 `Auto`；`as_str`、`label`）、`UsedVoice { Baidu, Youdao, Sapi }`（`label` 中文标签）与 `Speaker::speak_with_options(text, use_cache, engine) -> Result<UsedVoice, String>`；回退顺序：`Sapi` 或 `tts_cache = false` → SAPI；`Auto` 短英文（≤60 个可打印 ASCII 字符）有道→百度，否则百度；`Baidu`：百度；`Youdao`：有道→百度；全部在线失败 → SAPI；`stop()` / 退出 / 新朗读会停掉在线播放；下载中断不写缓存。在线 MP3 缓存写 `<数据目录>/audio/<hash>.mp3`（按在线音源分域 key），SAPI 仍为 `sapi-wav-v1` 域 WAV；`is_plausible_mp3` 校验（ID3/帧同步、>512 字节、非 JSON）；`.tmp` + rename 原子写；坏缓存自动删除并重试下一候选；`clear_audio_cache` 同时停播并清理 `.wav` / `.mp3`。
- **安装包与可选代码签名**：新增 `installer/lexicode.nsi`（NSIS Unicode，按当前用户安装到 `%LOCALAPPDATA%\Programs\LexiCode`，无需管理员；开始菜单 + 桌面快捷方式；写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode` 卸载项；卸载删除程序/快捷方式/卸载项但保留 `%APPDATA%\LexiCode`）；`.github/workflows/release.yml` 的 `v*` tag 发布流程扩展为：构建 release → 校验 tag 与 `Cargo.toml` 版本 → 可选签名（Secrets `WINDOWS_SIGN_CERT_PFX_BASE64`、`WINDOWS_SIGN_CERT_PASSWORD`；Variable `WINDOWS_SIGN_TIMESTAMP_URL` 默认 `http://timestamp.digicert.com`，signtool SHA-256 + RFC 3161 时间戳，签 exe 并 verify）→ 安装 NSIS → 打包 `lexicode-v<ver>-windows-x64.zip` 并用 `makensis` 生成 `lexicode-v<ver>-windows-x64-setup.exe` → 可选签安装包 → 生成各 `.sha256` 与 `SHA256SUMS.txt` → 发布 GitHub Release；未配置签名 Secrets 时输出 warning 并发布未签名产物。新增 `docs/SIGNING.md`（证书准备、Secrets 配置、流水线行为、本地签名/验证、SmartScreen 说明、安全注意）。
- **设置页「朗读引擎」下拉**：自动（在线优先）/ 在线 · 百度女声 / 在线 · 有道（英文词）/ 离线 · Windows SAPI；下方说明自动模式的在线优先与回退规则、`<数据目录>/audio` 缓存位置。`Settings.tts_engine`（默认 `"auto"`，`load()` 规范化，非法值回退 `auto`，旧 JSON 兼容），配置字段总数由 18 增至 19；保存时规范化；朗读成功状态栏显示所用音色（「在线音色 · 百度 / 在线音色 · 有道 / 离线音色 · SAPI」），英文界面同步双语。
- **工程与文档**：`Cargo.toml` 版本 `0.3.0`；`.gitignore` 增加本地发布产物忽略（`/lexicode-v*-windows-x64.zip*`、`/lexicode-v*-windows-x64-setup.exe*`、`/SHA256SUMS.txt`）；测试增至 **172 passed = 132 单元 + 40 集成**（单元：`app` 5、`autostart` 2、`capture` 13、`conflict` 2、`hotkey` 9、`i18n` 6、`llm` 17、`settings` 5、`single_instance` 1、`term` 8、`theme` 13、`tts` 24、`uia` 10、`wordbook` 17；集成 40 不变）；全部离线、不调用真实 LLM/网络；README / README.en.md / CONTRIBUTING / CHANGELOG 与 v0.3 同步；`docs/SIGNING.md` 新增。README 截图章节补充 `docs/images/streaming.png` 与 `docs/images/settings-tts.png`。

### 变更

- 查词与整句翻译从非流式改为流式（SSE）优先；等待与生成中的状态文案改为流式状态；流式期间禁用「加入生词本」「重新解释 / 重新翻译」；非流式 `explain()` / `explain_text()` 仍保留供兼容与测试。
- 朗读从「仅 SAPI」改为「在线音色优先 + SAPI 回退」：默认 `tts_engine = auto` 时短英文先试有道再百度、其余先用百度；`sapi` 或 `tts_cache = false` 时只走 SAPI；音频缓存从仅 WAV 扩展为 WAV + MP3（分域 key）；清除音频缓存同时停播并删 `.wav` / `.mp3`。
- 请求兼容逻辑扩展到流式：400/422 响应体含 `thinking` 或 `stream_options` 时去掉对应字段重试一次（与旧 thinking 重试逻辑一致）。
- 发布流水线从「zip + `.sha256`」扩展为「zip + NSIS 安装包 + 各 `.sha256` + `SHA256SUMS.txt`」并支持可选代码签名；tag 版本仍必须与 `Cargo.toml` 的 `version` 一致。
- 文档：README / README.en.md 增加流式输出、在线 TTS、安装包与签名说明与两张 v0.3 截图，配置字段补 `tts_engine`（19 个字段），已知限制与测试数更新；CONTRIBUTING 更新测试基线（172 = 132 + 40，`tts` 24、`llm` 17）、模块与发布/签名说明。

### 修复

- 修复流式输出中途换词时旧流覆盖新结果的问题：`lookup_seq` 递增并在 `Delta` 处理时校验序号与当前词条，不匹配即丢弃；迟到/过期结果不再写入当前显示。
- 修复流式生成中途出错时已生成内容丢失的问题：错误时保留界面已生成部分并提示「生成中断：…（已保留已生成的部分内容）」；该次未完成，不写查询缓存、不计完成记录。
- 修复在线 TTS 下载中断或缓存文件损坏导致朗读失败的问题：先写 `.tmp` 再原子改名，校验 MP3（ID3/帧同步、>512 字节、非 JSON），坏缓存自动删除并重试下一候选，下载中断不写缓存；失败自动回退 SAPI。
- 修复兼容网关不认 `stream_options` / `thinking` 时流式请求直接失败的问题：400/422 且响应体提到对应字段时去掉该字段重试一次。
- 修复在线朗读无法停止或退出后仍在播放的问题：`stop()`、退出与新朗读都会停掉 MCI 在线播放并结束 SAPI 子进程。

### 已知限制

详见 [README.md](README.md) 的「已知限制」，要点如下：

- **流式输出**：依赖服务端支持 SSE；若服务端不返回末尾 usage，则没有用量行、本次统计按 0 token 记；中途出错保留界面已生成内容，但该次不写查询缓存、不计完成记录；总超时仍为 120 秒。
- **在线音色**：依赖百度/有道公开 HTTP 接口，接口变更、限流或网络不通会回退 SAPI；`tts_cache = false` 时强制 SAPI（在线音源必须走缓存）；未采用 Edge TTS（开发机网络下其端点 TLS 握手被重置，不可用）；非 Windows 平台不支持朗读。
- **安装包与签名**：`v0.3.0` 已发布（2026-12-20；Release 资产 zip 5,550,054 B、setup.exe 4,088,154 B、各 `.sha256`、`SHA256SUMS.txt`）；runner 上 NSIS 构建与校验步骤实跑成功（本地 `makensis` 4,086,729 B 与 runner 产物略有差异）；未配置签名证书，发布产物未签名（首次运行可能触发 SmartScreen 提示），签名路径未用真实证书验证（仅有 workflow 代码）；没有自动更新、MSI、崩溃上报或遥测。
- **请求**：思考模式仅对 `api.deepseek.com` 生效；查询缓存 key 不含 `thinking` / `max_tokens` / `temperature`，改这些参数不会自动失效旧缓存。
- **取词 / 热键 / 托盘 / 本地化 / 数据目录 / 导入导出 / 生词本**：与 0.2.0 相同（见下方 0.2.0 小节与 README）。
- **平台**：面向 Windows 10/11；非 Windows 平台未适配、未验证。

## [0.2.0] - 2026-12-20

> 对应状态（2026-12-20，构建与测试记录，不是发布日期）：`Cargo.toml` 版本为 `0.2.0`；`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release --locked` 全绿；**157 passed = 117 单元 + 40 集成**；release 产物 `target/release/lexicode.exe` 为 12,114,944 字节，2026-12-20 12:13:20 构建，SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6`；exe VERSIONINFO 的 FileVersion / ProductVersion 为 `0.2.0`（`build.rs` 从 `CARGO_PKG_VERSION` 读取）。
>
> 仓库与发布：v0.2 的改动已提交到 `main`（`7e8f80f`）；`v0.2.0` tag 与 GitHub Release 已推送/发布（资产 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256` 97 B）；CI（run 50580646101）与 Release（run 50580631828）工作流在 GitHub Actions runner 上运行成功。
>
> 真机验证：已通过——设置页滚动与数据目录行换行修复、真实整句翻译与布局、主题切换（深色/浅色）与界面语言切换并持久化、English 界面、简洁/详解与 usage 行、缓存命中 0 token、解释语言 en-US 英文回答、TTS 音频缓存与停止、数据目录迁移与清除缓存、热键冲突提示卡 + 白名单确认关闭 + 重试、UIA/热键取词与剪贴板恢复、单实例四项。详见 [README.md](README.md) 的「项目状态」。

### 新增

- **v0.2 界面与本地化**：界面主题 `auto` / `light` / `dark`（跟随 Windows 深浅色，深浅两套自绘配色）；界面语言 `zh-CN` / `en-US`（主要界面文案、提示卡、状态栏等中英双语，保存后立即切换）；设置页整页可滚动，并修复数据目录行在窄窗口下的换行布局。
- **回答档位与用量**：查词页「简洁 / 详解」分段切换。简洁档目标 150–250 字，实际 `max_tokens` 自动限制在 600 以内（`effective_max_tokens`）；详解档给出完整六段（一句话、词义、拆分、编程语境、作用与场景、易混与示例）；结果区显示本次档位与 token 用量（输入 / 输出 / 缓存命中），无用量信息（如生词本命中）或缓存命中时有对应文案；默认 `max_tokens` 调整为 800。
- **解释语言**：`explain_language` 支持 8 种输出语言（`zh-CN`、`en-US`、`ja-JP`、`ko-KR`、`fr-FR`、`de-DE`、`es-ES`、`ru-RU`），词条/标识符/代码保持原文，查词与整句翻译共用该设置。
- **整句 / 文本翻译**：`term::looks_like_text` 识别中文句读或多词文本后走文本模式（上限 2000 字符），调用独立的翻译提示词，输出「翻译 + 要点 + 术语说明」三段；文本不拆词、不写入生词本、不自动保存、不进入查询缓存，查词页按钮相应变成「解释 / 翻译」「重新解释 / 重新翻译」。
- **查询缓存与查词统计**：`lookup_cache` 表按 `词条 + 回答档位 + 模型 + 解释语言 + PROMPT_VERSION`（当前 `v3-2026-12-20`）缓存成功的词条解释；查词顺序为生词本 → 查询缓存 → 模型；缓存命中显示 0 token 且不触发 `auto_save`；被 `length` 截断的答案与文本翻译不缓存；`lookups` 表记录查询次数与输出 token（今日 / 累计），设置页可查看并「清除查询缓存」（不影响生词本与统计）。
- **TTS 音频缓存**：`tts_cache`（默认开启）把 SAPI 合成的朗读结果缓存为 `<数据目录>\audio\<哈希>.wav`，命中后用 `PlaySound` 异步播放，可离线重播；关闭后每次即时朗读、不写缓存；设置页可「清除音频缓存」（只删缓存目录顶层 `.wav` / `.mp3`）。
- **数据目录可迁移**：`Settings.data_dir`（绝对路径）与环境变量 `LEXICODE_DATA_DIR`（优先级更高）控制 `wordbook.db`、`audio/` 的位置；`settings.json` 始终留在 `%APPDATA%\LexiCode`；保存设置时迁移：目标已有 `wordbook.db` 则沿用目标现有数据，否则复制当前数据库（含 `-wal` / `-shm`）与音频缓存，旧目录保留不删；失败则留在旧目录并报错。设置页显示当前生效目录及来源（环境变量 / 设置 / 默认），并提供「更改目录…」「恢复默认」「打开目录」。
- **热键冲突提示卡与白名单**：热键注册失败或管理器初始化失败时，窗口顶部显示提示卡（重试注册 / 更换热键 / 关闭提示）；可从白名单里检测并列出正在运行的进程，经二次确认后才结束白名单进程并重试注册；默认白名单为空 = 绝不结束任何进程。白名单输入会规范化为小写 exe 名（逗号/分号/换行分隔，自动补 `.exe`，跳过自身与 PID 0/4）。相关新增模块 `src/conflict.rs`（2 个单元测试）。
- **UI Automation 取词**：`src/uia.rs` 通过 Windows UI Automation 的 TextPattern 读取焦点元素（及其最多 6 层父元素）的选区，清洗规则：拒绝控制字符、空串、超过 2000 字符或超过 2 行的选区，折叠空白；取词时先试 UIA（最多 500ms 预算），失败或超时才回退模拟 `Ctrl+C`，UIA 命中时不读写剪贴板、不发按键。10 个单元测试。
- **取词链路增强**：`Ctrl+C` 回退路径等待修饰键松开（最多 800ms）后再发送；记录并还原剪贴板中的**纯文本**原文；无选区时沿用旧剪贴板内容并在状态栏提示「没有取到选区，已沿用剪贴板内容「…」」；`capture::decide` 纯函数覆盖选区/沿用/空结果与是否还原的决策（13 个单元测试）。
- **界面与外观**：主题/界面语言/解释语言/回答档位/数据目录/TTS 缓存/热键白名单等设置项全部可在设置页修改；新增 `src/theme.rs`（13 个单元测试）、`src/i18n.rs`（6 个单元测试）；顶栏保留「置顶 / 已置顶」；设置页新增「查询与缓存」区；状态栏在热键不可用时显示「热键 …（未生效）」。
- **0.1.0 起已有的基础能力（并入 0.2.0 首个发布目标）**：OpenAI 兼容 `/chat/completions` 非流式查词（默认 `https://api.deepseek.com`、`deepseek-flash`），系统提示词要求六节 Markdown；标识符拆分（camelCase / PascalCase / snake_case / kebab-case、缩写与数字边界）、词条规范化（保留泛型 `Vec<T>`，只剥最外层配对的 `<...>`）；深度思考开关（仅对 `api.deepseek.com` 发送 `thinking`，被 400/422 拒绝时去掉重试一次）；输出截断提醒；SQLite 生词本与 upsert；CSV / Anki / TXT 三种导入导出；Windows SAPI 朗读（`CREATE_NO_WINDOW`、`Stop` 按钮、`Drop` 清理）；全局热键可配置（默认 `Ctrl+Alt+D`）；从剪贴板取词；系统托盘与关闭到托盘、`EmptyWorkingSet`、`--minimized`、开机自启（HKCU Run）；单实例（命名互斥量 + 激活已有窗口）；窗口置顶 / 固定大小；应用图标（`assets/`、`build.rs` 嵌入图标与 VERSIONINFO）；`--minimized` 静默启动。
- **工程、测试与文档**：`Cargo.toml` 版本 `0.2.0`；`.gitignore` 增加 `/lexicode-anki.txt`、`/lexicode-wordbook.txt` 及本地运行数据/密钥条目；测试增至 **157 passed = 117 单元 + 40 集成**（单元：`app` 5、`autostart` 2、`capture` 13、`conflict` 2、`hotkey` 9、`i18n` 6、`llm` 13、`settings` 5、`single_instance` 1、`term` 8、`theme` 13、`tts` 13、`uia` 10、`wordbook` 17；集成：settings 6、term 10、regression 6、txt 6、wordbook 12）；全部离线、不调用真实 LLM。README / CONTRIBUTING / CHANGELOG 与 v0.2 功能同步。

### 变更

- 版本号由开发阶段内部值升为 `0.2.0`；默认 `max_tokens` 由 1200 调整为 800；默认回答档位为 `compact`（简洁）。
- 默认提示词拆分为简洁、详解与整句翻译三套，并引入 `PROMPT_VERSION = "v3-2026-12-20"` 作为查询缓存 key 的一部分；`finish_reason = length` 时简洁档也会给出截断提醒。
- 热键取词从「总是模拟 `Ctrl+C`」改为「优先 UI Automation，失败回退 `Ctrl+C` + 剪贴板还原」；`CaptureSource::{Selection, Clipboard}` 用于区分取到选区与沿用旧剪贴板。
- 查词流程引入「生词本 → 查询缓存 → 模型」三级；「重新解释 / 重新翻译」强制绕过前两级；生词本直接命中的词条不计入查词统计。
- 设置页重新分组为「外观 / 模型接口 / 朗读 / 保存按钮 / 数据与热键 / 查询与缓存」，原先写在模型接口区的按钮移到朗读区之后；数据目录、热键、白名单与缓存管理集中在「数据与热键」「查询与缓存」。
- 说明：0.1.0 开发期记录过的测试数与 release 产物属于历史构建快照，已被本小节的 157 passed 与 12,114,944 字节（12:13:20 产物）取代，不再单列。

### 修复

- 修复设置页在窗口较矮时下方设置项无法滚动到的问题（整页包入 `ScrollArea`），以及「数据目录」行在窄窗口下溢出/换行错位的问题。
- 修复同一程序可同时启动多个实例的问题：`src/single_instance.rs` 用命名互斥量 `Local\LexiCode.SingleInstance` 保证同一登录会话只运行一个实例；重复启动时先请已有实例的托盘窗口恢复主窗口（私有消息 `WM_APP + 2`），托盘未就绪时按标题 `LexiCode` 兜底「恢复 + 置前」，随后第二个进程直接退出，不建窗口、不注册热键、不占托盘。
- 修复热键取词后窗口没有恢复/置前的问题：取词与窗口恢复移入热键线程，窗口最小化或隐藏在托盘时也能恢复并前置。
- 修复热键触发时 `Ctrl+C` 被目标程序识别成 `Ctrl+Alt+C` 的问题：发送前等待 Ctrl/Alt/Shift/Win 全部松开（最多 800 毫秒）。
- 修复取词会覆盖用户原剪贴板且无法找回的问题：`Ctrl+C` 取词后把操作前的纯文本剪贴板原文写回；无选区时沿用旧剪贴板并在状态栏明确提示；UIA 命中时不触碰剪贴板。
- 修复自身导出的 CSV 再导入时 `created_at` / `updated_at` 被拼进解释的问题：识别 4 列导出格式（后两列为 `%Y-%m-%d %H:%M:%S` 时间戳）时只取第 2 列；表头只在第一行识别，`word` / `term` 数据行不再被误跳过。
- 修复 Anki 导入把 `#define`、`#include` 等 `#` 词条当注释丢弃的问题：只跳过 6 种已知元信息头；修复 Anki 导出只转义解释、词条中的制表符/换行导致列错位的问题。
- 修复词条规范化会剥掉泛型尖括号或误伤比较运算符的问题：`Vec<T>`、`Option<Vec<T>>`、`HashMap<String, Vec<u8>>`、`a < b`、`x >= y` 保持原样，只剥最外层成对且中途未提前闭合的 `<...>`（`<Vec<T>>` → `Vec<T>`、`<div>` → `div`）。
- 修复模型输出达到 `max_tokens` 上限时没有提示的问题：`finish_reason` 为 `length` 时保留内容并追加截断提醒；内容为空时给出带 `finish_reason` 的错误。
- 修复 `auto_save` 失败会中断本轮消息处理的问题：记录错误后继续处理队列里的其它消息。
- 修复切换词条后迟到的旧查询结果覆盖当前词条的问题：按当前输入校验并丢弃过期结果；「重新解释」改为作用于当前显示结果对应的词条，而不是输入框里尚未提交的新文本。
- 修复配置加载的边界：`load()` 对空白 `base_url` / `model` 回填默认值；旧配置缺少 `thinking`、`theme`、`ui_language`、`answer_style`、`data_dir`、`tts_cache`、`conflict_processes` 等字段时使用默认值，非法主题/界面语言/解释语言回退默认，非法热键回退 `Ctrl+Alt+D`。
- 修复热键管理器初始化失败时程序直接退出的问题：窗口照常打开并提示；注册失败时给出可读原因并保留旧键；设置页应用失败会回滚旧热键；保存时若热键非法或切换失败，其它设置也不会被写入。
- 修复 TTS 每次朗读都闪 PowerShell 控制台窗口的问题（`CREATE_NO_WINDOW`）；修复退出或重新朗读后残留 `powershell.exe` 进程的问题（`Drop` 与新朗读开始时终止旧子进程）。
- 修复通过 `DEEPSEEK_API_KEY` 兜底读入的 Key 在点「保存设置」后落盘成明文的问题：保存时检测并剔除等于当前环境变量的 Key，设置页给出提示。
- 修复整句翻译的若干布局与结果处理问题（已推送提交 `f300ffd`），并在 v0.2 中补齐文本模式与缓存/生词本/统计的隔离。

### 已知限制

> 以下为 `0.2.0` 发布时的已知限制记录；`0.3.0` 已补上的能力（流式输出、在线音色、NSIS 安装包与可选签名）见上方 `[0.3.0]` 小节。

详见 [README.md](README.md) 的「已知限制」，要点如下：

- **平台**：面向 Windows 10/11；非 Windows 平台未适配、未验证。
- **请求**：非流式，需等待模型完整返回（总超时 120 秒、连接超时 15 秒）；思考模式仅对 `api.deepseek.com` 生效；查询缓存 key 不含 `thinking` / `max_tokens` / `temperature`，改这些参数不会自动失效旧缓存。
- **取词**：UIA 只在开发机上验证，尚未在真实应用上逐一实测，仅读焦点元素及最多 6 层父元素的 TextPattern 选区；`Ctrl+C` 回退只还原纯文本剪贴板，图片/富文本无法还原；无选区时沿用旧剪贴板；管理员窗口、禁止复制的应用等可能取不到。
- **热键**：全局只有一个热键；提示卡与白名单只有在用户填写并二次确认后才会结束白名单进程，默认不杀任何进程；热键不可用时仍可用「从剪贴板取词」。
- **托盘与单实例**：未实现 `WM_TASKBARCREATED`，Explorer 重启后托盘图标不会自动恢复；托盘创建失败时关闭窗口即退出；单实例在托盘消息失败时按窗口标题 `LexiCode` 兜底，改标题会使兜底失效；互斥量 API 异常时会记录并继续启动（此时可能多实例）。
- **本地化**：`en-US` 覆盖主要界面，但后端模块返回的错误文本、托盘右键菜单与托盘提示、文件对话框部分文案仍为中文；窗口标题固定 `LexiCode`。
- **朗读**：仅 PowerShell + SAPI；未实现 Edge TTS/在线语音；纯英文尽量选 en-US 语音，缺失时用系统默认语音；音频缓存是 SAPI 生成的 WAV，只支持本机复用。
- **数据目录**：迁移不删旧目录、不合并目标已有数据库；`settings.json` 不随数据目录迁移；`LEXICODE_DATA_DIR` 为相对路径时回退默认目录并在设置页提示。
- **导入导出**：TXT 只支持 UTF-8；Anki 导出会替换词条与解释中的制表符/换行，解释里字面量 `<br>` 再导入会变回换行；CSV 4 列识别依赖后两列为标准时间戳；TXT 块格式要求单行词条，任意一行像 `=== 词条 ===` 就按块格式解析；SQLite 无事务封装与 schema 迁移。
- **生词本**：搜索只匹配词条；删除无确认、无撤销；界面不提供编辑解释（需导出编辑再导入）；`COLLATE NOCASE` 只覆盖 ASCII 大小写；`term` 唯一。
- **打包与发布**：没有安装包/MSI、自动更新、代码签名、崩溃上报或遥测；`v0.2.0` 的 tag / Release 已发布（zip 5,518,950 B + `.sha256`），CI/Release runner 结果均为成功；exe 内嵌 VERSIONINFO 的版本号由 `build.rs` 从 `CARGO_PKG_VERSION` 自动写入（当前 `0.2.0`）；默认模型 `deepseek-flash` 以实际账号可用性为准。
- **尚未实现/未纳入本版**：Edge TTS 与在线语音、UI Automation 的更多模式（目前只有 TextPattern）、托盘 `WM_TASKBARCREATED`、安装包与自动更新、正式发布流程（打 tag 后由 `release.yml` 生成 zip + `.sha256` 并创建 Release）。
