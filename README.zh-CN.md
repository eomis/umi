# umi

[English](README.md) · 简体中文

umi 是一款开源的桌面个人助理，支持 macOS 和 Windows。你可以在对话里和 umi 商量一件事，之后打开对应的事项，就能接着看当时的讨论、后续进展和处理结果。

umi 用 Vue 和 TypeScript 编写界面，桌面端基于 Tauri 和 Rust，数据保存在本机的 SQLite 数据库中。启动应用无需注册账号。要让助理参与工作，请先[接入模型或本机 CLI](docs/providers.zh-CN.md)。每次请求时，模型服务会收到 umi 发送的相关上下文。

[下载 umi](https://github.com/eomis/umi/releases/latest) · [使用指南](docs/guide.zh-CN.md)

## 从源码运行

准备好 Node.js 24 和 [Rust 稳定版](https://rustup.rs/)，参照 [Tauri 环境配置指南](https://v2.tauri.app/start/prerequisites/) 安装系统依赖。

- **macOS** — 运行 `xcode-select --install` 安装 Xcode 命令行工具。
- **Windows** — 安装 Visual Studio 生成工具，选择“使用 C++ 的桌面开发”，同时安装 Windows SDK 和 WebView2。Rust 选用 MSVC 工具链。

```sh
git clone https://github.com/eomis/umi.git
cd umi
npm ci
npm run desktop
```

首次启动需要编译 Rust 依赖。开发时保持终端运行，修改 Vue 界面后，桌面窗口会自动刷新。

## 开发和测试

只看[界面组件](http://127.0.0.1:1420/ui)时，可以用 `npm run dev` 单独启动前端。组件预览、桌面开发和浏览器测试共用 1420 端口，切换前请先停止正在运行的开发服务。

| 命令                     | 用途                                                      |
| ------------------------ | --------------------------------------------------------- |
| `npm run check:quick`    | 检查格式、代码规范和类型，运行单元测试                    |
| `npm run verify`         | 运行完整检查，涵盖浏览器、Rust 和原生窗口测试             |
| `npm run bundle -- --ci` | 为当前平台打包，输出到 `src-tauri/target/release/bundle/` |

首次运行完整测试前，执行 `npx playwright install chromium` 安装 Chromium，再执行 `rustup component add rustfmt clippy` 安装 Rust 检查工具。

[参与开发](CONTRIBUTING.zh-CN.md) · [架构](docs/architecture.zh-CN.md) · [版本发布](docs/releasing.zh-CN.md) · [安全](SECURITY.zh-CN.md)

## 许可证

[MIT](LICENSE) · [第三方声明](src-tauri/PI-NOTICES.txt)
