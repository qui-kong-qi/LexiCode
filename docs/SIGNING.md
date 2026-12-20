# 安装包与代码签名

本文说明 LexiCode 的 Windows 安装包（NSIS）怎么构建、发布流水线怎么做可选的代码签名，以及 SmartScreen 提示是怎么回事。

## 1. 发布产物

推送 `v*` tag 后，`.github/workflows/release.yml` 会在 `windows-latest` 上：

1. `cargo build --release --locked`；
2. 打包便携版 `lexicode-v<version>-windows-x64.zip`（`lexicode.exe` + `LICENSE` + `README.md`）；
3. 用 `installer/lexicode.nsi` + `makensis` 构建安装包 `lexicode-v<version>-windows-x64-setup.exe`；
4. 为每个产物生成 `.sha256`，并生成 `SHA256SUMS.txt`；
5. 发布 GitHub Release（含上述全部文件）。

安装包行为（`installer/lexicode.nsi`）：

- 按**当前用户**安装（`%LOCALAPPDATA%\Programs\LexiCode`），不需要管理员权限（`RequestExecutionLevel user`）；
- 写开始菜单与桌面快捷方式，图标取自 `lexicode.exe`；
- 写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LexiCode`，所以「设置 → 应用」里可卸载；
- 卸载只删除程序文件、快捷方式和该注册表项；**设置、生词本、音频缓存保留**在 `%APPDATA%\LexiCode` 或你自定义的数据目录；
- 覆盖安装会替换 exe；如果 LexiCode 正在托盘运行，请先从托盘右键「退出」，否则文件被占用会失败。

本地构建安装包（需要先装 NSIS 并构建 release）：

```powershell
winget install NSIS.NSIS          # 或 choco install nsis -y
cargo build --release --locked
makensis /DVERSION=0.3.0 /DOUTFILE=lexicode-v0.3.0-windows-x64-setup.exe installer\lexicode.nsi
```

### 1.1 本地与 CI 实测记录（2026-12-20）

- 环境：Windows 11，NSIS 3.13（`winget install NSIS.NSIS`），release exe 为 `0.3.0`（12,187,648 B，SHA-256 `60110C72…`）。
- `makensis /DVERSION=0.3.0 /DOUTFILE=lexicode-v0.3.0-windows-x64-setup.exe installer\lexicode.nsi` 构建成功，安装包 **4,086,729 B**。
- 静默安装 `setup.exe /S /D=<仓库路径>\target\nsis-test`（`<仓库路径>` 为测试机本仓库的绝对路径）：安装目录出现 `lexicode.exe`、`LICENSE`、`README.md`、`Uninstall.exe`；桌面与开始菜单快捷方式指向安装目录；`HKCU\...\Uninstall\LexiCode` 的 `DisplayVersion` 为 `0.3.0`；安装后的 exe 可启动（窗口标题 `LexiCode`）。
- 静默卸载 `Uninstall.exe /S`：安装目录、快捷方式、卸载注册表项全部删除；`%APPDATA%\LexiCode` 的用户数据保留。
- **GitHub Actions 实测（v0.3.0）**：Release run **50589698117**（tag `v0.3.0`；CI run 50589684566）在 `windows-latest` 上实跑成功：构建 release、可选签名判断、安装 NSIS 并构建安装包、生成 `.sha256`/`SHA256SUMS.txt`、发布 GitHub Release（2026-12-20 14:15，https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 ）。runner 产物：zip `lexicode-v0.3.0-windows-x64.zip` 5,550,054 B（SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`）、setup `lexicode-v0.3.0-windows-x64-setup.exe` 4,088,154 B（SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`）、zip `.sha256` 97 B、setup `.sha256` 103 B、`SHA256SUMS.txt` 203 B；lead 已下载并核对 SHA-256 全部匹配。runner setup 与本地 4,086,729 B 略有差异（环境/NSIS 版本差异），两者均构建/安装成功。
- 说明：以上本地与 runner 验证均为**未签名产物**（`WINDOWS_SIGN_CERT_PFX_BASE64` 未配置，workflow 走 `::warning::` → 跳过签名）；代码签名路径只用占位证书配置检查过 workflow 逻辑，**尚未用真实证书跑过**。未配置证书时发布的是未签名产物。

## 2. 代码签名（可选但推荐）

发布流水线支持使用 PFX 证书签名 `lexicode.exe` 与安装包；**不配置也能发布**，只是产物未签名，用户下载时 SmartScreen 会提示「Windows 已保护你的电脑 / 未知发布者」。

### 2.1 准备证书

- 购买/申请一张 Windows 代码签名证书（OV 或 EV；推荐支持 **SHA-256 + RFC 3161 时间戳** 的证书；EV 证书通常走硬件令牌/USB Key 或云签名服务）。
- 从证书颁发机构拿到 `.pfx`（同时设置一个导出密码）。EV 硬件令牌通常不能直接导出 PFX，此时需要改用云签名（Azure Trusted Signing / 证书厂商的 HSM 服务）并调整流水线，当前仓库内置的 PFX 路径不适用。
- 使用标准代码签名证书（非自签名）：自签名证书对普通用户没有意义，SmartScreen 不会因此放行。

### 2.2 配置 GitHub Secrets

在仓库 **Settings → Secrets and variables → Actions** 添加：

| Secret | 说明 |
| --- | --- |
| `WINDOWS_SIGN_CERT_PFX_BASE64` | `.pfx` 文件的 Base64（一行，无换行） |
| `WINDOWS_SIGN_CERT_PASSWORD` | `.pfx` 的导出密码 |

可选变量（Variables）：

| Variable | 默认 | 说明 |
| --- | --- | --- |
| `WINDOWS_SIGN_TIMESTAMP_URL` | `http://timestamp.digicert.com` | RFC 3161 时间戳服务地址；也可使用 `http://timestamp.acs.microsoft.com` 等 |

