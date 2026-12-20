# LexiCode v0.2 路线图与设计（2026-12-20 12:16 复核）

> **状态（按 2026-12-20 12:06 源码、lead 11:59 测试与 12:14 E2E 复核更新）**：v0.2 功能开发与真机 E2E 已全部通过，已于 2026-12-20 发布 v0.2.0（commit `7e8f80f`、tag `v0.2.0`，GitHub Release 资产 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256` 97 B；CI/Release 均为成功）。已有 157 passed = 117 单元（Windows）+ 40 集成；release exe 为 12,114,944 B（mtime 2026-12-20 12:13:20，SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6`，lead 12:13:20 重建）；`build.rs` VERSIONINFO 已改为读取 `CARGO_PKG_VERSION`（当前 0.2.0）；`v0.2.0` tag、CI 与 GitHub Release 由 lead 执行（提交/推送状态以 lead 的 Git 记录为准）。
>
> 真机状态：A3 冒烟、C-续1 主题/界面语言、C-续4 单实例 + 冲突提示卡/白名单/重试、C-续5 简洁/详解+usage、C-续6 缓存命中 0 token、C-续7 TTS WAV 缓存与停止、C-续9 托盘/自启/图标/TXT、D-续1 数据目录迁移与清除缓存、D-续2 解释语言 en-US、D-续3 English 界面、整句翻译、UIA/热键取词+剪贴板恢复均已于 lead 12:14 E2E 通过；逐应用 UIA 矩阵与边界明细未逐项回填，安装包/签名/自动更新未做（以 `docs/ARCHITECTURE.md` §9.2 为准）。本 agent（arch-docs）未运行 `cargo` / `git`，源码行号与测试数按 12:03–12:06 静态核对；真机结论引用 lead 12:14 复核。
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

> 任务编号沿用 `docs/分工详情单.md` §13/§13.1；整句/段落翻译（用户 12:04 追加）在源码中已实现（`llm::explain_text`），本文按“整句/段落翻译”记录，不再新造任务编号。

### 1.3 v0.2 目标

1. **更好用**：现代主题与卡片式界面、设置页分区、整句/段落翻译、解释语言可选、界面中/英文、查询缓存与 TTS 缓存、简洁/详解档位。
2. **更可控**：固定窗口/置顶、热键可配置、单实例、热键冲突提示与白名单、数据目录可修改、关闭到托盘/开机自启、低占用。
3. **可发布**：版本号 `0.2.0`、`.gitignore` 覆盖 v0.2 数据、CI/Release 工作流与 `v0.2.0` GitHub Release。

---

## 2. 交付状态总表（2026-12-20 12:16 复核）

