# LexiCode 路线图与设计（v0.3，2026-12-20）

> **状态（按 2026-12-20 13:5x 源码/测试/真机记录更新；发布结果按 lead 14:15 记录回写）**：**v0.3.0 已发布**（2026-12-20 14:15，`main` = `35841e6`，`35841e6d76322939e37dc6bd92fa248ce0f80f3d`；tag `v0.3.0`；CI run **50589684566** / Release run **50589698117** 成功；https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 ）。v0.3 三项能力均已落地：① SSE 流式输出；② 在线 TTS 音色（百度/有道 MP3 + MCI 播放 + SAPI 回退，`tts_engine` 设置）；③ NSIS 安装包 + 可选代码签名（`installer/lexicode.nsi`、`.github/workflows/release.yml`、`docs/SIGNING.md`）。已有 **172 passed = 132 单元（Windows）+ 40 集成**；开发机 release exe **12,187,648 B**（2026-12-20 13:47:52，SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`，VERSIONINFO 0.3.0）；Release 资产：zip `lexicode-v0.3.0-windows-x64.zip` **5,550,054 B**（SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`）、`-setup.exe` **4,088,154 B**（SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`）、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B；lead 已下载核对哈希全部匹配。本地安装包 4,086,729 B（13:54:07）静默安装/启动/卸载通过，与 runner 产物略有差异（环境/NSIS 版本差异，均成功）。**签名证书未配置，发布产物未签名**；签名路径仅 workflow 代码、未用真实证书验证。v0.2 已于 2026-12-20 发布（`main` `7e8f80f`、tag `v0.2.0`、Release zip 5,518,950 B + `.sha256` 97 B；CI 50580646101 / Release 50580631828 成功）。
>
> 真机状态：v0.3 真机 E2E 通过流式（约 1.5s 半段 + spinner/“正在生成”、4.9s 完成、usage/缓存正常）、在线音色（Auto + `getUserById` → 有道 5,184 B MP3；百度 + 「异步编程」→ 百度 12,384 B MP3；停止正常）、设置页「朗读引擎」下拉切换并保存（`tts_engine=auto` 落盘）、中/英文设置页 TTS 区无裁剪、安装包本地静默装/启动/卸载；v0.2 真机项见 §4.2。**未逐项回填/未验证**：断网/超时/网关报错/长回答/中途取消的流式边界、Edge TTS、签名（证书路径，当前产物未签名）、逐应用 UIA 矩阵；发布流水线（CI/Release）已在 runner 实跑成功、Release 资产已由 lead 核对（见 §4.1）。本 agent（arch-docs）未运行 `cargo` / `git`，源码行号与测试数按 13:5x 静态核对；真机结论引用 lead 13:5x 记录；发布结果以 lead 14:15 记录与 GitHub Release 为准。
>
> 实现由 Codex/lead 负责，dsh 负责测试与文档同步；源码与本文冲突时以源码与 `docs/ARCHITECTURE.md` 为准。历史版本见 Git 记录与 `CHANGELOG.md`。

---

## 1. 用户要求与版本目标

### 1.1 v0.1 基线

Windows 桌面词典 + 编程术语解释器（Rust + eframe/egui）：全局热键 `Ctrl+Alt+D` → 模拟 Ctrl+C 取词 → OpenAI 兼容 `/chat/completions` 解释 → 生词本（SQLite）+ CSV/Anki/TXT 导入导出 + Windows TTS。v0.1 已完成 A1–A4、A3 真机冒烟、A-续1/2/4/5/6/7 加固与 GitHub 首次推送（A-续3）。

### 1.2 v0.2 用户要求（按时间）

| 时间 | 用户要求 | 对应任务 |
| --- | --- | --- |
| 2026-12-19 22:32 | UI 简洁好看；窗口可固定大小；热键可自定义；热键冲突时先关闭占用软件 | C-续1、C-续2、C-续3、C-续4 |
| 2026-12-19 22:59 | 可以修改文件目录、支持基础语言；给出仓库并合商方案 | D-续1、D-续2、D-续3、A-续3 |
| 2026-12-19 23:35 | 方便启动（桌面快捷方式/exe）；生词本新增 TXT 导入导出 | 快捷方式、D-续4 |
| 2026-12-19 23:50 | 后台运行：关闭到托盘、开机自启、低占用、图标 | C-续9、图标 |
| 2026-12-20 00:14 | 修复“能同时启动两个一模一样的软件” | C-续4（单实例） |
| 2026-12-20 12:04 | 增加对句子和文章段落的翻译（不只翻译单词）；界面简洁现代；设置项好找 | 整句/段落翻译、C-续1、C-续5/C-续6 设置整理 |

### 1.3 v0.3 用户要求与目标

- 流式输出：回答逐段出现，不必等整段生成完；失败时可保留已生成的部分。
- 更自然、高质量的朗读音色（在线 TTS；Edge TTS 因端点 TLS 被重置未采用，改用百度/有道 MP3 + MCI 播放，失败回退 SAPI）。
- 发布体验：NSIS 安装包 + 可选代码签名 + Release 同时产出便携 zip 与 `setup.exe`（含 `.sha256` 与 `SHA256SUMS.txt`）。

> 任务编号沿用 `docs/分工详情单.md` §13/§13.1；v0.3 三项以能力名记录，不新造编号。用户原始消息与时间见 `AGENTS.md` 变更记录与 `CHANGELOG.md`。

### 1.4 v0.3 目标

1. **响应更快**：流式输出、逐字渲染、`lookup_seq` 丢弃过期流、`pending` 时禁用保存/重解释、错误保留部分内容。
2. **朗读更自然**：设置页可选「自动 / 百度 / 有道 / SAPI」，在线音色失败回退 SAPI，MP3/WAV 双缓存，停播/清缓存兼容。
3. **可安装发布**：`0.3.0` 版本号、NSIS 按用户安装、HKCU 卸载项、卸载保留数据、可选 PFX 签名、Release 资产齐全。

---

## 2. 交付状态总表（2026-12-20 13:5x；发布结果截至 14:15）

| 编号 | 内容 | 状态 | 实现要点 / 证据 |
| --- | --- | --- | --- |
| C-续1 | 主题与简洁现代 UI | ✅ 已实现，真机通过 | `src/theme.rs`（13 单测）；设置页分区、顶栏/页签/卡片；v0.2 12:14 E2E 通过；v0.3 设置页 TTS 区中/英文无裁剪 |
| C-续2 | 窗口置顶 / 固定大小 | ✅ 已实现，真机通过 | `Settings.pinned` / `fixed_size`；`apply_window_prefs` + `sync_window_frame`（Win32 兜底） |
| C-续3 | 热键可配置 | ✅ 已实现，真机通过 | `src/hotkey.rs`（9 单测）；默认 `Ctrl+Alt+D`；失败回滚；设置页输入 + 应用 |
| C-续4 | 单实例 + 冲突提示/重试/换键/白名单 | ✅ 已实现，真机通过 | `src/single_instance.rs`（1 单测）+ `src/conflict.rs`（2 单测）+ `hotkey_prompt`；v0.2 真机四项通过 |
| C-续5 | 简洁/详解档 + usage + max_tokens | ✅ 已实现，真机通过 | 三套系统提示词 + `PROMPT_VERSION`；`effective_max_tokens`（简洁封顶 600）；`lookup_stats`；`format_usage_line`；v0.3 流式下 usage 正常 |
| C-续6 | 查询缓存 | ✅ 已实现，真机通过 | `lookup_cache` 键 `(term, style, model, language, prompt_version)`；命中 0 token；截断/文本/流式中断不缓存；v0.3 流式完成后写入正常 |
| C-续7 | TTS 音频缓存 | ✅ 已实现，真机通过 | `src/tts.rs`：SAPI WAV 缓存（`sapi-wav-v1`）+ `PlaySoundW`/回退即时朗读；设置页缓存开关/清除；v0.2 12:14 E2E 通过 |
| C-续8 | 发布准备 | ✅ v0.2、v0.3 均已发布 | `Cargo.toml`/`Cargo.lock`/VERSIONINFO `0.3.0`；`.gitignore` 忽略本地发布产物；v0.2.0 已发布；**v0.3.0 已发布**（`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117、Release 2026-12-20 14:15；资产见 §4.1） |
| C-续9 | 托盘/关闭到托盘/开机自启/图标/TXT | ✅ 已实现，真机通过 | `tray.rs`、`autostart.rs`、`build.rs` + `assets/`、`wordbook.rs` TXT；`WM_TASKBARCREATED` 仍未实现 |
| D-续1 | 数据目录可修改 | ✅ 已实现，真机通过 | `Settings.data_dir` + `LEXICODE_DATA_DIR`；`resolve_data_dir`/`migrate_data_dir`；旧目录保留 |
| D-续2 | 解释语言 | ✅ 已实现，真机通过 | `explain_language` 8 种，默认 `zh-CN`；`language_instruction`；缓存键含语言；8 种全矩阵未逐项回填 |
| D-续3 | 界面语言 i18n | ✅ 已实现，真机通过 | `src/i18n.rs`（6 单测）；`ui_language` 即时切换；后端错误字符串仍以中文为主 |
| — | 整句/段落翻译 | ✅ 已实现，真机通过 | `llm::explain_text`/`explain_text_stream` + `SYSTEM_PROMPT_TEXT`；不写生词本/缓存；v0.3 起默认走流式 |
| — | UIA 取词 | ✅ 已实现，E2E 通过 | `src/uia.rs`（约 308 行，10 单测）+ `capture.rs` UIA-first（500ms 预算、Ctrl+C 回退，13 单测）；逐应用矩阵未逐项回填 |
| **v0.3-流式** | SSE 流式输出 | ✅ 已实现，真机通过 | `llm::explain_stream`/`explain_text_stream`、`build_stream_payload`、SSE 解析、400/422 去 `thinking`/`stream_options` 重试；`app.rs` `Delta{seq,term,text}` + `lookup_seq`；llm 单测 13→17；真机 13:5x 通过（约 1.5s 半段、4.9s 完成） |
| **v0.3-在线 TTS** | 在线音色（百度/有道 MP3 + MCI） | ✅ 已实现，真机通过 | `TtsEngine{Auto,Baidu,Youdao,Sapi}`、`UsedVoice`、`speak_with_options`；Auto：短英文（≤60 可打印 ASCII）有道→百度，否则百度；失败/取消回退 SAPI；MP3 `<数据目录>/audio/<hash>.mp3` 缓存（域隔离、`.tmp` 原子写、坏缓存自愈）；tts 单测 13→25（Windows 24）；真机有道 5,184 B / 百度 12,384 B MP3 通过；**Edge TTS 未采用（端点 TLS 重置）** |
| **v0.3-安装包** | NSIS 安装包 + 可选签名 + Release 资产 | ✅ 安装包本地与 runner 验证通过；⚠️ 签名未用真实证书验证；✅ v0.3.0 已发布 | `installer/lexicode.nsi`（NSIS 3.13，Unicode，按用户装到 `%LOCALAPPDATA%\Programs\LexiCode`，开始菜单/桌面快捷方式，`HKCU\...\Uninstall\LexiCode`，卸载保留 `%APPDATA%\LexiCode`）；本地 `setup.exe` 4,086,729 B 静默安装/启动/卸载通过；`release.yml` 在 runner 实跑成功（Release run 50589698117）：zip 5,550,054 B、setup 4,088,154 B、各 `.sha256`（97 B/103 B）、`SHA256SUMS.txt` 203 B，lead 核对哈希匹配；**未配置证书 → 未签名产物**，PFX 签名逻辑未用真实证书验证；本地 setup 与 runner 产物略有差异（环境/NSIS 差异） |
| 文档同步 | 本轮文档（ARCHITECTURE/PROMPT/roadmap/issues/uia-research/SIGNING） | ✅ 已按 v0.3 与发布结果更新（14:1x 回写） | 按 13:5x 源码、172 passed、exe/setup 与真机记录、14:15 Release 记录同步；README/CHANGELOG/CONTRIBUTING/AGENTS/分工单由 readme-docs/lead 负责 |

