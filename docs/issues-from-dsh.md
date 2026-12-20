# LexiCode 问题清单与当前状态（v0.3，2026-12-20）

> 文档性质：本文记录 dsh 侧测试/审阅/文档核对中发现的问题及其**当前状态**，不是待派工单。更早版本（v0.1/v0.2 期间的原始问题清单、当时测试数与 exe 记录）由 Git 历史保留，本文只记录当前状态与仍存在的限制，不重复历史数字。
>
> 基线：`src/**` 与 `tests/**` 为 2026-12-20 13:5x 版本（`src/llm.rs` 869 行、`src/app.rs` 3215 行、`src/tts.rs` 1868 行、`src/settings.rs` 490 行、`src/wordbook.rs` 953 行）；`cargo test` **172 passed = 132 单元（Windows）+ 40 集成**（lead 13:5x 实测）；开发机 release exe 12,187,648 B（mtime 2026-12-20 13:47:52，SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`）；本地 NSIS 安装包 4,086,729 B（13:54:07，SHA-256 `CC1894DB2D1331B0B4CE51FE53253BCC030A360B616CE2463DCA0C81241DCFF3`）；v0.3 真机 E2E 通过（lead 13:5x，见 §3.1）；**`v0.3.0` 已发布**（2026-12-20 14:15，`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功；资产 zip 5,550,054 B / SHA-256 `cd0a99e7…`、setup 4,088,154 B / SHA-256 `76ed4e05…`、`.sha256` 97 B/103 B、`SHA256SUMS.txt` 203 B，lead 下载核对哈希匹配；**产物未签名**，签名证书未配置）。真机状态与限制的权威记录见 `docs/ARCHITECTURE.md` §9.2/§9.3 与 `AGENTS.md`；本 agent 未运行 `cargo` / `git`。

---

## 1. 当前摘要