| 编号 | 内容 | 状态 | 实现要点 / 证据 |
| --- | --- | --- | --- |
| C-续1 | 主题与简洁现代 UI | ✅ 已实现，真机通过 | `src/theme.rs`（13 单测）：`Theme { Auto, Dark, Light }`、`Palette`、`resolve`、`detect_system_dark`、`apply_theme`；默认偏暗色、自动模式失败回退暗色；顶栏/页签/卡片/设置页分区。真机 11:58 设置页滚动/换行、12:14 主题切换并持久化/English 界面 E2E 通过；代表截图已入库 `docs/images/`（深色主界面、简洁/详解、缓存命中、浅色英文、设置页上/中/下、热键冲突提示卡，共 9 张；全页视觉矩阵未逐项覆盖） |
| C-续2 | 窗口置顶 / 固定大小 | ✅ 已实现，真机通过 | `Settings.pinned` / `fixed_size`；`apply_window_prefs` + `sync_window_frame`（winit 只清 `WS_SIZEBOX` 不清 `WS_MAXIMIZEBOX`，需 Win32 兜底）；真机通过（AGENTS 23:00 记录） |
| C-续3 | 热键可配置 | ✅ 已实现，真机通过 | `src/hotkey.rs`（9 单测）；默认 `Ctrl+Alt+D`；仅修饰键 + A–Z/0–9/F1–F12，无录制按钮；设置页输入 + 应用；失败回滚；真机通过（AGENTS 23:17 记录） |
| C-续4 | 单实例 + 冲突提示/重试/换键/白名单 | ✅ 已实现，真机通过 | 单实例真机通过（00:17–00:18）；冲突提示卡 + 白名单确认关闭 + 重试 12:14 E2E 通过；实现见 `conflict.rs` 2 单测、`hotkey_prompt`、`app.rs:814` |
| C-续5 | 简洁/详解档 + usage + max_tokens | ✅ 已实现，真机通过 | 三套系统提示词 + `PROMPT_VERSION`；`AnswerStyle`；`effective_max_tokens`（简洁档封顶 600）；`lookup_stats` 今日/累计；`format_usage_line`；设置页解释设置；12:14 E2E 简洁/详解与 usage 通过 |
| C-续6 | 查询缓存 | ✅ 已实现，真机通过 | `lookup_cache` 表；键 `(term, style, model, language, prompt_version)`；命中 0 token 并提示；`force` 跳过；截断/文本不缓存；设置页条数 + 清除；12:14 E2E 命中 0 token 通过 |
| C-续7 | TTS 音频缓存 | ✅ 已实现，真机通过 | `src/tts.rs`：SAPI 生成 WAV → 缓存到 `<数据目录>/audio/<hash>.wav` → `PlaySoundW` 播放；无缓存/失败回退即时朗读；设置页「缓存朗读音频」+「清除音频缓存」；12:14 E2E WAV 缓存与停止通过 |
| C-续8 | 发布准备 | ✅ 已发布 | `.gitignore` 已覆盖 v0.2 数据；`Cargo.toml` 版本 `0.2.0`，`build.rs` VERSIONINFO 版本读取 `CARGO_PKG_VERSION`（0.2.0 已核对）；CI/Release 工作流已存在；`v0.2.0` 已发布（`7e8f80f`、tag、Release zip + sha256）；无安装器/签名/自动更新 |
| C-续9 | 托盘/关闭到托盘/开机自启/图标/TXT | ✅ 已实现，真机通过 | `tray.rs`、`autostart.rs`、`single_instance.rs`、`build.rs` + `assets/`、`wordbook.rs` TXT；真机（23:50–23:57、11:26、00:17–00:18）；`WM_TASKBARCREATED` 仍未实现 |
| D-续1 | 数据目录可修改 | ✅ 已实现，真机通过 | `Settings.data_dir` + `LEXICODE_DATA_DIR` 覆盖；`resolve_data_dir`（绝对路径校验）；`migrate_data_dir` 复制库/音频、旧目录保留；设置页输入 + 更改目录/恢复默认/打开目录；12:14 E2E 迁移与清除缓存通过；边界未逐项记录 |
| D-续2 | 解释语言 | ✅ 已实现，真机通过 | `explain_language` 8 种，默认 `zh-CN`；`language_instruction()`；缓存键含语言；11:25 真实整句翻译、12:14 E2E `en-US` 通过；8 种全矩阵未逐项回填 |
| D-续3 | 界面语言 i18n | ✅ 已实现，真机通过 | `src/i18n.rs`（6 单测）：`Lang { ZhCn, EnUs }`、`parse`、`pick`、`tr`；`ui_language` 设置与即时切换；12:14 E2E English 界面通过；后端错误字符串仍以中文为主 |
| — | 整句/段落翻译 | ✅ 已实现，真机通过 | `llm::explain_text` + `SYSTEM_PROMPT_TEXT`；`build_text_prompt`；整句输入 4000 字符上限、UI 2000 字符；不写生词本/缓存；11:25 真机通过 |
| — | UIA 取词 | ✅ 已实现，E2E 通过 | `src/uia.rs`（约 308 行，10 单测）+ `capture.rs` UIA-first（500ms 预算、in-flight 防重入、Ctrl+C 回退，13 单测）；12:14 E2E UIA/热键取词 + 剪贴板恢复通过；逐应用矩阵未逐项回填 |
| B-续6 | 文档同步 | ✅ 已完成（待 lead 复核） | `ARCHITECTURE.md`、`PROMPT.md`、`roadmap-v0.2.md`、`issues-from-dsh.md`、`uia-research.md` 按 12:06 源码与 12:14 复核同步；README/CHANGELOG/CONTRIBUTING 由 readme-docs/lead 负责 |

