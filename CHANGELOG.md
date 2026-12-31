# Changelog

All notable changes to **TermAI** are recorded here in clear, non-technical language suitable for release notes.

This project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release tags use a `v` prefix (for example `v1.0.0`). Release sections use the same four buckets throughout: **Major Feature**, **Minor Feature**, **Bug Fixes**, and **Miscellaneous**.

> **How releases work:** The newest numbered heading below is the current version, and it must
> match the version in `Cargo.toml`. Every commit that reaches `main` is built and published as
> that version, tagged `vX.Y.Z`, with that section as the release notes. If the version is already
> released, its tag, files and notes are replaced with the new build. Entries under `[Unreleased]`
> never appear in release notes.

## [Unreleased]

> **Contributors:** Put every user-facing change here under the matching bucket (**Major
> Feature**, **Minor Feature**, **Bug Fixes**, or **Miscellaneous**). Do **not** create a
> `## [x.y.z]` heading and do **not** add to a numbered version. Pull requests go to `dev`.
>
> **Maintainer:** To cut a release, on `dev` move these entries under a new
> `## [x.y.z] - YYYY-MM-DD` heading, set the same version in `Cargo.toml`, run `cargo check` so
> `Cargo.lock` follows, and leave `[Unreleased]` empty. Then open a pull request from `dev` to
> `main`.

## [1.5.4] - 2026-12-31

### Major Feature

- **Coding agents can do what the built-in agent does**: Claude Code, Codex, Antigravity and other coding agents that accept TermAI's tools now show the secure password window when a command needs a password, such as `ssh` or `sudo`. It works on servers, in local terminals and for commands running in the background. What you type is never shown to the agent.

### Minor Feature

- **Antigravity is the Google agent**: it replaces Gemini CLI in the list of coding agents and uses your Google login. If you had Gemini CLI selected, TermAI switches to Antigravity. In an SSH session it works on the server only, never on your own computer.
- **Coding agents work in your local terminal**: they can run commands in the terminal you are looking at, so you see everything and can step in.
- **Coding agents can answer programs that ask questions**: they can reply to menus and yes/no prompts, and keep working inside an `ssh` login they opened.
- **Coding agents can ask you a question**: they can show the same question card as the built-in agent.
- **Check now for coding agents**: the **Check now** button also appears while a coding agent waits for a long command.
- **Inspect running commands**: expand a command in the AI panel to see exactly what’s running, even before it prints anything. This also works for commands sent from another thread.

### Bug Fixes

- **Codex in Full auto can use your SSH session**: Codex no longer refuses to run commands on the server when Permissions is set to Full auto.
- **Permissions apply from the first message**: a coding agent now uses your Permissions setting before it starts on your first message, not shortly after.
- **Agent commands preserve terminal history**: when an agent’s command clears the screen, you can still scroll back to earlier output and AI cards. Your own `clear` command still works as usual.
- **Output after a clear stays with its command**: commands such as `clear; echo hello` no longer lose their output or show stray characters.
- **Scroll to the start of the conversation**: the input box no longer prevents you from scrolling all the way up to the first lines of an AI card.
- **Expand earlier commands**: you can open command cards from previous conversations in the terminal and click a pinned command header to fold or unfold its output.

## [1.5.3] - 2026-12-22

### Bug Fixes

- **Codex works in your SSH session**: Codex now runs commands and edits files on the server you are connected to, in the thread you asked in. Before, it could only reach the server by opening extra threads. Its own shell, which acts on your computer, is off in SSH sessions.
- **Agents stay in your session**: no AI agent can look at, use or open other threads until you mention another thread or server (or agree when it suggests one). TermAI enforces this for every agent and Permissions setting. Agents also can't open a second thread on the same machine unless you ask for one.
- **Every coding agent can use the server's tools over SSH**: agents that accept TermAI's tools can all run commands and edit files on the server you are connected to.
- **Full auto with Codex**: Full auto now uses Codex's full access mode, so it no longer reviews every step ("Guardian Review").
- **Clear permission questions from Codex**: when Codex asks to use one of TermAI's tools, the question shows the command or file, and your Permissions setting is applied to it.

## [1.5.2] - 2026-12-22

### Minor Feature

