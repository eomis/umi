# Contributing to UMI

**English** · [简体中文](CONTRIBUTING.zh-CN.md)

Follow the [setup instructions](README.md#run-from-source). Start with a user action, an observable outcome and the data that should survive a failure. Extend the [acceptance cases](docs/cases.md) and add a regression test. Explain platform coverage and untested paths in your pull request.

## Implementation

- Keep domain rules in `src/domain.ts` or adjacent modules. Use `src/native.ts` for desktop calls and register commands in `src-tauri/src/lib.rs`. Keep SQL, executable arguments and endpoint validation in Rust.
- Append numbered migrations. Test upgrade and rollback with old data. Refuse unknown newer schemas. Check revisions in the write transaction and preserve drafts on conflict. Require durable evidence for successful actions.
- Never construct shell scripts from input or auto-enable a discovered executable. Describe the data sent to each provider, timeout behavior and recovery. Keep secrets, personal content and raw stderr out of errors and fixtures.
- Keep identifiers and comments in English. Add every UI key to [English](src/i18n/en.json) and [Simplified Chinese](src/i18n/zh-CN.json), then use `tr()`. Localize persisted enum values only for display. Preserve original input, quotes and language-specific test cases. Update both language editions of affected guides.

## Desktop UI

Use [tokens](src/ui/tokens.css), [desktop form styles](src/ui/desktop.css), Button, Dialog, StatusMark and UmiMark. Add default, disabled, keyboard and long-label states to the [gallery](src/ui/Gallery.vue). Check 1280 × 820 and 940 × 630. Give every icon an accessible name. Describe state in text. Restore focus on close and dismiss only the current layer on Escape. Respect composition input. Enter sends a chat message, Shift+Enter inserts a newline and Cmd/Ctrl+Enter posts a task comment.

## Verification

Run `npm run format` and `cargo fmt --manifest-path src-tauri/Cargo.toml`, then follow the [verification sequence](README.md#verify-and-build). Keep the lockfiles. Use synthetic data. In a POSIX shell, `UMI_SHOTS=1 npm run test:ui` writes preview images to `.tools`. Review images before copying them into `docs/images`. Exclude logs, local profiles and credentials.