**测试分布（静态核对，lead 11:59 实测、12:14 复核 157 passed）**：单元 117（Windows）= app 5 + autostart 2 + capture 13 + conflict 2 + hotkey 9 + i18n 6 + llm 13 + settings 5 + single_instance 1 + term 8 + theme 13 + tts 13 + uia 10 + wordbook 17；`tts.rs` 另有 1 个 `#[cfg(not(windows))]` 测试（文件内 14，Windows 计 13）。集成 40 = regression 6 + settings 6 + term 10 + txt 6 + wordbook 12。

---

## 3. 设计与实现要点

### 3.1 主题与界面（C-续1、D-续3）

- `src/theme.rs`：`Theme` 支持 `auto` / `light` / `dark`；`palette(dark)` 提供背景/面板/卡片/文字/强调/状态色；`resolve` 把 Auto 解析为检测到的系统明暗（`detect_system_dark`，取 `raw.system_theme` 或 `ctx.system_theme`，检测不到回退暗色）；`apply_theme` 同时设置暗/亮 `Visuals`、样式与 `ctx.set_theme(...)`；`build_visuals` / `apply_style` / `card_frame` 统一圆角、间距与卡片层次。
- 界面：顶栏（品牌/副标题、置顶按钮、设置/生词本/查词切换）、页签、查词输入卡片、结果卡片（支持 `###` 标题、`- ` 列表、行内 `**bold**` 与 `` `code` ``，不支持表格/代码块/链接）、生词本卡片列表、设置页按分区组织（外观、模型接口、查询与缓存、数据目录、热键与白名单、朗读、通知/更新等，以源码为准）。
- `src/i18n.rs`：`Lang { ZhCn, EnUs }`，`parse` 兼容 `zh-CN`/`en-US` 及别名，非法回退中文；`pick(zh, en)` / `tr(key)` 供界面文案；`Settings.ui_language` 默认 `zh-CN`，切换后即时重绘并写盘；prompt 语言由 `explain_language` 单独控制，与界面语言解耦。后端错误字符串（llm/settings/wordbook/capture 等）目前仍以中文为主，英文界面下可能混有中文提示（已知限制）。
- 窗口外观：主窗口 560×720、最小 460×560；图标 `assets/icon-64.rgba`（64×64）由 `main.rs` 通过 `.with_icon` 设置；`pinned`/`fixed_size` 启动即生效（见 §3.2）。

### 3.2 窗口置顶 / 固定大小（C-续2）

- `Settings.pinned` / `fixed_size` 默认 `false`，`main.rs` 按设置加 `with_window_level` / `with_resizable(!fixed_size)` / `with_maximize_button(!fixed_size)`；运行期 `apply_window_prefs`（`app.rs:374`）比较 `applied_pinned` / `applied_fixed_size` 后发 `ViewportCommand::WindowLevel` / `Resizable` / `EnableButtons`；`sync_window_frame`（`app.rs:2780`）每帧用 Win32 兜底同步 `WS_SIZEBOX` / `WS_MAXIMIZEBOX`（固定大小且已最大化时 `SW_RESTORE`）。
- 顶栏「置顶/已置顶」按钮（`toggle_pinned`，`app.rs:419`）立即写盘并提示；设置页「窗口」行两个复选框。旧 `settings.json` 缺字段走默认。
- 注意：winit 的 `resizable(false)` 只清 `WS_SIZEBOX`，不清 `WS_MAXIMIZEBOX`，所以需要 `EnableButtons` + Win32 样式位兜底（不这样做会出现“固定大小但仍可最大化”）。

### 3.3 热键可配置与冲突处理（C-续3 / C-续4）

