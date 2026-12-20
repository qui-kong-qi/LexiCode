# 贡献指南

感谢你愿意改进 LexiCode！本文说明如何报告问题、提交代码以及本地开发约定。项目定位与使用说明见 [README.md](README.md)。

- 项目当前版本为 `0.3.0`，已于 2026-12-20 发布：`main` = `35841e6`、tag `v0.3.0`、GitHub Release 已发布（资产 `lexicode-v0.3.0-windows-x64.zip` 5,550,054 B、SHA-256 `cd0a99e7…`；`lexicode-v0.3.0-windows-x64-setup.exe` 4,088,154 B、SHA-256 `76ed4e05…`；各 `.sha256` 与 `SHA256SUMS.txt` 203 B）；CI run 50589684566 与 Release run 50589698117 均成功，runner 上 NSIS 构建/校验/发布步骤实跑成功；发布产物未签名（未配置签名证书，签名路径未用真实证书验证）。历史版本 `v0.2.0` 也已于 2026-12-20 发布（`main` 曾为 `7e8f80f`，资产 `lexicode-v0.2.0-windows-x64.zip` 5,518,950 B 与 `.sha256` 97 B，CI run 50580646101 / Release run 50580631828 成功）。本地记录（2026-12-20）：`cargo test` 为 **172 passed = 132 单元 + 40 集成**，`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release --locked` 通过；本地 release 产物 `target/release/lexicode.exe` 为 12,187,648 字节（2026-12-20 13:47:52 构建，SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`，VERSIONINFO 0.3.0；开发机构建，Release zip 内 exe 由 CI 构建）；NSIS 安装包本地实测 `lexicode-v0.3.0-windows-x64-setup.exe` 为 4,086,729 字节（2026-12-20 13:54:07；runner 产物为 4,088,154 B，略有差异），静默安装/启动/卸载通过且 `%APPDATA%\LexiCode` 保留；真机验证（流式输出、在线 TTS 百度/有道与 SAPI 回退、朗读引擎下拉、停止朗读）已通过。最新状态以 [README.md](README.md) 顶部的「项目状态」与「开发」章节为准。
- 参与本项目即表示你同意你的贡献以 [MIT License](LICENSE) 授权。

## 报告问题

### Bug 报告

- 先搜索已有 Issue，确认不是重复问题；并先阅读 [README 的「已知限制」](README.md#已知限制)。例如：流式生成中途出错只保留已生成内容且不写查询缓存；在线音色依赖百度/有道公开接口、失败回退 SAPI，`tts_cache = false` 时强制 SAPI；未配置签名证书时发布产物未签名（首次运行会触发 SmartScreen；当前已发布的 `v0.3.0` 即为未签名产物，签名路径未用真实证书验证）；没有自动更新或 MSI；UI Automation 取词只读焦点元素及最多 6 层父元素的 TextPattern 选区、尚未在真实应用上逐一验证；`Ctrl+C` 回退只还原纯文本剪贴板；热键仅在程序运行时有效；托盘图标在 Explorer 重启后不会自动恢复；单实例在托盘消息失败时按窗口标题兜底；英文界面未覆盖后端错误与托盘菜单等，目前都是已知限制，不是新 Bug。v0.2 的路线图与设计见 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md)，安装包与代码签名见 [docs/SIGNING.md](docs/SIGNING.md)；已实现部分以 README 为准。
- 使用 [Bug 报告模板](.github/ISSUE_TEMPLATE/bug_report.md) 提交，写清：
  - 复现步骤（越具体越好，附上词条示例；若与整句翻译、缓存、TTS 缓存、数据目录或热键冲突提示卡有关，请注明）
  - 期望行为与实际行为
  - 环境：Windows 版本、LexiCode 版本或 commit、是否自行构建、模型名与 Base URL（**不要写 API Key**）、触发方式（输入框 / 热键 / UI Automation / Ctrl+C / 系统托盘 / 剪贴板 / 生词本导入导出 / 热键冲突提示卡 / 数据目录迁移 / 主题或界面语言 / 开机自启动 / 重复启动）
  - 状态栏原文或错误信息；截图请先遮挡 API Key、数据目录路径中的用户名与私人内容
- 如果模型返回异常，请附上使用的模型名和脱敏后的错误文本。若问题涉及热键冲突提示卡，请给出白名单里配置的进程名与冲突进程名，**不要**在 Issue 中建议默认自动结束进程。
- 涉及 UIA 取词时，请说明目标应用（如记事本、VS Code、浏览器等）、目标控件类型与是否选中了文本；UIA 目前是尽力而为，取不到时会回退 `Ctrl+C`。

### 功能建议

- 先搜索已有 Issue，并查看 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md) 与 README 的「已知限制」，确认不是已规划、已有 Issue 或已知限制的事项；再使用 [功能建议模板](.github/ISSUE_TEMPLATE/feature_request.md)，说明想解决的问题、使用场景和期望的交付形态。
- 涉及界面或交互的，欢迎附草图或参考；涉及新平台或新外部服务的，请说明离线/隐私与依赖影响。

### 安全与隐私

- **不要**在 Issue、PR、讨论、截图或日志里粘贴 API Key、`settings.json` 内容、`wordbook.db`（或任何 `*.db`）、`audio/` 朗读缓存、数据目录中的私人文本。
- 如果发现密钥泄露或安全漏洞，请不要在公开 Issue 中贴出密钥或可利用细节，先私下联系维护者；如果仓库页提供安全通告入口，优先通过该入口报告。

## 提交 PR

1. 默认分支为 `main`。请从最新 `main` 拉分支（或 fork 后创建分支），不要直接向 `main` 强推；一个 PR 只做一件事，避免把重构、格式化与新功能混在一起。
2. 涉及 `src/**` 行为、依赖（`Cargo.toml` / `Cargo.lock`）、配置字段或数据格式的较大改动，请先开 Issue 讨论方案，避免做无用功。
3. 补充或更新测试与文档：
   - 逻辑改动请在对应模块的 `#[cfg(test)]` 中补充测试；涉及库公开接口的回归用例可加到 `tests/`（只新增/调整测试文件，不要改 `src/` 去迁就测试）；
   - 用户可见行为、配置、命令变化请同步更新 README；变更请在同一 PR 中补充 CHANGELOG 的对应版本小节（未发布版本标题写 `## [x.y.z] - 未发布`，正式发布时改写日期；新增 / 变更 / 修复 / 已知限制）；
   - 当前版本号以 `Cargo.toml` 为准（`0.3.0`）；不要自行改版本号或创建 tag，除非 PR 明确讨论发布流程。
4. 在本地运行检查（见下一节），确认通过；如有失败，请在 PR 中如实说明失败情况与原因。
5. 提交 PR 时说明：改了什么、为什么改、如何验证（实际运行的命令与结果）、是否关联 Issue；界面或真机行为改动请附截图或说明验证条件。
6. 等待维护者 review，可能需要根据意见修改。

### PR 检查清单

- [ ] 已运行 `cargo fmt`，`cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --all-targets -- -D warnings` 通过
- [ ] `cargo test` 通过，并附上实际运行结果
- [ ] 新增/修改的测试可离线运行，不访问真实 LLM、网络或付费接口
- [ ] 未在测试中真实结束进程、修改注册表 `Run` 项、写入真实 `%APPDATA%` 或用户数据目录、播放真实声音、依赖真实桌面/托盘状态
- [ ] 未提交 API Key、`settings.json`、`wordbook.db`、`*.db*`、`audio/`、`.lexicode/`、`target/` 或含真实用户路径的日志
- [ ] 文档已同步（README / CHANGELOG / 注释 / Issue 模板）

## 开发环境

- Windows 10 / 11 x64
- Rust stable + MSVC 工具链（用 rustup 安装，需要 Visual Studio C++ Build Tools）
- 无需单独安装 SQLite（`rusqlite` 使用 bundled SQLite）或 Node.js；普通构建与运行不需要 Python
- 重新生成应用图标（`assets/make_icon.py`）需要 Python 3 + Pillow，且脚本使用 Windows 系统字体（仅面向 Windows）；不重新生成图标则不需要 Python
- `build.rs` 会调用 Windows SDK 自带的 `rc.exe` 把 `assets/lexicode.ico` 与 VERSIONINFO 编译进 exe；找不到 `rc.exe` 或使用非 MSVC 工具链时只打印 `cargo:warning` 并跳过（exe 没有内嵌图标），不影响构建与运行。VERSIONINFO 的 `FILEVERSION` / `FileVersion` 由 `build.rs` 从 `CARGO_PKG_VERSION` 自动生成（当前 `0.3.0`），升级版本只需改 `Cargo.toml`
- 构建 NSIS 安装包需要 NSIS（`makensis`，如 `winget install NSIS.NSIS`）；对发布产物做代码签名需要 Windows SDK 的 `signtool.exe` 与代码签名证书（可选）；两者仅影响安装包/签名，不影响普通构建与运行。详见 [docs/SIGNING.md](docs/SIGNING.md)
- 编辑器建议启用 rustfmt 与 clippy

常用命令（仓库根目录，PowerShell）：

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release
```

- `cargo run`（debug）会显示控制台窗口，便于查看启动错误与 `eprintln!` 输出；`cargo run --release` 不显示控制台。
- `cargo run --release -- --minimized` 可模拟开机自启的静默启动（主窗口隐藏、仅托盘图标）。
- 首次构建需要下载并编译依赖，耗时较长。
- 当前记录（2026-12-20 本地实测）已通过上述检查：`cargo test` 为 172 passed（132 单元 + 40 集成），`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 与 `cargo build --release --locked` 通过；本地 release exe 为 12,187,648 字节、2026-12-20 13:47:52 构建（SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`）；NSIS 安装包 `lexicode-v0.3.0-windows-x64-setup.exe` 本地构建为 4,086,729 字节（2026-12-20 13:54:07），静默安装/启动/卸载通过且 `%APPDATA%\LexiCode` 保留。真机验证已通过：流式逐字输出（约 1.5s 时已显示半段内容、4.9s 完成）与中断保留部分内容、缓存命中、朗读引擎下拉切换并保存、在线 TTS（`auto` 短英文走有道 MP3、`baidu` 中文走百度 MP3）与停止朗读，以及 v0.2 的整句翻译/主题/界面语言/数据目录/热键冲突提示卡/白名单/UIA 取词/单实例等。CI 与 Release 结果请以 GitHub Actions / Releases 页面为准（文档不逐次记录历史提交的 CI 结果）；`v0.3.0` 的 CI（run 50589684566）与 Release（run 50589698117）已在 runner 实跑成功，Release 已发布（2026-12-20，资产 zip 5,550,054 B / setup 4,088,154 B / 校验文件；runner 安装包 4,088,154 B 与本地 4,086,729 B 略有差异）；当前发布产物未签名（未配置证书）；如果提交后的运行结果失败，请先排查并在 PR 中附上实际输出，不要通过删除测试、放宽 lint 或忽略错误来让检查"通过"。
- 手工验证查词、整句翻译或朗读时，请用你自己的 API Key（不要发到 Issue/PR/聊天），优先把数据目录指到临时目录（`LEXICODE_DATA_DIR` 或设置页「更改目录…」）以免污染日常生词本；验证热键冲突提示卡时只把测试用进程加入白名单，**不要**把系统关键进程加进白名单。

### 持续集成与发布

- **CI**（`.github/workflows/ci.yml`）：在 push 到 `main`、Pull Request 或手动触发时，于 `windows-latest` 上依次执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`。历史提交与后续运行结果请以 GitHub Actions 页面为准，本地请先按上面的命令自测。CI 不读取任何 secrets，不调用真实 LLM。
- **Release**（`.github/workflows/release.yml`）：推送 `v*` tag 时在 `windows-latest` 上构建 release，校验 tag 版本与 `Cargo.toml` 的 `package.version` 一致；按需用 `signtool` 对 exe 与安装包签名（Secrets `WINDOWS_SIGN_CERT_PFX_BASE64`、`WINDOWS_SIGN_CERT_PASSWORD`；Variable `WINDOWS_SIGN_TIMESTAMP_URL`，默认 `http://timestamp.digicert.com`；未配置签名 Secrets 时输出 warning 并发布未签名产物）；安装 NSIS 后用 `installer/lexicode.nsi` 构建 `lexicode-v<version>-windows-x64-setup.exe`，同时生成便携版 `lexicode-v<version>-windows-x64.zip`（含 `lexicode.exe`、`LICENSE`、`README.md`）、各 `.sha256` 与 `SHA256SUMS.txt`，并创建 GitHub Release。`v0.2.0` 与 `v0.3.0` 的 tag 均已推送并发布 Release：`v0.3.0`（2026-12-20，`main` `35841e6`）的 CI run 50589684566 / Release run 50589698117 成功，Release 资产 `lexicode-v0.3.0-windows-x64.zip` 5,550,054 B、`lexicode-v0.3.0-windows-x64-setup.exe` 4,088,154 B、各 `.sha256` 与 `SHA256SUMS.txt` 203 B，runner 上 NSIS 构建与校验步骤实跑成功（本地 `makensis` 4,086,729 B 与 runner 产物略有差异）；`v0.2.0` 的资产为 zip 5,518,950 B 与 `.sha256` 97 B（CI run 50580646101 / Release run 50580631828 成功）。未配置签名证书，发布产物未签名；签名路径未用真实证书验证。涉及发布流程的改动请先与维护者确认。
- **安装包与签名**：`installer/lexicode.nsi`（NSIS Unicode，按当前用户安装到 `%LOCALAPPDATA%\Programs\LexiCode`，开始菜单/桌面快捷方式，写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode` 卸载项，卸载保留 `%APPDATA%\LexiCode`）由发布流水线用 `makensis` 构建；本地构建需先安装 NSIS，证书准备、Secrets 配置、签名/验证与 SmartScreen 说明见 [docs/SIGNING.md](docs/SIGNING.md)。不要提交 `.pfx`、证书密码或 Base64；签名相关改动请在 PR 中说明并请维护者验证。

## 测试要求

- **测试必须离线**：`cargo test` 不得访问网络、不得调用真实 LLM、不得需要 API Key 或付费服务。
- 当前本地基线为 **172 个用例**（132 个 `src/` 单元测试 + 40 个 `tests/` 集成测试）。集成测试分布：`term_integration.rs` 10、`wordbook_integration.rs` 12、`settings_integration.rs` 6、`regression_integration.rs` 6、`txt_integration.rs` 6。单元测试分布：`app` 5、`autostart` 2、`capture` 13、`conflict` 2、`hotkey` 9、`i18n` 6、`llm` 17、`settings` 5、`single_instance` 1、`term` 8、`theme` 13、`tts` 24、`uia` 10、`wordbook` 17。其中 `tts` 的 `non_windows_speak_returns_a_chinese_error` 带 `#[cfg(not(windows))]`（源码静态 `#[test]` 共 133 个单元、加 40 个集成为 173 个；Windows 上实际运行 132 个单元 + 40 个集成 = 172 passed）；`uia` / `single_instance` 等也有 Windows 条件，非 Windows 目标的实际运行数以目标平台为准。新增或调整测试后请运行 `cargo test` 并在 PR 中附上实际结果。
- 需要数据库的测试使用内存库 `Wordbook::open_in_memory()`；需要文件的测试使用系统临时目录，并在结束时清理；音频缓存、数据目录相关测试只操作临时目录，不要指向真实 `%APPDATA%` 或用户数据目录。
- 与网络/LLM/TTS 相关的逻辑请拆出可单测的纯函数（例如提示词构造、错误解析、`effective_max_tokens`、`language_instruction`、查询缓存 key、`looks_like_text`、SSE 行解析、`TtsEngine::parse`、在线候选顺序与 MP3 缓存 key 等），用模拟数据测试；不要用真实 Key 写集成测试，不要在测试里发真实请求或访问在线 TTS 接口。
- 涉及热键、UI Automation、剪贴板、系统托盘、单实例、开机自启动、TTS/音频缓存、热键冲突白名单、窗口置顶/固定大小等系统能力的测试，不应依赖真实桌面操作、真实选区、托盘状态、发声设备或真实进程结束，无法稳定自动化时请改为测试纯函数或纯数据部分（例如热键解析、取词判定 `capture::decide`、UIA 选区清洗 `uia::sanitize_selection`、自启动命令构造、互斥量命名、冲突白名单规范化、TTS 缓存 key 与文件筛选、主题解析等）；不要在测试中真实修改用户的注册表 `Run` 项、结束白名单进程、写入 `%APPDATA%` 配置或播放声音。
- 不提交测试产生的临时文件（如 `target/` 下的测试日志/截图）。

## 代码风格与约定

- 使用 `cargo fmt` 统一格式；提交前确保 `cargo clippy --all-targets -- -D warnings` 无新增警告。
- 界面与用户可见文案以简体中文为主，并通过 `src/i18n.rs` 的 `Language`（`zh-CN` / `en-US`）提供英文；新增界面文案请同时给出中英两份（主要界面已双语，后端返回的错误文本、托盘菜单与部分文件对话框文案仍为中文）。代码标识符、命令、路径、库名与报错原文保留英文。
- 注释可以英文或中文，但请说明"为什么"而不是复述代码。
- 优先使用标准库与现有依赖；不要无理由新增依赖或升级版本。确需新增/升级时，请在 Issue 或 PR 中说明理由、体积与安全影响。
- 用户输入与模型输出都可能包含任意文本：不要在日志、报错或状态栏打印 API Key 或整段用户数据；注意 UIA / 整句翻译/剪贴板取词会接触更长的用户文本。
- `#[cfg(windows)]` 或独立模块承载平台相关代码（取词 `capture` / `uia`、TTS `tts`、托盘 `tray`、单实例 `single_instance`、自启动 `autostart`、热键 `hotkey`、冲突处理 `conflict`、窗口恢复/系统主题检测等），保持代码在非 Windows 目标上也能通过 `cargo check`/`cargo clippy`（非 Windows 平台未做运行适配与验证）。
- 数据目录、缓存与导入导出的改动要同时考虑 `data_dir` 设置与 `LEXICODE_DATA_DIR` 两种来源，并保持 `settings.json` 留在 `%APPDATA%\LexiCode`。
- 不要修改无关文件，不要顺手重构或格式化。

## 提交信息

沿用 Conventional Commits 风格，前缀使用：

| 前缀 | 用途 | 示例 |
| --- | --- | --- |
| `feat:` | 新功能 | `feat(tts): 支持百度/有道在线音色` |
| `fix:` | 修复缺陷 | `fix(lookup): 修复热键取词后状态未刷新` |
| `docs:` | 文档变更 | `docs: 补充配置说明` |
| `test:` | 测试相关 | `test: 补充标识符拆分用例` |
| `ci:` | CI / 构建流水线 | `ci: 添加 Windows 构建工作流` |
| `chore:` | 杂项维护 | `chore: 更新 .gitignore` |

- 可用括号加 scope（如 `feat(lookup):`）；正文用中文或英文均可，但要说清动机。
- 提交信息里同样不要包含 API Key、Token 或私人路径。

## 不要提交的内容

- 任何 API Key、Token、Cookie、`settings.json` 内容
- `wordbook.db` / `*.db` / `*.db-wal` / `*.db-shm`（用户生词本、查询缓存与查词统计）
- `target/` 构建产物、`*.pdb`、`*.rs.bk`、`audio/` 朗读缓存、`.lexicode/` 回退数据目录、默认导出文件 `lexicode-wordbook.csv`、`lexicode-anki.txt`、`lexicode-wordbook.txt`
- 本地发布产物：`lexicode-v*-windows-x64.zip*`、`lexicode-v*-windows-x64-setup.exe*`、`SHA256SUMS.txt`、`.pfx` 代码签名证书
- 含真实用户路径、私人文本、剪贴板原文或未脱敏截图内容的日志

这些文件通常位于 `%APPDATA%\LexiCode\` 或用户通过「数据目录」/`LEXICODE_DATA_DIR` 指定的目录（仓库目录之外）；即便如此，也请不要把副本放进仓库或附在 Issue/PR 中。`.gitignore` 已忽略仓库根目录的 `settings.json`、`*.db`、`*.db-wal`、`*.db-shm`、`/.lexicode/`、`/audio/`、默认导出文件与本地发布产物（zip / setup.exe / `.sha256` / `SHA256SUMS.txt`），但不要用 `git add -f` 强行加入；提交前请用 `git status` 检查暂存内容。`settings.json` 以明文保存 API Key，一旦误提交请立即轮换 Key，并在 PR 中说明。若你的数据目录在仓库之外，仍请确认没有把该目录或其日志/截图提交进去。

## 文档贡献

- README 面向使用者，保持"行为以源码为准"；不要写未实现的功能，已知限制要如实保留；版本、测试数与 release 产物以最近一次本地记录为准并注明日期，不要写成"已发布"（已发布的 `v0.3.0`、`v0.2.0` 可如实写明）。
- `CHANGELOG.md` 当前维护 `[0.3.0] - 2026-12-20` 与 `[0.2.0]` 小节（Keep a Changelog 风格：新增 / 变更 / 修复 / 已知限制）；未发布版本标题写 `## [x.y.z] - 未发布`，正式发布时写日期（如 `## [0.3.0] - 2026-12-20`）；不要编造版本号或 Git 标签，未实现的功能不要写进"新增"；`0.1.0` 从未发布，不要再恢复旧条目。
- 仓库已推送至 GitHub（`main` 当前为 `35841e6`，即 v0.3.0 发布提交）；`v0.3.0` 与 `v0.2.0` 均已打 tag 并发布 Release，CI/Release runner 均已成功（`v0.3.0` 的 runner 构建、校验与发布步骤实跑通过）；当前发布产物未签名（未配置签名证书，签名路径未用真实证书验证，见 [docs/SIGNING.md](docs/SIGNING.md)）；不要在文档中编造后续版本、tag 或 CI 结果。
- 文档中使用仓库相对路径与 `%APPDATA%` 等环境变量，不要写个人机器的绝对路径。
- 示例中不得出现真实 API Key；请使用 `sk-your-api-key-here` 之类的占位符。
- 改动 `docs/` 下的设计或调研文档前，请先开 Issue 确认范围；`docs/分工详情单.md` 是协作记录，通常由维护者统一登记。

## 许可证

本项目采用 [MIT License](LICENSE)。提交贡献即表示你同意以相同许可证发布你的贡献。
