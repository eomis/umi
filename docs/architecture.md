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

The current input and response schema take priority. Global history initially receives two thirds of the remaining budget. A scoped request reserves three quarters for the task and its history. Immediate and queued workers rebuild that view for their own model. Select complete turns newest first, then restore chronological order. Preserve both ends of an oversized recent turn and mark the omission. Drop optional context before rejecting a current message that cannot fit. Keep that message locally.

When recent turns fill the budget, reserve up to a quarter of the history allocation for earlier user excerpts. Rank matches on overlapping character pairs and Latin words, giving corrections and decisions priority. Retired sources, embedded references and queue instructions stay out of later retrieval. Task discussions exclude draft previews. Only a separately authorized continuation can request the previous draft. This lexical search can miss paraphrases. No extra model call generates a summary.

## Performance checks

Measure startup, idle memory, scrolling, search and input on both desktops with 1,000 tasks and 10,000 messages. These are test scenarios. See the [verification matrix](cases.md) for outstanding manual checks.
