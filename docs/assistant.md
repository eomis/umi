# How UMI follows a task

**English** · [简体中文](assistant.zh-CN.md)

Suppose you say “Only retry Windows installation. Keep the other results.” A useful response identifies the existing task, preserves previous work and reports exactly which change was saved. A second task or an unsupported claim of success makes the conversation unreliable.

## From input to receipt

1. Save the original message or comment. Notes only stops here. A supported local overview can count tasks across the database without sending them all to a model.
2. Select candidate tasks, recent turns and relevant memories within the [context budget](architecture.md#long-conversations). Task comments are scoped to their task. A model may request one bounded read for more detail.
3. The main model can propose a change or delegate a text request. Explicit mentions and configured automatic delegation guide routing. A delegate cannot grant itself tools, inspect the main conversation or directly modify the database.
4. Validate IDs, revisions, run ownership, permissions and supporting input. Reject conflicting edits and unsupported actions. Save the result with a receipt. Undo must also pass revision and dependency checks. Memory edits and produced documents have separate lifecycles.

## Following up without repeated prompts

The local overview counts all open tasks that need the user and shows up to three, ordered by the earliest unacknowledged date, pin and recent activity. A task number selects the exact task. When titles collide, UMI lists numbers and spaces locally. An ordinal reply uses the order in that list. A quote cannot authorize a change.

Only a scheduled follow-up starts a local check. Overdue appointments on one task produce one comment. An unchanged last suggestion on the same day or a clear request for quiet in the latest task input suppresses the comment. Ordinary reminders and scheduled writing stay independent.

Automatic learning rejects recognizable opposites and duplicate defaults. A correction has to match one editable entry across the category. Provisional evidence expires after 90 local days. Saved preferences persist until edited or removed. Deletion excludes the linked turns from later retrieval while preserving the chat.

## What to evaluate

Compare explicit commitments with tentative remarks and negations. Repeat a request with different wording and check for duplicates. Edit a task while a model is running. Check whether UMI keeps the human edit, offers recoverable output and avoids reporting an uncommitted action as complete.

Test ambiguous references, one-off exceptions and corrected habits across sessions. Count missed commitments, incorrect changes, duplicate tasks, false claims, retrieval errors and unnecessary calls. The [acceptance suite](cases.md) checks deterministic behavior. Live model accuracy and language parity need separate evaluation.
