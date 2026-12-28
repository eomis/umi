# Desktop components

**English** · [简体中文](ui.zh-CN.md)

Run `npm run dev` and open [the gallery](http://127.0.0.1:1420/ui). It uses the desktop styles and sample data. The gallery is excluded from production builds.

## Choosing a component

| Interaction             | Start with                                                               | Keep consistent                                                                                                                                            |
| ----------------------- | ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Action                  | [Button](../src/ui/Button.vue)                                           | Use `plain` by default, `primary` for the main action, `ghost` for low emphasis, `icon` with a localized accessible name. Pass `type="submit"` explicitly. |
| Text field              | [Input](../src/ui/Input.vue)                                             | Use a visible label, string `v-model` and native validation attributes. Preserve native semantics for file inputs, checkboxes and text areas.              |
| Modal                   | [Dialog](../src/ui/Dialog.vue)                                           | Supply a title and handle `close`. Put content in `.dbody`, actions in `.dfoot`. Escape closes only the top layer.                                         |
| Agent activity          | [AgentStatus](../src/ui/AgentStatus.vue)                                 | Map real events to `running`, `waiting`, `failed` or `done`. Pass a localized label. Show completion only after the result is saved.                       |
| Task state and identity | [StatusMark](../src/ui/StatusMark.vue), [UmiMark](../src/ui/UmiMark.vue) | Use task state for the former, assistant motion for the latter. Keep user and Agent identities separate.                                                   |

## Desktop menus and focus

- [DesktopMenus](../src/ui/DesktopMenus.vue) handles single-select menus, input suggestions and text context actions across the app and component gallery. Use labeled `select` and `option` elements to preserve Vue bindings and change events. Point `data-suggestions` at a local `datalist` so the browser does not display a second suggestion box.
- Use [DateField](../src/ui/DateField.vue) for local dates, 24-hour times and scheduled runs. Click or press Space for the [picker](../src/ui/DateMenu.vue). Arrow keys move between days. Escape dismisses only the active popup.
- Preserve Tab and Shift+Tab. Buttons use an inset shadow for keyboard focus. Inputs use a single border. Forced colors keep a high-contrast indicator. The context menu shows applicable text actions and reads the clipboard only on Paste. File selection uses system dialogs.

## Adding a control

1. Check the gallery and [Detent UI](https://detentui.com/components) first. Its [prompt](https://detentui.com/components/prompt) and [agent status](https://detentui.com/components/agent-status) are interaction references. Use Vue for rendering. Keep model and effort settings out of the chat composer. Preserve drafts and show failures where the user can retry.
2. Review the [shadcn-vue registry](https://www.shadcn-vue.com/docs/components) for a matching primitive. The button and input adapt New York registry source under the [MIT notice](../public/shadcn-vue-LICENSE.txt). The button uses Reka UI and class-variance-authority. The input uses Vue's native `defineModel`. Review generated changes to [components.json](../components.json), imports, dependencies, licenses and CSS before replacing existing controls.
3. Keep global values in [tokens.css](../src/ui/tokens.css). [Tailwind CSS v4](../src/ui/tailwind.css) maps semantic colors and radii onto those tokens. Preflight is omitted to preserve native controls. Use complete prefixed utilities such as `tw:flex tw:gap-2 tw:text-muted-foreground`. Merge conditional classes with [cn](../src/lib/utils.ts). Use component styles for layout that cannot be shared. Avoid new palette values and silent overrides of legacy selectors.
4. Keep keyboard focus visible. [Focus styles](../src/ui/focus.css) provide one indicator per control, including composite editors and forced colors. Pointer-opened dialogs preserve focus without a keyboard outline. Do not call `blur()` to hide focus. Name icon buttons and pair icons with text when announcing a state. Honor reduced motion.
5. Add examples to [Gallery.vue](../src/ui/Gallery.vue), localize both languages and verify at 940 × 630 and 1280 × 820. Cover empty, working, success, failure, disabled, long labels and keyboard behavior as applicable. Run `npm run check` and inspect the production bundle after dependency changes.
