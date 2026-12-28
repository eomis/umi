# 发布桌面应用

[English](releasing.md)

## 首次准备

使用可信的 Mac，准备 Node 24、Rust stable、Xcode 及命令行工具、Python 3、Git 和新版 GitHub CLI。为 Git 和 `gh` 配置 `github.com/eomis/umi` 的发布权限，需能推送版本标签、管理 Release、读取仓库变量和触发 Actions。保护 `main`、工作流变更和 `v*` 标签，条件允许时启用不可变发布。

Developer ID Application 私钥始终留在本机钥匙串。首次使用时通过 Apple 交互提示保存[公证配置](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
xcrun notarytool store-credentials UMI-notary
```

已有其他配置时用 `UMI_NOTARY_PROFILE` 选择。若有多张证书，用 `UMI_SIGN_IDENTITY` 指定公开证书的 SHA-1 指纹。将十位公开 Apple Team ID 填入 **仓库 Actions 变量** `UMI_APPLE_TEAM_ID`，缺失或不匹配时 CI 会拒绝发布。无需向 GitHub 提供签名密钥或安装自托管 runner。

## 从已合入的版本发布

1. 合入版本变更，保持 `package.json`、两份锁文件、`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 一致。使用递增的稳定版 `x.y.z`，每段取值 0–65535。本机干净的 `main` 分支须与 GitHub 主分支最新提交一致，origin 拉取和推送地址都应直连官方仓库。
2. 等待该提交在 `main` 上由 **push** 触发的 [Desktop](../.github/workflows/desktop.yml) 通过。测试包保留 14 天。手动触发和 PR 检查无法代替该结果。
3. 可先运行 `npm run release -- --dry-run`。离线预演会检查本地版本文件、提示工作区问题，不访问 GitHub 和钥匙串。用 `npm run test:release` 运行模拟测试。
4. **确认准备好对外公开** 后执行以下命令。执行过程中不再询问是否发布。

```sh
npm run release
```

命令核对 Windows 与 Desktop 的产物，从独立的 Git 归档构建双架构 Mac 应用，在本机签名，等待 Apple 接受公证，装订票据并验证最终 ZIP。再次核对主分支和 Desktop 后，只推送一个带摘要和签名状态的附注标签，创建草稿，上传三个安装包及 `SHA256SUMS.txt`。随后在 main [触发](https://docs.github.com/en/rest/actions/workflows#create-a-workflow-dispatch-event) [Release](../.github/workflows/release.yml)，最多等待该次运行 30 分钟，最后复核发布结果。

单独推送标签不会发布。只读预检将标签当作数据，核对主分支历史、版本、Desktop 及清单。[访问草稿需要写权限](https://docs.github.com/en/rest/releases/releases#list-releases)。两个有写权限的任务均不检出仓库、不解包、不运行安装程序。第一个任务下载并校验四个附件，通过保留一天的 Actions 产物交给只读平台任务。因此能读取仓库的人可能在正式发布前看到候选包。macOS 核对双架构、应用标识、版本、Developer ID 团队、时间戳、强化运行时、公证票据和 Gatekeeper。Windows 检查版本、签名状态及同一提交的 NSIS 安装内容。最后一个任务重新核对附件 ID 和摘要、标签对象及版本顺序后才公开。

## 可选的 Windows 签名

尚未配置证书时，原样分发 Desktop 的**未签名**安装包。SmartScreen 可能提示风险。NSIS 安装配置禁止降级。

需要强制签名时，在仓库变量 `UMI_WINDOWS_CERT_SHA256` 中填写可信签名证书的 SHA-256 指纹，共 64 个十六进制字符。在可信 Windows 工作站从指定的 Desktop 运行下载 `UMI-setup.exe`，使用 Windows SDK、已安装的代码签名证书和可信时间戳服务。私钥留在工作站或硬件令牌中。

```powershell
signtool sign /sha1 $env:CERT_THUMBPRINT /fd SHA256 /tr $env:TIMESTAMP_URL /td SHA256 UMI-setup.exe
signtool verify /pa /v UMI-setup.exe
```

仅把已签名的安装包传到 Mac，执行 `npm run release -- --windows-signed /path/to/UMI-setup.exe`。[PE 文件比对](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format)只允许签名所需的差异。CI 要求 [Authenticode 签名有效](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.security/get-authenticodesignature)、证书指纹匹配且有时间戳。配置指纹后禁止回退为未签名包。

## 恢复与升级

- 创建标签前若失败，查明原因后先移走 `release/<版本号>/` 的残留文件，再从头运行。公证失败或缺少票据时停止发布。
- 已有标签时保留原文件、附注标签及工作区。断网或等待超时后先检查 Actions。原任务结束后运行 `npm run release -- --resume`。命令会核验摘要，跳过匹配的附件，只补传缺失文件，也能识别已发布的版本。若 main 已前进，原提交仍在主分支历史中时可在原提交继续。
- 本地文件缺失时恢复字节完全一致的原件。遇到异常附件或上传中断的残留，先调查再手动移除失败的上传。无法找回原件或 Desktop 产物时准备新版本。禁止移动标签或绕过失败的检查。
- [应用内更新](guide.zh-CN.md#更新-umi)核对附注标签的精确清单和 [GitHub 附件摘要](https://docs.github.com/en/rest/releases/assets)，信任范围包括 GitHub 和仓库维护者。当前不会自动安装。启用自动安装还需独立更新签名密钥对、应用内固定的公钥、按平台签名的更新包、密钥轮换方案，以及双端安装和恢复验证。
