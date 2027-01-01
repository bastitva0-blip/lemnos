# lemnos

The signal fire for your coding agents.

Lemnos is one place for all your coding agents. It lives in the macOS menu bar or the Windows system tray, watches your agent sessions, and shows which one needs you, what each is doing, and what it costs so far.

![Sessions, sorted by what needs you](screenshots/sessions-dark.png)

> **Status:** v1.0. Builds are not code-signed yet; see [Install](#install). The macOS build has not yet been tested on a real Mac.

## Why

Running several agents at once means several terminals, each of which may be quietly waiting for a yes. Lemnos puts every session in one list sorted by what needs you, lets you answer permission requests from the tray, and keeps a running total of what the work would cost at API prices.

## What it does

- **Sessions:** finds your agents' sessions on your machine and follows them live: project, model, status (waiting, running, idle, done, error), last action, context used and cost.
- **Approvals:** answer a blocked tool call from the tray or the window, with a risk label for each command. If Lemnos is closed or nobody answers in time, the agent asks in its own terminal as usual. Lemnos never approves anything you didn't approve, apart from patterns you saved yourself, and those never cover high-risk or chained commands.
- **Costs:** today, this week and this month, by project, by model and per day. Subscription users see an "API equivalent", never a bill.
- **Budgets:** daily and per-session caps with a warning, and an optional auto-deny when a cap is reached (off by default).
- **Alerts:** desktop notifications, and optional phone alerts through ntfy.
- **History:** every session Lemnos has seen, searchable, kept even after the agent deletes its old logs.

![A waiting approval with its risk label](screenshots/approval.png)

| Costs | History |
|---|---|
| ![Costs by project, model and day](screenshots/costs-light.png) | ![Searchable history of past sessions](screenshots/history-dark.png) |

## Agents

- **Supported in v1:** Claude Code.
- **Planned:** Codex, OpenCode and Antigravity. Each is added once its local session data has been checked and can be read reliably.

## Install

Download the latest build from [Releases](https://github.com/bastitva0-blip/lemnos/releases): `.msi` or `-setup.exe` for Windows, `.dmg` for macOS (one universal build for Apple silicon and Intel). winget and Homebrew packages will follow the first release.

The v1 builds are not code-signed yet, so your OS warns the first time:

- **Windows:** SmartScreen says "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **macOS:** open the app once with right-click (or Control-click) → **Open** → **Open**. On recent macOS versions you may need **System Settings → Privacy & Security → Open Anyway** instead.

On first start Lemnos shows three short steps: the sessions it found, the optional approvals hook, and how you pay for Claude Code.

## How approvals work

Claude Code can call a program before it asks you for permission (a `PermissionRequest` hook). Lemnos installs a small one, `lemnos-hook`, that passes the request to the running app over a local connection on 127.0.0.1, protected by a token only the app and the hook can read.

- **Installing:** Settings → Approvals → **Preview install** shows the exact change to `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR/settings.json`) before anything is written. The current file is backed up next to it as `settings.json.lemnos-backup-<date>-<time>`, and your other settings and hooks are kept.
- **While it runs:** a request waits in Lemnos for the time you set (30 s by default, 10 to 300 s). If you answer, Claude Code gets your answer. If you don't, or Lemnos isn't running, the hook steps aside and Claude Code asks in its terminal as if Lemnos weren't there.
- **Uninstalling the hook:** Settings → Approvals → **Preview removal**, then apply. Only the Lemnos entry is removed. You can also restore the backup file by hand.
- **Uninstalling Lemnos:** remove the hook first, then uninstall the app as usual. Lemnos's own files are in `%APPDATA%\dev.lemnos.app` and `%LOCALAPPDATA%\lemnos` on Windows, and `~/Library/Application Support/dev.lemnos.app` and `~/Library/Application Support/lemnos` on macOS: settings, saved patterns, request history and the session index. Delete those folders to remove everything.

## Privacy

Lemnos runs entirely on your machine. It only reads your agents' local session files. It sends no telemetry and has no account.

The only network call is the optional phone alert through [ntfy](https://ntfy.sh). It is off until you turn it on in Settings, and goes only to the server you choose (ntfy.sh by default), using the system's own `curl`. Anyone who knows your topic can read those alerts, so Lemnos starts with a long random one. Alerts carry the action and a shortened command, never file contents, with likely secrets hidden. The app window itself makes no network requests: its content security policy allows no outside hosts. On Windows the window is drawn by Microsoft's WebView2, which is part of Windows and may contact Microsoft for its own services; Lemnos turns off the background networking it can (updates, reporting, hint lists), but a connection to Microsoft from WebView2 can still appear in a network monitor. Lemnos sends nothing through it.

## Alerts

Lemnos shows a desktop notification for each new permission request, an error, a finished turn and a budget threshold, unless alerts are paused or it is within your quiet hours. Clicking a notification opens that session, with its waiting approval. On Windows this works while the notification is on screen and only in the installed app (not a development build); a notification clicked later in the Action Center may only bring Lemnos forward. Notifications have no Approve or Deny buttons; you decide in Lemnos.

## Platforms

Windows 10 or later, macOS 14 or later.

**Resource use**, measured on Windows 11 with 20 sessions: about 119 MB of memory while Lemnos sits in the tray (155 MB with the window open) and close to 0 % CPU. Most of that memory is Microsoft's WebView2, which draws the window; Lemnos's own process uses about 9 MB. The download is about 2 MB and the app about 6 MB.

## FAQ

**Does Lemnos send my code anywhere?** No. It reads your agents' log files locally. The only network call is the phone alert you can turn on, and it carries no file contents.

**Are the costs my bill?** No. They are worked out from token counts at API list prices. With a subscription they show what the same usage would cost on the API. Models without a known price are left out, and the Costs screen names them.

**What if Lemnos crashes while a request is waiting?** Claude Code asks in its terminal. Lemnos never answers for you after it's gone.

**Can "Always allow" approve something dangerous?** Patterns only cover a single shell command that isn't high risk. Chained commands (`a; b`, `a && b`, `a || b`, `a | b`) and high-risk commands always wait for you, even if a pattern matches.

**Can I approve from my phone?** Not in v1. Phone alerts tell you something needs you; you answer on the computer.

**Why does History not show sessions from before I installed Lemnos?** History is Lemnos's own index, filled from the sessions it reads. The first scan covers the current month and the last seven days.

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