- 上轮清单中的 v0.1 问题（剪贴板不恢复、无选区误用旧剪贴板、修饰键误触发、泛型尖括号被剥、`Speaker::stop` 未接入、环境变量 Key 落盘、CSV 往返拼时间戳、CSV 表头误判、Anki 丢 `#` 词条、`length` 截断无提示、`auto_save` 失败中断循环、过期结果覆盖、空 `base_url`/`model` 未回填、TTS 闪控制台/退出残留、热键管理器失败退出等）**均已修复**，对应测试/行为见 §2。
- v0.2 新功能（主题/UI、整句翻译、档位与 usage、查询缓存、TTS 缓存、数据目录、解释语言、界面 i18n、热键冲突提示与白名单、单实例、托盘/自启/图标/TXT）**均已实现并发布 v0.2.0**（2026-12-20，`main` `7e8f80f`、tag `v0.2.0`、Release zip 5,518,950 B + `.sha256` 97 B；CI 50580646101 / Release 50580631828）。
- v0.3 三项能力（SSE 流式输出、在线 TTS 音色、NSIS 安装包 + 可选代码签名）**已实现、本地验证并随 v0.3.0 发布**（§2.5、§3.1；`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功、Release 2026-12-20 14:15）；发布流水线完整实跑成功，但**签名证书未配置、产物未签名**，签名路径仅 workflow 代码、未用真实证书验证；Edge TTS 因端点 TLS 被重置未采用。
- 仍存在限制见 §3：流式无主动取消/超时覆盖整段、在线 TTS 依赖第三方公开端点且 UI 线程发起、签名未用真实证书验证（当前产物未签名）、无自动更新、托盘 `WM_TASKBARCREATED` 未实现、UIA 矩阵未逐项回填等；多数不阻塞 v0.3.0 发布（已发布）。

---

## 2. 已修复 / 已实现（按主题）

### 2.1 取词与热键

- 取词前记录原纯文本剪贴板，取到选区后写回；无选区时沿用旧剪贴板并在状态栏提示「没有取到选区，已沿用剪贴板内容…」（`capture::decide`、`CaptureSource`/`Captured`；A-续1/2）。
- 模拟 Ctrl+C 前等待 Ctrl/Alt/Shift/Win 松开（最多 800ms）+ 30ms，避免变成 Ctrl+Alt+C（`capture.rs`）。
- UIA-first 取词：`src/uia.rs`（约 308 行，10 单测）+ `capture.rs` 的 500ms 预算、`UIA_PROBE_IN_FLIGHT` 防重入、失败/为空/在途回退 Ctrl+C（13 单测）；UIA 成功不触碰剪贴板。
- `normalize_term` 不再剥掉泛型尖括号：`Vec<T>` / `Option<Vec<T>>` / `<Vec<T>>` / `<div>` / `a < b` 等保持或按约定剥离（`keeps_generic_angle_brackets` 等 8 个 term 单测）。
- 热键可配置（`src/hotkey.rs`，9 单测；默认 `Ctrl+Alt+D`、A–Z/0–9/F1–F12、失败回滚、旧配置兼容）与冲突提示卡/重试/换键/白名单确认结束进程（`conflict.rs` 2 单测、`hotkey_prompt`）。
- 单实例：`Local\LexiCode.SingleInstance` 互斥量 + `activate_existing`（优先托盘 `WM_APP+2`，兜底标题 `LexiCode`），真机双开/隐藏/最小化/`--minimized` 通过。
- 取词完成由热键线程恢复并置前窗口（`restore_window_now`，Win32 `FindWindowW`/`IsIconic`/`ShowWindow`/`SetForegroundWindow`），解决窗口最小化时 egui 不跑 `update()` 卡死；热键线程内不再依赖 UI 轮询取词。

### 2.2 模型请求、提示词与流式

- `Settings.thinking`（默认关）仅对 `api.deepseek.com` 发送 `thinking`；非流式 400/422 且响应含 `thinking` 时去掉字段重试一次；流式 400/422 时按错误体依次去 `thinking`、`stream_options` 重试（最多 4 次尝试）。
- 三套系统提示词 + `PROMPT_VERSION`（`v3-2026-12-20`）+ `language_instruction`；简洁档 `max_tokens` 封顶 600，详解/整句用设置值（默认 800）；`finish_reason == "length"` 追加截断警告；空内容按 `finish_reason` 报错；`usage` 解析 DeepSeek 缓存字段；`ping` 走非流式 1 token 最小请求。
- **SSE 流式**：`explain_stream`/`explain_text_stream`（`llm.rs:142/159`）→ `build_stream_payload`（`stream: true` + `stream_options.include_usage: true`）→ `stream_request` → 逐行 `parse_sse_line`（`data:`/`[DONE]`/`delta.content`/`finish_reason`/`usage`/`error` 块）；兼容网关忽略 `stream` 直接返回整段 JSON；流式错误文案「读取流式响应失败」「模型返回错误」；缺 `finish_reason` 默认 `stop`；`"length"` 仍追加截断警告。UI 只调流式入口；`explain`/`explain_text` 保留为非流式公开 API。
- `src/app.rs`：`WorkerMsg::Delta{seq,term,text}` + `lookup_seq`；生词本命中/缓存命中/发起查询三处递增 `lookup_seq`，`poll_worker` 先按 `seq` 丢弃过期流/结果；`Delta` 累加并触发重绘，`result` 为空时状态改为「正在生成「{term}」…」；`pending` 时加入生词本/重新解释禁用；流式中断若已有部分内容则保留并提示「生成中断：{e}（已保留已生成的部分内容）」，不写缓存/统计/生词本；无部分内容则清空并报错。
- `llm.rs` 单测 13→17：新增 `parse_sse_line_handles_content_finish_usage_and_done`、`parse_sse_line_surfaces_gateway_errors`、`stream_payload_requests_sse_with_usage`、`streaming_helpers_report_missing_key_without_network_call`。
- 整句/段落翻译：`explain_text`/`explain_text_stream` + `SYSTEM_PROMPT_TEXT` + `build_text_prompt`；折叠空白、空文本拒绝、4000 字符上限；应用层识别与 2000 字符上限；不写生词本/查询缓存；v0.3 起默认走流式。
- 失败时展示中文错误（缺 Key/模型、超时、连接失败、非 JSON、非 2xx 提取 `error.message`、流式读取/网关错误等）。

### 2.3 生词本、缓存与统计

- CSV：导出/导入往返不再把 `created_at`/`updated_at` 拼进解释（本应用导出识别 + 时间戳解析）；表头只认第一行；数据行即使首列为 `term`/`word` 也保留；回归测试 6 个。
- Anki：导入只跳过 `#separator:`/`#html:`/`#columns:`/`#notetype:`/`#deck:`/`#tags:` 六类表头，`#define`/`#include` 等词条保留；导出对 term 与 explanation 的 Tab/换行做转义（`<br>`）；相关单测与回归测试覆盖。
- TXT：导出可往返块格式 + TSV/纯词表导入自动识别；`# ` 注释、外层空行、CRLF 兼容；桌面 82 条 `wordbook.txt` 真机往返无损（11:26）；`tests/txt_integration.rs` 6 例。
- 查询缓存：`lookup_cache` 表（键含 term/style/model/language/prompt_version）；命中 0 token 并提示；`force` 跳过；截断/文本/流式中断不缓存；流式完成后写入；设置页条数与清除。
- 查询统计：`lookups` 表 + `lookup_stats` 今日/累计次数与 token；清缓存不影响统计；流式成功才记，失败/中断不记。
- 数据库：`words`、`lookup_cache`、`lookups` 三表 + 索引；旧库启动迁移；CSV/Anki/TXT 导入用 upsert 去重；`NOCASE` 仅 ASCII（见 §3）。
- `DEEPSEEK_API_KEY` 环境变量兜底 Key 不落盘（`for_disk`/`env_api_key`）；缺字段/空 `base_url`/`model` 回填默认；热键/解释语言/数据目录/`tts_engine` 保存时校验并规范化。
- 数据目录：`LEXICODE_DATA_DIR` > `Settings.data_dir` > 默认；绝对路径校验；迁移复制数据库/WAL/SHM/audio、旧目录保留、目标已有库沿用；回滚路径。

