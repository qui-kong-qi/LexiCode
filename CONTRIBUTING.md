# 贡献指南

感谢你愿意改进 LexiCode！本文说明如何报告问题、提交代码以及本地开发约定。项目定位与使用说明见 [README.md](README.md)。

- 项目当前处于 0.1.0 早期阶段：本地开发记录（2026-12-20 00:16）`cargo test` 为 92 passed（52 单元 + 40 集成），`cargo fmt --all -- --check` 与 `cargo clippy --all-targets -- -D warnings` 通过；仓库已推送至 GitHub，CI 在最近一次已推送提交 `1d804da` 上成功（Release 工作流已配置但尚未发布），最新一批功能（TXT 导入导出、应用图标、系统托盘与开机自启动、单实例与重复启动激活）的 release 构建与真机验证均已通过（2026-12-20 00:01–00:18 本地记录）；最新状态以 [README.md](README.md) 顶部的「项目状态」与「开发」章节为准。
- 参与本项目即表示你同意你的贡献以 [MIT License](LICENSE) 授权。

## 报告问题

### Bug 报告

- 先搜索已有 Issue，确认不是重复问题；并先阅读 [README 的「已知限制与后续方向」](README.md#已知限制与后续方向)。例如：取词仍依赖模拟 `Ctrl+C` 且未实现 UI Automation、剪贴板只还原纯文本、无安装包/自动更新、请求非流式、热键仅在程序运行时有效、热键冲突时需手动换键（启动注册失败提示卡/重试尚未实现）等，目前都是已知限制，不是新 Bug；v0.2 已规划事项见 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md)。
- 使用 [Bug 报告模板](.github/ISSUE_TEMPLATE/bug_report.md) 提交，写清：
  - 复现步骤（越具体越好，附上词条示例）
  - 期望行为与实际行为
  - 环境：Windows 版本、LexiCode 版本或 commit、是否自行构建、模型名与 Base URL（**不要写 API Key**）、触发方式（输入框 / 热键 / 系统托盘 / 剪贴板 / 生词本导入导出 / 开机自启动 / 重复启动）
  - 状态栏原文或错误信息；截图请先遮挡 API Key 与私人内容
- 如果模型返回异常，请附上使用的模型名和脱敏后的错误文本。

### 功能建议

- 先搜索已有 Issue，并查看 [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md) 与 README 的「后续方向」，确认不是已规划或已有 Issue 的事项；再使用 [功能建议模板](.github/ISSUE_TEMPLATE/feature_request.md)，说明想解决的问题、使用场景和期望的交付形态。
- 涉及界面或交互的，欢迎附草图或参考。

### 安全与隐私

- **不要**在 Issue、PR、讨论、截图或日志里粘贴 API Key、`settings.json` 内容、`wordbook.db` 或他人的私人文本。
- 如果发现密钥泄露或安全漏洞，请不要在公开 Issue 中贴出密钥或可利用细节，先私下联系维护者；如果仓库页提供安全通告入口，优先通过该入口报告。

## 提交 PR

1. 默认分支为 `main`。请从最新 `main` 拉分支（或 fork 后创建分支），不要直接向 `main` 强推；一个 PR 只做一件事，避免把重构、格式化与新功能混在一起。
2. 涉及 `src/**` 行为、依赖（`Cargo.toml` / `Cargo.lock`）或配置字段的较大改动，请先开 Issue 讨论方案，避免做无用功。
3. 补充或更新测试与文档：
   - 逻辑改动请在对应模块的 `#[cfg(test)]` 中补充测试；涉及库公开接口的回归用例可加到 `tests/`（只新增测试文件，不改 `src/` 去迁就测试）；
   - 用户可见行为、配置、命令变化请同步更新 README；尚未发布的变更请在同一 PR 中补充 CHANGELOG（`0.1.0` 小节，不写发布日期）。
4. 在本地运行检查（见下一节），确认通过；如有失败，请在 PR 中如实说明失败情况与原因。
5. 提交 PR 时说明：改了什么、为什么改、如何验证（实际运行的命令与结果）、是否关联 Issue；界面改动请附截图。
6. 等待维护者 review，可能需要根据意见修改。

### PR 检查清单

- [ ] 已运行 `cargo fmt`，`cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --all-targets -- -D warnings` 通过
- [ ] `cargo test` 通过，并附上实际运行结果
- [ ] 新增/修改的测试可离线运行，不访问真实 LLM、网络或付费接口
- [ ] 未提交 API Key、`settings.json`、`wordbook.db`、`target/` 或含真实用户路径的日志
- [ ] 文档已同步（README / CHANGELOG / 注释 / Issue 模板）

## 开发环境

- Windows 10 / 11 x64
- Rust stable + MSVC 工具链（用 rustup 安装，需要 Visual Studio C++ Build Tools）
- 无需单独安装 SQLite（`rusqlite` 使用 bundled SQLite）或 Node.js；普通构建与运行不需要 Python
- 重新生成应用图标（`assets/make_icon.py`）需要 Python 3 + Pillow，且脚本使用 Windows 系统字体（仅面向 Windows）；不重新生成图标则不需要 Python
- `build.rs` 会调用 Windows SDK 自带的 `rc.exe` 把 `assets/lexicode.ico` 与 VERSIONINFO 编译进 exe；找不到 `rc.exe` 或使用非 MSVC 工具链时只打印 `cargo:warning` 并跳过（exe 没有内嵌图标），不影响构建与运行
- 编辑器建议启用 rustfmt 与 clippy

常用命令（仓库根目录，PowerShell）：

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release
```

- `cargo run`（debug）会显示控制台窗口，便于查看启动错误与 `eprintln!` 输出；`cargo run --release` 不显示控制台。
- 首次构建需要下载并编译依赖，耗时较长。
- 当前记录（2026-12-20 00:16 本地实测）已通过上述检查：`cargo test` 为 92 passed（52 单元 + 40 集成），`cargo fmt --all -- --check` 与 `cargo clippy --all-targets -- -D warnings` 也通过；最新一批功能（TXT、图标、托盘、开机自启、单实例与重复启动激活）的 release 构建与真机验证均已通过（2026-12-20 00:01–00:18 本地记录），CI 在已推送提交 `1d804da` 上成功，之后提交的运行结果以实际为准。如果你的环境或改动导致失败，请先排查并在 PR 中附上实际输出，不要通过删除测试、放宽 lint 或忽略错误来让检查"通过"。

### 持续集成与发布

- **CI**（`.github/workflows/ci.yml`）：在 push 到 `main`、Pull Request 或手动触发时，于 `windows-latest` 上依次执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`。工作流已随仓库推送，但**运行结果尚未在文档中核实**；请以 GitHub Actions 页面为准，本地请先按上面的命令自测。CI 不读取任何 secrets，不调用真实 LLM。
- **Release**（`.github/workflows/release.yml`）：推送 `v*` tag 时构建 Windows release，校验 tag 版本与 `Cargo.toml` 的 `package.version` 一致，生成 `lexicode-v<version>-windows-x64.zip`（含 `lexicode.exe`、`LICENSE`、`README.md`）与同名 `.sha256`，并创建 GitHub Release。打包逻辑已在本地用 release exe 实测；**工作流本身尚未在 runner 实跑，项目也尚未真正发布过 Release**，当前没有可下载的预编译包；涉及发布流程的改动请先与维护者确认。

## 测试要求

- **测试必须离线**：`cargo test` 不得访问网络、不得调用真实 LLM、不得需要 API Key 或付费服务。
- 当前本地基线为 92 个用例（52 个 `src/` 单元测试 + 40 个 `tests/` 集成测试）；集成测试分布：`term_integration.rs` 10、`wordbook_integration.rs` 12、`settings_integration.rs` 6、`regression_integration.rs` 6、`txt_integration.rs` 6；单元测试分布：`app` 4、`autostart` 2、`capture` 6、`hotkey` 9、`llm` 7、`settings` 3、`single_instance` 1、`term` 6、`wordbook` 14。新增或调整测试后请运行 `cargo test` 并在 PR 中附上实际结果。
- 需要数据库的测试使用内存库 `Wordbook::open_in_memory()`；需要文件的测试使用系统临时目录，并在结束时清理。
- 与网络/LLM 相关的逻辑请拆出可单测的纯函数（例如提示词构造、错误解析），用模拟数据测试；不要用真实 Key 写集成测试。
- 涉及热键、TTS、剪贴板、系统托盘、单实例、开机自启动等系统能力的测试，不应依赖真实桌面操作、托盘状态或发声设备，无法稳定自动化时请改为测试纯函数部分（例如热键解析、取词判定、自启动命令构造、互斥量命名）；不要在测试中真实修改用户的注册表 `Run` 项或 `%APPDATA%` 配置。
- 不提交测试产生的临时文件。

## 代码风格与约定

- 使用 `cargo fmt` 统一格式；提交前确保 `cargo clippy --all-targets -- -D warnings` 无新增警告。
- 界面与用户可见文案使用简体中文；代码标识符、命令、路径、库名与报错原文保留英文。
- 注释可以英文或中文，但请说明"为什么"而不是复述代码。
- 优先使用标准库与现有依赖；不要无理由新增依赖或升级版本。确需新增/升级时，请在 Issue 或 PR 中说明理由、体积与安全影响。
- 用户输入与模型输出都可能包含任意文本：不要在日志、报错或状态栏打印 API Key 或整段用户数据。
- `#[cfg(windows)]` 或独立模块承载平台相关代码（取词、TTS、托盘、单实例、自启动、窗口恢复），保持代码在非 Windows 目标上也能通过 `cargo check`/`cargo clippy`（非 Windows 平台未做运行适配与验证）。
- 不要修改无关文件，不要顺手重构或格式化。

## 提交信息

沿用 Conventional Commits 风格，前缀使用：

| 前缀 | 用途 | 示例 |
| --- | --- | --- |
| `feat:` | 新功能 | `feat(tts): 支持选择朗读语音` |
| `fix:` | 修复缺陷 | `fix(lookup): 修复热键取词后状态未刷新` |
| `docs:` | 文档变更 | `docs: 补充配置说明` |
| `test:` | 测试相关 | `test: 补充标识符拆分用例` |
| `ci:` | CI / 构建流水线 | `ci: 添加 Windows 构建工作流` |
| `chore:` | 杂项维护 | `chore: 更新 .gitignore` |

- 可用括号加 scope（如 `feat(lookup):`）；正文用中文或英文均可，但要说清动机。
- 提交信息里同样不要包含 API Key、Token 或私人路径。

## 不要提交的内容

- 任何 API Key、Token、Cookie、`settings.json` 内容
- `wordbook.db` / `*.db` / `*.db-wal` / `*.db-shm`（用户生词本数据）
- `target/` 构建产物、`*.pdb`、`*.rs.bk`、`audio/` 朗读缓存、`.lexicode/` 回退数据目录
- 含真实用户路径、私人文本或未脱敏截图内容的日志

这些文件通常位于 `%APPDATA%\LexiCode\`（仓库目录之外）；即便如此，也请不要把副本放进仓库或附在 Issue/PR 中。`.gitignore` 已忽略仓库根目录的 `settings.json`、`*.db`、`/.lexicode/`、`/audio/` 与默认导出文件 `lexicode-wordbook.csv` 等，但不要用 `git add -f` 强行加入；提交前请用 `git status` 检查暂存内容。`settings.json` 以明文保存 API Key，一旦误提交请立即轮换 Key，并在 PR 中说明。

## 文档贡献

- README 面向使用者，保持"行为以源码为准"；不要写未实现的功能，已知限制要如实保留。
- `CHANGELOG.md` 当前只维护 `[0.1.0] - 未发布` 小节（Keep a Changelog 风格：新增 / 修复 / 已知限制）；不要写发布日期、不要编造版本号或 Git 标签，未实现的功能不要写进"新增"。
- 仓库已推送至 GitHub，文档中的仓库地址、CI 与 Release 状态要如实描述；不要把"已配置工作流"写成"CI 已通过"或"已发布 Release"。
- 文档中使用仓库相对路径与 `%APPDATA%` 等环境变量，不要写个人机器的绝对路径。
- 示例中不得出现真实 API Key；请使用 `sk-your-api-key-here` 之类的占位符。
- 改动 `docs/` 下的设计或调研文档前，请先开 Issue 确认范围。

## 许可证

本项目采用 [MIT License](LICENSE)。提交贡献即表示你同意以相同许可证发布你的贡献。