- **Refresh a coding agent's models**: the model picker has a **Refresh models** button under each coding agent, so a saved list can be updated without starting the agent.

### Bug Fixes

- **Newest Claude models show up**: Claude Code now runs with the version installed on your computer when it is newer than the one that comes with the agent, so new models such as Opus 5.6 are listed as soon as your Claude Code has them.

## [1.5.1] - 2026-12-22

### Minor Feature

- **Default AI mode**: choose whether new terminals and threads start in **Chat** or **Agent** mode, under **Settings › Agents**. Chat is the default, and the New thread screen now follows this setting too.
- **Pick a coding agent's model before it starts**: the model picker can now list the models of Claude Code, Codex and other coding agents without starting a session. Click **Show models** and choose one.

### Bug Fixes

- **First message uses the chosen model**: a coding agent now switches to the model you picked before your first message is sent, instead of sometimes answering it with its default model.

## [1.5.0] - 2026-12-22

### Major Feature

- **Queue messages while the AI is working**: you can keep typing and send follow-up messages (including attachments and `@`-mentions) while the AI or a coding agent is still thinking or running commands. Queued messages appear in a compact tray above the input where you can reorder, edit, remove or clear them, and TermAI sends each one in order as soon as the current turn finishes. Pressing **Stop** pauses the queue instead of discarding it.
- **Terminal search (Ctrl+F)**: search terminal output and scrollback with live match highlights, match count, and Enter / Shift+Enter navigation (automatically unfolding matching blocks).
- **Terminal mouse support and clickable links**: full-screen programs such as `htop`, `tmux`, `vim` and `mc` now respond to clicks, dragging and the scroll wheel. Hold **Shift** while dragging to select text locally instead. Terminal links (OSC 8 and web URLs) open on Ctrl+click, and links in AI answers and web search results are clickable.
- **SFTP editor upgrades**: syntax highlighting for common languages and configuration files (Shell, JSON, YAML, TOML, INI/Nginx/systemd, Rust, Python, JS/TS, Dockerfile, SQL, Markdown, HTML/XML), unified undo and redo across typing, smart indentation and find/replace, external-change detection before saving, and open SFTP panes and editor tabs now stay intact when an SSH session reconnects.

### Minor Feature

- **Fuller `~/.ssh/config` import**: importing your OpenSSH config now brings in `Host *` defaults, multi-alias `Host` lines, `ProxyJump` jump hosts, `IdentityFile` keys (without duplicating keys already in your vault) and `Include` files.
- **SSH agent forwarding and OpenSSH host-key compatibility**: forward your local SSH agent to remote servers when using agent authentication, verify servers across multiple host-key algorithms without false key-change warnings, and recognise hosts already trusted in `~/.ssh/known_hosts`.
- **Faster, more reliable AI conversations**: TermAI automatically retries temporary network and rate-limit errors, keeps system prompts stable so providers can use prompt caching (with cached tokens shown in the usage meter), adjusts context compaction to the model in use, supports `/compact` to free up context on demand, and handles multi-tool replies without dropping extra calls.
- **Remote clipboard (OSC 52) and IME support**: remote programs such as `tmux` and `neovim` can copy directly to your local clipboard, and IME composition (such as CJK and dead-key input) now works in the terminal.
- **Optional passphrase-encrypted vault exports**: use **Export encrypted…** in **Settings › Vault & data** to protect exported backups (including SSH private keys) with a passphrase. Importing detects encrypted exports automatically and prompts inline for the passphrase while keeping plain JSON export and import working as before.
- **Windows ARM64 auto-updates and Linux `ssh://` links**: built-in automatic updates and `install.ps1` now support Windows on ARM64, and clicking `ssh://` links opens directly in TermAI on Linux.
- **Managed update policy**: administrators can disable automatic and manual updates with `DisableUpdates`, and enforce organisation policies via managed files on Linux (`/etc/termai/policy.json`) and macOS as well as the Windows registry.

### Bug Fixes

