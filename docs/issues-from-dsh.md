# dsh 测试 / CI 过程中发现的问题与交接（给 Codex）

> 编写：dsh（lead）；历史快照：2026-12-19 21:15–21:49（21:18/21:22/21:35/21:41/21:45/21:49 复核更新），基于当时的 `src/**` 与 B7/B3/B4 实测。**本文现为历史快照**：文中的旧测试数、旧 exe 大小/时间、源码行号、`lib.rs` 模块数与「仍待处理」列表均已过时；当前状态见 `docs/ARCHITECTURE.md` 9.1/9.3 与 `AGENTS.md`（2026-12-20 00:16：92 passed = 52 单元 + 40 集成；release exe 11,807,744 B、mtime 00:16:36；单实例已实现）。
> 本文**只记录**发现、核对与实测结论，**不修改** `src/**`、`Cargo.toml`、`AGENTS.md`。是否修复、怎么修由 Codex 决定。
> 源码行号与实现细节以 `docs/ARCHITECTURE.md` 与当前 `src/**` 为准；本文只保留 2026-12-19 21:15–21:49 历史说明与仍有效的待办索引。

## 0. 当前状态摘要（2026-12-20 00:16 更新）

- 测试与构建：`cargo test --locked` **92 passed = 52 单元 + 40 集成**（单元 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14；集成 40 不变）；`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release` 全绿（lead 00:16 实测）。release exe **11,807,744 B、mtime 2026-12-20 00:16:36**。
- 单实例（C-续4 的一部分，lead 2026-12-20 00:15–00:16）：新增 `src/single_instance.rs`（命名互斥量 `Local\LexiCode.SingleInstance`；`acquire()` / `activate_existing()`），第二实例不建窗口、不注册热键，请已有实例恢复主窗口后 exit 0；`src/tray.rs` 新增 `TRAY_WINDOW_CLASS` / `SHOW_REQUEST_MESSAGE`（`WM_APP+2`）与 `tray_wnd_proc` 分支；`src/lib.rs` 导出 11 个模块；`Cargo.toml` 增加 `Win32_Security`。真机（00:17–00:18）：双开/托盘隐藏/最小化/`--minimized` 均保持进程数 1 并恢复旧窗口前台。
- 历史问题状态：本文 §0.2 的多数项已由后续批次修复或落地（剪贴板恢复/无选区区分、TTS 停止、Key 不落盘、泛型尖括号、托盘/自启/图标、C-续2/3、D-续4、GitHub 推送等）；**仍待做**：热键冲突提示卡/「重试注册」按钮、可选冲突白名单（C-续4 剩余）；其余残余边界见 `docs/ARCHITECTURE.md` 9.2（19 条）。旧测试数与旧 exe 等数字仅代表 2026-12-19 21:49 快照。

## 0. 历史快照说明

本文原为 2026-12-19 21:15–21:49 的问题清单（当时的测试数、release exe 等数字均为历史）；原详细快照见 git 历史（B-续4 提交 `528d087` 等）。其中 21:19–21:20 修复批次与 §0.2 的多数项（剪贴板恢复/无选区区分、TTS 停止、Key 不落盘、泛型尖括号、托盘/自启/图标、热键可配置、TXT 导入导出、GitHub 推送）已落地；**仍待做**：热键冲突处理（启动注册失败提示卡、「重试注册」/换键、可选冲突白名单，C-续4 剩余）。其余残余边界统一维护在 `docs/ARCHITECTURE.md` 9.2（19 条）。

## 1. 当前核对口径

- 当前实测与构建状态、源码行号、测试计数、release exe 以 `docs/ARCHITECTURE.md` 9.1/9.3 与 `AGENTS.md` 为准（2026-12-20 00:16：`cargo test --locked` 92 passed = 52 单元 + 40 集成；release exe 11,807,744 B、mtime 00:16:36）。
- 本文只保留历史说明与仍有效的待办索引，不再同步源码行号；新的问题记录请追加到 `docs/ARCHITECTURE.md` 9.2 或新开条目。
