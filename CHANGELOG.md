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
