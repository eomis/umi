# Using umi

**English** · [简体中文](guide.zh-CN.md)

## Try umi

Start in **Notes only** to keep messages, manage tasks, track dates and leave comments without a model. **View demo** opens an isolated example with a task board, calendar and library. [See the desktop tour](preview.md).

- Hover over a message or tab to its actions to quote or copy it. Edit and resend keeps the original. Follow a quote back to its source.
- Open a task from chat or the board. Add a checklist, link a date, or leave a comment for later. Open the full page for longer work.
- Click a calendar date to inspect the day. Double-click an empty area to add an event. Click the chat avatar for the current model, recent tasks handled by umi, reminders and unread replies. The gear opens settings shortcuts.
- Set your nickname, photo and language in **Settings → Profile & access**. The default follows the system, using Simplified Chinese for Chinese locales and English otherwise. Switching languages preserves drafts and saved data. Some assistant prompts, recognition rules and runtime messages still use Chinese.

### Local projects and tasks

- Ask “What languages do the projects on this computer use?” or name a directory. In chat the main model can list directories, search names or text, read text and follow up using the results. Each turn allows up to eight calls. Search depth and excerpts are bounded.
- **Read local files in chat** starts on under **Settings → Profile & access**. Paths and excerpts go directly to the selected model with no per-read prompt. OS permissions still apply. Task comments, delegates and scheduled jobs do not have these tools.
- Use **+** to attach UTF-8 files, folders or library references even when automatic access is off. Click the attachment to review or edit the excerpt. Attaching a folder includes its path, a top-level listing and project notes in the saved message. Type **@** to link a task.
- Open a task, document or HTTPS link alongside your draft. Web previews block scripts and forms. Use the external browser button for sites that require scripting or refuse embedding.
- Drag the sidebar edge to resize or double-click it to reset. In Tasks, filter beside Search, create from a column header and drag a card or use its status menu to move it. Go to Settings → Archived tasks to search or restore them.
- umi puts the conclusion in chat. Open a report or draft from its card or find it in Library. Follow up on the last report or quote its message to request changes. Relevant text is included within the context budget. Each revision is saved separately.
- Read-only local analyses stay in the original reply. Open them and older long replies in the viewer. Copy the full text to keep the Markdown formatting.
- Drag the left edge of the viewer to resize it. Double-click to reset. Open a task in a centered dialog to edit it without leaving chat. Click a quoted message to read the original.
- Try “Create a task to deploy the frontend tomorrow at 6 pm.” Open the task and its date from the reply. This records the plan without deploying anything.
- Use the plus beside Properties for custom fields. Checklists, subtasks, dates and files have separate add actions. Use the task menu to edit, access tools, pause follow-ups or archive.

### Search, files and calendar

- Press **⌘K** or **Ctrl+K** in umi to see recent tasks. Search across all categories or pick one to narrow the results. Each comment shows its task number and title. Use ↑, ↓ or Tab to select a result and Enter to open it in context. Escape closes search and restores focus. Search runs on the loaded workspace.
- In **Library → Add file**, load a local copy of UTF-8 text (up to 200,000 characters), PNG or JPEG (3 MiB). Check the filename. If you have a draft, choose **Keep draft** to cancel the attachment or **Replace content** to load it. You can quote text in a message. Markdown supports headings, tables, quotes and code blocks. HTML is shown as text. Remote images in Markdown are never loaded automatically. Store each revision separately and choose a comparison in preview. umi compares text within a task, or personal documents with the same title. Minus lines belong to the selected reference, plus lines to the open document.
- In **Calendar**, use the calendar arrows icon to preview a UTF-8 .ics file (2 MB, 1,000 events). Import keeps titles and start times to the minute. UTC and IANA time zones convert to local time. Floating times stay local and all-day starts become midnight. Recurring, cancelled and unsupported events are skipped. Preview counts new, duplicate and unsupported events. A matching UID or matching title and start in the workspace or an earlier accepted file entry counts as a duplicate. After import, the calendar selects the first day actually added. If nothing is added, your selected date stays in view. There is no live sync.
- Export writes all event titles and starts as UTC to a new .ics file in Downloads. The file excludes task links, durations and alerts. The demo uses a browser download.

### Connect a model

In **Settings → Connections**, choose a compatible OpenAI-style API, local Ollama, Claude Code, CodeBuddy CLI or Codex CLI. Discovery alone does not enable a tool. umi does not supply a model or require a particular CLI. [Connection requirements and usage checks](providers.md).

Once connected, try asking umi to track a beta launch and remind you tomorrow to collect feedback. Review the resulting task and date. Undo checks for intervening edits. A reply alone does not confirm a change.

