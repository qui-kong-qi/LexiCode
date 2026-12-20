# LexiCode 问题清单与当前状态（v0.2，2026-12-20 12:16 复核）

> 文档性质：本文记录 dsh 侧测试/审阅/文档核对中发现的问题及其**当前状态**，不是待派工单。v0.1 期间的原始问题清单（发现时点、旧测试数、旧 exe 记录）已由 Git 历史保留，本文不再重复历史数字。
>
> 基线：`src/**` 与 `tests/**` 为 2026-12-20 12:06 版本（此后仅 `build.rs` 的 VERSIONINFO 改为读取 `CARGO_PKG_VERSION`，当前 0.2.0）；`cargo test` 157 passed = 117 单元（Windows）+ 40 集成（lead 11:59 实测、12:14 复核）；release exe 12,114,944 B（mtime 2026-12-20 12:13:20，SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6`，lead 12:13:20 重建）；真机 E2E 已全部通过（lead 12:14，见 §3.1）；`v0.2.0` tag、Release 与提交推送由 lead 执行（以 lead 记录为准）。真机状态与限制的权威记录见 `docs/ARCHITECTURE.md` §9.2/§9.3 与 `AGENTS.md`；本 agent 未运行 `cargo` / `git`。

---

## 1. 当前摘要

- 上轮清单中的 v0.1 问题（剪贴板不恢复、无选区误用旧剪贴板、修饰键误触发、泛型尖括号被剥、`Speaker::stop` 未接入、环境变量 Key 落盘、CSV 往返拼时间戳、CSV 表头误判、Anki 丢 `#` 词条、`length` 截断无提示、`auto_save` 失败中断循环、过期结果覆盖、空 `base_url`/`model` 未回填、TTS 闪控制台/退出残留、热键管理器失败退出等）**均已修复**，对应测试/行为见 §2。
- v0.2 新功能（主题/UI、整句翻译、档位与 usage、查询缓存、TTS 缓存、数据目录、解释语言、界面 i18n、热键冲突提示与白名单、单实例、托盘/自启/图标/TXT）**均已实现**；**真机验证尚未全部完成**（§2.2）。
- **仍存在限制**见 §3：多数不影响 v0.2 发布，但 UIA 真机矩阵、冲突提示/白名单、数据目录迁移、usage/缓存/TTS 缓存真机与部分文档状态仍需 lead 补测与确认；`WM_TASKBARCREATED` 等代码层限制仍开放。

---

## 2. 已修复 / 已实现（按主题）

### 2.1 取词与热键

- 取词前记录原纯文本剪贴板，取到选区后写回；无选区时沿用旧剪贴板并在状态栏提示「没有取到选区，已沿用剪贴板内容…」（`capture::decide`、`CaptureSource`/`Captured`；A-续1/2）。
- 模拟 Ctrl+C 前等待 Ctrl/Alt/Shift/Win 松开（最多 800ms）并加 30ms 延迟，避免变成 Ctrl+Alt+C（`capture.rs`）。
- UIA-first 取词：`src/uia.rs`（约 308 行，10 单测）+ `capture.rs` 的 500ms 预算、`UIA_PROBE_IN_FLIGHT` 防重入、失败/为空/在途回退 Ctrl+C（13 单测，含 `decide`/超时/还原等）；UIA 不触碰剪贴板。
- `normalize_term` 不再剥掉泛型尖括号：`Vec<T>` / `Option<Vec<T>>` / `<Vec<T>>` / `<div>` / `a < b` 等保持或按约定剥离（`keeps_generic_angle_brackets` 等 8 个 term 单测）。
- 热键可配置（`src/hotkey.rs`，9 单测；默认 `Ctrl+Alt+D`、A–Z/0–9/F1–F12、失败回滚、旧配置兼容）与冲突提示卡/重试/换键/白名单确认结束进程（`conflict.rs` 2 单测、`hotkey_prompt`）。
- 单实例：`Local\LexiCode.SingleInstance` 互斥量 + `activate_existing`（优先托盘 `WM_APP+2`，兜底标题 `LexiCode`），真机双开/隐藏/最小化/`--minimized` 通过。
- 取词完成由热键线程恢复并置前窗口（`restore_window_now`，Win32 `FindWindowW`/`IsIconic`/`ShowWindow`/`SetForegroundWindow`），解决窗口最小化时 egui 不跑 `update()` 卡死；热键线程内不再依赖 UI 轮询取词。