**测试分布（静态核对，lead 13:5x 实测 172 passed = 132 单元（Windows）+ 40 集成）**：单元 132 = app 5 + autostart 2 + capture 13 + conflict 2 + hotkey 9 + i18n 6 + llm 17 + settings 5 + single_instance 1 + term 8 + theme 13 + tts 24 + uia 10 + wordbook 17；`tts.rs` 另有 1 个 `#[cfg(not(windows))]` 测试（文件内 25，Windows 计 24）。集成 40 = regression 6 + settings 6 + term 10 + txt 6 + wordbook 12。

---

## 3. 设计与实现要点

### 3.1 主题与界面（C-续1、D-续3）

- `src/theme.rs`：`Theme` 支持 `auto` / `light` / `dark`；`palette(dark)` 提供背景/面板/卡片/文字/强调/状态色；`resolve` 把 Auto 解析为检测到的系统明暗（`detect_system_dark`，取 `raw.system_theme` 或 `ctx.system_theme`，检测不到回退暗色）；`apply_theme` 同时设置暗/亮 `Visuals`、样式与 `ctx.set_theme(...)`；`build_visuals` / `apply_style` / `card_frame` 统一圆角、间距与卡片层次。
- 界面：顶栏（品牌/副标题、置顶按钮、设置/生词本/查词切换）、页签、查词输入卡片、结果卡片（支持 `###` 标题、`- ` 列表、行内 `**bold**` 与 `` `code` ``，不支持表格/代码块/链接）、生词本卡片列表、设置页按分区组织（外观、模型接口、朗读、查询与缓存、数据与热键等）。
- `src/i18n.rs`：`Lang { ZhCn, EnUs }`，`parse` 兼容 `zh-CN`/`en-US` 及别名，非法回退中文；`pick(zh, en)` / `tr` 供界面文案；`Settings.ui_language` 默认 `zh-CN`，切换后即时重绘并写盘；prompt 语言由 `explain_language` 单独控制，与界面语言解耦。后端错误字符串仍以中文为主，英文界面下可能混有中文提示（已知限制）。

