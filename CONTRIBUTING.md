# Contributing to umi

**English** · [简体中文](CONTRIBUTING.zh-CN.md)

## Send a change

Check the [desktop roadmap](docs/roadmap.md) for scope and acceptance criteria. Fork the repository, work on a branch in your fork, then open a pull request against `main`. Use `npm run verify` locally. You can build a test app with `npm run bundle -- --ci` without an Apple developer account or any release credentials.

Only maintainers sign and notarize [official releases](docs/releasing.md). Keep credentials out of patches, logs, test fixtures and pull requests. Do not run a contributor's branch with release credentials.

Follow the [setup instructions](README.md#run-from-source). Start with a user action, an observable outcome and the data that should survive a failure. Extend the [acceptance cases](docs/cases.md) and add a regression test. Explain platform coverage and untested paths in your pull request.

## Implementation

- Keep domain rules in `src/domain.ts` or adjacent modules. Use `src/native.ts` for desktop calls and register commands in `src-tauri/src/lib.rs`. Keep SQL, executable arguments and endpoint validation in Rust.
- Append numbered migrations. Test upgrade and rollback with old data. Refuse unknown newer schemas. Check revisions in the write transaction and preserve drafts on conflict. Require durable evidence for successful actions.
- Never construct shell scripts from input or auto-enable a discovered executable. Describe the data sent to each provider, timeout behavior and recovery. Keep secrets, personal content and raw stderr out of errors and fixtures.
- Keep identifiers and comments in English. Add every UI key to [English](src/i18n/en.json) and [Simplified Chinese](src/i18n/zh-CN.json), then use `tr()`. Localize persisted enum values only for display. Preserve original input, quotes and language-specific test cases. Update both language editions of affected guides.

## Desktop UI

Start with the [component guide](docs/ui.md) for reusable controls, Tailwind utilities, keyboard focus and interaction references.

Use [tokens](src/ui/tokens.css), [desktop form styles](src/ui/desktop.css), Button, Dialog, StatusMark and UmiMark. Add default, disabled, keyboard and long-label states to the [gallery](src/ui/Gallery.vue). Check 1280 × 820 and 940 × 630. Give every icon an accessible name. Describe state in text. Restore focus on close and dismiss only the current layer on Escape. Respect composition input. Enter sends a chat message, Shift+Enter inserts a newline and Cmd/Ctrl+Enter posts a task comment.

## Local checks

Use Node.js 24 (see `.node-version`), stable Rust with rustfmt and Clippy, and the system dependencies in the [README](README.md#run-from-source). Run `npm ci` after dependency changes. Stop the desktop dev server before Playwright uses port 1420. For the [component gallery](http://127.0.0.1:1420/ui) alone, run `npm run dev`.

| When                | Command                  | Coverage                                                            |
| ------------------- | ------------------------ | ------------------------------------------------------------------- |
| While editing       | `npm run check:quick`    | Prettier, ESLint, strict TypeScript, Vitest and documentation links |
| After a UI change   | `npm run check`          | Quick checks, production web build and Playwright                   |
| After a Rust change | `npm run native:check`   | rustfmt, Clippy with warnings denied, and locked Rust tests         |
| Before submitting   | `npm run verify`         | All of the above and a real desktop WebView smoke test              |
| Before distributing | `npm run bundle -- --ci` | Local platform bundle, without signing or notarization by default   |

Install the test browser once with `npx playwright install chromium`. Run `npm run lint:fix`, `npm run format` and `cargo fmt --manifest-path src-tauri/Cargo.toml` to apply automatic fixes. Inspect the diff before committing. Keep both lockfiles in sync. Use `UMI_SHOTS=1 npm run test:ui` in a POSIX shell to capture synthetic screenshots under `.tools`.

## CI and failure reports

[Desktop](.github/workflows/desktop.yml) runs on pushes to `main` and `integration/desktop-assistant`, pull requests and manual dispatches. Linux checks formatting, lint, types and unit tests independently of the macOS and Windows runners. Both desktop jobs build, test the UI, run native checks, open a temporary WebView and verify the output under `src-tauri/target/release/bundle`. A failure on one platform leaves the other running.

For a browser failure, download the failed job’s Playwright artifact within five days. Run `npx playwright show-trace path/to/trace.zip`. Reproduce a single case with `npm run test:ui -- recovery.spec.ts -g "日期和时间"`. Inspect related controls in the same frame. Prefer layout constraints over exact subpixel coordinates.

CI uses an Intel Mac by default because hosted Apple Silicon runners can run out of capacity. To test on Apple Silicon, use **Actions → Desktop → Run workflow** and select `macos-26` or `macos-15`. Before distributing a build, verify it on the intended architecture. Never enable paid live model tests in CI. Describe any untested paths in the pull request.

## Feature acceptance

Before implementing each feature, define user actions and pass criteria in [acceptance cases](docs/cases.md). Include failure recovery and a regression across affected modules. Capture UI changes at 940 × 630 and 1280 × 820 with synthetic data. Include error states, disabled actions, keyboard focus and long labels. Check English and Chinese for clipping. Follow the [design guide](docs/design.md).