- **AI & coding-agent reliability and safety**:
  - Stricter safety checks catch destructive commands hidden inside shell wrappers (`bash -c`, `sh -c`, `eval`, `pwsh -c`), double-quoted substitutions and extra `sudo`/`env`/`xargs` flags while keeping benign commands running smoothly in **Auto-run safe** and **Full auto**.
  - Fixed read-only mode edge cases with multiline commands, `find -delete`/`-exec`, `env`, mutating `git` options and typing into running prompts.
  - Off-screen Enter approval no longer bypasses confirmation for destructive cross-thread commands.
  - Built-in file tools now back up destination files before overwriting during cross-thread copies, avoid misreporting a completed write as failed if backup renaming hits a temporary lock, and block reading TermAI's own vault and backup files while keeping normal user files (such as `~/.ssh/config` and `.env`) accessible.
  - Copying a file over 10 MB onto an existing one between threads now keeps the previous version next to it as `name.termai-old`, so a failed copy can no longer lose it. Copies onto pipes and devices are refused instead of hanging, and two copies to the same file no longer mix their contents.
  - Saved threads, Markdown copies, exported transcripts, cross-thread reads/searches and agent logs now scrub known secret tokens as well as session secrets so credentials aren't persisted or exposed across restarts.
  - `OPENAI_API_KEY` is no longer passed to non-OpenAI coding agents such as Claude Code and Gemini CLI, and local/LAN/Tailscale AI URL detection now parses the host properly.
  - Fixed coding-agent (ACP) SFTP recovery after channel drops, bounded retained finished-job memory, fixed `wait_for_exit` thread leaks, and hardened Windows command escaping.
- **SSH & terminal**:
  - The secure password card now recognises the `sudo` prompt used by newer Ubuntu releases (`[sudo: authenticate] Password:`), instead of refusing to type the password.
  - Closing a session connected through a jump host now closes the jump-host connection instead of leaking it, and jump-host tunnels now time out cleanly instead of hanging.
  - Local shells whose path contains spaces (such as `C:\Program Files\PowerShell\7\pwsh.exe`) now launch properly on Windows.
  - Starting a port forward or SFTP browser for a host that prompts for a password now attaches to the newly opened session instead of another open tab or dropping the request.
  - SSH sessions now advertise truecolor support (`COLORTERM=truecolor`), SOCKS5 forwarding reports connection errors accurately instead of closing abruptly, and remote port forwards reject unknown ports cleanly.
  - Opening an `ssh://` link no longer auto-runs a saved host's startup snippet.
  - Modern terminal apps (`neovim`, `helix`, `fish`, `delta`) start without waiting on query timeouts thanks to in-stream cursor, device-attribute and theme-colour replies.
  - Screen and scrollback clear sequences split across network packets now clear cleanly without double-counting evicted rows, dragging to select text starts from the exact character clicked, and `docker ps` / `kubectl` tables handle `sudo -u` flags and CJK/emoji widths cleanly.
  - Fixed Windows default-terminal handoff handle leaks and registration matching, plus PowerShell/Zsh shell-integration path quoting.
- **SFTP & editor**:
  - Cancelling an SFTP replace copy no longer deletes the existing destination file, and saving files from the built-in editor writes safely via a temporary file so a dropped connection can't leave an empty file.
  - Fixed file loss when copying or moving in the SFTP tab: replacing a file with a hard link to itself no longer empties it, moving items into the same folder through a symlink no longer deletes them, and replacing a folder with something inside it is now refused.
  - Clicking **Cancel** interrupts stalled SFTP transfers immediately, opening folders with many symlinks no longer floods the server with simultaneous requests, double-clicking on a slow link no longer opens duplicate editor tabs, and "Open the terminal here" quotes Windows remote paths properly.
  - Binary files with NUL bytes beyond the first 8 KB are now detected cleanly, and case-sensitive remote renames and Windows self-copy guards work accurately.
- **Updater, vault & settings**:
  - Updates installed interactively, on quit and via the elevated Windows updater now verify the downloaded file's SHA-256 hash while copying it into place, and elevated Windows updates also re-verify the signed update manifest and target binary before replacing it.
  - Vault and thread files now write safely via unique temporary files with `fsync`, and thread/draft saves run in the background so the interface stays smooth.
  - Forgetting a known host while new fingerprints arrive can no longer remove the wrong server, importing an older vault runs migrations before unlocking keys, and installing a public key safely quotes comments and rejects malformed multi-line keys.
  - Password, passphrase and API key fields no longer leave typed secrets in undo history after closing or saving, and `--purge-data` now cleans up staged updater downloads on Windows as well.
  - Updated **Settings › Keyboard** so shortcuts match current behaviour (`Ctrl+Shift+N` for new thread, `Ctrl+Shift+L` to show or hide AI in the timeline, and `Ctrl+F` to find in terminal output).