- `src/hotkey.rs`：`DEFAULT_HOTKEY = "Ctrl+Alt+D"`；`HotkeySpec`；`normalize_hotkey`（大小写/空格不敏感，至少一个 Ctrl/Alt/Shift/Win，恰好一个主键 A–Z、0–9、F1–F12；拒绝空、重复修饰、多主键、未知项）；`format_hotkey` / `format_hotkey_of`；`describe_register_error`（把 Win32 注册失败翻译为中文提示）。**未实现**按键录制按钮，不支持 Space/Tab/Enter/Esc/方向键。
- `src/app.rs`：`switch_hotkey` / `apply_hotkey` / `try_switch_hotkey`（注销旧键 → 注册新键，失败回滚旧键并保留原设置）；部署时启动注册失败会显示 `hotkey_prompt` 提示卡（重试注册 / 换键 / 关闭提示），并进入“未生效”状态（状态栏提示）；`hotkey_manager` 由 `LexiCodeApp` 持有，运行期操作在 UI 线程完成。
- `src/conflict.rs`：`normalize_process_names`（逗号/分号/换行分隔，归一化为小写 exe 名）、`find_running`（按名匹配当前进程）、`terminate`（`TerminateProcess`）。`Settings.conflict_processes` 默认空；**留空时绝不结束任何进程**；仅在提示卡中点击「关闭它们并重试」并二次确认后才结束白名单内进程，随后延时重试注册几次；白名单命中信息会显示在提示卡中。
- 残余限制：`try_switch_hotkey` 失败不落盘、旧键保留，但全局热键管理器初始化失败时需要重启；冲突检测按进程名匹配，不做窗口/热键持有者精确识别；白名单结束进程会丢失该进程未保存数据（需用户确认）。

### 3.4 单实例（C-续4）

- `src/single_instance.rs`（157 行）：`Local\LexiCode.SingleInstance` 命名互斥量（`CreateMutexW` + `GetLastError() == ERROR_ALREADY_EXISTS`），`InstanceGuard` 存活期间持锁、Drop 释放；`acquire()` 在 `main.rs` 最开头调用，已有实例时执行 `activate_existing()` 后直接 `exit 0`（不开窗、不注册热键、不建托盘）；`guard` 活到 `main` 结束。
- `activate_existing()` 最多等约 5 秒（50×100ms）：优先 `FindWindowW("LexiCodeTray")` 并 `PostMessageW(WM_APP + 2)`（`tray::SHOW_REQUEST_MESSAGE`），让旧实例走正常显示流程（`request_show()` → `show_window`）；托盘窗口尚未建好时兜底按标题 `LexiCode` 查找窗口并 `ShowWindow`/`SetForegroundWindow`。真机双开/隐藏/最小化/`--minimized` 四种场景通过（AGENTS 00:17–00:18）。
- 与 `--minimized` 的交互：`main.rs` 识别 `--minimized` 后先取互斥量，已有实例时仍先激活旧窗口。

### 3.5 简洁/详解档、usage、max_tokens（C-续5）

- 设置：`answer_style`（`compact` 默认 / `detailed`）、`max_tokens`（默认 800，设置页 200–4000）、`temperature`（默认 0.2，设置页 0.0–1.5）。
- 提示词与预算：三套系统提示词与 `PROMPT_VERSION`（`v3-2026-12-20`）见 `docs/PROMPT.md`；`effective_max_tokens` 对简洁档 `clamp(1, 600)`，详解与整句用设置值；`max_tokens` 设置说明“简洁目标是 180–250 token；详解给完整六段”。
- usage：`llm::Usage` 解析 `prompt_tokens` / `completion_tokens` / `total_tokens` / `prompt_cache_hit_tokens` / `prompt_cache_miss_tokens`；`total_tokens == 0` 用输入+输出补齐；无 usage 则 `None`。结果上方显示「档位 · 本次输入 X / 输出 Y tokens（缓存命中 Z）」；缓存命中显示「缓存命中（0 token）」。
- 查询统计：`lookups` 表记录每次查询（时间、来源、输入/输出/缓存命中 token 等），`lookup_stats` 汇总今日/累计次数与 token 并显示在设置页；`lookups` 是**累计历史，清空缓存不重置**。
- 档位切换：查词页「简洁｜详解」分段按钮；切档或点「重新解释」以 `force=true` 请求；缓存命中后切档会重新请求并覆盖当前档位缓存；整句模式不使用档位选择。

### 3.6 查询缓存（C-续6）

