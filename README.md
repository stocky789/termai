# TermAI

A fast, native terminal and SSH client with AI built in. Written in Rust, free and open source.

Use the AI when you want it: ask a question, have it explain a failed command, or hand an agent a goal and approve each step. Switch it off and TermAI is a plain terminal.

![An AI agent diagnosing a failed nginx restart over SSH, waiting for approval to run a fix](docs/screenshots/ai-session.png)

## Why TermAI

- **AI in the terminal itself.** The AI sees the session it is helping with and runs its commands there, on the local machine or over SSH.
- **Free, with no account.** Bring your own API key or a local model (ACP via claude, antigravity and chatgpt available). There is no sign-up and no subscription.
- **Fast.** A native Rust app, with no Electron and no web view.
- **AI is optional.** Shell mode is a terminal with no AI in it.

## Features

- **Terminal:** local shells and SSH sessions, shown as a classic terminal or as command blocks.
- **AI:** chat, command suggestions, explanations of failed commands, and an agent that works step by step and asks before it changes anything.
- **Models:** three ways to connect one.
  - **API key:** any OpenAI-compatible service (OpenAI, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI).
  - **Local:** Ollama or LM Studio, with no key at all.
  - **ACP agents:** Claude Code, Codex and Antigravity run inside a session through the Agent Client Protocol, so an existing Claude, ChatGPT or Google subscription works without an API key.
- **SSH:** saved hosts and groups, keys, jump hosts, ssh-agent, and local, remote and SOCKS5 port forwarding.
- **SFTP:** a two-pane file manager: copy, cut, paste, move, duplicate, delete and upload or download whole folders, by menu, keyboard or drag and drop, with permissions, filtering and back/forward. Text files open in a built-in editor with line numbers, change markers, find and replace, and a red/green review of the changes before saving.
- **Threads:** every session is saved with its conversation and can be resumed.
- **Secrets:** passwords and API keys go in the operating system's credential store, and SSH private keys are encrypted on disk.

## Agent history and recovery

Open **History > Agent activity** to search tool calls and approvals across saved threads. Select **View thread** for the conversation and output. Clearing thread history removes these activity entries.

**History > Backups** keeps the latest 100 file backups across hosts, encrypted locally with the vault key in the system keychain. Clearing threads leaves backups in place. Keep access to that key to recover files.

- TermAI backs up existing files before its local or SSH file tools edit or overwrite them, including ACP `fs/write_text_file` requests. If it cannot read or back up the original, it cancels the write. File recovery supports files up to 10 MiB.
- Click **Restore** to return to the contents immediately before a change. For SSH files, connect to the same account and server first. If the contents have changed again, TermAI stops. Undo multiple edits newest first. A restore creates its own backup.
- If a write fails, Restore checks the partial file against the bytes TermAI could read back. If the connection dropped before verification, Restore also accepts an exact prefix of the planned contents, including an empty file. Avoid simultaneous in-place edits during restore, especially over SSH.
- Recovery covers file contents only. New files, shell commands, cross-host copies and changes made by independent tools are outside its scope.

## Screenshots

| Hosts | SFTP |
| --- | --- |
| ![Saved hosts in groups](docs/screenshots/hosts.png) | ![Two-pane SFTP browser with a transfer in progress](docs/screenshots/sftp.png) |

| Threads | Model settings |
| --- | --- |
| ![Saved threads that can be resumed](docs/screenshots/history.png) | ![AI provider and model settings](docs/screenshots/settings.png) |

## Install

**Windows** (PowerShell, no administrator rights needed):

```
irm https://raw.githubusercontent.com/stocky789/termai/main/packaging/install.ps1 | iex
```

**Linux** (picks the .deb, .rpm or Arch package for your system, or installs into `~/.local`):

```
curl -fsSL https://raw.githubusercontent.com/stocky789/termai/main/packaging/install.sh | sh
```

Add `-s -- --user` (install into `~/.local` without root), `--appimage`, `--deb`, `--rpm` or `--arch` after `sh` to choose. Every file is also on the [releases page](https://github.com/stocky789/termai/releases/latest).

TermAI updates itself: when a new version is out, a button in the title bar installs it and restarts. Updates are signed, and TermAI checks each download before installing it. You can turn this off in Settings › Updates.

## Build

TermAI needs [Rust](https://rustup.rs); the pinned toolchain installs itself on the first build.

```
cargo build --release
```

The binary is `target/release/termai` (`termai.exe` on Windows).

On Debian or Ubuntu, install the build dependencies first:

```
sudo apt install build-essential pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

## Contributing

Open pull requests against the `dev` branch, and add a line for any user-facing change under `[Unreleased]` in [CHANGELOG.md](CHANGELOG.md).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
