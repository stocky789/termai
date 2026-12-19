# git and GitHub CLI
git: Distributed version control system
  -C <path:dir>: Run as if started in this directory
  -c <name=value>: Set a configuration value for this command
  --version: Print the Git version
  -h,--help: Show help
  -p,--paginate: Pipe output into a pager
  -P,--no-pager: Do not pipe output into a pager
  --git-dir <path:dir>: Set the path to the repository
  --work-tree <path:dir>: Set the path to the working tree
  --bare: Treat the repository as a bare repository
  init: Create an empty Git repository
    -b,--initial-branch <branch>: Name for the initial branch
    --bare: Create a bare repository
    -q,--quiet: Only print errors and warnings
    --template <dir:dir>: Directory to use templates from
    [directory:dir]
  clone: Clone a repository into a new directory
    -b,--branch <branch>: Check out this branch instead of HEAD
    --depth <depth:number>: Create a shallow clone with this many commits
    --single-branch: Clone only one branch
    --recurse-submodules: Initialize submodules after cloning
    --bare: Make a bare Git repository
    --mirror: Set up a mirror of the source repository
    -o,--origin <name>: Use this name instead of origin
    --filter <filter-spec>: Partial clone filter, e.g. blob:none
    --sparse: Initialize the sparse-checkout file
    --no-checkout: Do not check out HEAD after cloning
    -q,--quiet: Operate quietly
    <repository:url> [directory:dir]
  add: Add file contents to the index
    -A,--all: Add changes from all tracked and untracked files
    -u,--update: Stage modified and deleted tracked files
    -p,--patch: Interactively choose hunks to stage
    -i,--interactive: Add modified contents interactively
    -n,--dry-run: Show what would be added
    -f,--force: Allow adding otherwise ignored files
    -N,--intent-to-add: Record that the path will be added later
    -v,--verbose: Be verbose
    [pathspec:path]...
  status: Show the working tree status
    -s,--short: Give the output in the short format
    -b,--branch: Show branch and tracking info
    --porcelain: Machine-readable output
    -u,--untracked-files <mode:{no|normal|all}>: Show untracked files
    --ignored: Show ignored files as well
    -v,--verbose: Also show the staged diff
    [pathspec:path]...
  commit: Record changes to the repository
    -m,--message <msg>: Use this as the commit message
    -a,--all: Stage all modified and deleted files first
    --amend: Replace the tip of the current branch
    --no-edit: Use the selected message without launching an editor
    -v,--verbose: Show the diff in the commit message template
    -s,--signoff: Add a Signed-off-by trailer
    -S,--gpg-sign: GPG-sign the commit
    --no-verify: Bypass pre-commit and commit-msg hooks
    --allow-empty: Allow a commit with no changes
    --fixup <commit:git_ref>: Create a fixup commit for a later autosquash
    -F,--file <file:file>: Take the commit message from a file
    --author <author>: Override the commit author
    --date <date>: Override the author date
    -p,--patch: Interactively choose hunks to commit
    -q,--quiet: Suppress the commit summary
    [pathspec:path]...
  diff: Show changes between commits, the index and the working tree
    --staged,--cached: Show changes staged for the next commit
    --stat: Show a diffstat
    --name-only: Show only names of changed files
    --name-status: Show names and status of changed files
    -w,--ignore-all-space: Ignore whitespace when comparing lines
    --word-diff: Show a word-level diff
    --color-words: Show colored word-level diff
    -U,--unified <n:number>: Lines of context to show
    --no-color: Turn off colored diff
    --check: Warn about whitespace errors
    -R: Swap the two inputs
    [commit:git_ref]... [path:path]...
  log: Show commit logs
    --oneline: Show each commit on a single line
    --graph: Draw a text-based graph of the history
    --all: Show commits from all refs
    --decorate: Show ref names of commits
    -p,--patch: Show the diff of each commit
    --stat: Show a diffstat for each commit
    -n,--max-count <n:number>: Limit the number of commits
    --author <pattern>: Limit to commits by this author
    --grep <pattern>: Limit to commits whose message matches
    --since,--after <date>: Show commits newer than a date
    --until,--before <date>: Show commits older than a date
    --follow: Continue listing the history of a file past renames
    --pretty,--format <format>: Pretty-print commits in this format
    --reverse: Output commits in reverse order
    --first-parent: Follow only the first parent of merges
    --no-merges: Do not print merge commits
    --merges: Print only merge commits
    -S <string>: Find commits that add or remove this string
    -G <regex>: Find commits whose diff matches this regex
    --name-only: Show names of changed files
    --name-status: Show names and status of changed files
    [revision:git_ref]... [path:path]...
  show: Show various types of objects
    --stat: Show a diffstat
    --name-only: Show only names of changed files
    --oneline: Show the commit on a single line
    --pretty,--format <format>: Pretty-print in this format
    -s,--no-patch: Suppress diff output
    [object:git_ref]...
  branch: List, create, or delete branches
    -a,--all: List local and remote-tracking branches
    -r,--remotes: List remote-tracking branches
    -v,--verbose: Show SHA and subject for each head
    -vv: Also show upstream branch
    -d,--delete <branch:git_branch>: Delete a fully merged branch
    -D <branch:git_branch>: Force-delete a branch
    -m,--move <branch:git_branch>: Rename a branch
    -M <branch:git_branch>: Force-rename a branch
    -c,--copy <branch:git_branch>: Copy a branch
    -u,--set-upstream-to <upstream:git_branch>: Set the upstream of the branch
    --unset-upstream: Remove the upstream information
    --merged [commit:git_ref]: List branches merged into a commit
    --no-merged [commit:git_ref]: List branches not merged into a commit
    --contains <commit:git_ref>: List branches containing a commit
    --show-current: Print the name of the current branch
    --sort <key>: Sort by this key, e.g. -committerdate
    -f,--force: Reset the branch even if it exists
    -t,--track: Set up upstream tracking
    [branch:git_branch] [start-point:git_ref]
  checkout,co: Switch branches or restore working tree files
    -b <new-branch>: Create and check out a new branch
    -B <new-branch>: Create or reset and check out a branch
    -t,--track: Set up upstream tracking
    --orphan <new-branch>: Create a new branch with no history
    -f,--force: Discard local changes when switching
    -m,--merge: Merge local changes into the new branch
    --detach: Check out a commit in detached HEAD state
    -p,--patch: Interactively select hunks to discard
    --ours: Check out our version for unmerged paths
    --theirs: Check out their version for unmerged paths
    [branch:git_branch] [path:path]...
  switch: Switch branches
    -c,--create <new-branch>: Create and switch to a new branch
    -C,--force-create <new-branch>: Create or reset and switch to a branch
    -d,--detach: Switch to a commit in detached HEAD state
    --orphan <new-branch>: Create a new branch with no history
    -t,--track: Set up upstream tracking
    -f,--force,--discard-changes: Discard local changes
    -m,--merge: Merge local changes into the new branch
    [branch:git_branch]
  restore: Restore working tree files
    -s,--source <tree:git_ref>: Restore from this commit
    -S,--staged: Restore the index
    -W,--worktree: Restore the working tree (default)
    -p,--patch: Interactively select hunks to restore
    --ours: Restore our version for unmerged paths
    --theirs: Restore their version for unmerged paths
    <pathspec:path>...
  merge: Join two or more development histories together
    --no-ff: Always create a merge commit
    --ff-only: Refuse to merge unless fast-forward is possible
    --squash: Squash changes into the working tree without committing
    --abort: Abort the current conflict resolution
    --continue: Continue after resolving conflicts
    -m <msg>: Message for the merge commit
    --no-commit: Merge but do not commit
    --no-edit: Accept the auto-generated message
    -s,--strategy <strategy:{ort|recursive|resolve|octopus|ours|subtree}>: Merge strategy to use
    -X,--strategy-option <option>: Option for the merge strategy
    --allow-unrelated-histories: Allow merging unrelated histories
    <branch:git_branch>...
  rebase: Reapply commits on top of another base tip
    -i,--interactive: Edit the list of commits to rebase
    --onto <newbase:git_ref>: Rebase onto this commit
    --continue: Continue after resolving a conflict
    --abort: Abort and restore the original branch
    --skip: Skip the current patch and continue
    --autosquash: Move fixup and squash commits automatically
    --autostash: Stash local changes before and pop after
    --root: Rebase all commits reachable from the branch
    --rebase-merges,-r: Preserve merge commits
    -x,--exec <cmd:command>: Run a command after each commit
    [upstream:git_branch] [branch:git_branch]
  cherry-pick: Apply the changes introduced by existing commits
    -n,--no-commit: Apply changes without committing
    -e,--edit: Edit the commit message
    -x: Append a line citing the original commit
    -m,--mainline <parent:number>: Parent number of a merge commit
    --continue: Continue after resolving conflicts
    --abort: Cancel and return to the previous state
    --skip: Skip the current commit
    <commit:git_ref>...
  revert: Revert some existing commits
    -n,--no-commit: Revert without committing
    --no-edit: Do not edit the commit message
    -m,--mainline <parent:number>: Parent number of a merge commit
    --continue: Continue after resolving conflicts
    --abort: Cancel the revert
    <commit:git_ref>...
  reset: Reset current HEAD to the specified state
    --soft: Keep the index and working tree
    --mixed: Reset the index but not the working tree
    --hard: Reset the index and working tree
    --merge: Reset but keep unmerged local changes
    --keep: Reset but keep local changes
    -p,--patch: Interactively select hunks to unstage
    -q,--quiet: Only report errors
    [commit:git_ref] [path:path]...
  stash: Stash the changes in a dirty working directory
    -u,--include-untracked: Include untracked files
    -a,--all: Include untracked and ignored files
    -k,--keep-index: Keep staged changes in the index
    -m,--message <msg>: Description for the stash
    -p,--patch: Interactively select hunks to stash
    push: Save local modifications to a new stash entry
      -m,--message <msg>: Description for the stash
      -u,--include-untracked: Include untracked files
      -a,--all: Include untracked and ignored files
      -k,--keep-index: Keep staged changes in the index
      -p,--patch: Interactively select hunks to stash
      -S,--staged: Stash only staged changes
      [pathspec:path]...
    list: List stash entries
    show: Show the changes recorded in a stash entry
      -p,--patch: Show the full diff
      [stash]
    pop: Apply a stash and remove it from the list
      --index: Also restore the index
      [stash]
    apply: Apply a stash without removing it
      --index: Also restore the index
      [stash]
    drop: Remove a single stash entry
      [stash]
    clear: Remove all stash entries
    branch: Create a branch from a stash
      <branch> [stash]
  pull: Fetch from and integrate with another repository
    --rebase: Rebase instead of merging
    --no-rebase: Merge instead of rebasing
    --ff-only: Only fast-forward
    --no-ff: Always create a merge commit
    --autostash: Stash local changes before and pop after
    --all: Fetch all remotes
    -p,--prune: Prune deleted remote-tracking branches
    --tags: Fetch all tags
    --depth <depth:number>: Limit fetching to this many commits
    -q,--quiet: Operate quietly
    -v,--verbose: Be verbose
    [remote:git_remote] [branch:git_branch]
  push: Update remote refs along with associated objects
    -u,--set-upstream: Set upstream for the pushed branch
    -f,--force: Force the update of remote refs
    --force-with-lease: Force only if the remote ref is as expected
    --all: Push all branches
    --tags: Push all tags
    --follow-tags: Push annotated tags reachable from pushed refs
    -d,--delete: Delete the listed refs from the remote
    -n,--dry-run: Do everything except send the updates
    --no-verify: Bypass the pre-push hook
    -o,--push-option <option>: Transmit a push option to the server
    --mirror: Mirror all refs to the remote
    -q,--quiet: Suppress output
    -v,--verbose: Run verbosely
    [remote:git_remote] [refspec:git_branch]...
  fetch: Download objects and refs from another repository
    --all: Fetch all remotes
    -p,--prune: Remove deleted remote-tracking refs
    -P,--prune-tags: Remove deleted tags
    -t,--tags: Fetch all tags
    --no-tags: Do not fetch tags
    --depth <depth:number>: Limit fetching to this many commits
    --unshallow: Convert a shallow repository to a complete one
    -f,--force: Force update of local branches
    --dry-run: Show what would be done
    -q,--quiet: Operate quietly
    -v,--verbose: Be verbose
    [remote:git_remote] [refspec:git_branch]...
  remote: Manage set of tracked repositories
    -v,--verbose: Show remote URLs
    add: Add a remote
      -f: Fetch the remote after adding it
      -t <branch>: Track only this branch
      --mirror <mode:{fetch|push}>: Set up the remote as a mirror
      <name> <url:url>
    remove,rm: Remove a remote
      <name:git_remote>
    rename: Rename a remote
      <old:git_remote> <new>
    set-url: Change the URL of a remote
      --push: Change the push URL
      --add: Add a URL instead of changing it
      --delete: Delete matching URLs
      <name:git_remote> <newurl:url>
    get-url: Print the URL of a remote
      --push: Show the push URL
      --all: List all URLs
      <name:git_remote>
    show: Show information about a remote
      <name:git_remote>
    prune: Delete stale remote-tracking branches
      -n,--dry-run: Only report what would be pruned
      <name:git_remote>
    update: Fetch updates for remotes or remote groups
      -p,--prune: Prune deleted branches
      [group:git_remote]...
    set-head: Set the default branch of a remote
      -a,--auto: Query the remote to determine HEAD
      <name:git_remote> [branch:git_branch]
  tag: Create, list, delete or verify tags
    -a,--annotate: Make an annotated tag
    -m,--message <msg>: Tag message
    -s,--sign: Make a GPG-signed tag
    -d,--delete: Delete tags
    -f,--force: Replace an existing tag
    -l,--list: List tags matching a pattern
    -n <lines:number>: Print lines of each tag message
    --sort <key>: Sort by this key, e.g. -v:refname
    --contains <commit:git_ref>: List tags containing a commit
    -v,--verify: Verify the GPG signature of tags
    [tagname] [commit:git_ref]
  rm: Remove files from the working tree and the index
    --cached: Only remove from the index
    -r: Allow recursive removal
    -f,--force: Override the up-to-date check
    -n,--dry-run: Show what would be removed
    -q,--quiet: Suppress output
    <pathspec:path>...
  mv: Move or rename a file, directory, or symlink
    -f,--force: Force the move even if the target exists
    -k: Skip move or rename actions that would error
    -n,--dry-run: Show what would happen
    -v,--verbose: Report names of moved files
    <source:path>... <destination:path>
  clean: Remove untracked files from the working tree
    -n,--dry-run: Show what would be removed
    -f,--force: Actually remove files
    -d: Also remove untracked directories
    -x: Also remove ignored files
    -X: Remove only ignored files
    -i,--interactive: Clean interactively
    -e,--exclude <pattern>: Add an exclude pattern
    [path:path]...
  blame: Show who last modified each line of a file
    -L <range>: Annotate only this line range
    -w: Ignore whitespace changes
    -C: Detect lines moved or copied from other files
    -M: Detect lines moved within the file
    -e,--show-email: Show author email instead of name
    -s: Suppress the author name and timestamp
    --since <date>: Ignore commits older than this date
    [rev:git_ref] <file:file>
  bisect: Use binary search to find the commit that introduced a bug
    start: Start a bisect session
      [bad:git_ref] [good:git_ref]...
    bad,new: Mark a commit as bad
      [rev:git_ref]
    good,old: Mark a commit as good
      [rev:git_ref]...
    skip: Skip a commit that cannot be tested
      [rev:git_ref]...
    reset: End the bisect session
      [commit:git_ref]
    run: Bisect automatically by running a script
      <cmd:command> [args]...
    log: Show the bisect log
    visualize,view: Show remaining suspects in gitk or git log
  reflog: Manage reflog information
    show: Show the log of a reference
      [ref:git_ref]
    expire: Prune older reflog entries
      --expire <time>: Prune entries older than this
      --all: Process the reflogs of all refs
    delete: Delete single entries from the reflog
      <ref:git_ref>...
    exists: Check whether a ref has a reflog
      <ref:git_ref>
  config: Get and set repository or global options
    --global: Use the global config file
    --system: Use the system config file
    --local: Use the repository config file
    --worktree: Use the per-worktree config file
    -f,--file <file:file>: Use this config file
    -l,--list: List all variables
    -e,--edit: Open an editor on the config file
    --get <name>: Get the value of a variable
    --get-all <name>: Get all values of a multi-valued variable
    --unset <name>: Remove a variable
    --unset-all <name>: Remove all values of a variable
    --add <name>: Add a new value without altering existing ones
    --show-origin: Show the origin file of each value
    --type <type:{bool|int|bool-or-int|path|expiry-date|color}>: Ensure the value has this type
    [name] [value]
  submodule: Initialize, update or inspect submodules
    --quiet: Only print error messages
    add: Add a repository as a submodule
      -b,--branch <branch>: Branch to track
      --depth <depth:number>: Create a shallow clone
      <repository:url> [path:dir]
    init: Initialize submodules from .gitmodules
      [path:path]...
    update: Update registered submodules
      --init: Initialize uninitialized submodules first
      --recursive: Recurse into nested submodules
      --remote: Use the remote-tracking branch's status
      --force: Force checkout
      --depth <depth:number>: Create a shallow clone
      [path:path]...
    status: Show the status of submodules
      --recursive: Recurse into nested submodules
    sync: Sync submodule remote URLs from .gitmodules
      --recursive: Recurse into nested submodules
    deinit: Unregister submodules
      -f,--force: Remove even with local modifications
      --all: Unregister all submodules
      [path:path]...
    foreach: Run a command in each submodule
      --recursive: Recurse into nested submodules
      <command:command>
    summary: Summarize submodule changes
  worktree: Manage multiple working trees
    add: Create a new working tree
      -b <new-branch>: Create a new branch
      -B <new-branch>: Create or reset a branch
      -f,--force: Allow a branch already checked out elsewhere
      --detach: Detach HEAD in the new worktree
      <path:dir> [commit-ish:git_branch]
    list: List working trees
      --porcelain: Machine-readable output
    remove: Remove a working tree
      -f,--force: Remove even with local changes
      <worktree:dir>
    prune: Prune stale worktree information
      -n,--dry-run: Only report what would be removed
    move: Move a working tree
      <worktree:dir> <new-path:dir>
    lock: Prevent a working tree from being pruned
      --reason <string>: Reason for the lock
      <worktree:dir>
    unlock: Allow a working tree to be pruned
      <worktree:dir>
    repair: Repair worktree administrative files
  grep: Print lines matching a pattern in tracked files
    -i,--ignore-case: Ignore case differences
    -n,--line-number: Prefix line numbers
    -l,--files-with-matches: Show only names of matching files
    -c,--count: Show the number of matches per file
    -w,--word-regexp: Match whole words only
    -v,--invert-match: Select non-matching lines
    -E,--extended-regexp: Use POSIX extended regexps
    -F,--fixed-strings: Use fixed strings, not patterns
    -P,--perl-regexp: Use Perl-compatible regexps
    --cached: Search in the index instead of the work tree
    --untracked: Also search untracked files
    <pattern> [rev:git_ref]... [path:path]...
  shortlog: Summarize git log output by author
    -s,--summary: Show only commit counts
    -n,--numbered: Sort by number of commits
    -e,--email: Show email addresses
    [revision:git_ref]...
  describe: Name a commit after the most recent reachable tag
    --tags: Use any tag, including lightweight ones
    --all: Use any ref
    --always: Show an abbreviated commit as fallback
    --abbrev <n:number>: Use this many hex digits
    --dirty: Append -dirty if the work tree is modified
    [commit:git_ref]...
  archive: Create an archive of files from a named tree
    --format <fmt:{tar|tar.gz|tgz|zip}>: Archive format
    -o,--output <file:file>: Write the archive to this file
    --prefix <prefix>: Prepend a prefix to each path
    -l,--list: Show available formats
    <tree-ish:git_ref> [path:path]...
  apply: Apply a patch to files and/or to the index
    --check: Check whether the patch applies
    --stat: Show a diffstat of the patch
    --index: Apply to both index and working tree
    --cached: Apply only to the index
    -R,--reverse: Apply the patch in reverse
    --3way,-3: Fall back to a three-way merge
    --reject: Leave rejected hunks in .rej files
    <patch:file>...
  am: Apply a series of patches from a mailbox
    -3,--3way: Fall back to a three-way merge
    -s,--signoff: Add a Signed-off-by trailer
    --continue: Continue after resolving a failure
    --skip: Skip the current patch
    --abort: Restore the original branch
    [mbox:file]...
  format-patch: Prepare patches for email submission
    -o,--output-directory <dir:dir>: Store files in this directory
    -n,--numbered: Name output in [PATCH n/m] format
    --cover-letter: Generate a cover letter
    --stdout: Print all commits to standard output
    -v,--reroll-count <n:number>: Mark the series as a reroll
    <since:git_ref>
  ls-files: Show information about files in the index
    -c,--cached: Show cached files (default)
    -m,--modified: Show modified files
    -d,--deleted: Show deleted files
    -o,--others: Show untracked files
    -i,--ignored: Show only ignored files
    --exclude-standard: Use standard Git exclusions
    -s,--stage: Show staged contents' mode and object name
    [file:path]...
  ls-remote: List references in a remote repository
    -h,--heads: Limit to branch heads
    -t,--tags: Limit to tags
    --refs: Do not show peeled tags
    [repository:git_remote] [patterns]...
  ls-tree: List the contents of a tree object
    -r: Recurse into subtrees
    -d: Show only trees
    --name-only: List only names
    <tree-ish:git_ref> [path:path]...
  rev-parse: Pick out and massage parameters
    --short: Shorten the object name
    --abbrev-ref: Print a short ref name, e.g. current branch
    --show-toplevel: Print the top-level directory of the work tree
    --git-dir: Print the path to the .git directory
    --is-inside-work-tree: Print whether inside a work tree
    --verify: Verify exactly one valid object name
    [arg:git_ref]...
  rev-list: List commit objects in reverse chronological order
    --count: Print the number of commits
    --all: Include all refs
    -n,--max-count <n:number>: Limit the number of commits
    <commit:git_ref>...
  cat-file: Show content or type of repository objects
    -t: Show the object type
    -s: Show the object size
    -p: Pretty-print the object contents
    -e: Exit zero if the object exists
    <object:git_ref>
  gc: Clean up unnecessary files and optimize the repository
    --aggressive: Optimize more aggressively
    --auto: Only run if housekeeping is needed
    --prune <date>: Prune loose objects older than this
  fsck: Verify the connectivity and validity of objects
    --full: Check all object directories
    --unreachable: Print unreachable objects
    --lost-found: Write dangling objects into lost-found
  prune: Prune all unreachable objects
    -n,--dry-run: Only report what would be removed
  sparse-checkout: Reduce the working tree to a subset of files
    init: Enable sparse checkout
      --cone: Use cone mode
    set: Set the sparse-checkout patterns
      <directory:dir>...
    add: Add sparse-checkout patterns
      <directory:dir>...
    list: List the sparse-checkout patterns
    disable: Disable sparse checkout
    reapply: Reapply the sparsity patterns
  lfs: Git Large File Storage
    install: Install Git LFS hooks and filters
    track: Track file patterns with LFS
      [pattern]...
    untrack: Stop tracking file patterns with LFS
      <pattern>...
    ls-files: List files tracked by LFS
    pull: Fetch and check out LFS files
    push: Push LFS files to a remote
      <remote:git_remote> [branch:git_branch]
    fetch: Download LFS files
    status: Show the status of LFS files
    migrate: Migrate history to or from LFS
  notes: Add or inspect object notes
    add: Add a note to an object
      -m <msg>: Note message
      [object:git_ref]
    show: Show the note for an object
      [object:git_ref]
    list: List notes
    remove: Remove the note for an object
      [object:git_ref]
  range-diff: Compare two commit ranges
    <range1> <range2>
  difftool: Show changes using a diff tool
    -t,--tool <tool>: Use this diff tool
    -d,--dir-diff: Perform a directory diff
    -y,--no-prompt: Do not prompt before launching the tool
    [commit:git_ref]... [path:path]...
  mergetool: Run merge conflict resolution tools
    -t,--tool <tool>: Use this merge tool
    -y,--no-prompt: Do not prompt before launching the tool
    [file:file]...
  maintenance: Run tasks to optimize repository data
    run: Run one or more maintenance tasks
    start: Register the repository and start scheduled maintenance
    stop: Stop scheduled maintenance
    register: Add the repository to scheduled maintenance
    unregister: Remove the repository from scheduled maintenance
  help: Display help information about Git
    -a,--all: Print all available commands
    -g,--guides: Print a list of guides
    [command]
  version: Display version information about Git
  whatchanged: Show logs with the difference each commit introduces
  instaweb: Browse the working repository in gitweb
  daemon: A really simple server for Git repositories
  bundle: Move objects and refs by archive
    create: Create a bundle file
      <file:file> <rev-list-args>...
    verify: Check that a bundle is valid
      <file:file>
    unbundle: Unpack a bundle into the repository
      <file:file>

