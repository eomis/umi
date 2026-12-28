# 开发约定

[English](CONTRIBUTING.md) · **简体中文**

## 提交贡献

先查看[桌面版开发计划](docs/roadmap.zh-CN.md)中的范围和验收条件。把仓库 Fork 到自己的账号，在分支上完成修改，运行 `npm run verify`，再向上游的 `main` 提交 PR。运行 `npm run bundle -- --ci` 即可生成测试包，无需 Apple 开发者账号或发布凭据。

维护者负责[正式版本](docs/releasing.zh-CN.md)的签名和公证。补丁、日志、测试数据和 PR 中都不能包含凭据。请勿在持有发布凭据的环境中运行贡献者分支。

## 语言和文档

代码标识符和注释使用英文。界面文案同步添加到 [英文](src/i18n/en.json) 和 [简体中文](src/i18n/zh-CN.json) 资源，使用 tr() 渲染。原有的数据库枚举和协议字段仅在展示时转换。保留测试原文、真实语境的输入与提示词。更新文档时同步两种语言，检查链接和截图，禁止放入个人资料。

## 每次变更

1. 定义用户操作、可观察结果和失败时应保留的内容。新增或更新 [用例](docs/cases.zh-CN.md)，用小范围测试先覆盖回归路径。
2. 领域规则放在 `src/domain.ts` 或其同层模块。界面通过 `src/native.ts` 调用桌面能力。原生接口在 `src-tauri/src/lib.rs` 注册。不要在组件中拼接 SQL、命令行或网络地址。
3. 运行 `npm run format`、`cargo fmt --manifest-path src-tauri/Cargo.toml`。按下文运行对应检查。提交范围只包含代码、文档、必要资源和锁文件。
4. 变更说明写清验证平台、失败路径、数据兼容性和未测试部分。使用合成数据，禁止把账号信息、用户日志、私有仓库路径、模型原始输入写进测试与截图。

## 桌面界面

新增界面前先读[组件规范](docs/ui.zh-CN.md)，其中列出了可复用控件、Tailwind 工具类、键盘焦点和交互参考。

- 统一使用 `src/ui/tokens.css` 中定义的文字、背景、边框、焦点、状态和品牌颜色。通用控件放入 `src/ui`，在 `Gallery.vue` 补齐默认、禁用、键盘焦点和长文案样例。
- 以 1280 × 820 为主要桌面尺寸，同时在最小窗口 940 × 630 验证。左栏承担导航，信息优先于装饰。用户消息用 `--bubble` 灰底和 `--ink` 深色字，主按钮用 `--fill` 炭黑底和 `--on-fill` 白字。杏橙 `--signal` 用于标识、待处理数和小面积标记。样式颜色从 `src/ui/tokens.css` 取值，窗口内标识复用 `UmiMark`。参见[桌面设计与升级](docs/design.zh-CN.md)。状态需要文字，不能单靠颜色表达。
- 系统标题栏和表单样式集中在 `src/ui/desktop.css`。表单使用 `Dialog`、`.dbody` 和 `.dfoot`，保留原生控件语义。检验焦点、禁用、就地错误及 940 × 630 窗口下的滚动。运行 `UMI_SHOTS=1 npm run test:ui` 可在 `.tools` 生成示例截图。
- 使用语义化按钮、标签和原生 dialog。图标操作必须有可读名称。关闭浮窗恢复焦点，Esc 只退出当前一层，中文输入法选词不得发送。对话 Enter 发送、Shift+Enter 换行。事项评论用 Cmd/Ctrl+Enter 发布。
- 优先复用 Button、Dialog 和 StatusMark。只有多个界面需要同一行为时才提取更高层组件。组件库只在开发模式开放。

## 数据与原生边界

- 数据库迁移按数字顺序新增。已发布迁移不原地修改。升级和失败回滚都要有历史样本测试。旧客户端遇到新 schema 应停止写入，禁止删除重建。
- 冲突要保留用户输入，提示用户查看最新内容。每次更新在事务中校验 revision，写入变更历史。涉及外部操作时，状态与证据分开，手工关闭不能伪造结果。
- CLI 参数和 Ollama 地址由 Rust 固定。兼容服务基址必须在原生侧校验。禁止将用户文本拼接成脚本，禁止自动启用发现的工具。测试不能对真实用户模型、凭据或项目目录发起操作。
- 仅记录必要的故障类型和耗时，错误文案不回显用户内容、令牌或第三方 stderr。新能力先说明数据会去哪里、调用边界、超时和恢复路径。
- TypeScript 开启 strict。Rust 运行 rustfmt、Clippy 和测试。前端使用 package-lock.json，原生使用 Cargo.lock，CI 通过锁文件安装。

## 本地检查

推荐使用 Node.js 24（见 `.node-version`）和带 rustfmt、Clippy 的 Rust 稳定版。系统依赖见 [README](README.zh-CN.md#从源码运行)。依赖变更后运行 `npm ci`。首次运行界面用例前执行 `npx playwright install chromium`。桌面开发、组件预览和浏览器测试共用 1420 端口，请分开运行。用 `npm run dev` 启动[组件预览](http://127.0.0.1:1420/ui)。

| 场景      | 命令                     | 覆盖范围                                           |
| --------- | ------------------------ | -------------------------------------------------- |
| 日常修改  | `npm run check:quick`    | Prettier、ESLint、严格类型检查、单元测试和文档链接 |
| 修改界面  | `npm run check`          | 快速检查、生产环境前端构建和 Playwright            |
| 修改 Rust | `npm run native:check`   | rustfmt、Clippy 零警告和使用锁文件的 Rust 测试     |
| 提交前    | `npm run verify`         | 上述全部检查和系统 WebView 冒烟测试                |
| 分发前    | `npm run bundle -- --ci` | 生成当前平台的应用包，默认不签名、不公证           |

可以用 `npm run lint:fix`、`npm run format` 和 `cargo fmt --manifest-path src-tauri/Cargo.toml` 自动修复部分问题。提交前核对差异，并保持两份锁文件与依赖一致。

## CI 与排错

向 `main` 或 `integration/desktop-assistant` 推送、提交 PR 或手动触发时，[Desktop](.github/workflows/desktop.yml) 会在 Linux 上独立检查格式、lint、类型和单元测试。macOS 与 Windows 分别进行构建、界面测试、原生检查、系统窗口验证和打包。产物位于 `src-tauri/target/release/bundle`。一个平台失败不会取消另一个平台的任务。

浏览器用例失败后，五天内可在对应运行页下载 Playwright 轨迹。解压后运行 `npx playwright show-trace path/to/trace.zip`。例如，用 `npm run test:ui -- recovery.spec.ts -g "日期和时间"` 复现日程表单用例。比较控件位置时，在同一帧测量，检查实际排版要求，避免精确比较小数像素。

由于 GitHub 托管的 Apple Silicon 运行器多次排队超时，日常 CI 默认使用 Intel Mac。要验证 Apple Silicon，请在 **Actions → Desktop → Run workflow** 选择 `macos-26` 或 `macos-15`。发布前请在实际分发的架构上验证。CI 禁止使用真实模型账户。PR 里请注明未验证的部分。

## 功能验收

每项新功能在实现前先在[验收用例](docs/cases.zh-CN.md)定义用户动作和通过条件，覆盖失败恢复，并补跨模块回归。界面改动用合成数据分别在 940 × 630 和 1280 × 820 截图，包含异常态、禁用操作、键盘焦点和长标题。检查中英文有无截断，参照[设计指南](docs/design.zh-CN.md)。