Ask “What needs my attention?” for local counts and up to three tasks with next steps. If several tasks share a title, use the number shown beside the task or reply “the second one” to the list.

A **Follow-up** checks the task’s next step, checklist and open subtasks locally. Open **Task actions** (⋯) to check its status, pause or resume follow-ups. You can also comment “Pause follow-ups” or “Resume follow-ups”, or include the task number in chat, as in “U-001, pause follow-ups”. Quotes, ambiguous questions and unrelated comments leave the setting unchanged.

Pausing keeps the dates on the calendar and stops pending follow-up alerts, overview entries and automatic comments for that task. Reminders and deadlines still work. The setting survives restarts and backups. Resuming groups overdue follow-ups into one check.

To prepare a document, enter instructions in a task comment and click the clock. Run now or choose a time. Optionally configure an Agent and mention it by name. Results appear in comments and the library. Scheduled work runs while umi is open. On restart, jobs up to 24 hours late can catch up. Review older or interrupted jobs in the activity panel. [Execution and recovery](recovery.md).

Review, edit or pause preferences in **Settings → Memory**. Learning uses observations from the main chat on distinct days. You can turn it off. [How learning works](honcho.md).

## Desktop & reminders

In **Settings → General**, each option starts off. They are unavailable in the demo.

- **Keep umi running** hides the window when you close it. Use the menu bar or system tray to show umi or quit. Scheduled work can still contact configured providers while hidden. Quitting stops work and reminders.
- **System notifications** cover reminders, deadlines and follow-ups. Allow alerts for the installed app (the macOS app bundle or Windows installation with its Start menu shortcut). Banners omit titles. While umi is running, click to open the linked task or calendar entry. A batch or stale link opens the activity panel. In-app reminders still work if permission is denied.
- **Global shortcut** focuses the existing chat draft with **Command+Shift+U** on Mac or **Ctrl+Shift+U** on Windows. Finish any open dialog first. Turn the switch off to release the keys.

The app stores desktop options in WebView storage and records notified date IDs and due times in `reminders.json` in the app data directory. Rescheduling changes the due time and allows another alert.

To save a text file, ask in a task comment, for example “Save the decisions as notes.md”. Open **Save to folder…** on the draft to review the path and contents. Use **Task actions → Task tools** to manually run [local file operations, Skills and MCP tools](tools.md). Task tool permissions expire when umi quits. Read access in chat is a separate preference.

## Update umi

Open **Settings → General → App updates**. Choose **Check for updates** or enable a check at startup. Startup checks are off by default. The demo never checks. GitHub receives standard network information such as your IP address and the umi client name. No conversation, account credentials or installation ID are sent.

When the Settings gear shows an update, select it to jump to the new version in **General**. Press Tab to reach **Download and verify**. Expand **SHA-256 checksum** to inspect the full value. An unsigned installer warning stays visible even when the checksum is collapsed.

umi offers newer stable releases for your platform only. **Download and verify** rechecks the release and matches the file against GitHub’s SHA-256 digest, checksum list and annotated tag. The download goes to Downloads without replacing an existing file. If verification fails, check again. Avoid opening any file whose source is uncertain.

Back up your data and quit umi before upgrading. On macOS, unzip and move umi to Applications. Keep Gatekeeper enabled. On Windows, check the publisher and SmartScreen prompt before running the installer. An unsigned build has no verified publisher. If in doubt, wait for a signed build. umi never launches the package. The [release checks](releasing.md) rely on GitHub and the maintainers.

## Data and privacy

umi stores messages, tasks, comments and memories in `umi.sqlite3` without additional encryption. Use **Settings → Profile & access → Backup & restore** to [save a backup or move to another computer](backups.md). The unencrypted `.umi` file includes your profile, display preferences and saved drafts. Your connections, agents and OS credentials stay on the device. A raw database copy excludes WebView drafts.

- macOS typically uses `~/Library/Application Support/app.umi.desktop/`.
- Windows typically uses `%APPDATA%\app.umi.desktop\`.

Back up before upgrading. Schema versions 1–7 get a one-time `umi-before-v8.sqlite3` snapshot on upgrade. Schema 8 gets `umi-before-v9.sqlite3` and schema 9 gets `umi-before-v10.sqlite3`. Protect it as carefully as the working database. [Moving from 0.6](design.md).

A configured provider may receive your nickname, request, quotes, history excerpts, memories and relevant task details. An Agent can use a different provider. Inspect access before switching. Cancellation cannot recall a request already sent. [Security and reporting](../SECURITY.md).