- 表：`lookup_cache`（`key TEXT PRIMARY KEY`、`term`、`style`、`model`、`language`、`prompt_version`、`explanation`、`finish_reason`、`created_at` 等，完整 DDL 见 `docs/ARCHITECTURE.md` §5.1）。
- 键：`(term, style, model, language, prompt_version)`；`prompt_version` 取自 `llm::PROMPT_VERSION`；`force=true`（重新解释/档位切换）跳过读取并覆盖写入。
- 命中与写入：`start_lookup` 先查生词本（非 force），再查 `lookup_cache`；命中直接展示并提示「缓存命中（0 token）「term」；点「重新解释」可重新请求模型」；只有成功且 `finish_reason != "length"` 的非文本查词才写缓存；整句翻译不缓存；`auto_save` 仍独立决定是否写入生词本。
- 清理：设置页显示缓存条数并「清除查询缓存」；清缓存不影响生词本与 `lookups` 历史；当前没有按 TTL/容量自动淘汰策略。
- 限制：缓存键不含 `temperature`，改温度不会自动失效（需递增 `PROMPT_VERSION` 或清缓存）；缓存按规范化后的 `term` 命中。

### 3.7 TTS 音频缓存（C-续7）

- `Settings.tts_cache`（默认 `true`）：开时首次用 PowerShell `System.Speech` 生成 WAV（`SetOutputToWaveFile`），写入 `<数据目录>/audio/<16 位十六进制>.wav`；之后用 `PlaySoundW` 进程内播放，不再拉起 `powershell.exe`。
- 键与校验：`cache_key = "sapi-wav-v1|" + voice + "|" + trim(text)` 的 FNV-1a 64 位哈希（`tts.rs:558` 附近）；缓存文件需大于 44 字节 WAV 头（`is_valid_cached_wav`）；生成超时约 10 秒（轮询子进程）；生成成功后 `play_wav_file`；缓存缺失/无效时生成并尝试播放；生成失败回退即时朗读；`stop()` 可中断当前子进程；`Speaker` 退出时由 Drop 清理子进程。
- 设置页：朗读分区有「缓存朗读音频」开关与「清除音频缓存」（仅删 `<数据目录>/audio` 下 `wav`/`mp3`，不影响生词本）；关闭缓存后每次即时朗读、不写新缓存，但旧缓存文件保留到手动清除。
- 与设计稿的差异：未实现 `tts_engine`（SAPI/Edge）、`tts_voice`、`tts_rate`、试听与在线神经语音；当前只用系统默认语音 + SAPI WAV 缓存。Edge TTS 保留为后续候选（见 §5）。
- 目录：音频缓存随数据目录（`audio_dir` 由 `data_dir_or_default` 决定）；`clear_audio_cache()` 当前实现见 `tts.rs:519` 附近。

### 3.8 数据目录可配置（D-续1）

- `Settings.data_dir` 默认空（用默认 `%APPDATA%\LexiCode`）；解析顺序：`LEXICODE_DATA_DIR` 环境变量 > `Settings.data_dir` > 默认目录（`settings::resolve_data_dir`，`settings.rs:260`）；环境变量/配置必须是绝对路径，否则报错并回退默认目录（设置页显示 `data_dir_error` 提示）。
- `settings.json` 始终在 `%APPDATA%\LexiCode`（要先读到它才知道 `data_dir`）；`wordbook.db` 与 `audio/` 在生效数据目录下；`wordbook_path()` / `audio_dir()` 使用生效目录。
- 迁移（`app.rs:600` `migrate_data_dir`）：保存设置时若数据目录变化，弹确认后迁移——目标目录与当前目录相同则不动；`create_dir_all` + 探针检查可写；若目标目录已有 `wordbook.db` 则沿用目标现有数据（不覆盖）；否则先对当前库 `PRAGMA wal_checkpoint(TRUNCATE)`，复制 `wordbook.db` / `-wal` / `-shm` 与音频缓存（音频复制失败不阻断），再打开目标库；打开失败回滚旧库；成功后重新打开生词本、刷新缓存/统计；旧目录数据保留。
- 设置页：数据目录输入框（L200 字符）+「更改目录」「恢复默认」「打开目录」；显示当前生效目录与来源（默认/设置/环境变量）及说明；`LEXICODE_DATA_DIR` 生效时设置页提示覆盖关系。
- 待办：真机迁移验证（目标为空、目标已有库、同目录、非法相对路径、WAL 存在）。

### 3.9 解释语言（D-续2）