### 3.2 窗口置顶 / 固定大小（C-续2）

- `Settings.pinned` / `fixed_size` 默认 `false`；`apply_window_prefs`（`app.rs:378`）比较 `applied_pinned` / `applied_fixed_size` 后发 `ViewportCommand`；`sync_window_frame`（`app.rs:2915`）每帧用 Win32 兜底同步 `WS_SIZEBOX` / `WS_MAXIMIZEBOX`（固定大小且已最大化时 `SW_RESTORE`）。
- 顶栏「置顶/已置顶」按钮（`toggle_pinned`，`app.rs:423`）立即写盘并提示；设置页「窗口」行两个复选框。旧 `settings.json` 缺字段走默认。

### 3.3 热键可配置与冲突处理（C-续3 / C-续4）

- `src/hotkey.rs`（323 行，9 单测）：`DEFAULT_HOTKEY = "Ctrl+Alt+D"`；`normalize_hotkey`（大小写/空格不敏感，至少一个 Ctrl/Alt/Shift/Win，恰好一个主键 A–Z、0–9、F1–F12）；`format_hotkey`；`describe_register_error`。未实现按键录制；不支持 Space/Tab/Enter/Esc/方向键。
- `src/app.rs`：`switch_hotkey`（718）/`apply_hotkey`（746）/`try_switch_hotkey`（2805）/`retry_hotkey`（787）；`hotkey_prompt`（827）提示卡：重试注册 / 换键 / 关闭提示，白名单进程存在时提供「关闭它们并重试」（二次确认）；托盘右键菜单不提供换键入口。
- `src/conflict.rs`（126 行，2 单测）：`normalize_process_names`、`find_running`（Toolhelp32）、`terminate`（按 PID）；`conflict_processes` 默认空，空/未确认绝不结束进程；按 exe 名匹配，不做占用者精确定位。

