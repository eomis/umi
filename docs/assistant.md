# How umi follows a task

**English** · [简体中文](assistant.zh-CN.md)

Suppose you say “Only retry Windows installation. Keep the other results.” A useful response identifies the existing task, preserves previous work and reports exactly which change was saved. A second task or an unsupported claim of success makes the conversation unreliable.

## From input to receipt

1. Save the original message or comment. Notes only stops here. A supported local overview can count tasks across the database without sending them all to a model.
2. Select candidate tasks, recent turns and relevant memories within the [context budget](architecture.md#long-conversations). Task comments are scoped to their task. A model may request one bounded read for more detail.
3. The main model can propose a change or delegate a text request. Explicit mentions and configured automatic delegation guide routing. A delegate cannot grant itself tools, inspect the main conversation or directly modify the database.
4. Validate IDs, revisions, run ownership, permissions and supporting input. Reject conflicting edits and unsupported actions. Save the result with a receipt. Undo must also pass revision and dependency checks. Memory edits and produced documents have separate lifecycles.

## Following up without repeated prompts

The local overview reports how many tasks need your input, how many are overdue and how many are in progress. Up to three cards show the next step or, if none is set, the first unfinished checklist item. Confirming a notification leaves the deadline in effect while the task still needs your input. Past calendar events and acknowledged reminders or follow-ups do not affect the order.

The cards and full list use the same local order. Overdue deadlines come first, followed by the earliest remaining dates. At the same time a deadline takes precedence. Pins, most recent updates and then higher task numbers break ties. Each answer saves the cards in order with their task numbers, titles, dates and next steps. Dates outside this year include the year. If a task changes, the earlier answer is marked as historical. Open a card to see the current task by number. Older replies without saved cards keep their original text.

A task number selects the exact task. When titles collide, umi lists numbers and spaces locally. An ordinal reply uses the order in that list. A quote cannot authorize a change.

Only a scheduled follow-up starts a local check. Overdue appointments on one task produce one comment. An unchanged last suggestion on the same day or a clear request for quiet in the latest task input suppresses the comment. Ordinary reminders and scheduled writing stay independent.

Automatic learning rejects recognizable opposites and duplicate defaults. A correction has to match one editable entry across the category. Provisional evidence expires after 90 local days. Saved preferences persist until edited or removed. Deletion excludes the linked turns from later retrieval while preserving the chat.

## What to evaluate

Compare explicit commitments with tentative remarks and negations. Repeat a request with different wording and check for duplicates. Edit a task while a model is running. Check whether umi keeps the human edit, offers recoverable output and avoids reporting an uncommitted action as complete.

Test ambiguous references, one-off exceptions and corrected habits across sessions. Count missed commitments, incorrect changes, duplicate tasks, false claims, retrieval errors and unnecessary calls. The [acceptance suite](cases.md) checks deterministic behavior. Live model accuracy and language parity need separate evaluation.
