# UMI

**English** · [简体中文](README.zh-CN.md) · [Screenshots](docs/preview.md)

UMI is a personal assistant for macOS and Windows. Tell it what you need to follow up on, then open the task a week later to see what you agreed to, what changed and what still needs your attention.

![UMI showing two tasks that need a decision](docs/images/en-home.png)

## From a message to a task

> We're testing the Windows installer this week. Track the feedback and remind me tomorrow at 3 pm to check in.

With a model connected, UMI can create a task and a reminder from that message. Open the task from the reply or find it on the board. The original message stays one click away.

As feedback comes in, add it to the task as comments. When you're ready to share the results, type “Draft a short summary of the install problems” and click the clock beside the comment box. Run it now or choose a time. UMI posts the draft on the task and saves a copy in **Library**. Keep the app open for scheduled work.

## Try it

Choose **View demo** to explore a sample project without an account or API key. Leave the demo to start with an empty board. You can write notes, manage tasks and set reminders offline.

For AI replies, choose a model in **Settings → Connections**. UMI works with Ollama, OpenAI-compatible APIs, Codex CLI, Claude Code and CodeBuddy CLI. [How to connect a model](docs/providers.md)

Your records live on this computer. A connected model may receive relevant messages, task details and saved preferences. You can review or disable learning in **Settings → Memory**. [Data storage and backups](docs/guide.md#data-and-privacy)

## Run from source

Install Node.js 24, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. On macOS you'll need Xcode Command Line Tools. On Windows use the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK and WebView2.

```sh
git clone https://github.com/eomis/umi.git
cd umi
npm ci
npm run desktop
```

The interface supports English and Simplified Chinese. Some assistant rules and messages still use Chinese.

[User guide](docs/guide.md) · [Contributing and tests](CONTRIBUTING.md) · [Architecture](docs/architecture.md) · [Security](SECURITY.md) · [MIT license](LICENSE) · [Third-party notices](src-tauri/PI-NOTICES.txt)