### 3.4 单实例（C-续4）

- `src/single_instance.rs`（157 行，1 单测）：`Local\LexiCode.SingleInstance` 命名互斥量；`acquire()` 在 `main` 最开头调用，已有实例时 `activate_existing()` 后直接退出（不开窗、不注册热键、不建托盘）。
- `activate_existing()` 最多等约 5s：优先 `FindWindowW("LexiCodeTray")` + `PostMessageW(WM_APP + 2)`（`tray::SHOW_REQUEST_MESSAGE`），让旧实例走正常显示流程；托盘窗口未建好时按标题 `LexiCode` 兜底恢复置前。真机双开/隐藏/最小化/`--minimized` 四种场景通过（AGENTS 00:17–00:18）。

### 3.5 简洁/详解档、usage、max_tokens（C-续5）

- 设置：`answer_style`（`compact` 默认 / `detailed`）、`max_tokens`（默认 800，设置页 200–4000）、`temperature`（默认 0.2，设置页 0.0–1.5）。
- 提示词与预算见 `docs/PROMPT.md`；`effective_max_tokens` 对简洁档 `clamp(1, 600)`；详细说明与流式下 usage 取得方式见 `docs/PROMPT.md` §4。
- usage：`llm::Usage` 解析 5 个 token 字段；`total_tokens == 0` 用输入+输出补齐；流式从末尾 usage 块（`stream_options.include_usage`）或兼容完整 JSON 取得；无 usage 为 `None`。结果上方显示「档位 · 本次输入 X / 输出 Y tokens（缓存命中 Z）」；缓存命中显示「缓存命中（0 token）」。
- 查询统计：`lookups` 记录成功查询；`lookup_stats` 汇总今日/累计；`lookups` 为累计历史，清缓存不重置；流式中断/失败不记。查词页「简洁｜详解」切换或「重新解释」以 `force=true` 重查；整句模式不使用档位选择。

### 3.6 查询缓存（C-续6）

- 表 `lookup_cache`；键 `(term, style, model, language, prompt_version)`；`force=true` 跳过读取并覆盖写入；只有成功且 `finish_reason != "length"` 的非文本结果写缓存（流式需等 `Explained` 完整结束）；整句不缓存；`auto_save` 独立。
- 限制：无 TTL/容量/LRU；键不含 `temperature`；按规范化后的 `term` 命中；`PROMPT_VERSION` 变化令全部旧缓存失效。

### 3.7 TTS 与音频缓存（C-续7 + v0.3）

- `Settings.tts_cache`（默认 `true`）与 `Settings.tts_engine`（默认 `auto`，19 字段之一）。
- **引擎选择**：`speak_with_options(text, use_cache, engine)`（`tts.rs:279`）。`use_cache=false` 或 `engine=Sapi` → SAPI 路径；`engine=Auto` → 短英文（≤60 字符、可打印 ASCII/空格）走 有道→百度，否则 百度；`Baidu` → 百度；`Youdao` → 有道→百度；在线全部失败 → 回退 SAPI；取消（`stop()`）不回退。
- **在线音色**：百度/有道 HTTP MP3（`fetch_mp3` L1171）；MCI `mciSendStringW` 播放（L1196–1211）；缓存 `<数据目录>/audio/<hash>.mp3`（域 `baidu-mp3-v1`/`youdao-mp3-v1`，`online_cache_key` L920）；校验 `is_valid_cached_mp3`（>1024 B）与 `is_plausible_mp3`（不似 JSON/HTML、ID3 或帧同步）；`.tmp` 原子写；坏缓存删除重取；`clear_audio_cache` 同时清 `.wav`/`.mp3`。
- **SAPI 离线**：首次用 PowerShell `System.Speech` 生成 WAV（`sapi-wav-v1`、FNV-1a64 键、`<数据目录>/audio/<hash>.wav`，`has_cjk` 选 `zh-default`/`en-US`）；`PlaySoundW` 异步播放；生成超时 10s、轮询 10ms；失败回退即时朗读；`CREATE_NO_WINDOW` 不闪控制台。
- **停播/缓存**：`stop()` 取消当前生成/播放；`SpeechHandle::drop` 在最后一个 clone 释放时停播并杀子进程；停止按钮在查词页与生词本页均可用（A-续5）；`clear_audio_cache` 先停本进程播放，只删缓存目录顶层 `.wav`/`.mp3`（不递归）。
- **真机**：Auto + `getUserById` → 有道 5,184 B MP3；百度 + 「异步编程」→ 百度 12,384 B MP3；停止正常；设置页下拉切换并保存（`tts_engine=auto` 落盘）；中/英文设置页 TTS 区无裁剪。
- **未实现/限制**：Edge TTS（因 TLS 重置未采用，保留候选）；语音/语速/试听选择；在线请求与 MCI 播放都在 UI 线程同步/阻塞发起（首次取流期间界面可能短暂无响应）；在线接口为第三方公开 HTTP 端点，可用性与合规性无 SLA；MP3 缓存校验是启发式；§9.3（ARCH）详列。

