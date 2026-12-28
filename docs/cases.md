# Desktop acceptance cases

**English** · [简体中文](cases.zh-CN.md) · [Assistant evaluation and desktop sign-off](evaluation.md)

Start from a clean profile. Browser tests use synthetic IPC. Native tests use temporary SQLite files and test services. Never consume a personal model quota in CI.

| ID  | Action and expected result                                                                          | Test entry                                                  |
| --- | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| D01 | Start without a model. Record a note with no sample data or outbound call.                          | domain.test.ts, workspace.spec.ts                           |
| D02 | Convert a multiline message and rename the task. Preserve the original link and prevent duplicates. | workspace.spec.ts, db/tests.rs                              |
| D03 | Comment, change status and reopen. Restore state and history.                                       | db/tests.rs, examples/smoke.rs                              |
| D04 | Write with a stale revision. Preserve the current version and comment.                              | db/tests.rs                                                 |
| D05 | Return a late or duplicate result. Keep newer messages intact.                                      | db/tests.rs                                                 |
| D06 | Open a newer schema. Refuse writes and preserve data.                                               | db/tests.rs                                                 |
| D07 | Search by number, message or comment. Return one entry per matching task.                           | domain.test.ts, workspace.spec.ts                           |
| D08 | Dismiss a draft. Recover it on reopen without narrow-window overflow.                               | workspace.spec.ts                                           |
| D09 | Discover CLI tools. Do not launch them until selected. Reject unknown paths.                        | provider.rs, workspace.spec.ts                              |
| D10 | Run a Unix CLI stub. Read only the final output and isolate its working directory.                  | provider.rs                                                 |
| D11 | Check request shape, parsing and bounded history with a fake Ollama server.                         | ollama_test.rs, provider.rs                                 |
| D12 | Open and dismiss dialogs. Verify a real WebView write through SQL.                                  | workspace.spec.ts, examples/smoke.rs                        |
| D13 | Upgrade existing data. Persist new links and properties and reject invalid dates.                   | db/flows.rs                                                 |
| D14 | Reject speculative, duplicate or unrelated changes and preserve the input.                          | db/flows.rs                                                 |
| D15 | Undo creation or an edit. Protect subsequent changes.                                               | db/flows.rs                                                 |
| D16 | Save and deduplicate preferences. Retrieve the edited text and its source.                          | db/flows.rs                                                 |
| D17 | Handle pagination and timeouts without disclosing account data or crossing endpoints.               | provider/probe.rs, provider/api.rs                          |
| D18 | Delegate an explicit mention. Link the result and reject unauthorized routing.                      | team.rs, db/flows.rs                                        |
| D19 | Open the demo and inspect the task dialog. Keep local data isolated.                                | flows.spec.ts                                               |
| D20 | Remove a service. Disable affected Agents and respect address-scoped secrets.                       | flows.spec.ts                                               |
| D21 | Use a compatible local HTTP stub without a CLI. Check task and receipt.                             | provider/api.rs                                             |
| D22 | Count all 16 tasks across a provider change. Answer supported counts locally.                       | harness.rs                                                  |
| D23 | Check search and CodeBuddy settings persistence. Keep task creation off the chat header.            | desktop.spec.ts                                             |
| D24 | Restart at different points. Never resend silently or duplicate a result.                           | db/lifecycle.rs, recovery.spec.ts                           |
| D25 | Reject repeated or out-of-scope reads. Block late writes after cancellation or correction.          | db/lifecycle.rs                                             |
| D26 | Migrate and reschedule reminders. Exclude closed and archived tasks from follow-up.                 | db/lifecycle.rs, attention.test.ts                          |
| D27 | Use service and date forms at minimum size. Cancel cleanly.                                         | desktop.spec.ts, recovery.spec.ts                           |
| D28 | Check native title bar spacing, reminders, pending work and cancellation.                           | examples/smoke.js                                           |
| D29 | Start the bundled Pi worker without PATH. Allow one bounded read across two calls.                  | tests/pi_worker.rs                                          |
| D30 | Migrate preferences. Retrieve among 40 entries and enforce pin, pause and delete rules.             | db/memory/tests.rs                                          |
| D31 | Reopen memory settings. Preserve usage modes.                                                       | memory.spec.ts                                              |
| D32 | Correct a convention. Preserve identity and retire obsolete context and index entries.              | db/memory/tests.rs                                          |
| D33 | Reject ambiguous, protected or invented correction targets.                                         | db/memory/tests.rs                                          |
| D34 | Retry a failed receipt transaction without a partial memory write.                                  | db/memory/tests.rs                                          |
| D35 | Change categories and reopen. Exclude both categories from delegated prompts.                       | memory.spec.ts, db/flows.rs                                 |
| D36 | Check distinct days, repeated evidence, expiry, temporary exceptions and contradictions.            | db/memory/tests.rs                                          |
| D37 | Disable learning during a request. Reject stale observations and handle retries.                    | db/memory/tests.rs, smoke.js                                |
| D38 | Inspect sources, retrieve repeated context and clear or pause learning.                             | db/memory/tests.rs, profile.spec.ts                         |
| D39 | Use all settings at 940 × 630. Recover from a missing CLI and long model names.                     | profile.spec.ts                                             |
| D40 | Handle a busy legacy database, interrupted import and repeated startup safely.                      | upgrade.rs                                                  |
| D41 | Preserve newer preferences and drafts. Search both number formats and isolate the demo.             | upgrade.spec.ts, domain.test.ts                             |
| D42 | Expand recent tasks and use reminders in compact navigation.                                        | desktop.spec.ts, recovery.spec.ts, smoke.js                 |
| D43 | Keep old theme preferences inactive. Check text contrast and distinct button surfaces.              | upgrade.spec.ts, appearance.spec.ts, profile.spec.ts        |
| D44 | Center the chat mark. Check smaller comment assets and image decoding.                              | desktop.spec.ts, smoke.js                                   |
| D45 | Validate CSS tokens, source artwork and Windows icon sizes.                                         | brand.test.ts                                               |
| D46 | Reject negated requests and unsupported claims of success.                                          | db/flows.rs                                                 |
| D47 | Create a task and linked reminder. Check undo and protect edited records.                           | db/flows.rs                                                 |
| D48 | Run a due follow-up across days. Avoid duplicate summaries.                                         | db/followup.rs, db/flows.rs                                 |
| D49 | Verify provider-specific usage checks and independent source selection.                             | desktop.spec.ts, provider/probe.rs                          |
| D50 | Select an eligible Agent and restrict continuation to the permitted task.                           | db/flows.rs                                                 |
| D51 | Keep a single database snapshot before migration.                                                   | upgrade.rs                                                  |
| D52 | Restart, cancel, expire and change connections. Deliver generated work once.                        | db/jobs.rs                                                  |
| D53 | Edit during execution. Review before appending documents or comments.                               | db/jobs.rs                                                  |
| D54 | Retrieve relevant history. Exclude retired sources and reject oversized input locally.              | db/lifecycle.rs, harness.rs                                 |
| D55 | Schedule separately from normal comments. Pause mismatched jobs and cancel on close.                | recovery.spec.ts, examples/smoke.js                         |
| D56 | Keep complete turns and option endings. Retrieve among 600 inputs within scope.                     | db/flows.rs, db/lifecycle.rs, db/agent/history.rs           |
| D57 | Check known and fallback model budgets. Prevent oversized calls.                                    | context.rs, harness.rs                                      |
| D58 | Show thinking and execution phases. Respect reduced motion and failure.                             | activity.spec.ts, smoke.js, db/lifecycle.rs                 |
| D59 | Ignore stale phase events on retry and prevent historical success animations.                       | activity.test.ts                                            |
| D60 | Copy, edit, resend and quote. Preserve source and clear the loading placeholder.                    | chat-controls.spec.ts, activity.spec.ts                     |
| D61 | Save CLI choices and custom IDs. Keep photos local and pass the nickname.                           | chat-controls.spec.ts, db/lifecycle.rs, live_model_catalogs |
| D62 | Retain selection across month and week views. Add an event and inspect its task.                    | chat-controls.spec.ts, flows.spec.ts                        |
| D63 | Show endpoint errors during focus and clear the error style after correction.                       | recovery.spec.ts                                            |
| D64 | Switch languages and reload. Preserve drafts, original text and follow-up category.                 | language.spec.ts                                            |
| D65 | Check English demo screens and narrow settings for untranslated text and overflow.                  | language.spec.ts                                            |
| D66 | Toggle desktop options, deny access, reschedule, restart and click a reminder. Preserve drafts.     | desktop.test.ts, desktop-controls.spec.ts, reminders.rs     |
| D67 | Find identical comments by parent, preserve drafts and preview mixed imports.                       | library.spec.ts, library.test.ts, db/library.rs             |
| D68 | Opt in, focus updates without CLI scans, show signing status, verify files and never overwrite.     | updates.spec.ts, updates.rs                                 |
| D69 | Verify one-shot task approvals, path limits, MCP and skill fixtures, cancellation and restart.      | tools/tests.rs, tools.spec.ts, tools.test.ts                |
| D70 | Move a backup both ways. Check counts, links, images, drafts, paused jobs and grant isolation.      | db/backup/tests.rs, backup.spec.ts, backup.test.ts          |
| D71 | Reject corruption or conflicts. Roll back partial writes and recover after interruption.            | db/backup/tests.rs, backup.test.ts                          |
| D72 | Simulate a release, reject wrong commits and failed notarization, resume without replacing assets.  | release.test.mjs                                            |
| D73 | Switch model and reasoning level per agent. Preserve the provider model ID.                         | settings-models.spec.ts                                     |
| D74 | Move cards by keyboard or drag. Keep filters across views and find archives in settings.            | board.spec.ts                                               |
| D75 | Resize both panes. Open a task, file and web page without losing the draft.                         | viewer.spec.ts                                              |
| D76 | Open the report from a short reply. Reload and follow up using its text.                            | replies.spec.ts, db/flows.rs                                |
| D77 | Keep local analysis read-only. Block embedded HTML and remote images.                               | replies.spec.ts, harness.rs                                 |

