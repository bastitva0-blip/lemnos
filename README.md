# lemnos

The signal fire for your coding agents.

Lemnos lives in the macOS menu bar or the Windows system tray and watches your Claude Code sessions. It shows which session needs you, what each one is doing, and what it costs so far.

> **Status: early development.** There is no release yet. The app builds and opens, but session tracking is still being written.

## What it will do

- Discover Claude Code sessions on your machine and follow them live.
- Show each session's project, model, status (waiting, running, idle, done, error), last action, context used and cost.
- Let you approve or deny a blocked tool call from the tray, using Claude Code's hooks. If Lemnos is not running, Claude Code falls back to its normal terminal prompt.
- Track spend against a daily cap. Subscription users see an "API equivalent" figure, never a bill.
- Notify you when a session needs approval, fails or finishes.

## Privacy

Lemnos runs entirely on your machine. It only reads Claude Code's local session files. It sends no telemetry and has no account. The only network call is the optional phone notification you configure yourself.

## Platforms

Windows 10 or later, macOS 14 or later.

## Build from source

Prerequisites: Node.js LTS, Rust (stable), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS. On Windows this means the Microsoft C++ Build Tools with the MSVC Rust toolchain.

```sh
npm install
npm run tauri dev
```

Checks:

```sh
npm run check
cargo test --manifest-path src-tauri/Cargo.toml
```

## Known issues

- Windows: the tray icon follows the app theme, not the taskbar setting. If Windows uses a light app theme with a dark taskbar (or the reverse), the icon can be hard to see.

## License

[MIT](LICENSE)