### Miscellaneous

- Improved rendering and scrolling performance by caching terminal themes, table layouts, editor layout jobs and diff computations (linear-space Myers diff for large files).
- Hardened CI and release pipelines: Windows Clippy checks, pinned and hash-verified Linux packaging tools (`appimagetool` and `cargo-deb`), fail-closed release signing, header-based git authentication in workflows, and domain-separated encryption for agent file backups (fully compatible with existing backups).

## [1.4.0] - 2026-12-21

### Minor Feature

- Type **@** in the AI input to mention another thread. A list of your threads shows up, most recently used first, and you can pick one with the arrow keys and Enter. The AI gets a short summary of that thread and can read the whole thing if it needs more. On the New thread screen the same list also shows your hosts.
- In the blocks view, `docker ps`, `docker compose ps`, `docker images`, other `docker … ls` lists and `kubectl get` show as tidy tables: one line per container with a coloured status, short port mappings and columns that fit the window instead of wrapping. **Show the raw output** on the block brings back the original text.
- Blocks now work on Windows servers over SSH, in both cmd and PowerShell. cmd can't report exit codes, so its blocks don't show whether a command failed.

### Bug Fixes

- What you type in a thread's AI input or shell editor (and on the New thread screen) is no longer lost when you switch to another thread, close the tab or restart TermAI. Anything that looks like a password or token is never saved to disk.
- The terminal no longer flashes while a command redraws its progress, such as a `docker pull` or `docker compose up`.
- Resizing the window or changing the text size no longer cuts off text that was already on screen. Earlier output now rewraps to the new width.
- Symbols such as ✔, ✘, ★ and the spinners that tools like Docker print no longer show as empty boxes.
- Turning on blocks for a Windows server over SSH no longer types Linux commands into its prompt.
- Box-drawing characters and progress bars in tables now join up cleanly instead of showing gaps between lines.

### Miscellaneous

- Finished blocks only show a risk label for destructive commands, not on every `sudo` command.

## [1.3.1] - 2026-12-20

### Major Feature

- **History > Agent activity** lets you search saved actions across hosts, including commands and copy paths, and open the original thread. Deleting threads removes their activity from the list.
- **History > Backups** keeps the latest 100 encrypted backups on this computer. TermAI backs up existing local and SSH files before edits and overwrites through its file tools, including requests from coding agents over ACP. **Restore** checks for newer edits and backs up the current contents first.

### Bug Fixes

- You can recover the original file after an interrupted write. Backup cleanup now leaves work in progress alone.
- On Unix, trying to edit a named pipe no longer blocks other file operations.
- A command shown as an example in a finished agent reply no longer prompts the agent to run it.
- **Explain** ignores late replies from the agent it stopped. Local commands such as `/help` and `/model` leave pending approvals intact.
- If a coding agent rejects a prompt, TermAI includes the intervening **Chat** messages again on the next attempt.

## [1.3.0] - 2026-12-20

### Major Feature

- The built-in agent can search the web for current documentation, release notes and troubleshooting advice with supported providers, including xAI Grok. You can see the query, results and available source links in the chat. Searches work even when the server you're connected to over SSH has no internet access.

### Minor Feature

- Web searches run automatically in **Full auto** and **Auto-run safe**. In other modes, TermAI asks first. These rules also apply when a coding agent asks TermAI for permission to search the web or fetch a page.
- TermAI enables live web search when starting Codex in **Full auto** or **Auto-run safe**, unless you've already set a search preference in `CODEX_CONFIG`.

### Bug Fixes

