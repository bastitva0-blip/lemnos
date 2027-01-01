<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Lemnos icon">
</p>

<h1 align="center">Lemnos</h1>

<p align="center">
  <b>The signal fire for your coding agents.</b><br>
  One tray app that shows which agent session needs you, lets you answer its permission requests, and tracks what the work costs.
</p>

<p align="center">
  <a href="https://github.com/bastitva0-blip/lemnos/actions/workflows/ci.yml"><img src="https://github.com/bastitva0-blip/lemnos/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/bastitva0-blip/lemnos/releases"><img src="https://img.shields.io/github/v/tag/bastitva0-blip/lemnos?sort=semver&label=version" alt="Latest version"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-lightgrey" alt="Windows and macOS">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/bastitva0-blip/lemnos" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#how-approvals-work">How approvals work</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

![Sessions, sorted by what needs you](screenshots/sessions-dark.png)

> **Status:** v1.0. Builds are not code-signed yet; see [Install](#install). The macOS build has not yet been tested on a real Mac.

## Why

Running several agents at once means several terminals, each of which may be quietly waiting for a yes. Lemnos lives in the Windows system tray or the macOS menu bar, puts every session in one list sorted by what needs you, lets you answer permission requests without hunting for the right terminal, and keeps a running total of what the work would cost at API prices.

## Highlights

- **One list, sorted by attention.** Waiting first, then errors, running, idle and done, with project, model, last action, context used and cost for each session.
- **Approve from the tray.** A blocked tool call shows up with a risk label (LOW, MED or HIGH) and the reason for it. Answer it with a click or a keystroke. If Lemnos is closed or nobody answers in time, the agent asks in its own terminal as usual.
- **Never approves on its own.** Only patterns you saved yourself are allowed automatically, and they never cover high-risk or chained commands. Every decision records who or what made it.
- **Costs you can read.** Today, this week and this month, by project, by model and per day. Subscription users see an "API equivalent", never a bill.
- **Budgets.** Daily and per-session caps with a warning, and an optional auto-deny when a cap is reached (off by default).
- **Alerts.** Desktop notifications that open the session when clicked, and optional phone alerts through ntfy, with pause and quiet hours.
- **History.** Every session Lemnos has seen, searchable, kept even after the agent deletes its old logs.
- **Local and light.** No account, no telemetry, about 2 MB to download.

![A waiting approval with its risk label](screenshots/approval.png)

| Costs | History |
|---|---|
| ![Costs by project, model and day](screenshots/costs-light.png) | ![Searchable history of past sessions](screenshots/history-dark.png) |

## Agents

| Agent | Sessions and costs | Approvals |
|---|---|---|
| Claude Code | Yes | Yes, through its `PermissionRequest` hook |
| Codex | Planned (v1.1) | — |
| OpenCode | Planned (v1.1) | — |
| Antigravity | Planned (v1.2), if its local data can be read without hacks | — |

Each agent is added only once its local session data has been checked and can be read reliably.

## Install

Download the latest build from [Releases](https://github.com/bastitva0-blip/lemnos/releases):

| OS | File |
|---|---|
| Windows 10 or later (x64) | `Lemnos_<version>_x64-setup.exe` or `Lemnos_<version>_x64_en-US.msi` |
| macOS 14 or later (Apple silicon and Intel) | `Lemnos_<version>_universal.dmg` |

winget and Homebrew packages will follow.

The builds are not code-signed yet, so your OS warns the first time:

- **Windows:** SmartScreen says "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **macOS:** open the app once with right-click (or Control-click) → **Open** → **Open**. On recent macOS versions you may need **System Settings → Privacy & Security → Open Anyway** instead.

## Quick start

1. Start Lemnos. Its icon appears in the system tray (Windows; check the `^` overflow) or the menu bar (macOS), and three short welcome steps follow: the sessions it found, the optional approvals hook, and how you pay for Claude Code.
2. Click the icon (or press **Ctrl+Alt+L** / **⌥⌘L**) for the popover: sessions that need you are on top.
3. To answer permission requests in Lemnos, install the hook: **Settings → Approvals → Preview install**, check the change, then **Install hook**. Restart running Claude Code sessions so they pick it up.
4. Optional: set a daily cap in **Settings → Budget**, and phone alerts in **Settings → Phone alerts**.

### Keyboard shortcuts

| Action | Windows | macOS |
|---|---|---|
| Show or hide the popover (anywhere) | Ctrl+Alt+L | ⌥⌘L |
| Approve the request on screen (not for HIGH risk) | Ctrl+Enter | ⌘↩ |
| Open the main window from the popover | Ctrl+0 | ⌘0 |
| Close the popover, or go back from a session | Esc | ⎋ |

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

## Requirements

Windows 10 or later, macOS 14 or later.

**Resource use**, measured on Windows 11 with 20 sessions: about 119 MB of memory while Lemnos sits in the tray (155 MB with the window open) and close to 0 % CPU. Most of that memory is Microsoft's WebView2, which draws the window; Lemnos's own process uses about 9 MB. The download is about 2 MB and the app about 6 MB.

## FAQ

**Does Lemnos send my code anywhere?** No. It reads your agents' log files locally. The only network call is the phone alert you can turn on, and it carries no file contents.

**Are the costs my bill?** No. They are worked out from token counts at API list prices. With a subscription they show what the same usage would cost on the API. Models without a known price are left out, and the Costs screen names them.

**What if Lemnos crashes while a request is waiting?** Claude Code asks in its terminal. Lemnos never answers for you after it's gone.

**Can "Always allow" approve something dangerous?** Patterns only cover a single shell command that isn't high risk. Chained commands (`a; b`, `a && b`, `a || b`, `a | b`) and high-risk commands always wait for you, even if a pattern matches.

**Can I send instructions to a session from Lemnos?** Not yet. Lemnos shows what each session is doing and answers permission requests; you still type instructions in the agent's own terminal. Sending a message to a session is planned for v2.0, through each agent's official resume interface, with a preview and an explicit Send, never automatic.

**Can I approve from my phone?** Not in v1. Phone alerts tell you something needs you; you answer on the computer.

**Why does History not show sessions from before I installed Lemnos?** History is Lemnos's own index, filled from the sessions it reads. The first scan covers the current month and the last seven days.

## Contributing

Bug reports, agent data samples and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, checks and what fits the project, and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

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
