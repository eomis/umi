# Desktop development plan

[简体中文](roadmap.zh-CN.md)

This plan starts at [0.9.3](https://github.com/eomis/umi/releases/tag/v0.9.3). Each row describes a target and how to test it. Check the release notes for shipped features. The first two platforms are macOS and Windows.

## A week in the life of one task

On Monday the user floats an idea. On Tuesday they commit. On Wednesday they change the participant list. An older draft arrives on Thursday. On Friday they reopen the app, switch providers and ask what still needs their attention. There should be one task, a traceable older draft, the correct list and a clear decision for the user. Every external action needs matching authorization.

| Track           | Model and effort      | Implementation order                                                                                                                                              | Evidence required                                                                                                                                     |
| --------------- | --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| 01 Assistant    | GPT-6.3 Astra · xhigh | Budget chat and job context together. Resolve old decisions, corrections and ambiguous tasks. Then handle conflicting preferences and follow-ups                  | Recall earlier decisions beyond six comments. Corrections win. No unrelated records, duplicate check-ins or reminders for closed work                 |
| 02 Execution    | GPT-6.3 Astra · xhigh | Scope permissions before adding file access, restricted commands, MCP and skills. Track previews, approval, execution, results and cancellation before delegation | Reject missing or stale authority, path escapes and replay. Test calls, failures and timeouts with isolated fixtures                                  |
| 03 Desktop      | GPT-6.3 Astra · high  | Optional background operation, tray, quit, notifications and quick capture                                                                                        | Explicit quit stops work. Denied notifications do not break the app. Wake events do not duplicate reminders                                           |
| 04 Data         | GPT-6.3 Astra · xhigh | Consistent snapshots, export, restore preview, confirmation, rollback and manual transfer                                                                         | Older data migrates. Corrupt input leaves the current database intact. Exclude keys and prevent imported grants or pending actions from taking effect |
| 05 Everyday use | GPT-6.2 Sol · high    | Search and jump to source, attachments, versions, calendar exchange and onboarding                                                                                | Check both languages, keyboard navigation, empty states and repeated imports. Never treat reference text as instructions                              |
| 06 Evaluation   | GPT-6.2 Sol · high    | Fix the dataset and output format before measuring long histories and live providers                                                                              | Report false creations, misses, misrouting, stale writes, interruptions and unauthorized actions separately. Label simulated and live results         |
| 07 Distribution | GPT-6.3 Astra · xhigh | One command for preflight, signing, notarization, drafts, upload and verification. Check updates in the app. Prepare Windows and updater signing                  | Reject changed files, version mismatches and missing tickets. Test retries. Verify provenance and signatures before installation                      |
| 08 Connections  | GPT-6.2 Sol · high    | Connection failures, usage, quota, cost and retry                                                                                                                 | Missing measurements remain unknown. Never change providers silently. Keep credentials and prompts out of diagnostics                                 |
| 09 Integration  | GPT-6.3 Astra · high  | Review the changes together across migrations, settings, inbox, task entry points, types and authorization                                                        | Upgrade from 0.9.3 once, restore a snapshot and record desktop, browser, Rust and release rehearsal results                                           |

## Integration order

1. Establish the evaluation baseline in 06. Track 04 owns migration. Test new tables from 02, 04 and 05 together. Grants stay local.
2. Integrate 01, 03 and 08 in parallel. Exercise input, wake, offline use, provider changes, restart and late results. Never resubmit a billable request just because the app restarted.
3. Connect 02 and 05 through the main assistant or a task. Tool use cannot silently expand its scope. Documents and comments must link back to the task and result.
4. Repeat the evaluations and [manual platform checks](cases.md). Record real account and clean Windows results separately. Mark untested cases.
5. Rehearse 07 before following the [release instructions](releasing.md). Real signing, changes to GitHub access and publication require separate authorization.

## Dependencies for later work

- Continuous device sync needs device identities, end-to-end encryption, conflict handling and deletion propagation. Test manual transfer first. Never share a live SQLite file between devices.
- Two-way calendars require a provider, consent scopes, time zones and deletion semantics. Calendar file exchange can ship independently.
- Windows distribution requires a code signing identity. Unattended updates need a separately managed signing key and a rotation plan.
- Revisit mobile clients when desktop data and permission contracts are stable.