### 3.8 数据目录可配置（D-续1）

- 解析顺序：`LEXICODE_DATA_DIR` 环境变量 > `Settings.data_dir` > 默认 `%APPDATA%\LexiCode`（`settings::resolve_data_dir` T268）；环境变量/配置必须是绝对路径，否则报错并回退默认目录（设置页显示 `data_dir_error`）。
- `settings.json` 始终在 `%APPDATA%\LexiCode`；`wordbook.db` 与 `audio/` 在生效数据目录下。
- 迁移（`migrate_data_dir`，`app.rs:608`）：保存设置时若数据目录变化，先校验目标可写；目标已有 `wordbook.db` 则沿用目标（不覆盖）；否则 `checkpoint` 后复制 `wordbook.db`/`-wal`/`-shm` 与 `audio/`（音频失败不阻断），打开新库；失败回滚旧库并报错；旧目录保留。真机 12:14 E2E 迁移与清缓存通过；边界矩阵未逐项记录。

### 3.9 解释语言（D-续2）

- `Settings.explain_language` 默认 `zh-CN`，8 种（`settings::EXPLAIN_LANGUAGES`）；`language_instruction`（`llm.rs:197`）追加到系统提示词；查词与整句均追加；缓存键含语言。
- 整句模式的翻译方向仍由 `SYSTEM_PROMPT_TEXT` 决定（英文/其它→简体中文，中文→英文），`explain_language` 主要约束要点/术语等解释文字；`en-US` 真机通过，其余 7 种未逐项回填。

### 3.10 整句/段落翻译

- `llm::explain_text`（非流式）/`explain_text_stream`（流式，UI 默认）：`split_whitespace().join(" ")` 折叠空白；空文本直接报错；`chars().count() <= 4000`；`SYSTEM_PROMPT_TEXT` + 语言指令 + `build_text_prompt`；`max_tokens` 用设置值；不发送档位指令。
- 应用层：`term::looks_like_text` 识别；UI 输入上限 2000 字符；结果渲染同 Markdown；**不写生词本、不读写查询缓存、不参与 `auto_save`**；结果区显示用量行；v0.3 起与词条模式一样走流式，`Explained` 成功才记 `lookups`（`style` 记 `text`）。
- 真机：v0.2 11:25 真实整句翻译通过；v0.3 流式下整句实际输出未单独记录（流式主链路已通过），边界待补。

### 3.11 UIA 取词

- 设计见 `docs/uia-research.md`（§0.2 与 §3.5 为落地状态）；`src/uia.rs`（约 308 行，10 单测）+ `src/capture.rs`（约 583 行，13 单测）；`copy_selection`（`capture.rs:184`）UIA-first（500ms 预算、in-flight 防重入），失败回退 `copy_selection_via_ctrl_c`。
- 清洗与边界见 `docs/ARCHITECTURE.md` §4；逐应用矩阵未逐项回填；来源仍不区分 UIA/Ctrl+C。

### 3.12 托盘、开机自启、图标与 TXT（C-续9、D-续4）

- 托盘（`src/tray.rs`，280 行）：`LexiCodeTray` 隐藏窗口 + `Shell_NotifyIconW`；左键/双击打开、右键菜单「打开 LexiCode」「退出」；关闭窗口默认隐藏到托盘 + `EmptyWorkingSet`；`--minimized` 启动只留托盘；**`WM_TASKBARCREATED` 未实现**。
- 自启（`src/autostart.rs`，189 行）：HKCU Run 写 `"<exe>" --minimized`；`sync` 在保存设置时调用；失败只提示；`is_enabled` 只读。
- 图标（`assets/` + `build.rs`）：`make_icon.py` 生成 1024 母版与 `lexicode.ico`/`lexicode-256.png`/`icon-64.rgba`；`build.rs` 用 `rc.exe` 编图标 + VERSIONINFO（`0.3.0`）；窗口图标 `with_icon`。
- TXT（D-续4）：`export_txt`/`import_txt`/`import_txt_str`；块格式/TSV/纯词表自动识别；`# ` 注释、外层空行、CRLF 兼容；真机桌面 `wordbook.txt` 82 条往返无损。

### 3.13 流式输出（v0.3）

