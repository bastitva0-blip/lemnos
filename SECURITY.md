# Security policy

Lemnos sits between your coding agent and its permission prompts, so security problems matter more here than in most small apps. Thank you for reporting them privately.

## Reporting a vulnerability

Open a private report through this repository's **Security** tab → **Report a vulnerability**. It is visible only to the maintainers. Please do not open a public issue for a security problem.

Include what you can:

- the Lemnos version (Windows: Settings → Apps; macOS: Finder → Lemnos → Get Info) and your OS version;
- what an attacker can do, and what they need first (local access, another user account, a malicious project, a crafted session log);
- steps or a proof of concept.

You will get a first reply within 7 days. Fixes for confirmed problems ship as a new release, and the report is credited in the changelog unless you ask otherwise.

## Supported versions

Only the latest release gets security fixes.

## What is in scope

Examples of what we want to hear about:

- anything that lets a request be approved without the user: through the local hook connection on 127.0.0.1, its token, saved patterns, or the budget and timeout logic;
- a way for another local user or process to read or replace Lemnos's runtime file or token;
- changes to `~/.claude/settings.json` beyond the Lemnos hook entry, or a backup that loses the user's settings;
- session log content that runs code, opens links or reaches the network through the app window;
- a phone alert that carries file contents or secrets.

## Design notes

- The hook never approves on its own. When the app is closed, slow or unreachable, it steps aside and the agent asks in its own terminal.
- The local server listens on 127.0.0.1 only and requires a random token stored in the user's own app data folder.
- The app window's content security policy allows no outside hosts. The only network call is the optional ntfy alert, sent over HTTPS with the system `curl`.
- Builds are not code-signed yet. Download them only from this repository's Releases page.