### 2.4 界面、设置与系统集成

- 主题/i18n：`theme.rs` 13 单测；`i18n.rs` 6 单测；设置页分区、顶栏/页签/卡片、长说明换行；`ui_language` 即时切换。
- 窗口：置顶/固定大小（顶栏按钮 + 设置页复选框 + Win32 兜底），真机通过；关闭拦截→托盘；`--minimized` 启动；托盘「打开 LexiCode」「退出」；`EmptyWorkingSet` 低占用；开机自启（HKCU Run + `--minimized` 参数）与状态提示；图标资源嵌入 EXE + 窗口图标 + 桌面快捷方式稳定图标路径。
- 热键冲突提示卡、重试注册、换键、白名单确认结束进程（v0.2 12:14 E2E 通过）；热键线程无条件监听（无热键时从剪贴板/手动仍可用）。
- 设置页分区：外观、模型接口（含解释语言、回答档位）、朗读（`tts_engine` 下拉 + 缓存开关 + 清除音频缓存）、操作行、数据与热键、查询与缓存；保存设置时对 Key/URL/模型 trim、max_tokens 200–4000、temperature 0.0–1.5、解释语言白名单、白名单进程规范化、`tts_engine` 规范化。
- TTS：`CREATE_NO_WINDOW` 不闪控制台；SAPI WAV 缓存（`sapi-wav-v1`、`<数据目录>/audio/<hash>.wav`、`PlaySoundW`、回退即时朗读）；停止朗读（查词页 + 生词本页）与退出一致清理子进程；**v0.3 新增在线音色**（见 §2.5）。
- 测试与构建：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（172 passed）、`cargo build --release --locked` 由 lead 13:5x 报告全绿；v0.2 CI/Release 已实跑成功（50580646101 / 50580631828）；**v0.3.0 已发布**（CI 50589684566 / Release 50589698117，Release 2026-12-20 14:15，资产见 §3.1 第 4 项）。

### 2.5 v0.3 新增：在线 TTS、安装包与可选签名

