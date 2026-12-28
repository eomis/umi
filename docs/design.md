# Desktop design and upgrades

**English** · [简体中文](design.zh-CN.md)

## One conversation

Keep the main navigation compact. Chat shows a centered umi mark and task links. Preview tasks, documents and HTTPS links beside chat. Expand a task into the same centered dialog used on the board. Keep chat, its draft and the viewer in place. Use comments to record inputs and conclusions. Model selection belongs in Settings. The chat avatar shows the model, work by umi, reminders and settings shortcuts. Keep a single settings list with archived tasks at the end. Messages fade under the header as they scroll. Keep native window controls clear. Keep the sidebar open with the wordmark and Search above the outline navigation icons. Use a neutral fill on the selected row. The sidebar ranges from 196 to 384 px. Reserve 680 px for the main area when the viewer is closed. With the viewer open, keep at least 420 px for chat and 300 px for the viewer. Arrow keys, Home and End move the divider. Enter or a double-click resets either divider. The sidebar defaults to 228 px and the viewer to 34% of the window.

In task details, add a property from the Properties section. Each other section has its own add action. The task menu handles editing, tools, follow-ups and archiving.

## Assets and motion

The soft ears, wordmark and app icons share one silhouette from `src/ui/soft.ts`. [Open Bot Avatar](https://github.com/DominikScholz/open-bot-avatar) supplies gaze and pose blending. The [Bloub transition notes](https://github.com/jeremy-prt/bloub/blob/main/docs/architecture.md) informed the choice to resume at the last visible pose. Only the chat header follows the pointer. It rests after 90 seconds of inactivity and wakes on interaction. The avatar listens while you type. Active work takes precedence. Reading, delegation, review and failure have distinct poses. A single nod follows a saved result. Static marks stay still. Keep text and surfaces neutral. Use the small accent for attention, and include text for status. Thinking and execution poses follow run events. Ignore stale events and respect reduced motion. See [UI conventions](../CONTRIBUTING.md#desktop-ui).

Run `npm run icons` on macOS with librsvg and iconutil to rebuild PNG, ICO and ICNS resources. Normal builds use the checked-in assets.

Profile photos stay local and are included in [manual backups](backups.md).

## Migrating from 0.6

Quit the old app and back up first. On first launch, umi attempts to import an existing local database including pending WAL data. An existing destination database takes precedence. Each installation then has an independent database. Changes do not sync back.

WebView settings migration uses known default locations and preserves newer preferences. Custom locations may require selecting a model again. Demo mode skips preference migration. On upgrades, the credential location can be shared with the legacy installation. Removing a key for the same address may affect both. The OS may ask again for access.

New task numbers use `U-001`. Older `M-001` searches remain valid. Original text and numeric keys are preserved.

## Review states

Before implementing each feature, define a user action, an observable acceptance check and recovery after failure. Selecting a calendar file shows valid and skipped counts before import. Cancellation preserves existing dates. Restoring requires explicit trust. After a timeout check the destination before retrying.

Use [Gallery](../src/ui/Gallery.vue) at /ui with synthetic data. ReviewCheck binds a boolean to a labelled checkbox. CalendarPreview lists the local time and title of each event. The import dialog groups new and duplicate events and reports the counts. ToolOutput displays plain text with optional count units. Keep permissions, persistence and focus in the caller. Pair diff theme colors with plus and minus signs.
