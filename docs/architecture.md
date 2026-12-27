# Desktop architecture

**English** · [简体中文](architecture.zh-CN.md)

UMI uses Vue 3 and TypeScript inside Tauri 2. The system WebView is WKWebView on macOS and WebView2 on Windows. Both engines need native checks. Node.js builds and tests the frontend. The installed app runs without a Node service.

## Boundaries

1. Components call the workspace layer through [typed IPC](../src/native.ts). Rust owns local paths, SQL, credentials, tool arguments and outbound requests.
2. SQLite stores user content, revision history and jobs. The desktop process holds a data directory lock. Commands return authoritative records. Stale revisions must never replace newer edits.
3. The [assistant](assistant.md) builds a bounded request, runs [Pi](pi-memory.md) for model decisions and validates the proposed changes before committing. The UI shows the resulting receipt.
4. [Provider adapters](providers.md) isolate credentials and enforce transport constraints. Ordinary notes and local summaries can bypass the model. [Recovery](recovery.md) distinguishes interrupted requests from scheduled jobs.

## Long conversations

Rust reserves about a quarter of a known model window for output and overhead. Estimated input is capped at 32,768 tokens and 96 KiB for known models. Unknown models fall back to 12,288 tokens and 40 KiB. Both estimates include instructions and serialization. A proxy may enforce a smaller limit.

The current input and response schema take priority. Recent history initially receives two thirds of the remaining budget. Select complete turns newest first, then restore chronological order. Preserve both ends of an oversized recent turn and mark the omission. Drop optional context before rejecting a current message that cannot fit. Keep that message locally.

Unscoped requests can retrieve matching excerpts from older inputs using three-character sequences. Exclude retired memory sources. Task-scoped conversations stay within the task. This lexical search can miss paraphrases. No extra model call generates a summary.

## Performance checks

Measure startup, idle memory, scrolling, search and input on both desktops with 1,000 tasks and 10,000 messages. These are test scenarios. See the [verification matrix](cases.md) for outstanding manual checks.