## Assistant regression scenarios

| ID   | Action and expected result                                                              | Test entry                   |
| ---- | --------------------------------------------------------------------------------------- | ---------------------------- |
| D101 | Pick the second duplicate task. Ignore quoted commands and recover an early correction. | db/agent/scenarios.rs        |
| D102 | Vary worker budgets, change a task before dispatch and edit again during review.        | db/jobs.rs                   |
| D103 | Drop expired sources and reject duplicate or conflicting preferences after restart.     | db/memory/tests.rs           |
| D104 | Pause and resume across restarts. Keep regular reminders. Roll back on failure.         | db/followup.rs, reminders.rs |

## Manual checks

- On installed macOS and Windows builds, check close to tray, show, quit, resume after sleep, notification clicks, revoked permission, and shortcut conflicts and release.

- Verify both WebViews with keyboard navigation, composition input, minimum size and long localized labels.
- Measure startup, idle memory, search and scrolling on a large database.
- Test credential creation, restart, replacement, shared addresses, removal and denied OS access.
- Evaluate ambiguous commitments and duplicates with consented live providers separately from CI.
- Interrupt a comment, edit its task and reopen. Confirm that a result cannot overwrite a newer revision.
- Upgrade real legacy installations on both systems and verify drafts, provider choices, credential prompts and history.
