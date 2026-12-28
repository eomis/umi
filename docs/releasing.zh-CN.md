# 发布桌面应用

[English](releasing.md)

[Desktop](../.github/workflows/desktop.yml) 把各平台构建成功的测试包保存在 Actions 中，保留 14 天。推送版本标签才会触发 [Release](../.github/workflows/release.yml)。

## 准备安装包

在 main 上选定要发布的提交，先推送到 GitHub。对应的 Desktop 检查必须通过，Windows 构建产物需要仍在保留期内。在有 Developer ID Application 证书的 Mac 上，确认工作区干净，在仓库根目录运行以下命令。

```sh
npm ci
rustup target add aarch64-apple-darwin x86_64-apple-darwin
xcrun notarytool store-credentials UMI-notary
bash scripts/package-macos.sh
```

首次使用时按 Apple 的交互提示保存凭据，以后可跳过第三条命令。私钥留在本机钥匙串。已有公证配置可通过 `UMI_NOTARY_PROFILE` 指定，有多张证书可通过 `UMI_SIGN_IDENTITY` 指定公开证书的 SHA-1 指纹。下载者可以查看签名者身份。两个架构的应用都需要通过签名、公证和票据验证。

## 发布

```sh
version=$(node scripts/release-version.mjs)
git tag -a "v$version" -m "UMI v$version" -m "macOS: notarized" \
  -m "$(cd "release/$version" && shasum -a 256 UMI-*.zip)"
git push origin "refs/tags/v$version"
```

如果明确允许发布未经公证的版本，打包命令改用 `bash scripts/package-macos.sh sign-only`，标签中的状态也要改为 `macOS: sign-only`。系统可能阻止打开这类应用。

在 GitHub 的 Releases 页面编辑新生成的草稿，附上 `release/<版本号>/` 下的两个 ZIP 文件，保存为草稿。也可用 `gh release upload "v$version" release/"$version"/*.zip` 上传。尽量在 Desktop 完成前传好文件。如果发布任务因缺少文件而停止，上传后重新运行 Release。

流水线会按标签中的摘要核对两个 ZIP，加入同一提交构建的 Windows x64 未签名安装程序，生成 `SHA256SUMS.txt`。四个附件全部回下载并验证后才公开。遇到失败先检查草稿和日志，已发布的标签不要移动到其他提交。
