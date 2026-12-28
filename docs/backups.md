# Back up or move UMI

**English** · [简体中文](backups.zh-CN.md)

## Save a copy

1. Open **Settings → Profile & access → Backup & restore** outside the demo. Finish editing any open forms first.
2. Choose **Export backup**. Wait for the filename, then choose **Open backup folder**. UMI writes a new `.umi` file under `Backups` in the [app data directory](guide.md). You can leave UMI open.
3. Keep a private copy on another device or an encrypted drive. For a manual move, transfer just that file and install the same or a newer UMI on the destination. UMI does not sync later changes.

**Backups are unencrypted.** They include personal content exactly as written. A secret pasted into a message or draft will travel with that text. The checksum detects damage but cannot prove who made a file. Use only your own trusted backups.

| Included                                                                                                          | Stays on the destination                                                                 |
| ----------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Chat, tasks, history, comments, calendar entries, library records, memories, learning preferences and work status | Connections, agent configurations, CLI paths, tool permissions, credentials and sign-ins |
| Nickname, profile photo, language, board layout, recent and read state, saved chat and task drafts, quotes        | Other WebView storage and unsaved form edits                                             |

## Restore a copy

1. Wait for active requests to finish. On the destination, use **Choose file** in the same settings section. Select a `.umi` file up to 64 MiB. A raw SQLite file or an automatic upgrade snapshot cannot be imported here.
2. Review the date and counts. **Restoring replaces the included data without merging it.** Cancel to keep the current workspace, or confirm the source and choose **Replace and restore**.
3. UMI first saves the current data as `UMI-before-restore-….umi`. If this fails the workspace stays unchanged. After success, reload UMI, check drafts and reconnect any required models. Review queued work and pending results in the bell panel. UMI will not automatically replay imported requests.
4. To undo a successful restore, choose the previous `UMI-before-restore-….umi` file and repeat the steps. Keep both copies until verified. Remove unwanted files yourself using the operating system.

If interrupted, reopen UMI. It checks for an unfinished restore before starting work. If recovery cannot write drafts, check storage permissions and free space, then retry. If a file is rejected, keep the original and retry with an intact, compatible copy. If data changed during confirmation, review the latest workspace before starting again.

## What UMI checks

The [native backup module](../src-tauri/src/db/backup.rs) reads one SQLite transaction, including committed WAL data. The portable file contains selected rows and an allowlist of WebView preferences. It excludes SQL and search indexes. UMI validates the format, SHA-256 checksum and schema version, recreates a database in memory using its own migrations, and checks constraints, references and record decoding.

Schema 9 adds a local recovery record. Before changing WebView settings UMI saves their previous values. It checks for concurrent writes and commits the workspace replacement, search index rebuild and removal of the recovery record together. An unfinished transaction leaves the old database in place and the recovery record available for [draft recovery](../src/backup.ts).
