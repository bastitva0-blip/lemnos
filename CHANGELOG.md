# Changelog

## 1.0.0 (2027-01-01)

First release. Claude Code on Windows 10+ and macOS 14+. Tested end to end on Windows; the macOS build is built and checked in CI but not yet tested on a real Mac.

- **Sessions:** every Claude Code session on the machine in one live list, sorted by what needs you, with project, model, status, last action, context and cost. A detail view shows each turn.
- **Approvals:** answer permission requests from the tray or the window, with a risk label for each command. Requests fall back to Claude Code's own terminal prompt when Lemnos is closed or nobody answers in time. "Always allow" patterns never cover high-risk or chained commands. Every decision records who or what made it.
- **Hook setup:** preview the exact change to Claude Code's settings before it is written, with a backup; removal takes out only the Lemnos entry.
- **Costs:** today, this week and this month, by project, by model and per day, at API list prices ("API equivalent" for subscriptions).
- **Budgets:** daily and per-session caps, a warning threshold, and optional auto-deny at the cap (off by default).
- **Alerts:** desktop notifications that open the session when clicked, optional phone alerts through ntfy, pause and quiet hours.
- **History:** a searchable list of every session Lemnos has seen, kept after Claude Code deletes old logs.
- **Settings:** wait time, theme, start at login, saved patterns and request history.
- **Privacy:** local only, no telemetry; the only network call is the optional ntfy alert.

Known limits: builds are not code-signed yet; on Windows a notification clicked in the Action Center may only bring Lemnos forward.