### 2.2 模型请求与提示词

- `Settings.thinking`（默认关）仅对 `api.deepseek.com` 发送 `thinking`，被 400/422 拒绝且响应含 `thinking` 时去掉字段重试一次；`llm.rs` 13 个单测覆盖 payload、thinking、usage、错误体、空 Key/空文本、PROMPT_VERSION。
- 三套系统提示词 + `PROMPT_VERSION`（`v3-2026-12-20`）+ `language_instruction`；简洁档 `max_tokens` 封顶 600，详解/整句用设置值（默认 800）；`finish_reason == "length"` 追加截断警告；空内容按 `finish_reason` 报错；`usage` 解析 DeepSeek 缓存字段；`ping` 走 1 token 最小请求。
- 整句/段落翻译：`explain_text` + `SYSTEM_PROMPT_TEXT` + `build_text_prompt`；折叠空白、空文本拒绝、4000 字符上限；应用层识别与 2000 字符上限；不写生词本/查询缓存。
- 2000 字符输入在应用层校验；失败时展示中文错误（缺 Key/模型、超时、连接失败、非 JSON、非 2xx 提取 `error.message` 等）。

### 2.3 生词本、缓存与统计

- CSV：导出/导入往返不再把 `created_at`/`updated_at` 拼进解释（本应用导出识别 + 时间戳解析）；表头只认第一行；数据行即使首列为 `term`/`word` 也保留；回归测试 6 个。
- Anki：导入只跳过 `#separator:`/`#html:`/`#columns:`/`#notetype:`/`#deck:`/`#tags:` 六类表头，`#define`/`#include` 等词条保留；导出对 term 与 explanation 的 Tab/换行做转义（`<br>`）；相关单测与回归测试覆盖。
- TXT：导出可往返块格式 + TSV/纯词表导入自动识别；`# ` 注释、外层空行、CRLF 兼容；桌面 82 条 `wordbook.txt` 真机往返无损（11:26）；`tests/txt_integration.rs` 6 例。
- 查询缓存：`lookup_cache` 表（键含 term/style/model/language/prompt_version）；命中 0 token 并显示提示；`force` 跳过；截断/文本不缓存；设置页条数与清除。
- 查询统计：`lookups` 表 + `lookup_stats` 今日/累计次数与 token；清缓存不影响统计。
- 数据库：`words`、`lookup_cache`、`lookups` 三表 + `idx_words_updated` / `idx_lookups_created`；旧库启动迁移；CSV/Anki/TXT 导入用 upsert 去重；`NOCASE` 仅 ASCII（见 §3）。
- `DEEPSEEK_API_KEY` 环境变量兜底 Key 不落盘（`for_disk`/`env_api_key`）；缺字段/空 `base_url`/`model` 回填默认；热键/解释语言/数据目录保存时校验并规范化。
- 数据目录：`LEXICODE_DATA_DIR` > `Settings.data_dir` > 默认；绝对路径校验；迁移复制数据库/WAL/SHM/audio、旧目录保留、目标已有库沿用；回滚路径。

### 2.4 界面、设置与系统集成