- In **Auto-run safe**, a coding agent can no longer bypass command checks by labelling a shell command as a web search. Searching for a command like `rm -rf /` no longer triggers a warning about running it.
- The built-in agent now reports a failed search if the provider returns an answer without evidence that it searched the web.
- If you stop a search and start another, a late reply from the first search can no longer replace the new results.
- After switching a conversation from **Chat** to **Agent**, the built-in agent no longer hands you commands to run yourself. It runs them, and if it does try to hand one back, TermAI tells it to carry on.
- Sending a **Chat** message while the built-in agent is still working now stops the agent cleanly. Previously the chat answer could end the agent's run as if it were the agent's final reply.
- When you switch from **Agent** to **Chat** and back while a coding agent such as Claude Code or Codex is running, the agent now receives the Chat messages you sent in between.

### Miscellaneous

## [1.2.4] - 2026-12-20

### Minor Feature

- Closing a live thread with the X (or a middle-click) in the left sidebar now moves it to the Archive instead of leaving it in the thread list. To keep it in the list, use **Close and pause** in the thread's right-click menu or press Ctrl+Shift+W.
- When an AI agent searches your other threads, it no longer looks through archived threads by default. It searches the archive only as a last resort, when nothing else turned up, and at most twice per request, so searches stay quick and cheap. Agents can read an archived thread but can't reopen it or take it out of the Archive.

### Bug Fixes

- Questions to the AI and its replies no longer disappear in the Blocks view when they're asked in a new tab or right after clearing the screen. They used to show only in the Terminal view.
- In the Terminal view, a question asked in a new tab or right after clearing the screen now shows above the prompt line instead of below it.

## [1.2.3] - 2026-12-20

### Bug Fixes

- Switching between threads no longer pauses for a second or more on threads with long AI conversations.
- TermAI uses much less memory over a long session. Memory it no longer needs is now given back to the system instead of being kept.
- Spinners on AI steps that were left in progress after the agent stopped no longer keep TermAI busy using CPU while they're on screen. Spinners that are still running now use less CPU.
- Full-screen coloured programs such as `htop`, `mc` and themed editors draw much faster, and scrolling and moving the mouse over long scrollback is quicker.

## [1.2.2] - 2026-12-19

### Miscellaneous

- Linux builds no longer fail when the build machine's Microsoft package sources are unavailable.

## [1.2.1] - 2026-12-19

### Bug Fixes

- Windows: TermAI no longer flashes and closes on start when installed with the **Software rendering** option on a PC with a graphics card. Software rendering now always draws on the CPU, and if it still can't draw on a PC, TermAI says so and suggests reinstalling without the option instead of closing silently.

## [1.2.0] - 2026-12-19

### Major Feature

