# Personal assistant evaluation

English · [简体中文](evaluation.zh-CN.md) · [Acceptance cases](cases.md)

Run from the repository root after installing dependencies. No service, keys, application database or fixed port is required.

## Offline checks

Run `npm run eval`. A failed check exits nonzero. The first JSON line tests the scorer with synthetic decisions for 96 scenarios in [scenarios.mjs](../tests/eval/scenarios.mjs). It checks missing answers, duplicate IDs, incorrect targets, unwanted memory and mutated expectations. There are zero model calls. The second line reports 48 checks against production modules loaded with Vite in middleware mode. Each group has 12 cases covering search by origin and fields, reminder suppression, worker mentions and recovery after cancellation. These use in-memory fixtures. For transactional coverage run `cargo test --offline --manifest-path src-tauri/Cargo.toml`, including reopening_preserves_task_comment_and_origin and stale_or_duplicate_answer_rejected.

## Optional model replay

1. Run `npm run --silent eval -- export > .tools/requests.jsonl` after creating .tools. Each line has an ID, the current Rust instruction, a synthetic input string and a decision template. Expected answers stay in the repository.
2. In an isolated local inference environment, pass system as the system message and input as the user message. Append the template to the system message as the required JSON shape with all fields required. Use a fresh session per row. Save one JSON object per line like `{"id":"falsePositive-1","decision":{...}}` with the complete returned object. Record the revision, model, seed, decoding settings and raw output locally. Use null for an invalid response. Never execute proposed actions.
3. Run `npm run --silent eval -- score answers.jsonl`. Inspect group counts and failed IDs with field names. Missing cases fail, duplicate or unknown IDs and malformed JSON stop the import. The groups cover unwanted writes, omissions, linking, corrections, authority, stale context, recovery and delegation. Alternatives separated by | are accepted. The scorer checks action, exact target, specified fields, required text fragments and unexpected structured edits. Review free text for false claims and omissions separately. A replay tests one proposed decision per case. It skips native schema generation, history selection, tool execution and persistence.

## Local benchmark

Run `npm run eval:bench` on an idle machine. The [fixture](../tests/eval/local.mjs) contains 1,000 tasks, 10,000 messages, 1,000 comments and 1,000 dates (916,828 JSON bytes). Each operation has 10 warm-ups and 100 timed iterations. The sample below uses macOS arm64 and Node v24.22.3. Times cover JS in memory. SQLite, IPC, rendering and inference require separate measurement.

| Operation                          | p50 ms | p95 ms |
| ---------------------------------- | -----: | -----: |
| Search for the last linked message |  0.837 |  1.273 |
| Select and sort 998 due entries    |  0.099 |  0.137 |
| Parse workspace JSON               |  1.778 |  2.091 |
| Serialize workspace JSON           |  1.879 |  2.409 |

## Desktop sign-off

Use a disposable profile with synthetic data and an offline fixture provider. Record build, OS, architecture, locale, scale, observed result and evidence for each cell. Mark pass, fail or blocked. Both columns start untested.

| Check                                                                                                             | macOS / WKWebView                 | Windows / WebView2               |
| ----------------------------------------------------------------------------------------------------------------- | --------------------------------- | -------------------------------- |
| Launch packaged build, switch through all four destinations by keyboard and verify focus on return                | ☐ Command shortcuts and VoiceOver | ☐ Control shortcuts and Narrator |
| Switch English and Chinese, resize, inspect long titles and scroll to the latest reply                            | ☐ Retina and narrow window        | ☐ 125% and 150% scaling          |
| Create two related tasks, attach one comment, search by origin and reopen after full quit                         | ☐ Command-Q then relaunch         | ☐ Exit then relaunch             |
| Stop a slow reply, retry and deliver the old result late. Verify one new result and the other task intact         | ☐                                 | ☐                                |
| Sleep across a reminder, resume and acknowledge. Check once after restart and verify completed tasks stay quiet   | ☐ Sleep and wake                  | ☐ Suspend and resume             |
| Disable the worker, mention it and check zero calls. Re-enable and mention twice in one comment, verify one draft | ☐                                 | ☐                                |
| Reopen a copy of an older synthetic workspace twice. Compare task count, links and drafts                         | ☐                                 | ☐                                |
