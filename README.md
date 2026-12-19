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
  - **ACP agents:** Claude Code, Codex and Gemini CLI run inside a session through the Agent Client Protocol, so an existing Claude or ChatGPT subscription works without an API key.
- **SSH:** saved hosts and groups, keys, jump hosts, ssh-agent, and local, remote and SOCKS5 port forwarding.
- **SFTP:** a two-pane file manager: copy, cut, paste, move, duplicate, delete and upload or download whole folders, by menu, keyboard or drag and drop, with permissions, filtering and back/forward. Text files open in a built-in editor with line numbers, change markers, find and replace, and a red/green review of the changes before saving.
- **Threads:** every session is saved with its conversation and can be resumed.
- **Secrets:** passwords and API keys go in the operating system's credential store, and SSH private keys are encrypted on disk.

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

### Windows installer (MSI)

Download `termai-<version>-windows-x86_64.msi` (or `-aarch64.msi` for Arm PCs) from the [releases page](https://github.com/stocky789/termai/releases) and run it. Each file has a `.sha256` checksum next to it. The installer is not code-signed, so SmartScreen may ask you to confirm with **More info › Run anyway**. A portable `.zip` is published too.

The installer asks whether to install **just for you** (into `%LOCALAPPDATA%\Programs\TermAI`, no administrator rights) or **for everyone** (into Program Files, needs administrator rights), and which extras you want. New versions upgrade in place and keep your choices; a running TermAI is closed and reopened. Change the extras later with **Settings › Apps › Installed apps › TermAI › Modify**. To also delete your settings, saved hosts and stored passwords when uninstalling, choose **Modify › Remove** and tick the box, or uninstall with `PURGEDATA=1`.

For silent or managed installs, pass properties to `msiexec`, for example:

```
msiexec /i termai-1.2.0-windows-x86_64.msi /qn ALLUSERS=1 DESKTOPSHORTCUT=1 DISABLE_AI=1
msiexec /x termai-1.2.0-windows-x86_64.msi /qn PURGEDATA=1
```

| Property | Default | Effect |
| --- | --- | --- |
| `ALLUSERS` | per user | `1` installs for everyone (needs administrator rights). Without it TermAI installs for the current user only. |
| `INSTALLDIR` | see above | The installation folder. |
| `DESKTOPSHORTCUT` | `0` | `1` adds a desktop shortcut. The Start menu shortcut is always created. |
| `ADDTOPATH` | `1` | Adds the TermAI folder to `PATH` (the system `PATH` for everyone installs, the user's otherwise). |
| `CONTEXTMENU` | `1` | Adds **Open TermAI here** to the right-click menu of folders and folder backgrounds. |
| `SSHPROTOCOL` | `1` | Opens `ssh://[user@]host[:port]` links in TermAI, using a saved host when one matches. |
| `DEFAULT_TERMINAL` | `0` | Makes TermAI the default terminal app, so console programs open in it (Windows 11 with Windows Terminal installed). Undone on uninstall. |
| `SOFTWARE_RENDERING` | `0` | x64 only. Installs Mesa's llvmpipe OpenGL next to TermAI, for virtual machines and remote desktops without a working OpenGL driver. |
| `ENABLE_SSH_AGENT` | `0` | Everyone installs only. Sets the Windows OpenSSH Authentication Agent service to start automatically and starts it, if it is installed. |
| `DISABLE_AI` | `0` | Everyone installs only. `1` turns TermAI's AI features off for all users (policy `DisableAI`). |
| `AI_ENDPOINT` | | Everyone installs only. Fixes the OpenAI-compatible base URL for all users (policy `AIEndpoint`). |
| `AI_MODEL` | | Everyone installs only. Fixes the AI model for all users (policy `AIModel`). |
| `PURGEDATA` | `0` | On uninstall, `1` also deletes the uninstalling user's settings, saved hosts and stored passwords. Upgrades never do this. |

Options are `1` for on and `0` for off. On upgrades, the extras keep their current state unless passed again, and the AI policies are kept. The policies are written to `HKLM\Software\Policies\TermAI`, so they can also be set by Group Policy or Intune: `DisableAI` (DWORD), `AIEndpoint` and `AIModel` (strings), under `HKLM` or `HKCU`.

To build the MSI yourself, install the [.NET SDK](https://dotnet.microsoft.com/download) and [7-Zip](https://www.7-zip.org), build TermAI, then run `packaging/windows/build-msi.ps1` (see the script for its options).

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
