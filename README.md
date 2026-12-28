# UMI

English · [简体中文](README.zh-CN.md)

UMI is an open-source desktop assistant for macOS and Windows. It keeps a conversation, the tasks that come out of it, and the work done on each task together on your computer.

The app uses Vue and TypeScript for the interface and Tauri, Rust and SQLite for the desktop backend. You can run it without an account. To use the assistant, [connect a model or a local CLI](docs/providers.md). The provider receives the context UMI sends with each request.

[Download UMI](https://github.com/eomis/umi/releases/latest) · [User guide](docs/guide.md)

## Run from source

Install Node.js 24 and [Rust stable](https://rustup.rs/). Follow the [Tauri setup guide](https://v2.tauri.app/start/prerequisites/) for your platform.

- **macOS** — Install Xcode Command Line Tools with `xcode-select --install`.
- **Windows** — Install Visual Studio Build Tools with Desktop development with C++, the Windows SDK and WebView2. Use the MSVC Rust toolchain.

```sh
git clone https://github.com/eomis/umi.git
cd umi
npm ci
npm run desktop
```

The first run compiles the Rust dependencies. Keep the terminal open while you work. Changes to the Vue interface reload in the desktop window.

## Development

Run `npm run dev` for the [component gallery](http://127.0.0.1:1420/ui) without the desktop backend. Stop the dev server before switching modes or running browser tests. They share port 1420.

| Command                  | What it does                                                        |
| ------------------------ | ------------------------------------------------------------------- |
| `npm run check:quick`    | Check formatting, lint, types and unit tests                        |
| `npm run verify`         | Run the full suite, including browser, Rust and native window tests |
| `npm run bundle -- --ci` | Build a local package in `src-tauri/target/release/bundle/`         |

Before the first full test run, install Chromium with `npx playwright install chromium` and Rust tools with `rustup component add rustfmt clippy`.

[Contributing](CONTRIBUTING.md) · [Architecture](docs/architecture.md) · [Releases](docs/releasing.md) · [Security](SECURITY.md)

## License

[MIT](LICENSE) · [Third-party notices](src-tauri/PI-NOTICES.txt)
