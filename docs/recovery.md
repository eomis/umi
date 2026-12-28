# Execution and recovery

**English** · [简体中文](recovery.zh-CN.md)

## What survives a restart

Ordinary input and a pending request are written together when a model is connected. A crash after saving leaves the original visible. Interrupted chat and comment requests are never silently resent. Retry under the last message, or click the chat avatar to retry or dismiss an unfinished reply. A retry interprets relative dates from the time of the original message. Later input in the same conversation or task supersedes older pending prompts.

Stopping a run prevents subsequent calls and stale writes. It cannot undo provider charges. Each attempt checks ownership before committing. Run records show input references, provider labels, elapsed time, results and linked documents. They exclude credentials, private reasoning and raw prompt dumps.

## Scheduling a document

Enter instructions in a task comment and choose the clock. Leave time empty to start now or select a future time. A job captures its source configuration and task revision. While umi is running the local queue handles due work. On startup it can catch up on queued jobs due in the last 24 hours. Older jobs, interrupted calls and changed connections need review or retry.

- Completion or archival cancels undelivered work. Cancellation prevents a late result from writing to the task.
- A change during worker startup pauses dispatch. If the task changes during generation, preview the result in the activity panel. A further edit requires a fresh review. Accepting it appends the document and comment without replacing intervening edits.
- Pending work and results awaiting review defer the local check. A due task follow-up can summarize the next step, open checklist items and subtasks locally. Ordinary reminders stay in the activity panel. There is no always-on scheduling service after quit.

## Validation

Use synthetic providers to interrupt after saving, during a call and before delivery. Retry twice, change the connection, cancel and reopen. Check for one durable result, preserved originals and no unintended provider call. See [cases](cases.md) and the [native smoke test](../src-tauri/examples/smoke.js).