- `Settings.explain_language` 默认 `zh-CN`；支持 8 种：`zh-CN`、`en-US`、`ja-JP`、`ko-KR`、`fr-FR`、`de-DE`、`es-ES`、`ru-RU`（`settings::EXPLAIN_LANGUAGES`）。
- `llm::language_instruction` 生成 `输出语言：{name}（{code}）。请用该语言输出全部解释；词条、标识符拆分与代码片段保持原文。`，追加到系统提示词后；`build_user_prompt(term, style, language)` 也带语言行；查词与整句模式都会追加。
- 缓存键含 `language`，改解释语言不会误命中旧语言缓存；`PROMPT_VERSION` 仍控制整体提示词版本。
- 界面：设置页「解释语言」下拉（8 项）；`app.rs:482` 保存时只接受白名单代码，防止手改配置；默认中文行为与旧配置一致。
- 注意：整句模式的翻译方向仍由 `SYSTEM_PROMPT_TEXT` 决定（英文/其它→简体中文，中文→英文），`explain_language` 主要约束要点/术语等解释文字；若选非中文解释语言，翻译方向与解释语言可能不同，需按真机结果确认体验。

### 3.10 整句/段落翻译

- `llm::explain_text(settings, text, style)`：`split_whitespace().join(" ")` 折叠空白；空文本直接报错（不发网络请求）；`chars().count() <= 4000`；使用 `SYSTEM_PROMPT_TEXT` + 语言指令 + `build_text_prompt`（`待翻译文本：\n{text}`）；请求非流式、`max_tokens` 用设置值；不发送档位指令；`temperature` 同设置。
- 应用层：输入识别（`term::looks_like_text`）与 `start_lookup` 决定查词还是整句/段落；整句输入 UI 上限 2000 字符（源码 4000 字符）；结果渲染同 Markdown；**不写生词本、不读写查询缓存、不写查询统计的档位缓存**（`lookups` 是否记录以源码为准；缓存/生词本路径明确排除）；结果显示「整句翻译/段落」标签与 usage（如有）。
- 状态与错误：超长/空输入、模型空内容、`length` 截断警告、缺 Key 等复用 `llm` 错误文案；`ping` 仍用于连接测试。
- 真机：11:25 真实整句翻译通过；多语言/超长文本边界待补。

### 3.11 UIA 取词

- 设计见 `docs/uia-research.md`（§0.2 与 §3.5 为 v0.2 落地状态）；实现：`src/uia.rs` 约 308 行、10 单测；`src/capture.rs` 中 `copy_selection`（`capture.rs:184`）先尝试 `uia::selection_text`（`UIA_PROBE_TIMEOUT = 500ms`，`timeout.min(500ms)`，`UIA_PROBE_IN_FLIGHT` 进程级防重入，`probe_with_budget`），失败/为空/在途时回退 `copy_selection_via_ctrl_c`（修饰键等待 800ms + 30ms、序列号轮询等）。
- 清洗与边界：`uia::sanitize_selection`（`uia.rs:35`）：≤2000 字符、≤2 行，拒绝非空白控制字符，折叠空白；焦点元素 + 最多 6 层祖先；仅取 TextPattern 首个选区 range；`GetText(-1)`；非 Windows 返回 `None`。
- 测试：`uia.rs` 10 个、`capture.rs` 13 个单测；12:14 E2E 取词 + 剪贴板恢复通过；逐应用兼容矩阵（VS Code、记事本、浏览器/Electron、Office、终端、提权窗口等）未逐项回填；来源仍不区分 UIA/Ctrl+C（`CaptureSource` 只有 Selection/Clipboard）。

### 3.12 托盘、开机自启、图标与 TXT（C-续9、D-续4）

