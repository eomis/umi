# UMI

[English](README.md) · **简体中文** · [看看界面](docs/preview.zh-CN.md)

UMI 是一款给 macOS 和 Windows 用的个人助理。聊天时说一句要跟进的事，UMI 就能帮你记成事项。隔几天再打开，起初怎么说的、后来改了什么、还有什么等你决定，都能在这件事里找到。

![UMI 在对话里列出两件等你决定的事](docs/images/home.png)

## 试着交给 UMI 一件事

> 这周要测一下 Windows 安装包。帮我跟进内测反馈，明天下午三点提醒我去问问大家。

接入模型后，UMI 可以根据这句话建一条事项，再加上明天下午的提醒。点回复里的事项就能打开详情，以后也可以从看板找到它。

收到反馈，随手贴到事项评论里。等到要发周报时，在评论框写「把大家遇到的安装问题整理成一份简报」，点旁边的时钟，选现在执行或约个时间。写好的简报会出现在评论区，「资料」里也能找到。定时执行需要保持应用运行。

## 第一次使用

打开应用，点**查看示例**，就能用一组示例数据逛逛看板、日程和资料。退出示例后，回到你自己的空白看板。记笔记、管事项、设提醒都可以离线用。

想让 UMI 帮你处理消息，在**设置 → 连接**里选一个模型。可以使用 Ollama、兼容 OpenAI 的 API，或本机已有的 Codex CLI、Claude Code、CodeBuddy CLI。[查看接入方法](docs/providers.zh-CN.md)

记录保存在这台电脑上。调用模型时，UMI 可能会把相关对话、事项和偏好发给你选择的服务商。你可以在**设置 → 记忆**里查看它记住了什么，也可以关闭自动学习。[数据位置与备份](docs/guide.zh-CN.md#数据与连接)

## 从源码运行

先安装 Node.js 24、Rust 稳定版，并按 [Tauri 环境准备指南](https://v2.tauri.app/start/prerequisites/) 配置系统依赖。macOS 需要 Xcode Command Line Tools。Windows 需要 MSVC 工具链、Visual Studio 的 C++ 桌面开发组件、Windows SDK 和 WebView2。

```sh
git clone https://github.com/eomis/umi.git
cd umi
npm ci
npm run desktop
```

界面支持简体中文和英文，可在「设置 → 个人与权限」中切换。部分助理规则和提示仍以中文为主。

[使用指南](docs/guide.zh-CN.md) · [开发与测试](CONTRIBUTING.zh-CN.md) · [架构](docs/architecture.zh-CN.md) · [安全说明](SECURITY.zh-CN.md) · [MIT 许可证](LICENSE) · [第三方许可](src-tauri/PI-NOTICES.txt)