- **在线 TTS 音色**（`src/tts.rs`，tts 单测 13→25，Windows 24）：`TtsEngine { Auto, Baidu, Youdao, Sapi }`、`UsedVoice`、`speak_with_options`；Auto 对短英文（≤60 可打印 ASCII/空格）走 有道→百度，其它走 百度；`Baidu`/`Youdao` 可固定；在线全部失败或 `tts_cache=false`/`Sapi` 走 SAPI；`stop()` 取消不回退；百度/有道 HTTP MP3 缓存 `<数据目录>/audio/<hash>.mp3`（域隔离 FNV-1a64、`.tmp` 原子写、坏缓存删除重取、≤1KiB 视为无效）；MCI `mciSendStringW` 播放；`clear_audio_cache` 同时清 `.wav`/`.mp3`；设置页「朗读引擎」下拉 + 说明；`tts_engine` 默认 `auto`（Settings 19 字段）。真机：Auto+`getUserById`→有道 5,184 B MP3；百度+「异步编程」→百度 12,384 B MP3；停止正常。**Edge TTS 未采用**（端点 TLS 被重置）。
- **NSIS 安装包**（`installer/lexicode.nsi`，108 行，NSIS 3.13，Unicode + UTF-8 BOM）：按用户装到 `%LOCALAPPDATA%\Programs\LexiCode`；开始菜单/桌面快捷方式；`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode` 卸载项；卸载移除程序/快捷方式/卸载键，保留 `%APPDATA%\LexiCode`；覆盖安装直接覆盖。本地 `setup.exe` 4,086,729 B（13:54:07）；静默安装 → 启动（标题 `LexiCode`）→ 静默卸载后清理、数据保留，实测通过。
- **签名与发布**（`.github/workflows/release.yml`，196 行；`docs/SIGNING.md`，113 行）：tag `v*` 触发；`cargo build --release --locked`；校验 tag 与 `Cargo.toml` 版本；可选 PFX 签名（`WINDOWS_SIGN_CERT_PFX_BASE64`/`WINDOWS_SIGN_CERT_PASSWORD`，RFC3161 时间戳，`WINDOWS_SIGN_TIMESTAMP_URL` 可覆盖；未配置时 warning 并发布未签名产物）；产出 `lexicode-v{ver}-windows-x64.zip`（exe+LICENSE+README）、`-setup.exe`、各 `.sha256` 与 `SHA256SUMS.txt`；`softprops/action-gh-release@v2` 发布。**v0.3.0 Release workflow 已在 runner 实跑成功**（Release run **50589698117**；CI run 50589684566）：构建 release、可选签名判断（未配置 → `::warning::` → 未签名产物）、安装 NSIS 并构建安装包、生成 `.sha256`/`SHA256SUMS.txt`、发布 Release 全流程通过；**签名步骤未用真实证书执行**。`v0.3.0` 已提交 `35841e6`、tag `v0.3.0`、Release 于 2026-12-20 14:15 发布。

---

## 3. 仍存在限制 / 待验证（当前清单）

> 代码层限制与矩阵/边界回填分开列；逐条来源见 `docs/ARCHITECTURE.md` §9.2/§9.3。真机结论以 lead 记录为准；未逐项回填的项不写成已通过。

### 3.1 真机验证结果

**v0.3（lead 13:5x 记录，已通过）**：