- **协议**：`build_stream_payload`（`llm.rs:486`）在普通 payload 上加 `stream: true`、`stream_options: { include_usage: true }`；`stream_request`（L573）发请求，非 2xx 时对 400/422 按错误体关键字依次去掉 `thinking`、`stream_options` 重试（最多 4 次尝试）；之后逐行读取。
- **SSE 解析**（`parse_sse_line` L291）：只处理 `data:` 行；`data: [DONE]` 结束；`delta.content`（或 `message.content`）累积；`finish_reason`、`usage` 取最后一次非空值；`error.message`/`error` 转错误；空行/非 `data:`/非法 JSON 忽略；兼容网关忽略 `stream` 直接返回整段 JSON 的行（L357–380）。
- **收尾**：累积内容 `trim` 后为空 → 空内容错误（有 `finish_reason` 则带上）；缺 `finish_reason` 默认 `"stop"`；`finish_explanation` 在 `"length"` 时追加截断警告；错误体与不完整流（未收到 `[DONE]` 但连接结束）按已收内容收尾/报错。
- **App 侧**：`start_lookup` 为每次查询递增 `lookup_seq`（生词本命中/缓存命中/spawn 三处），查询线程把 `Delta{seq,term,text}` 与最终 `Explained{seq,...}` 发回；`poll_worker` 先比对 `seq`（不匹配直接丢弃），再按输入词条判定过期；`Delta` 累加到 `result`，`result` 为空时状态改「正在生成「{term}」…」；`pending` 时加入生词本/重新解释禁用；流式中断若 `result` 非空则保留并提示「生成中断：{e}（已保留已生成的部分内容）」且不写缓存/统计/生词本。
- **测试**：llm 17 个（新增 4 个：`parse_sse_line_handles_content_finish_usage_and_done`、`parse_sse_line_surfaces_gateway_errors`、`stream_payload_requests_sse_with_usage`、`streaming_helpers_report_missing_key_without_network_call`）。
- **限制**：HTTP 总超时 120s 覆盖整个流；没有主动取消在途 HTTP 的连接（换查询/关窗只是丢弃结果，旧线程可能继续读到结束/超时）；`stream_options` 兼容重试依赖错误体关键字；SSE 只按单行 `data:` 解析，不合并多行 `data:`；不流式的情况（`ping`、公开 `explain`/`explain_text`）保留非流式；未做平滑节流/打字机延迟（增量来了就重绘）。

### 3.14 在线 TTS 音色（v0.3）

- 设计取舍：用户要求更自然的朗读音色；Edge TTS 端点 TLS 被重置、不可用，改用百度/有道公开 TTS HTTP 端点返回 MP3，经 MCI 播放；SAPI 作为离线/失败回退，保证无网也可读。
- 选择策略：`Auto` 下短英文（≤60 可打印 ASCII/空格）优先有道（英文词更自然），失败再百度；其它（含中文、长文本、代码标识符）用百度；`tts_engine` 可固定百度/有道/SAPI；`youdao_eligible`、`online_candidates` 见 `tts.rs:939–975`。
- 缓存：MP3 与 WAV 同目录（`<数据目录>/audio/`），域隔离哈希，`.tmp` 原子写；校验失败/播放失败删除重试，全部失败回退 SAPI；`clear_audio_cache` 同时清两类；`tts_cache=false` 时不读写缓存且直接走 SAPI。
- 状态与反馈：`UsedVoice` 用于状态栏音色提示（中文 `label()` / 英文 `voice_label_en`）；`TtsEngine` 有 `label`；设置页「朗读引擎」下拉 + 说明 + 缓存开关。
- 真机与限制见 §2、§3.7 与 `docs/ARCHITECTURE.md` §9.3。

### 3.15 NSIS 安装包、可选签名与 Release（v0.3）

