# Back up or move umi

**English** · [简体中文](backups.zh-CN.md)

## Save a copy

1. Save any open edits. Outside the demo, go to **Settings → Profile & access → Backup & restore** and choose **Export backup**. You can leave umi open.
2. Wait for the filename, then choose **Open backup folder**. Each export creates a new `.umi` file in `Backups` under the [app data directory](guide.md).
3. Keep a private copy on an encrypted drive or another trusted device.

**Both exports and automatic safety copies are unencrypted.** Anyone with the file can read its contents, including secrets pasted into chat, documents or drafts. The checksum detects damage but does not establish who created the file. Restore only trusted copies.

## Restore on another device

1. Install the same or a newer version of umi on the destination. Copy only the `.umi` file. Wait for active requests to finish, then choose **Choose file** in the same settings section. The limit is 64 MiB. Raw SQLite databases and upgrade snapshots cannot be imported here.
2. Check the filename, creation time and counts for messages, tasks, library items, calendar events and saved drafts. Counts come from the selected file. A library item with an image counts once. Task comments are separate from chat messages.
3. **Restoring replaces the data listed below without merging it.** Cancel to keep the current workspace. To proceed, check the confirmation box and choose **Replace and restore**. umi first saves the current data in a separate `.umi` file. If this fails, the workspace stays unchanged.
4. Reload umi. Open a task and check its original message, comments, dates, attached images and draft. Review queued work and pending results by clicking the chat avatar. Imported requests do not run automatically.

| What happens                  | Data                                                                                                                          |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Replaced from the backup      | Chat, tasks, history, comments, calendar entries, library records with images, memories, learning preferences and work status |
| Replaced from the backup      | Nickname, profile photo, language, board layout, recent and read state, saved chat and task drafts, quotes                    |
| Kept on the destination       | Connections, agent configurations, CLI paths, credentials, sign-ins and other WebView storage                                 |
| Cleared on successful restore | Tool permissions, pending approvals and tool execution history. Grant access again only when needed.                          |

## Move back or undo a restore

**To bring changes back**, export a fresh file on the second device and restore it on the first. Devices do not sync. Changes made separately on the first device will be replaced. Save anything you need before returning.

**To undo a restore**, select the `…-before-restore-….umi` file named on the completion screen. It contains the destination data from just before that restore. Keep both files until verified, then remove unwanted copies using the operating system.

If interrupted, reopen umi. If drafts cannot be written, check storage permissions and free space, then retry. If verification fails, use an intact, compatible copy. If the workspace changed during confirmation, review the latest records before selecting the file again.

## What umi checks

The [native backup module](../src-tauri/src/db/backup.rs) reads a single SQLite snapshot, including committed WAL data. The file contains selected rows and allowlisted WebView preferences. umi validates the format, SHA-256 checksum and schema version, rebuilds the database in memory using its own migrations, and checks constraints, references and record decoding.

Before changing WebView settings, umi stores their previous values locally. It checks for concurrent writes and commits the workspace replacement, search index rebuild and removal of the recovery record together. An unfinished transaction leaves the original database and [draft recovery record](../src/backup.ts) in place.
