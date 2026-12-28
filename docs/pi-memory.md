# Pi runtime and personal memory

**English** · [简体中文](pi-memory.zh-CN.md)

A question about scheduling a Wednesday review needs both the current calendar and a relevant preference. umi selects that context locally before starting the model loop.

## What ships

[Pi Agent Core](https://github.com/earendil-works/pi/tree/v1.12.0/packages/agent), Pi AI and Pi Schema are pinned together at 1.12.0. Agent Core runs the loop. Pi AI supplies messages, tools, argument validation and events. Schema defines parameters. [The build script](../runtime/build.mjs) bundles the worker with esbuild. Rust embeds it and starts the same executable in `--umi-pi-worker` mode under rquickjs before opening a window or acquiring the database lock.

The worker receives JSON and has no direct filesystem, network or credential interface. Rust handles provider transport and validates events and decisions. The main model can use one bounded `read_task` lookup. Delegates cannot use it. An attempt has at most two model calls in total. The adapter converts structured results to events. There is no general shell tool or token-by-token UI stream.

## Memory boundaries

Preferences and collaboration conventions are separate. Always-on entries are capped at three. Up to five relevant entries share a 1,500-character retrieval budget. Paused entries leave the index. The main conversation may propose a change. Comments and delegates cannot write personal memory.

Automatic correction needs a clear correction signal and a unique matching eligible record. Manual, pinned, ambiguous or paused entries stay protected. Corrections preserve identity while replacing the source and retiring affected turns from recent context. The original conversation remains available. Only the user can delete an entry in Settings.

See [Hermes](hermes.md) for the transaction experiment and [Honcho](honcho.md) for repeated observations. Test retrieval after edits, category changes, pause and deletion before widening access.
