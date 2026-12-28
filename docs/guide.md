# Using UMI

**English** · [简体中文](guide.zh-CN.md)

## Try UMI

Start in **Notes only** to keep messages, manage tasks, track dates and leave comments without a model. **View demo** opens an isolated example with a task board, calendar and library. [See the desktop tour](preview.md).

- Hover over a message or tab to its actions to quote or copy it. Edit and resend keeps the original. Follow a quote back to its source.
- Open a task from chat or the board. Add a checklist, link a date, or leave a comment for later. Open the full page for longer work.
- Click a calendar date to inspect the day. Double-click an empty area to add an event. The bell shows reminders and work in progress.
- Set your nickname, photo and language in **Settings → Profile & access**. The default follows the system, using Simplified Chinese for Chinese locales and English otherwise. Switching languages preserves drafts and saved data. Some assistant prompts, recognition rules and runtime messages still use Chinese.

### Search, files and calendar

- Press **⌘K** or **Ctrl+K** in UMI. Filter by category or use ↑, ↓ and Enter. A comment opens in its task, including older comments. Search runs on the loaded workspace.
- In **Library → Add file**, load a local copy of UTF-8 text (up to 200,000 characters), PNG or JPEG (3 MiB). Text replaces the editor contents and can be quoted in a message. HTML and Markdown appear as source. Images load only in preview. Store each revision separately and choose a comparison in preview. UMI compares text within a task, or personal documents with the same title. Minus lines belong to the selected reference, plus lines to the open document.
- In **Calendar**, use the calendar arrows icon to preview a UTF-8 .ics file (2 MB, 1,000 events). Import keeps titles and start times to the minute. UTC and IANA time zones convert to local time. Floating times stay local and all-day starts become midnight. Recurring, cancelled and unsupported events are skipped. An existing UID or matching title and start skips the event, preserving local edits. There is no live sync.
- Export writes all event titles and starts as UTC to a new .ics file in Downloads. The file excludes task links, durations and alerts. The demo uses a browser download.

### Connect a model

In **Settings → Connections**, choose a compatible OpenAI-style API, local Ollama, Claude Code, CodeBuddy CLI or Codex CLI. Discovery alone does not enable a tool. UMI does not supply a model or require a particular CLI. [Connection requirements and usage checks](providers.md).

Once connected, try asking UMI to track a beta launch and remind you tomorrow to collect feedback. Review the resulting task and date. Undo checks for intervening edits. A reply alone does not confirm a change.

Ask “What needs my attention?” for local counts and up to three tasks with next steps. If several tasks share a title, use the number shown beside the task or reply “the second one” to the list. A **Follow-up** on a task checks its next step, checklist and open subtasks locally. Overdue checks for that task are grouped. A request such as “U-001, do not remind me” in the latest linked input silences this check. Ordinary reminders stay separate.

To prepare a document, enter instructions in a task comment and click the clock. Run now or choose a time. Optionally configure an Agent and mention it by name. Results appear in comments and the library. Scheduled work runs while UMI is open. On restart, jobs up to 24 hours late can catch up. Review older or interrupted jobs in the bell panel. [Execution and recovery](recovery.md).

Review, edit or pause preferences in **Settings → Memory**. Learning uses observations from the main chat on distinct days. You can turn it off. [How learning works](honcho.md).

## Desktop & reminders

In **Settings → General**, each option starts off. They are unavailable in the demo.

- **Keep UMI running** hides the window when you close it. Use the menu bar or system tray to show UMI or quit. Scheduled work can still contact configured providers while hidden. Quitting stops work and reminders.
- **System notifications** cover reminders, deadlines and follow-ups. Allow alerts for the installed app (the macOS app bundle or Windows installation with its Start menu shortcut). Banners omit titles. While UMI is running, click to open the linked task or calendar entry. A batch or stale link opens the bell. The bell still works if permission is denied.
- **Global shortcut** focuses the existing chat draft with **Command+Shift+U** on Mac or **Ctrl+Shift+U** on Windows. Finish any open dialog first. Turn the switch off to release the keys.

The app stores desktop options in WebView storage and records notified date IDs and due times in `reminders.json` in the app data directory. Rescheduling changes the due time and allows another alert.

Open the wrench on a task to review and run [local file operations, Skills and MCP tools](tools.md). Permissions expire when UMI quits.

## Update UMI

Open **Settings → General → App updates**. Choose **Check for updates** or enable a check at startup. Startup checks are off by default. The demo never checks. GitHub receives standard network information such as your IP address and the UMI client name. No conversation, account credentials or installation ID are sent.

UMI offers newer stable releases for your platform only. **Download and verify** rechecks the release and matches the file against GitHub’s SHA-256 digest, checksum list and annotated tag. The download goes to Downloads without replacing an existing file. If verification fails, check again. Avoid opening any file whose source is uncertain.

Back up your data and quit UMI before upgrading. On macOS, unzip and move UMI to Applications. Keep Gatekeeper enabled. On Windows, check the publisher and SmartScreen prompt before running the installer. An unsigned build has no verified publisher. If in doubt, wait for a signed build. UMI never launches the package. The [release checks](releasing.md) rely on GitHub and the maintainers.

## Data and privacy

UMI stores messages, tasks, comments and memories in `umi.sqlite3` without additional encryption. Use **Settings → Profile & access → Backup & restore** to [save a backup or move to another computer](backups.md). The unencrypted `.umi` file includes your profile, display preferences and saved drafts. Your connections, agents and OS credentials stay on the device. A raw database copy excludes WebView drafts.

- macOS typically uses `~/Library/Application Support/app.umi.desktop/`.
- Windows typically uses `%APPDATA%\app.umi.desktop\`.

Back up before upgrading. Schema versions 1–7 get a one-time `umi-before-v8.sqlite3` snapshot on upgrade. Schema 8 gets `umi-before-v9.sqlite3`. Protect it as carefully as the working database. [Moving from 0.6](design.md).

A configured provider may receive your nickname, request, quotes, history excerpts, memories and relevant task details. An Agent can use a different provider. Inspect access before switching. Cancellation cannot recall a request already sent. [Security and reporting](../SECURITY.md).