- 主题/i18n：`theme.rs` 13 单测（Auto/Dark/Light、Palette、回退暗色、字体回退）；`i18n.rs` 6 单测（Lang 解析/别名/tr/pick；未知 key 回显、空 zh 回退 en）；设置页分区、顶栏/页签/卡片、长说明换行；`ui_language` 即时切换。
- 窗口：置顶/固定大小（顶栏按钮 + 设置页复选框 + Win32 兜底），真机通过；关闭拦截→托盘；`--minimized` 启动；托盘「打开 LexiCode」「退出」；`EmptyWorkingSet` 低占用；开机自启（HKCU Run + `--minimized` 参数）与状态提示；图标资源嵌入 EXE + 窗口图标 + 桌面快捷方式稳定图标路径。
- 热键冲突提示卡、重试注册、换键、白名单确认结束进程（12:14 E2E 通过）；热键线程无条件监听（无热键时从剪贴板/手动仍可用）。
- 设置页「查询与缓存」「数据目录」「热键与白名单」「朗读」「外观」「模型接口」集中展示；保存设置时对 Key/URL/模型 trim、max_tokens 200–4000、temperature 0.0–1.5、解释语言白名单、白名单进程规范化。
- TTS：`CREATE_NO_WINDOW` 不闪控制台；WAV 缓存（`sapi-wav-v1` 键、`<数据目录>/audio/<hash>.wav`、`PlaySoundW`、回退即时朗读）；设置页缓存开关/清除；停止朗读（查词页 + 生词本页）与退出一致清理子进程。
- 测试与构建：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（157 passed）、`cargo build --release` 由 lead/Codex 报告全绿（11:59 实测、12:14 复核；12:13:20 重建 exe）；CI/Release 工作流已在 runner 实跑成功（50580646101 / 50580631828），`v0.2.0` tag/Release 已发布（zip 5,518,950 B + `.sha256` 97 B）。

---

## 3. 仍存在限制 / 待验证（当前清单）

> 代码层限制与矩阵/边界回填分开列；逐条来源见 `docs/ARCHITECTURE.md` §9.2/§9.3。真机结论以 lead 12:14 E2E 复核为准；逐应用矩阵/边界明细未逐项回填。

### 3.1 真机验证结果（lead 12:14 E2E 全部通过）

1. **UIA/热键取词 + 剪贴板恢复**：12:14 E2E 通过；逐应用矩阵（VS Code、记事本、浏览器/Electron、Office、终端、提权窗口等）未逐项回填；来源不区分 UIA/Ctrl+C。
2. **C-续4 冲突提示卡/白名单/重试**：12:14 E2E 通过（提示卡 + 白名单确认关闭 + 重试）；换键与失败回滚沿用 C-续3 真机记录。
3. **C-续5/C-续6/C-续7**：12:14 E2E 简洁/详解与 usage、缓存命中 0 token、TTS WAV 缓存与停止通过；清除缓存、断网回退等边界未逐项记录。
4. **D-续1 数据目录迁移**：12:14 E2E 迁移与清除缓存通过；空目标、目标已有库、回滚边界未逐项记录。
5. **D-续2/D-续3**：12:14 E2E 解释语言 `en-US`、English 界面通过；8 种语言全矩阵未逐项回填；后端错误仍可能中文。
6. **C-续1**：12:14 E2E 主题切换并持久化、English 界面通过；亮/暗主题全页截图未归档。
7. **发布**：提交推送（`7e8f80f`）、CI、`v0.2.0` tag、Release zip/`.sha256` 已完成（2026-12-20；zip 5,518,950 B + `.sha256` 97 B）；截图进 `docs/images/` 未做。

### 3.2 代码层限制（当前仍存在）