- 托盘（`src/tray.rs`）：Win32 隐藏窗口类 `LexiCodeTray` + `Shell_NotifyIconW`；左键/双击打开 LexiCode，右键菜单「打开 LexiCode」「退出」；关闭窗口（点 X）默认隐藏到托盘并调用 `EmptyWorkingSet` 降低工作集；托盘「退出」真正退出；`--minimized` 启动时隐藏主窗、仅留托盘；**`WM_TASKBARCREATED` 未实现**，Explorer 重启后托盘图标不会自动恢复（已知限制，见 `docs/ARCHITECTURE.md` §9.2）。
- 自启（`src/autostart.rs`）：HKCU `Software\Microsoft\Windows\CurrentVersion\Run` 写 `"<exe>" --minimized`；`is_enabled` / `enable` / `disable` / `sync`；设置项 `start_with_windows` 默认 `false`，保存设置时同步注册表；失败在状态栏提示。
- 图标（`assets/` + `build.rs`）：`assets/make_icon.py` 生成 1024 母版（蓝紫→天蓝渐变圆角方块 + 白色「A 文」），输出 `lexicode.ico`（16–256 多尺寸）、`lexicode-256.png`、`icon-64.rgba`；`build.rs` 用 `rc.exe` 编译图标 + VERSIONINFO 嵌入 EXE（`FileVersion`/`ProductVersion` 读取 `CARGO_PKG_VERSION`，当前 0.2.0，lead 已核对）；`main.rs` 设置窗口图标；桌面快捷方式图标指向稳定路径 `%LOCALAPPDATA%\LexiCode\lexicode.ico`（69,883 B）。
- TXT（D-续4）：`Wordbook::export_txt` / `import_txt` / `import_txt_str`；导出可往返块格式（`=== 词条 ===` + 解释，行首 `\` 与块头样行转义）；导入自动识别块格式 / TSV（`词条\t…\t解释`，兼容桌面 `wordbook.txt` 的 `词条\t\t释义`）/ 纯词表；`# ` 注释跳过、外层空行裁剪、CRLF 兼容；生词本页「导入 TXT」「导出 TXT」；真机用户桌面 `wordbook.txt` 82 条导入、导出 82 条、往返无损（11:26）。

---

## 4. 测试与真机验证

### 4.1 自动化

- `cargo test`：**157 passed = 117 单元（Windows）+ 40 集成**（lead 11:59 实测、12:14 复核）；`src/tts.rs` 另有 1 个 `#[cfg(not(windows))]` 测试未计入。
- `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`：lead 11:59 报告 exit 0，12:14 复核通过。
- `cargo build --release`：exe 12,114,944 B（mtime 12:13:20，SHA-256 见页首，lead 12:13:20 重建）；由 Codex/lead 构建，本 agent 未运行。
- CI/Release：已在 GitHub runner 实跑成功（CI 50580646101、Release 50580631828）；`v0.2.0` tag 已推送，GitHub Release 已发布（`lexicode-v0.2.0-windows-x64.zip` 5,518,950 B + `.sha256` 97 B）。

### 4.2 真机状态（按 lead 12:14 E2E 复核）

**已通过（lead 12:14 汇总）**：

- A3 冒烟（查词、生词本、朗读、热键、设置、CSV/Anki 往返）；主题/界面语言切换并持久化；English 界面；简洁/详解与 usage 行；查询缓存命中 0 token；解释语言 en-US；TTS WAV 缓存与停止；数据目录迁移与清除缓存；热键冲突提示卡 + 白名单确认关闭 + 重试；UIA/热键取词 + 剪贴板恢复；单实例四项（重复启动/隐藏/最小化/`--minimized`）；
- 此前真机项：C-续2 置顶/固定大小；C-续3 热键可配置与回滚；C-续4 单实例（00:17–00:18）；C-续9 托盘/关闭到托盘/低占用/开机自启/热键从托盘恢复/图标；D-续4 TXT（桌面 82 条往返，11:26）；整句翻译真实请求（11:25）；设置页滚动与长说明换行（11:58）。

**未逐项回填 / 待执行（见 `docs/ARCHITECTURE.md` §9.2）**：

- 逐应用 UIA 矩阵明细（VS Code、Office、终端、提权窗口等）与边界用例；8 种解释语言全矩阵；数据目录迁移空目标/已有库/回滚边界；主题全页截图；
- 发布步骤：提交推送（`7e8f80f`）、CI、`v0.2.0` tag、Release zip/`.sha256` 已完成（2026-12-20）；代表截图已脱敏拷入 `docs/images/` 并由 README 引用；安装包、签名、自动更新未做。

### 4.3 发布前检查清单

