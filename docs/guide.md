# Using UMI

**English** · [简体中文](guide.zh-CN.md)

## Try UMI

Start in **Notes only** to keep messages, manage tasks, track dates and leave comments without a model. **View demo** opens an isolated example with a task board, calendar and library. [See the desktop tour](preview.md).

- Hover over a message or tab to its actions to quote or copy it. Edit and resend keeps the original. Follow a quote back to its source.
- Open a task from chat or the board. Add a checklist, link a date, or leave a comment for later. Open the full page for longer work.
- Click a calendar date to inspect the day. Double-click an empty area to add an event. The bell shows reminders and work in progress.
- Set your nickname, photo and language in **Settings → Profile & access**. The default follows the system, using Simplified Chinese for Chinese locales and English otherwise. Switching languages preserves drafts and saved data. Some assistant prompts, recognition rules and runtime messages still use Chinese.

### Connect a model

In **Settings → Connections**, choose a compatible OpenAI-style API, local Ollama, Claude Code, CodeBuddy CLI or Codex CLI. Discovery alone does not enable a tool. UMI does not supply a model or require a particular CLI. [Connection requirements and usage checks](providers.md).

Once connected, try asking UMI to track a beta launch and remind you tomorrow to collect feedback. Review the resulting task and date. Undo checks for intervening edits. A reply alone does not confirm a change.

To prepare a document, enter instructions in a task comment and click the clock. Run now or choose a time. Optionally configure an Agent and mention it by name. Results appear in comments and the library. Scheduled work runs while UMI is open. On restart, jobs up to 24 hours late can catch up. Review older or interrupted jobs in the bell panel. [Execution and recovery](recovery.md).

Review, edit or pause preferences in **Settings → Memory**. Learning uses observations from the main chat on distinct days. You can turn it off. [How learning works](honcho.md).

## Data and privacy

UMI stores messages, tasks, comments and memories in `umi.sqlite3` without additional encryption. Quit before copying the data directory. Drafts and connection choices live in WebView storage. API secrets are kept in the OS credential store. A database copy excludes both. Cloning this repository transfers code only.

- macOS typically uses `~/Library/Application Support/app.umi.desktop/`.
- Windows typically uses `%APPDATA%\app.umi.desktop\`.

Back up before upgrading. Schema versions 1–7 get a one-time `umi-before-v8.sqlite3` snapshot on upgrade. Protect it as carefully as the working database. [Moving from 0.6](design.md).

A configured provider may receive your nickname, request, quotes, history excerpts, memories and relevant task details. An Agent can use a different provider. Inspect access before switching. Cancellation cannot recall a request already sent. [Security and reporting](../SECURITY.md).