1. 流式输出：约 1.5s 出现半段、spinner/“正在生成”可见、4.9s 完成；usage 与缓存正常。
2. 在线音色：有道（Auto + `getUserById`，5,184 B MP3）、百度（百度 + 「异步编程」，12,384 B MP3）；停止朗读正常；设置页「朗读引擎」下拉切换并保存（`tts_engine=auto` 落盘）；中/英文设置页 TTS 区无裁剪。
3. 安装包：本地静默安装/启动/卸载通过；文件/快捷方式/HKCU 卸载项（DisplayVersion 0.3.0）正确；卸载后 `%APPDATA%\LexiCode` 保留；已恢复桌面快捷方式指向 `target\release\lexicode.exe`、setup 移入 `target/`。
4. 发布（2026-12-20 14:15，lead 核对）：CI run **50589684566**（push `35841e6`）与 Release run **50589698117**（tag `v0.3.0`）成功；GitHub Release `v0.3.0` 已发布（`draft=false`、`prerelease=false`）；资产 zip 5,550,054 B / SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`、setup 4,088,154 B / SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B，lead 下载核对哈希全部匹配；**产物未签名**（证书未配置）。runner setup 4,088,154 B 与本地 4,086,729 B 略有差异（环境/NSIS 差异）。

**v0.2（lead 12:14 E2E 全部通过）**：UIA/热键取词 + 剪贴板恢复、冲突提示卡/白名单/重试、简洁/详解 + usage、缓存命中 0 token、解释语言 en-US、TTS WAV 缓存与停止、数据目录迁移与清缓存、主题与 English 界面、单实例四项等。

**未逐项回填 / 待验证**：

- 流式：断网/超时/网关 400、`[DONE]` 缺失、长回答、中途换查询/关窗的取消、`stream_options` 被拒时的重试；整句流式的单独真机记录。
- 在线 TTS：断网/接口失败回退 SAPI、有道/百度单独失败切换、MP3 缓存损坏自愈、长文本/中文走在线、MCI 播放异常；Edge TTS（未采用）。
- 安装包/发布：升级安装（覆盖旧版）、静默卸载保留数据边界、签名证书路径（PFX/时间戳/verify）、SmartScreen；Release 资产已由 lead 下载核对（见 §3.1 第 4 项），发布流水线已实跑成功。
- 既有待补：逐应用 UIA 矩阵（VS Code、记事本、浏览器/Electron、Office、终端、提权窗口等）；8 种解释语言全矩阵；数据目录迁移边界；主题全页截图/中英文全页截图。

### 3.2 代码层限制（当前仍存在）

1. **托盘/更新**：`WM_TASKBARCREATED` 未实现（Explorer 重启后图标不自动恢复）；无自动更新；托盘右键菜单无换键入口；托盘只依赖 eframe/winit 消息泵。
2. **UIA**：无 `IUIAutomation2` 超时设置，仅靠 500ms 线程超时；只取首个选区 range（多 range/多行可能漏）；不支持按进程能力缓存/排除列表；来源不区分 UIA/Ctrl+C；逐应用矩阵未逐项回填。
3. **热键**：只支持修饰键 + A–Z/0–9/F1–F12，无录制；无 Space/Tab/Enter/Esc/方向键；冲突按进程名匹配，不精确定位占用者；热键管理器初始化失败需重启；启动时只注册一次。
4. **流式**：无主动取消在途 HTTP（换查询/关窗只丢弃结果，旧线程可能继续读到结束，总超时 120s 覆盖整段流）；`stream_options` 兼容重试依赖 400/422 错误体关键字；SSE 只按单行 `data:` 解析、不合并多行 `data:`；无打字机节流；流式中断不写缓存/统计/生词本且 `result_cached`/usage 置空；`"length"` 仍会追加警告并可能被 `auto_save` 写入；`finish_reason` 缺失按 `stop`；兼容网关返回完整 JSON 时仅在行首为 `{` 时识别；`ping`/`explain`/`explain_text` 仍非流式。
5. **在线 TTS**：依赖百度/有道公开 HTTP 端点，可用性/限流/合规性无 SLA；请求与 MCI 播放都在 UI 线程同步发起（首次取流/播放可能短暂卡住界面）；无语音/语速/试听/音量；Auto 的“短英文”启发式（≤60 可打印 ASCII/空格）可能误判；MP3 缓存校验为大小 + 魔数启发式（≤1KiB 无效、非 JSON/HTML），碰撞/损坏边界未穷举；失败只回退 SAPI、无重试/超时细项；Edge TTS 未实现（端点 TLS 重置）；`tts_engine` 只在 `use_cache=true` 且非 Sapi 时影响在线选择，关闭缓存即回 SAPI。
6. **查询缓存/统计**：无 TTL/容量自动淘汰；键不含 `temperature`；`lookups` 只增不减、无清理/导出；整句翻译不缓存；`cache_hit_tokens` 仅入库不在统计接口返回；流式中断/失败不记 `lookups`。查询状态机仍有一个窄竞态：`start_lookup` 在 `pending` 检查前写 `input`，若 A 在途时提交 B 被 `pending` 拒绝，A 的 `Explained` 会因 `term != 归一化(input)=B` 被丢弃（`seq` 机制已消除“过期结果清掉新查询 pending”的问题）。
7. **整句翻译**：翻译方向由 `SYSTEM_PROMPT_TEXT` 固定（EN↔ZH），`explain_language` 主要影响解释文字；超长（>2000 UI / >4000 源码上限）需分段；不写生词本/查询缓存；文本模式 `style` 记 `text`；含空格短句/中文短语可能被 `looks_like_text` 判为文本。
8. **数据目录**：迁移无进度条/取消；仅复制数据库与音频，不迁移 `settings.json`（始终在 `%APPDATA%`）；相对路径/非法环境变量回退默认并在设置页提示；已存在目标库不合并（沿用目标）；迁移成功但写盘失败时运行态与设置文件可能暂不一致。
9. **CSV/Anki/TXT 边界**：CSV 依赖 4 列时间戳启发式区分“本应用导出”；Anki 只跳过六类表头，其它 `#` 开头仍作词条；导出不转义字面 `<br>`，往返会变换行；TXT 块头/行首 `\` 转义有边界；三类导入均无整批事务，失败可能部分写入。
10. **数据库**：`COLLATE NOCASE` 仅 ASCII；无 schema 版本/迁移脚本（启动 `CREATE TABLE IF NOT EXISTS`、缺列靠补列）；时间戳秒级；单连接单线程；非法/无权限数据库回退内存库（重启丢数据，状态栏提示）。
11. **主题/渲染**：`render_markdown` 仅支持 `#`/`##`/`###` 标题、`- `/`* `/`• ` 列表、行内 `**bold**` 与 `` `code` ``，不支持表格/代码块/链接/图片/有序列表/引用；未配对标记会翻转后续样式；`Theme::Auto` 检测不到时回退暗色；自定义字体依赖系统字体。
12. **i18n**：后端（llm/settings/wordbook/capture/tts 等）错误字符串仍以中文为主，英文界面下可能混有中文；`tr` 未知 key 回显、空中文回退英文；界面语言与解释语言独立。
13. **环境变量 Key**：`DEEPSEEK_API_KEY` 兜底 Key 运行期可用但保存设置不写盘（`for_disk` 抹掉等于环境变量的 Key）；用户手填相同 Key 也不会落盘；环境变量变更需重启生效。
14. **Windows 专属**：UIA、托盘、单实例、自启动、TTS 缓存/在线播放、Win32 窗口兜底均在非 Windows 下降级/不可用；CI 只能在 Windows runner 跑真实行为。
15. **安装包/签名/发布**：仅 per-user 安装（无 MSI/ARM64/系统级安装）；卸载保留 `%APPDATA%\LexiCode` 数据不自动清理；`EstimatedSize` 为固定估值（12000）；无自动更新/静默更新；**v0.3.0 发布产物未签名**（证书未配置，SmartScreen 可能提示未知发布者）；签名仅支持 PFX + signtool，硬件令牌/云签名未支持；**发布流水线已在 runner 实跑成功（Release run 50589698117），但签名步骤未用真实证书执行**；本地 setup 4,086,729 B 与 runner 4,088,154 B 略有差异；NSIS 依赖 runner 安装（choco）或本机 `makensis`。
16. **发布/工程**：`cargo`/`git` 由 Codex/lead 执行；真机证据与发布状态以 `AGENTS.md`/Git/Release 为准；`README.md`/`CHANGELOG.md`/`CONTRIBUTING.md` 由 readme-docs 负责；`docs/分工详情单.md` 与 `AGENTS.md` 由 lead 维护，可能与本文档更新节奏不同；`tests/` 计数或产物变化时本文与 ARCH 需同步。
17. **未实现后续项**（不阻塞 v0.3）：Edge TTS 备选、语音/语速/试听、流式主动取消/重试、UIA 能力缓存与超时、托盘 `WM_TASKBARCREATED`、热键录制、自动更新、签名证书、数据迁移进度/取消、查询缓存淘汰策略、后端错误全量 i18n、CSV/Anki/TXT 导入事务。

---

## 4. 历史清单与验证说明

- 更早的 v0.1/v0.2 问题清单（B7 发现项、修复批次、A-续*/C-续* 待办）由 Git 历史保留；本文不再重复旧测试数与旧 exe 记录，避免被误读为现状。v0.2.0 发布事实（`7e8f80f`、tag、Release zip 5,518,950 B + `.sha256` 97 B）作为历史保留在 `CHANGELOG.md` 与 Release 页。
- 本版核对方式：按 13:5x 读取 `src/**`（行号/行为/测试）、`tests/**`（测试计数与覆盖）、`installer/**`、`.github/workflows/release.yml`、`docs/SIGNING.md` 与文档现状；测试计数与真机结论引用 lead 13:5x 记录；发布结果（`35841e6`、tag、run 50589684566/50589698117、资产与哈希、未签名）引用 lead 14:15 记录与 GitHub Release；本 agent（arch-docs）未运行 `cargo` / `git`，未修改 `src/**`、`tests/**`、`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/分工详情单.md`、`AGENTS.md`；发布结果回写轮次修改了 `docs/SIGNING.md` 与本清单。
- 相关文档：`docs/ARCHITECTURE.md`（架构、数据流、DDL、流式/在线 TTS/安装包、限制 §9.3）、`docs/PROMPT.md`（提示词/参数/流式与渲染器兼容）、`docs/uia-research.md`（UIA 调研 + 落地状态）、`docs/roadmap-v0.2.md`（任务状态与后续方向）、`docs/SIGNING.md`（安装包/签名）、`CHANGELOG.md`（版本变更）、`AGENTS.md`（协作与真机记录）。