1. 真机 E2E 结果由 lead 统一登记到 `AGENTS.md`；截图/日志（脱敏）补齐并归档。
2. ~~由 lead 提交并推送 v0.2 改动；确认 CI 绿；打 `v0.2.0` tag，运行 Release 工作流产出 zip 与 `.sha256`~~ ✅ 已完成（`7e8f80f`；CI 50580646101 / Release 50580631828 成功）。
3. 同步 README/CHANGELOG/CONTRIBUTING（readme-docs/lead）；本文件与 `ARCHITECTURE.md`、`PROMPT.md`、`uia-research.md`、`issues-from-dsh.md` 再核对一次数字与链接。
4. ~~截图从 `target/` 拷入 `docs/images/` 并脱敏；README 引用稳定路径。~~ ✅ 已完成（9 张脱敏截图；含 `oc_sk_` token 的 `e2e-uia-result.png` 已排除，不入库）。
5. 用户桌面 `settings.json` / 生词本不受测试影响（用隔离 `%APPDATA%` 验证）。

---

## 5. 后续待办与候选方向

### 5.1 v0.2 收尾（发布前）

- C-续8 提交、tag、Release（lead）；UIA 逐应用矩阵与边界用例明细回填；英文界面下后端错误文案中文化残留（可用 i18n key 化后续处理）；~~截图入 `docs/images/`~~ ✅ 已完成。
- 文档：`AGENTS.md` 顶部“当前进度”与变更记录、`docs/分工详情单.md` §11 由 lead 更新（本轮未改这两份）；`tests` 数、exe 时间/体积以页首本轮数据为准。

### 5.2 已存在限制（不阻塞 v0.2，详见 `docs/ARCHITECTURE.md` §9.3）

- 托盘 `WM_TASKBARCREATED` 未实现；无安装包/签名/自动更新；CI/Release 未在 runner 实跑；
- UIA：无 IUIAutomation2 超时、仅首个选区 range、来源不区分 UIA/Ctrl+C、无逐应用能力缓存、逐应用矩阵未逐项回填；
- 查询缓存无 TTL/容量淘汰；缓存键不含 `temperature`；`profile`/数据迁移无进度条；
- 解释语言与整句翻译方向叠加的体验待确认；英文界面下后端错误提示多为中文；
- 热键仍只支持修饰键 + A–Z/0–9/F1–F12，无录制；冲突检测按进程名、不精确识别热键占用者；
- TTS 仅 SAPI WAV 缓存（无 Edge/语音/语速/试听）；`Speaker` 无手动停止按钮（由 Drop 清理）；
- CSV/Anki 格式边界（字段内 `<br>`、Tab、换行）按 `docs/ARCHITECTURE.md` §9.3；
- 非 Windows 仅能编译降级，无实际可用性。

### 5.3 候选增强（P2 之后）

- 发布体验：安装包（NSIS/MSI）、自动更新、签名、GitHub Release notes；
- UIA：按进程能力缓存、`IUIAutomation2` 超时、多 range/多行选区、来源与失败原因提示；
- 音频：Edge TTS 在线神经语音 + 缓存、`tts_engine`/`tts_voice`/`tts_rate`、试听、快捷键；
- 缓存与统计：TTL/容量上限、按模型/语言筛选清理、usage 更细粒度；
- 热键：按键录制、冲突占用者定位、托盘菜单换键；
- 数据：迁移进度、备份/恢复、导出全部设置；
- i18n：后端错误字符串 key 化，英文界面全覆盖。

---

## 6. 协作与文档约定

- 分工：Codex/lead 负责 `src/**`、`Cargo.toml`、构建与真机；dsh 负责 README/CHANGELOG/CONTRIBUTING 与 `docs/**`（`docs/分工详情单.md` 正文与 §13 由 Codex 维护，dsh 只追加 §11 记录）。
- 文档同步触发：每次功能/修复批次后按新源码更新数字（测试数、行号、exe 体积/时间/哈希、真机状态），历史数字保留在 `CHANGELOG.md` 与 Git 记录中，不在当前文档中冒充现状。
- 验证口径：`cargo`/`git` 由 Codex/lead 执行，文档 agent 只读源码并静态核对；真机结论必须标明来源（`AGENTS.md` 记录、lead 同步、截图/日志）；未逐项回填项明确写“待补/未逐项回填”，不写成已通过。
- 文档链接：`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/uia-research.md`、`docs/issues-from-dsh.md`、`docs/roadmap-v0.2.md`（相对链接）。

---

*本文随 v0.2 实现与真机验证同步；状态或数字与源码/`AGENTS.md` 不一致时，以 `src/**`、`docs/ARCHITECTURE.md` 与 lead 的实测记录为准。*