- `installer/lexicode.nsi`（108 行，NSIS 3.13，Unicode + UTF-8 BOM）：按用户安装到 `%LOCALAPPDATA%\Programs\LexiCode`（`RequestExecutionLevel user`，无需管理员）；开始菜单与桌面快捷方式；`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode` 卸载项（DisplayName/Version/Publisher/URLInfoAbout/DisplayIcon/InstallLocation/UninstallString/QuietUninstallString/NoModify/NoRepair/EstimatedSize）；卸载移除文件/快捷方式/卸载键，**保留 `%APPDATA%\LexiCode`**；覆盖安装直接覆盖 exe。
- `release.yml`（196 行）：push tag `v*` 触发；`windows-latest`；`cargo build --release --locked`；校验 tag 版本与 `Cargo.toml` 一致；可选 PFX 签名（Secrets `WINDOWS_SIGN_CERT_PFX_BASE64`/`WINDOWS_SIGN_CERT_PASSWORD`，timestamp 默认 DigiCert RFC3161，可用 `WINDOWS_SIGN_TIMESTAMP_URL` 覆盖；未配置时 warning 并继续未签名）；打包 `lexicode-v{ver}-windows-x64.zip`（`target/release/lexicode.exe` + `LICENSE` + `README.md`）；安装 `nsis` 并 `makensis` 生成 `-setup.exe`；对各产物生成 `.sha256`（小写十六进制 + 两空格 + 文件名）与 `SHA256SUMS.txt`；`softprops/action-gh-release@v2` 发布 zip、setup、各 `.sha256` 与 `SHA256SUMS.txt`。
- `docs/SIGNING.md`（113 行）：说明产物、本地构建、NSIS 安装、可选签名、证书注意事项（OV/EV；硬件令牌/云签名不兼容当前 PFX 流程）与 SmartScreen 预期。
- 本地实测：`makensis` 生成 `lexicode-v0.3.0-windows-x64-setup.exe` 4,086,729 B（13:54:07，SHA-256 见页首）；静默安装（文件/快捷方式/HKCU 卸载项 DisplayVersion 0.3.0）→ 启动（标题 `LexiCode`）→ 静默卸载后文件/快捷方式/注册表清理、`%APPDATA%\LexiCode` 保留。
- runner 实测（2026-12-20 14:15）：CI run **50589684566** / Release run **50589698117** 成功；Release workflow 在 `windows-latest` 上完整实跑（构建 release、可选签名判断、安装 NSIS 并构建安装包、生成 `.sha256`/`SHA256SUMS.txt`、发布 Release），Release 已发布（https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 ）；资产 zip 5,550,054 B（SHA-256 `cd0a99e7…`）、setup 4,088,154 B（`76ed4e05…`）、`.sha256` 97 B/103 B、`SHA256SUMS.txt` 203 B，lead 下载核对哈希全部匹配；签名证书未配置 → `::warning::` → 未签名产物，签名逻辑未用真实证书验证；runner setup 与本地 4,086,729 B 略有差异（环境/NSIS 差异）。

---

## 4. 测试与真机验证

### 4.1 自动化

- `cargo test`：**172 passed = 132 单元（Windows）+ 40 集成**（lead 13:5x 实测）；`src/tts.rs` 文件内 25 个 `#[test]`，其中 1 个 `#[cfg(not(windows))]`，Windows 计 24；`llm.rs` 17 个。
- `cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release --locked`：lead 13:5x 报告全部通过；构建由 Codex/lead 执行，本 agent 未运行。
- release 产物：exe **12,187,648 B**（mtime 2026-12-20 13:47:52，SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`），VERSIONINFO 0.3.0；本地安装包 4,086,729 B（13:54:07）；两者已由 arch-docs 静态核对文件与哈希（只读命令）。
- CI/Release：v0.2.0 已实跑成功（CI 50580646101 / Release 50580631828；zip 5,518,950 B + sha256 97 B）；**v0.3.0 已发布**：`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功、Release 2026-12-20 14:15；资产 zip 5,550,054 B（SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`）、setup 4,088,154 B（SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`）、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B，lead 下载核对匹配；签名证书未配置，产物未签名。

### 4.2 真机状态

**v0.3 真机（lead 13:5x 记录）**：

- 流式输出：约 1.5s 出现半段、spinner/“正在生成”可见、4.9s 完成；usage 与缓存正常；
- 在线音色：有道（Auto + `getUserById`，5,184 B MP3）、百度（百度 + 「异步编程」，12,384 B MP3）；停止朗读正常；
- 设置页：「朗读引擎」下拉切换并保存（`tts_engine=auto` 落盘）；中/英文设置页 TTS 区无裁剪；
- 安装包：本地静默安装/启动/卸载通过（见 §3.15）；已恢复桌面快捷方式指向 `target\release\lexicode.exe`、setup 移入 `target/`；
- 发布：CI 50589684566 / Release 50589698117 成功，Release `v0.3.0` 已发布（2026-12-20 14:15），资产已由 lead 下载核对；产物未签名（见 §4.1）；
- 未逐项回填：流式断网/超时/网关 400、`[DONE]` 缺失、长回答、中途取消；在线音色断网/接口失败回退 SAPI；签名（证书路径，当前产物未签名）；逐应用 UIA 矩阵；8 种解释语言全矩阵；数据目录迁移边界；主题全页截图。

**v0.2 真机（lead 12:14 E2E 全部通过）**：

- A3 冒烟、主题/界面语言切换并持久化、English 界面、简洁/详解+usage、缓存命中 0 token、解释语言 en-US、TTS WAV 缓存与停止、数据目录迁移与清除缓存、热键冲突提示卡+白名单+重试、UIA/热键取词+剪贴板恢复、单实例四项；此前 C-续2/3/9、D-续4、整句翻译、设置页滚动等见 `AGENTS.md`。

### 4.3 发布结果与后续核对（2026-12-20 14:15）

