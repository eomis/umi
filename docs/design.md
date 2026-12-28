# Desktop design and upgrades

**English** · [简体中文](design.zh-CN.md)

## One conversation

Keep the main navigation compact. Chat shows a centered umi mark and task links. Open a task in a centered dialog from chat or the board, then expand for sustained work. Use comments to record inputs and conclusions. Model selection belongs in Settings. The bell collects actions that need a decision.

## Assets and motion

Use the same solid cat silhouette in the title bar, task comments and app icon. Keep text and surfaces neutral. Use the small accent for attention, and include text for status. Thinking and execution poses follow run events. Ignore stale events and respect reduced motion. See [UI conventions](../CONTRIBUTING.md#desktop-ui).

Run `npm run icons` on macOS with librsvg and iconutil to rebuild PNG, ICO and ICNS resources. Normal builds use the checked-in assets.

Profile photos stay local and are included in [manual backups](backups.md).

## Migrating from 0.6

Quit the old app and back up first. On first launch, umi attempts to import an existing local database including pending WAL data. An existing destination database takes precedence. Each installation then has an independent database. Changes do not sync back.

WebView settings migration uses known default locations and preserves newer preferences. Custom locations may require selecting a model again. Demo mode skips preference migration. On upgrades, the credential location can be shared with the legacy installation. Removing a key for the same address may affect both. The OS may ask again for access.

New task numbers use `U-001`. Older `M-001` searches remain valid. Original text and numeric keys are preserved.

## Review states

Before implementing each feature, define a user action, an observable acceptance check and recovery after failure. Selecting a calendar file shows valid and skipped counts before import. Cancellation preserves existing dates. Restoring requires explicit trust. After a timeout check the destination before retrying.

Use [Gallery](../src/ui/Gallery.vue) at /ui with synthetic data. ReviewCheck binds a boolean to a labelled checkbox. CalendarPreview lists the local time and title of each event. The import dialog groups new and duplicate events and reports the counts. ToolOutput displays plain text with optional count units. Keep permissions, persistence and focus in the caller. Pair diff theme colors with plus and minus signs.
