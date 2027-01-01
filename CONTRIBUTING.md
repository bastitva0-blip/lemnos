# Contributing to Lemnos

Thanks for helping. Bug reports, agent data samples and pull requests are all welcome. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting bugs

Open an issue with the **Bug report** form. The most useful reports have the Lemnos version, the OS, the agent and its version, what you did, what you expected and what happened.

Session logs can contain code, paths and secrets. Shorten and redact anything you paste.

For a security problem, follow [SECURITY.md](SECURITY.md) instead.

## Suggesting features

Open an issue with the **Feature request** form and describe the problem first, then the change you have in mind. Lemnos stays small on purpose, so some good ideas won't fit:

- **Local only.** No accounts, telemetry or cloud service. The optional ntfy alert is the one network call, and new ones need a very strong reason.
- **Never act for the user.** Lemnos answers a permission request only with the user's decision or a pattern the user saved. It never types into a terminal.
- **Agents are added only when their data can be read reliably.** Support for a new agent starts with samples of its local session files and a description of their format, from the agent's own documentation where possible.

## Development setup

You need Node.js LTS, Rust (stable) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS. On Windows that means the Microsoft C++ Build Tools and the MSVC Rust toolchain.

```sh
npm install
npm run tauri dev
```

The app is a Tauri 2 shell with a Rust core (`src-tauri/`) and a React and TypeScript interface (`src/`). The Rust core reads session logs, runs the local hook server and keeps all state; the interface only displays it. `lemnos-hook` (`src-tauri/src/bin/`) is the small program Claude Code runs for each permission request.

To work on the interface without real sessions, run `npm run dev` and open the page in a browser: it uses built-in sample data.

## Before you open a pull request

Run the same checks CI runs:

```sh
npm run check
npm run format:check
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Then:

- Keep a pull request to one change, and say what you tested, on which OS.
- Add a test for new logic, especially anything that parses agent data, decides an approval or writes a settings file.
- Anything that writes outside Lemnos's own folders (such as the agent's settings) must show the change first, back up the file, and keep everything else in it.
- Interface text is short, plain and specific. Use the words already on screen for the same thing.
- Use [Conventional Commits](https://www.conventionalcommits.org/) for commit messages, such as `fix(hook): ...` or `feat(ui): ...`.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