1. ✅ 提交并推送：`main` = `35841e6`（`35841e6d76322939e37dc6bd92fa248ce0f80f3d`），tag `v0.3.0` 指向同一提交；v0.3 代码与文档（含 `docs/SIGNING.md`、`installer/`、`docs/images/streaming.png`、`docs/images/settings-tts.png`）已提交。
2. ✅ CI/Release：CI run **50589684566** 成功；Release run **50589698117** 成功（runner 上构建 release、可选签名判断、NSIS 安装包、`.sha256`/`SHA256SUMS.txt`、发布 Release 全流程实跑）。
3. ✅ Release：GitHub Release `v0.3.0` 已发布（2026-12-20T06:15:25Z / 北京时间 14:15，`draft=false`、`prerelease=false`，https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 ）；资产 zip 5,550,054 B、setup 4,088,154 B、`.sha256` 97 B/103 B、`SHA256SUMS.txt` 203 B；lead 下载核对 SHA-256 全部匹配。
4. ⚠️ 签名：证书未配置，runner 走「未配置 → `::warning::` → 发布未签名产物」路径；**产物未签名**，PFX 签名/时间戳/verify 逻辑未用真实证书验证。后续由用户提供 OV/EV 证书并配置 Secrets 后重跑 Release 验证签名与 SmartScreen。
5. 文档：arch-docs 回写 6 份文档（ARCHITECTURE/PROMPT/roadmap/issues/uia-research/SIGNING）；README/CHANGELOG/CONTRIBUTING 由 readme-docs 同步；AGENTS/分工单由 lead 维护。
6. 未逐项真机项（§4.2 列表）在后续小版本补测并回填；代表截图/日志归入 `docs/images/` 或 `target/`（不入库）。

---

## 5. 后续待办与候选方向

### 5.1 v0.3 收尾（已发布，剩余可选项）

- ✅ 已完成（2026-12-20 14:15）：提交 `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功、Release 发布、资产下载核对、文档回写。
- ⚠️ 剩余：签名证书（需用户提供 OV/EV 证书与 Secrets；当前产物未签名）；真机补测并回填：流式失败/取消/长回答/网关差异；在线音色断网与回退；安装包升级安装/静默卸载保留数据边界；SmartScreen。

### 5.2 已存在限制（不阻塞 v0.3，详见 `docs/ARCHITECTURE.md` §9.3）

- 托盘 `WM_TASKBARCREATED` 未实现；无自动更新；签名证书未配置（v0.3.0 发布产物未签名）；
- 流式：无主动取消在途 HTTP（换查询只丢弃结果）、总超时 120s、`stream_options` 兼容依赖错误体关键字、不合并多行 `data:`、无打字机节流；
- 在线 TTS：第三方公开 HTTP 端点无 SLA/可随时变动、UI 线程同步发起、无语音/语速/试听、Edge TTS 未采用、MP3 缓存校验为启发式；
- UIA：无 IUIAutomation2 超时、仅首个选区 range、来源不区分 UIA/Ctrl+C、无逐应用能力缓存、矩阵未逐项回填；
- 查询缓存无 TTL/容量淘汰；`lookups` 只增不减；`COLLATE NOCASE` 仅 ASCII；
- 解释语言与整句翻译方向叠加的体验待确认；英文界面下后端错误提示多为中文；
- 热键无录制、冲突按进程名匹配；冲突白名单不精确定位占用者；
- 安装包仅 per-user、无 MSI/ARM64/自动更新/卸载保留数据的可选清理；NSIS 需本地/runner 安装；
- CSV/Anki/TXT 格式边界与导入无事务（见 `docs/ARCHITECTURE.md` §5、§9.3）。

### 5.3 候选增强（P2 之后）

- 发布体验：自动更新、签名证书/云签名、MSI/ARM64、Release notes 模板；
- 音频：Edge TTS 备选（若端点恢复）、`tts_voice`/`tts_rate`、试听、在线音色探测与超时上限、朗读失败原因展示；
- 流式：主动取消/断流重连、流式与缓存/自动保存的细粒度交互、长回答滚动跟随；
- UIA：按进程能力缓存、`IUIAutomation2` 超时、多 range/多行选区、来源与失败原因提示；
- 缓存与统计：TTL/容量上限、按模型/语言筛选清理、usage 更细粒度；
- 热键：按键录制、冲突占用者定位、托盘菜单换键；
- 数据：迁移进度/取消、备份/恢复、导出全部设置；
- i18n：后端错误字符串 key 化，英文界面全覆盖。

---

## 6. 协作与文档约定

- 分工：Codex/lead 负责 `src/**`、`Cargo.toml`、`installer/**`、`.github/**`、构建与真机；dsh 负责 README/CHANGELOG/CONTRIBUTING 与 `docs/**`（`docs/分工详情单.md` 正文与 §13 由 Codex 维护，dsh 只追加 §11 记录）。
- 文档同步触发：每次功能/修复批次后按新源码更新数字（测试数、行号、exe/setup 体积/时间/哈希、真机状态），历史数字保留在 `CHANGELOG.md` 与 Git 记录中，不在当前文档中冒充现状。
- 验证口径：`cargo`/`git` 由 Codex/lead 执行，文档 agent 只读源码并静态核对；真机结论必须标明来源（`AGENTS.md` 记录、lead 同步、截图/日志）；未逐项回填项明确写“待补/未逐项回填”，不写成已通过。
- 文档链接：`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/uia-research.md`、`docs/issues-from-dsh.md`、`docs/roadmap-v0.2.md`、`docs/SIGNING.md`（相对链接）。

---

*本文随 v0.3 实现与本地验证同步；状态或数字与源码/`AGENTS.md` 不一致时，以 `src/**`、`docs/ARCHITECTURE.md` 与 lead 的实测/发布记录为准。*