- TermAI now updates itself. When a new version is out, a button appears in the title bar: one click downloads it, installs it and restarts TermAI. This works for every way of installing it: the Windows app, the AppImage, the tarball, and the .deb, .rpm and Arch packages (these ask for your password, the same as the system's own updates). Updates are signed, and each download is checked before it is installed.
- Windows installer: each release now has an `.msi` for x64 and Arm PCs. Install just for yourself (no administrator rights) or for everyone, pick the extras you want, and launch TermAI from the last page. New versions upgrade in place and keep your choices, and Modify in Installed apps changes them later. The portable `.zip` is still published.
- The installer can add a desktop shortcut, add TermAI to `PATH`, add "Open TermAI here" to the right-click menu of folders, open `ssh://` links in TermAI, make TermAI the default terminal app, and install software rendering for virtual machines and remote desktops without a working OpenGL driver (x64). Every option can also be set for silent installs; see the README.

### Minor Feature

- Settings › Updates shows your version and whether it is up to date, with Check now, what's new in the next version, and switches for checking automatically, downloading in the background and installing when TermAI closes.
- The update button's panel shows what's new and the download's progress, and has Later and Skip this version.
- One-line installers: `irm …/install.ps1 | iex` on Windows (no administrator rights; adds a Start menu shortcut and an entry in Settings › Apps) and `curl -fsSL …/install.sh | sh` on Linux (picks the right package for your system).
- After an update, TermAI says which version it updated to.
- `termai --cwd <folder>` opens the first local shell in that folder.
- Opening an `ssh://user@host:port` link starts an SSH session, using a matching saved host when there is one.
- TermAI can be the Windows 11 default terminal app, so command-line programs open in a TermAI tab (needs Windows Terminal installed). Uninstalling TermAI switches it back.
- Administrators can turn off the AI features, or fix the AI endpoint and model for every user, with the installer or with the `DisableAI`, `AIEndpoint` and `AIModel` policies under `Software\Policies\TermAI`. TermAI then locks those settings.
- An update installed while TermAI is running closes it and opens it again afterwards.
- Uninstalling can also delete your TermAI settings, saved hosts and stored passwords: tick the box under Modify › Remove, or uninstall with `PURGEDATA=1`.
- Installing for everyone can turn on the Windows OpenSSH Authentication Agent, so SSH keys loaded into it work in TermAI right away.

### Miscellaneous

- termai.exe no longer needs the Visual C++ runtime installed.

## [1.1.1] - 2026-12-19

### Minor Feature

- Attach images and files to a message for the AI. Paste a screenshot with Ctrl+V, drop files on the window, or use the paperclip beside the input. The AI sees pictures and reads text files, and any other file type can be attached for the model to work out. This works in Chat, with the built-in agent and with coding agents, and on the New thread screen.
- An attachment the model can't read never blocks a conversation: it is taken out, marked on the message, and the AI carries on without it. You can also take a sent attachment out yourself with its ×.
- **Export transcript** saves a thread's whole story as a Markdown file you can hand to another AI or attach to a bug report: every message, the AI's thinking, each command and tool call with its output and what went back to the AI, permission questions, notices and errors, the connection log, the commands run in the terminal and its recent output. Use the download icon in the session's header, **Export transcript…** in the AI's ⋯ menu, type `/export`, or pick it from a thread's menu in History or the sidebar. Passwords entered in credential cards are masked.
- Completion now finds programs by path: typing `./TermA`, `../tools/`, `~/bin/` or `.\set` lists the files and folders there, with programs first. A bare name that matches a program in the current folder is offered as `./name`.

### Bug Fixes

- **Fix** on a failed command now hands it to the agent in Agent mode, which finds the cause and fixes it (asking before commands as your permissions say). **Explain** still answers in Chat.

## [1.1.0] - 2026-12-19

### Major Feature

- SFTP is now a full file manager. Select several items (Ctrl+click, Shift+click, Shift+arrows, Ctrl+A), then copy, cut and paste them between folders and between your computer and the server, duplicate them, move or copy them to a typed path, or delete them. Whole folders upload, download, copy and delete with everything in them.
- Drag files between the panes, onto a folder or onto a breadcrumb to move or copy them, and drop files from your desktop to upload them.
- When names already exist, you choose once: replace (folders are merged), keep both, or skip.
- Text files open in a built-in editor tab: line numbers, the cursor's line and column, indent guides, smart indentation (Tab, Shift+Tab and Enter), find and replace, go to line, and green, blue and red markers for added, changed and removed lines. "Review changes" shows the edits as a red/green diff before you save, and closing an unsaved tab asks first.

### Minor Feature

- SFTP panes have back and forward history, a filter box, a show/hide hidden files switch, type-to-jump, a footer with the selection's size, and the folder you came from stays selected when you go up.
- Properties dialog with the full date, owner, folder sizes on request, and a permissions editor (checkboxes or octal) for one or many items.
- New file (it opens in the editor), Upload files or a folder with a picker, Download to a chosen folder, Open with the default app, and Open the terminal here.
- The transfers drawer shows the speed, the time left, which file is copying, and can retry a failed or cancelled transfer. Copies keep the files' modification times and permissions.
- Keyboard: Enter opens, Backspace goes up, Alt+Left/Right go back and forward, F2 renames, F4 edits, F5 refreshes, F7 makes a folder, Ctrl+N makes a file, Ctrl+D duplicates, Ctrl+Enter sends to the other side, Ctrl+L types a path, Del deletes, Alt+Enter shows properties.
- The **Reconnect** button now has a drop-down arrow for resuming a thread somewhere else. If a
  server comes back on a new IP address (for example, a VM that rebooted), type the new address
  and carry on with the same conversation. You can save the new address to the host or use it
  just this once. You can also move the thread to another saved host.

## [1.0.0] - 2026-12-19

### Major Feature

- First public release of TermAI: a fast, native terminal and SSH client with AI built in.