1. **托盘**：`WM_TASKBARCREATED` 未实现，Explorer 重启后托盘图标不自动恢复；托盘菜单项与图标重建需用户手动重启或后续实现。
2. **UIA**：无 `IUIAutomation2` 超时设置，仅靠 500ms 线程超时；只取首个选区 range（多 range/多行可能漏）；不支持按进程能力缓存/排除列表；逐应用矩阵未逐项回填。
3. **热键**：只支持修饰键 + A–Z/0–9/F1–F12，无录制；无 Space/Tab/Enter/Esc/方向键；冲突按进程名匹配，不精确定位占用者；热键管理器初始化失败需重启。
4. **查询缓存**：无 TTL/容量自动淘汰；键不含 `temperature`；`lookups` 历史只增不减；整句翻译不缓存；缓存命中/重新解释的 UI 反馈在英文下需核对。
5. **整句翻译**：翻译方向由 `SYSTEM_PROMPT_TEXT` 固定（EN↔ZH），`explain_language` 主要影响解释文字；超长文本（>2000 UI / >4000 源码上限）需分段；不写生词本/查询缓存。
6. **TTS**：无 Edge/在线语音、无 `tts_voice`/`tts_rate`/`tts_engine`、无试听；WAV 缓存键只含 voice+文本的 FNV-1a 64 位（碰撞概率低但非加密哈希）；缓存文件损坏/截断时回退；无缓存大小上限。
7. **数据目录**：迁移无进度条/取消；仅复制数据库与音频，不迁移 `settings.json`（始终在 `%APPDATA%`）；相对路径/非法环境变量回退默认并在设置页提示；已存在的目标库不合并（沿用目标）。
8. **CSS/Anki/TXT 边界**：CSV 依赖 4 列时间戳启发式区分“本应用导出”；Anki 导入只跳过六类表头，其它 `#` 开头仍作为词条；导出不转义字面 `<br>`，往返会变换行；TXT 块头/行首 `\` 转义规则有边界（字面 `=== term ===` 行需转义）；CSV/TXT/Anki 导入无整批事务，失败可能部分写入。
9. **数据库**：`COLLATE NOCASE` 仅 ASCII 大小写不敏感；无 schema 版本/迁移脚本（启动 `CREATE TABLE IF NOT EXISTS`、缺列靠 `ALTER TABLE` 补）；`from_secs` 时间精度到秒；连接单线程使用；非法/无权限数据库文件回退内存库（重启丢数据，状态栏提示）。
10. **主题/渲染**：`render_markdown` 仅支持 `#`/`##`/`###` 标题、`- ` 列表、行内 `**bold**` 与 `` `code` ``，不支持表格/代码块/链接/图片/有序列表/引用；未配对标记会翻转后续样式；`Theme::Auto` 检测不到时回退暗色；自定义字体依赖系统字体（Segoe UI / Microsoft YaHei / Consolas），缺字可能回退默认。
11. **i18n**：后端（llm/settings/wordbook/capture 等）错误字符串仍以中文为主，英文界面下可能混有中文；`tr` 未知 key 回显、空中文回退英文；界面语言与解释语言独立。
12. **环境变量 Key**：`DEEPSEEK_API_KEY` 兜底 Key 在运行期可用但保存设置不会写盘（`for_disk` 抹掉等于环境变量的 Key）；若用户在环境变量存在时手填相同 Key，保存后也不会落盘；环境变量 Key 变更需重启应用生效。
13. **Windows 专属**：UIA、托盘、单实例、自启动、TTS 缓存播放、Win32 窗口兜底均在非 Windows 下降级/不可用；CI 只能在 Windows runner 跑真实行为，无交互桌面的测试不能覆盖真机矩阵。
14. **发布/工程**：无安装包（NSIS/MSI）、签名、自动更新；CI/Release 未在 v0.2 实跑；`AGENTS.md` 顶部状态与 `docs/分工详情单.md` §11 需 lead 补行；`tests/` 计数与 exe 时间/哈希变化时本文与 ARCH 需同步。
15. **未实现后续项**（不阻塞 v0.2）：UIA 能力缓存/超时、托盘 `WM_TASKBARCREATED`、Edge TTS / 语音语速/试听、热键录制、安装包/自动更新、数据迁移进度/取消、查询缓存淘汰策略、后端错误全量 i18n。

---

## 4. 历史清单与验证说明

- 原 v0.1 问题清单（B7 发现项、21:xx 修复批次、A-续*/C-续* 待办）已在本文件旧版本中逐条跟踪；旧版可通过 Git 历史查看，当前文档不再保留旧测试数与旧 exe 记录，避免被误读为现状。
- 本版核对方式：按 12:03–12:06 读取 `src/**`（行号/行为/测试）、`tests/**`（测试计数与覆盖）、文档现状；测试计数与真机结论引用 lead 11:59 测试与 12:14 E2E 复核；本 agent（arch-docs）未运行 `cargo` / `git`，未修改 `src/**`、`tests/**`、`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`docs/分工详情单.md`。
- 相关文档：`docs/ARCHITECTURE.md`（架构、数据流、DDL、限制 §9.3）、`docs/PROMPT.md`（提示词/参数/渲染器兼容）、`docs/uia-research.md`（UIA 调研 + §0.2/§3.5 v0.2 落地）、`docs/roadmap-v0.2.md`（任务状态与后续方向）、`CHANGELOG.md`（版本变更）、`AGENTS.md`（协作与真机记录）。
