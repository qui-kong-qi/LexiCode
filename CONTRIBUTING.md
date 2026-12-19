# 贡献指南

感谢你愿意改进 LexiCode！本文说明如何报告问题、提交代码以及本地开发约定。项目定位与使用说明见 [README.md](README.md)。

- 项目当前处于 0.1.0 早期阶段：本地实测编译、测试（58 passed：24 单元 + 34 集成）、`cargo fmt`、`cargo clippy` 与 release 构建已通过；真机冒烟测试与 GitHub Actions 首轮运行仍待完成；最新状态以 [README.md](README.md) 顶部的「项目状态」与「开发」章节为准。
- 参与本项目即表示你同意你的贡献以 [MIT License](LICENSE) 授权。

## 报告问题

### Bug 报告

- 先搜索已有 Issue，确认不是重复问题；并先阅读 [README 的「已知限制与后续方向」](README.md#已知限制与后续方向)。例如：无 UI Automation 取词、热键固定不可配置、无托盘/单实例/安装包、请求非流式、取词会覆盖剪贴板等，目前都是已知限制，不是新 Bug。
- 使用 [Bug 报告模板](.github/ISSUE_TEMPLATE/bug_report.md) 提交，写清：
  - 复现步骤（越具体越好，附上词条示例）
  - 期望行为与实际行为
  - 环境：Windows 版本、LexiCode 版本或 commit、是否自行构建、模型名与 Base URL（**不要写 API Key**）、触发方式（输入框 / 热键 / 剪贴板 / 生词本导入导出）
  - 状态栏原文或错误信息；截图请先遮挡 API Key 与私人内容
- 如果模型返回异常，请附上使用的模型名和脱敏后的错误文本。

### 功能建议

- 先搜索已有 Issue，再使用 [功能建议模板](.github/ISSUE_TEMPLATE/feature_request.md)，说明想解决的问题、使用场景和期望的交付形态。
- 涉及界面或交互的，欢迎附草图或参考。

### 安全与隐私

- **不要**在 Issue、PR、讨论、截图或日志里粘贴 API Key、`settings.json` 内容、`wordbook.db` 或他人的私人文本。
- 如果发现密钥泄露或安全漏洞，请不要在公开 Issue 中贴出密钥或可利用细节，先私下联系维护者；如果仓库页提供安全通告入口，优先通过该入口报告。

## 提交 PR

1. 从 `main` 拉分支（或 fork 后创建分支）；一个 PR 只做一件事，避免把重构、格式化与新功能混在一起。
2. 涉及 `src/**` 行为、依赖（`Cargo.toml` / `Cargo.lock`）或配置字段的较大改动，请先开 Issue 讨论方案，避免做无用功。
3. 补充或更新测试与文档：
   - 逻辑改动请在对应模块的 `#[cfg(test)]` 中补充测试；涉及库公开接口的回归用例可加到 `tests/`（只新增测试文件，不改 `src/` 去迁就测试）；
   - 用户可见行为、配置、命令变化请同步更新 README。
4. 在本地运行检查（见下一节），确认通过；如有失败，请在 PR 中如实说明失败情况与原因。
5. 提交 PR 时说明：改了什么、为什么改、如何验证（实际运行的命令与结果）、是否关联 Issue；界面改动请附截图。
6. 等待维护者 review，可能需要根据意见修改。

### PR 检查清单

- [ ] 已运行 `cargo fmt`，`cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --all-targets -- -D warnings` 通过
- [ ] `cargo test` 通过，并附上实际运行结果
- [ ] 新增/修改的测试可离线运行，不访问真实 LLM、网络或付费接口
- [ ] 未提交 API Key、`settings.json`、`wordbook.db`、`target/` 或含真实用户路径的日志
- [ ] 文档已同步（README / 注释 / Issue 模板）

## 开发环境

- Windows 10 / 11 x64
- Rust stable + MSVC 工具链（用 rustup 安装，需要 Visual Studio C++ Build Tools）
- 无需单独安装 SQLite（`rusqlite` 使用 bundled SQLite）、Node.js 或 Python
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
- 当前记录（2026-12-19 本地实测）已通过上述检查：`cargo test` 为 58 passed（24 单元 + 34 集成），`cargo fmt --all -- --check` 与 `cargo clippy --all-targets -- -D warnings` 也通过；真机冒烟测试与 GitHub Actions 首轮运行尚未完成，请以你本地的实际输出为准。如果你的环境或改动导致失败，请先排查并在 PR 中附上实际输出，不要通过删除测试、放宽 lint 或忽略错误来让检查"通过"。

### 持续集成与发布

- **CI**（`.github/workflows/ci.yml`）：在 push 到 `main`、Pull Request 或手动触发时，于 `windows-latest` 上依次执行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`cargo build --locked`。工作流已添加，但**尚未在 GitHub Actions runner 上实跑**；推送后请以 CI 结果为准，本地请先按上面的命令自测。CI 不读取任何 secrets，不调用真实 LLM。
- **Release**（`.github/workflows/release.yml`）：推送 `v*` tag 时构建 Windows release，校验 tag 版本与 `Cargo.toml` 的 `package.version` 一致，生成 `lexicode-v<version>-windows-x64.zip`（含 `lexicode.exe`、`LICENSE`、`README.md`）与同名 `.sha256`，并创建 GitHub Release。打包逻辑已在本地用 release exe 实测，**工作流本身尚未在 runner 实跑，项目也尚未真正发布过 Release**；涉及发布流程的改动请先与维护者确认。

## 测试要求

- **测试必须离线**：`cargo test` 不得访问网络、不得调用真实 LLM、不得需要 API Key 或付费服务。
- 当前本地基线为 58 个用例（24 个 `src/` 单元测试 + 34 个 `tests/` 集成测试，含 `regression_integration.rs` 6 个）；新增或调整测试后请运行 `cargo test` 并在 PR 中附上实际结果。
- 需要数据库的测试使用内存库 `Wordbook::open_in_memory()`；需要文件的测试使用系统临时目录，并在结束时清理。
- 与网络/LLM 相关的逻辑请拆出可单测的纯函数（例如提示词构造、错误解析），用模拟数据测试；不要用真实 Key 写集成测试。
- 涉及热键、TTS、剪贴板等系统能力的测试，不应依赖真实桌面操作或发声设备，无法稳定自动化时请改为测试纯函数部分。
- 不提交测试产生的临时文件。

## 代码风格与约定

- 使用 `cargo fmt` 统一格式；提交前确保 `cargo clippy --all-targets -- -D warnings` 无新增警告。
- 界面与用户可见文案使用简体中文；代码标识符、命令、路径、库名与报错原文保留英文。
- 注释可以英文或中文，但请说明"为什么"而不是复述代码。
- 优先使用标准库与现有依赖；不要无理由新增依赖或升级版本。确需新增/升级时，请在 Issue 或 PR 中说明理由、体积与安全影响。
- 用户输入与模型输出都可能包含任意文本：不要在日志、报错或状态栏打印 API Key 或整段用户数据。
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
- `wordbook.db` / `*.db`（用户生词本数据）
- `target/` 构建产物、`*.pdb`、`*.rs.bk`
- 含真实用户路径、私人文本或未脱敏截图内容的日志

这些文件通常位于 `%APPDATA%\LexiCode\`（仓库目录之外）；即便如此，也请不要把副本放进仓库或附在 Issue/PR 中。`settings.json` 以明文保存 API Key，一旦误提交请立即轮换 Key，并在 PR 中说明。

## 文档贡献

- README 面向使用者，保持"行为以源码为准"；不要写未实现的功能，已知限制要如实保留。
- 文档中使用仓库相对路径与 `%APPDATA%` 等环境变量，不要写个人机器的绝对路径。
- 示例中不得出现真实 API Key；请使用 `sk-your-api-key-here` 之类的占位符。
- 改动 `docs/` 下的设计或调研文档前，请先开 Issue 确认范围。

## 许可证

本项目采用 [MIT License](LICENSE)。提交贡献即表示你同意以相同许可证发布你的贡献。