gh: GitHub on the command line
  --version: Show the gh version
  -h,--help: Show help
  auth: Authenticate gh and git with GitHub
    login: Log in to a GitHub account
      -h,--hostname <host:host>: GitHub instance hostname
      -w,--web: Open a browser to authenticate
      --with-token: Read the token from standard input
      -s,--scopes <scopes>: Additional auth scopes to request
      -p,--git-protocol <protocol:{ssh|https}>: Protocol for git operations
    logout: Log out of a GitHub account
      -h,--hostname <host:host>: GitHub instance hostname
    status: Show authentication status
      -t,--show-token: Display the auth token
    token: Print the auth token gh is using
    refresh: Refresh stored authentication credentials
      -s,--scopes <scopes>: Additional auth scopes to request
    setup-git: Set up git with gh as a credential helper
    switch: Switch the active account
  repo: Manage repositories
    clone: Clone a repository locally
      <repository> [directory:dir]
    create: Create a new repository
      --public: Make the repository public
      --private: Make the repository private
      --internal: Make the repository internal
      -d,--description <text>: Repository description
      -s,--source <path:dir>: Local path to push from
      --push: Push local commits to the new repository
      -c,--clone: Clone the new repository locally
      --template <repo>: Create from a template repository
      [name]
    fork: Create a fork of a repository
      --clone: Clone the fork
      --remote: Add a git remote for the fork
      [repository]
    view: View a repository
      -w,--web: Open the repository in the browser
      -b,--branch <branch:git_branch>: View a specific branch
      [repository]
    list: List repositories owned by a user or organization
      -L,--limit <n:number>: Maximum number of repositories
      --visibility <v:{public|private|internal}>: Filter by visibility
      [owner]
    edit: Edit repository settings
      [repository]
    delete: Delete a repository
      --yes: Confirm deletion without prompting
      [repository]
    archive: Archive a repository
      [repository]
    sync: Sync a repository with its upstream
      [destination-repository]
    rename: Rename a repository
      [new-name]
    set-default: Set the default repository for gh
      [repository]
  pr: Manage pull requests
    list: List pull requests
      -s,--state <state:{open|closed|merged|all}>: Filter by state
      -a,--assignee <user>: Filter by assignee
      -A,--author <user>: Filter by author
      -l,--label <label>: Filter by label
      -B,--base <branch:git_branch>: Filter by base branch
      -L,--limit <n:number>: Maximum number of items
      -w,--web: Open the list in the browser
      --json <fields>: Output JSON with the specified fields
    create: Create a pull request
      -t,--title <title>: Title for the pull request
      -b,--body <body>: Body for the pull request
      -F,--body-file <file:file>: Read the body from a file
      -B,--base <branch:git_branch>: Branch to merge into
      -H,--head <branch:git_branch>: Branch containing commits
      -d,--draft: Mark the pull request as a draft
      -f,--fill: Use commit info for title and body
      -r,--reviewer <handle>: Request reviews from people or teams
      -a,--assignee <login>: Assign people by login
      -l,--label <name>: Add labels by name
      -w,--web: Open the browser to create the pull request
    view: View a pull request
      -w,--web: Open the pull request in the browser
      -c,--comments: View pull request comments
      [number]
    checkout,co: Check out a pull request locally
      -b,--branch <branch>: Local branch name to use
      -f,--force: Reset the existing local branch
      <number>
    merge: Merge a pull request
      -m,--merge: Merge the commits with a merge commit
      -s,--squash: Squash the commits into one commit
      -r,--rebase: Rebase the commits onto the base branch
      -d,--delete-branch: Delete the branch after merge
      --auto: Merge automatically once requirements are met
      --admin: Merge using administrator privileges
      [number]
    diff: View changes in a pull request
      --name-only: Display only names of changed files
      [number]
    status: Show status of relevant pull requests
    checks: Show CI status for a pull request
      --watch: Watch checks until they finish
      [number]
    review: Add a review to a pull request
      -a,--approve: Approve the pull request
      -r,--request-changes: Request changes
      -c,--comment: Comment on the pull request
      -b,--body <body>: Review body text
      [number]
    comment: Add a comment to a pull request
      -b,--body <text>: Comment body text
      [number]
    close: Close a pull request
      -d,--delete-branch: Delete the branch after closing
      [number]
    reopen: Reopen a pull request
      [number]
    edit: Edit a pull request
      [number]
    ready: Mark a pull request as ready for review
      [number]
  issue: Manage issues
    list: List issues
      -s,--state <state:{open|closed|all}>: Filter by state
      -a,--assignee <user>: Filter by assignee
      -A,--author <user>: Filter by author
      -l,--label <label>: Filter by label
      -L,--limit <n:number>: Maximum number of issues
      -w,--web: Open the list in the browser
      --json <fields>: Output JSON with the specified fields
    create: Create a new issue
      -t,--title <title>: Title for the issue
      -b,--body <body>: Body for the issue
      -a,--assignee <login>: Assign people by login
      -l,--label <name>: Add labels by name
      -w,--web: Open the browser to create the issue
    view: View an issue
      -w,--web: Open the issue in the browser
      -c,--comments: View issue comments
      <number>
    close: Close an issue
      <number>
    reopen: Reopen an issue
      <number>
    comment: Add a comment to an issue
      -b,--body <text>: Comment body text
      <number>
    edit: Edit an issue
      <number>
    status: Show status of relevant issues
    develop: Manage linked branches for an issue
      <number>
  run: View and manage GitHub Actions workflow runs
    list: List recent workflow runs
      -w,--workflow <workflow>: Filter by workflow
      -b,--branch <branch:git_branch>: Filter by branch
      -L,--limit <n:number>: Maximum number of runs
    view: View a summary of a workflow run
      --log: View the full log
      --log-failed: View the log of failed steps
      -w,--web: Open the run in the browser
      [run-id]
    watch: Watch a run until it completes
      [run-id]
    rerun: Rerun a workflow run
      --failed: Rerun only failed jobs
      [run-id]
    cancel: Cancel a workflow run
      [run-id]
    download: Download artifacts from a run
      -n,--name <name>: Download artifacts with this name
      -D,--dir <dir:dir>: Directory to download into
      [run-id]
    delete: Delete a workflow run
      [run-id]
  workflow: View details about GitHub Actions workflows
    list: List workflows
    view: View a workflow
      [workflow]
    run: Trigger a workflow_dispatch run
      -r,--ref <branch:git_branch>: Branch or tag to run on
      -f,--raw-field <key=value>: Add a string parameter
      [workflow]
    enable: Enable a workflow
      [workflow]
    disable: Disable a workflow
      [workflow]
  release: Manage releases
    list: List releases
    view: View a release
      [tag]
    create: Create a new release
      -t,--title <title>: Release title
      -n,--notes <notes>: Release notes
      -F,--notes-file <file:file>: Read release notes from a file
      -d,--draft: Save as a draft
      -p,--prerelease: Mark as a prerelease
      --generate-notes: Generate release notes automatically
      --target <branch:git_branch>: Target branch or commit
      [tag] [files:file]...
    upload: Upload assets to a release
      --clobber: Overwrite existing assets
      <tag> <files:file>...
    download: Download release assets
      -p,--pattern <glob>: Download assets matching a pattern
      -D,--dir <dir:dir>: Directory to download into
      [tag]
    delete: Delete a release
      [tag]
    edit: Edit a release
      <tag>
  gist: Manage gists
    create: Create a new gist
      -p,--public: Make the gist public
      -d,--desc <text>: Gist description
      <files:file>...
    list: List your gists
    view: View a gist
      [gist]
    edit: Edit a gist
      [gist]
    delete: Delete a gist
      [gist]
    clone: Clone a gist locally
      <gist> [directory:dir]
  browse: Open the repository in the browser
    -b,--branch <branch:git_branch>: Select a branch
    -s,--settings: Open repository settings
    [location]
  api: Make an authenticated GitHub API request
    -X,--method <method:{GET|POST|PUT|PATCH|DELETE}>: HTTP method to use
    -f,--raw-field <key=value>: Add a string parameter
    -F,--field <key=value>: Add a typed parameter
    -H,--header <header>: Add an HTTP request header
    --paginate: Fetch all pages of results
    -q,--jq <expression>: Filter the response with jq
    -i,--include: Include HTTP response headers
    <endpoint>
  search: Search for repositories, issues, and pull requests
    repos: Search for repositories
      <query>
    issues: Search for issues
      <query>
    prs: Search for pull requests
      <query>
    code: Search within code
      <query>
    commits: Search for commits
      <query>
  secret: Manage GitHub secrets
    list: List secrets
    set: Create or update a secret
      -b,--body <value>: Value of the secret
      <name>
    delete,remove: Delete a secret
      <name>
  variable: Manage GitHub Actions variables
    list: List variables
    set: Create or update a variable
      -b,--body <value>: Value of the variable
      <name>
    get: Get a variable
      <name>
    delete: Delete a variable
      <name>
  codespace,cs: Connect to and manage codespaces
    list: List codespaces
    create: Create a codespace
    ssh: SSH into a codespace
    code: Open a codespace in VS Code
    delete: Delete codespaces
    stop: Stop a running codespace
  label: Manage labels
    list: List labels
    create: Create a new label
      <name>
    delete: Delete a label
      <name>
  ssh-key: Manage SSH keys
    list: List SSH keys
    add: Add an SSH key to your account
      <key-file:file>
    delete: Delete an SSH key
      <id>
  extension: Manage gh extensions
    list: List installed extensions
    install: Install an extension
      <repository>
    upgrade: Upgrade installed extensions
      --all: Upgrade all extensions
    remove: Remove an extension
      <name>
  alias: Create command shortcuts
    list: List aliases
    set: Create a shortcut for a gh command
      <alias> <expansion>
    delete: Delete an alias
      <alias>
  config: Manage gh configuration
    get: Print a configuration value
      <key>
    set: Update a configuration value
      <key> <value>
    list: Print all configuration values
  status: Print info about relevant issues, PRs, and notifications
  cache: Manage GitHub Actions caches
    list: List caches
    delete: Delete caches
      [cache-id]