生成 Base64 的 PowerShell 示例（不要提交 `.pfx` 到仓库）：

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\to\lexicode-codesign.pfx")) |
  Set-Content -Encoding ascii C:\path\to\cert.b64
```

把 `cert.b64` 的全部内容粘贴进 `WINDOWS_SIGN_CERT_PFX_BASE64`（Actions 页面支持多行内容，但更稳妥的是单行 Base64）。

### 2.3 流水线行为

- 未配置 `WINDOWS_SIGN_CERT_PFX_BASE64`：`Configure code signing` 步骤输出 `::warning::` 并跳过签名步骤，其余构建/打包/发布照常进行（v0.3.0 发布即走此路径，产物未签名）；
- 已配置：先用 `signtool sign /fd SHA256 /f <pfx> /p <password> /tr <timestamp> /td SHA256` 签 `target\release\lexicode.exe`，再签安装包；每步之后 `signtool verify /pa /v` 校验；
- 如果证书密码错误、时间戳服务不可用或证书过期，签名会失败并中断发布（避免发出「以为签了其实没签」的产物）。

### 2.4 本地签名与验证

```powershell
# 在「x64 Native Tools Command Prompt」或已装 Windows SDK 的 PowerShell 里：
$signtool = (Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" |
  Sort-Object FullName -Descending | Select-Object -First 1).FullName

& $signtool sign /fd SHA256 /f .\lexicode-codesign.pfx /p "<密码>" /tr http://timestamp.digicert.com /td SHA256 .\target\release\lexicode.exe
& $signtool verify /pa /v .\target\release\lexicode.exe

# 查看签名信息
Get-AuthenticodeSignature .\target\release\lexicode.exe | Format-List Status,SignerCertificate,TimeStamperCertificate
```

### 2.5 SmartScreen 说明

- 未签名：下载后 SmartScreen 直接提示「未知发布者」，需要点「更多信息 → 仍要运行」；
- 已签名：显示发布者名称，但**新证书仍然需要积累下载声誉**，前若干下载可能仍提示「Windows 已保护你的电脑」；证书越常用、发布越稳定，提示会逐步消失；
- EV 证书过去有「立即获得信任」的说法，现在多数情况下也要看声誉；OV 证书更便宜，签名效果对用户相同（显示发布者、可验证完整性）；
- 证书有效期通常 1 年，到期前要续费并更新 Secrets；用时间戳签名后，证书过期前的已签名版本仍然有效；
- 任何安全软件误报与签名/证书链有关的问题，先在本地 `signtool verify` 与 `Get-AuthenticodeSignature` 自查，再对照 Actions 日志。

### 2.6 安全注意

- 不要把 `.pfx`、密码或 Base64 证书内容提交到仓库、issue、日志或 README；
- Secrets 只在发布 workflow 中读取，PR 不会触发 `tags` 推送，因此不会在 PR 中暴露证书；
- 如果怀疑证书泄露，立即在证书颁发机构吊销（CRL/OCSP）并替换 Secrets；必要时给发布流程加环境保护规则/审批。
- 若暂不签名，请至少在 Release 里保留 `SHA256SUMS.txt` 与各 `.sha256`，方便用户校验下载完整性。

## 3. 与旧版本的关系

- 便携版 zip 与安装包里的 exe 是同一份 `target\release\lexicode.exe`；
- 安装包写入的卸载项只影响 `HKCU`，不会弹 UAC；
- 用户从旧 zip 迁移到安装包：先退出托盘程序，再运行安装包覆盖即可；`%APPDATA%\LexiCode` 的设置与生词本会自动沿用。
