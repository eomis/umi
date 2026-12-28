# 桌面组件

[English](ui.md) · **简体中文**

运行 `npm run dev`，打开[组件库](http://127.0.0.1:1420/ui)。页面使用桌面应用的样式和示例数据，正式构建不包含这个页面。

## 选用组件

| 场景           | 组件                                                                     | 约定                                                                                                                               |
| -------------- | ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------- |
| 操作           | [Button](../src/ui/Button.vue)                                           | 默认使用 `plain`，主要操作用 `primary`，弱化操作用 `ghost`。使用 `icon` 时提供中英文可访问名称。提交表单显式传入 `type="submit"`。 |
| 文本输入       | [Input](../src/ui/Input.vue)                                             | 配合可见标签、字符串 `v-model` 和原生校验属性。文件选择、复选框和多行文本保留原生语义。                                            |
| 浮窗           | [Dialog](../src/ui/Dialog.vue)                                           | 提供标题并处理 `close`。正文使用 `.dbody`，底部操作使用 `.dfoot`。Escape 每次只关闭最上层。                                        |
| 执行进度       | [AgentStatus](../src/ui/AgentStatus.vue)                                 | 根据实际事件传入 `running`、`waiting`、`failed` 或 `done` 和本地化标签。结果写入成功后才显示完成。                                 |
| 事项状态和身份 | [StatusMark](../src/ui/StatusMark.vue)、[UmiMark](../src/ui/UmiMark.vue) | 前者表达事项状态，后者表达助理形象和动效。用户和自定义 Agent 使用各自的身份。                                                      |

## 桌面弹层与焦点

- [DesktopMenus](../src/ui/DesktopMenus.vue) 在应用和组件库中统一处理单选框、输入建议与文本右键菜单。用带标签的 `select` 和 `option` 声明选项，保留 Vue 表单绑定和 `change` 事件。输入建议用 `data-suggestions` 指向同页的 `datalist`，避免同时弹出浏览器候选框。
- 日期、时间及定时执行使用 [DateField](../src/ui/DateField.vue)。表单值保留本地日期和 24 小时时间，点击或按空格打开[选择面板](../src/ui/DateMenu.vue)。方向键移动日期，Esc 只关闭当前弹层。
- 保留 Tab 和 Shift+Tab。按钮用轻量内阴影区分键盘焦点，输入框只改变边框。系统强制配色模式保留高对比度焦点线。文本右键只展示适用的编辑操作，剪贴板仅在选择粘贴后读取。系统文件选择器仍由桌面环境提供。

## 新增控件

1. 先看组件库和 [Detent UI](https://detentui.com/components)。对照[输入框](https://detentui.com/components/prompt)和[执行状态](https://detentui.com/components/agent-status)的交互，用 Vue 实现。模型和思考程度留在设置中。保留草稿，在原位置提示错误并提供重试。
2. 到 [shadcn-vue 组件库](https://www.shadcn-vue.com/docs/components)查找接近的基础控件。按钮和输入框基于 New York 版本调整，保留 [MIT 声明](../public/shadcn-vue-LICENSE.txt)。按钮使用 Reka UI 和 class-variance-authority，输入框使用 Vue 原生 `defineModel`。导入其他组件时，核对 [components.json](../components.json)、引用路径、依赖、许可证及样式变更，避免覆盖已有控件。
3. 颜色和圆角等全局取值放在 [tokens.css](../src/ui/tokens.css)。[Tailwind CSS v4](../src/ui/tailwind.css) 将这些变量映射成语义类，关闭 Preflight 以保留原生控件样式。使用完整的带前缀类名，如 `tw:flex tw:gap-2 tw:text-muted-foreground`。用 [cn](../src/lib/utils.ts) 合并条件类。单个页面独有的布局写在组件中，避免增加零散色值或无意覆盖旧选择器。
4. [焦点样式](../src/ui/focus.css)统一管理按钮、输入框和复合编辑器的提示。鼠标打开浮窗时保留焦点，键盘导航时显示内侧焦点提示。不要用 `blur()` 隐藏焦点。图标按钮需要名称，状态变化需要文字提示。验证减少动态效果和系统强制配色。
5. 在 [Gallery.vue](../src/ui/Gallery.vue) 增加示例，补齐中英文，在 940 × 630 和 1280 × 820 下检查。按需覆盖空内容、运行中、成功、失败、禁用、长文案和键盘操作。运行 `npm run check`，依赖变更后检查生产包体积。
