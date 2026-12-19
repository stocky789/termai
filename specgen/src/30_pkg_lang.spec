# Package managers, language toolchains, build tools, databases, web servers

# ---------------------------------------------------------------- Debian/Ubuntu
%pkgl_aptget_install:
  -y,--yes,--assume-yes: Assume yes to all prompts
  --assume-no: Assume no to all prompts
  -q,--quiet: Produce less output
  -s,--simulate,--dry-run,--just-print,--recon,--no-act: Simulate without changing the system
  -d,--download-only: Only download packages
  -f,--fix-broken: Attempt to fix broken dependencies
  -m,--ignore-missing,--fix-missing: Ignore missing packages
  --no-install-recommends: Do not install recommended packages
  --install-suggests: Also install suggested packages
  --reinstall: Reinstall packages that are already installed
  --only-upgrade: Only upgrade already installed packages
  --no-upgrade: Do not upgrade already installed packages
  -t,--target-release <release>: Install from this release
  --allow-downgrades: Allow downgrading packages
  --allow-change-held-packages: Allow changing held packages
  -V,--verbose-versions: Show full versions of packages
  --print-uris: Print URIs instead of downloading

apt @linux: High-level package manager for Debian and Ubuntu
  -h,--help: Show help
  -v,--version: Show the version
  -o,--option <option>: Set an arbitrary configuration option
  -c,--config-file <file:file>: Read this configuration file
  install: Install packages
    -y,--yes,--assume-yes: Assume yes to all prompts
    -q,--quiet: Produce less output
    -s,--simulate,--dry-run: Simulate without changing the system
    -d,--download-only: Only download packages
    -f,--fix-broken: Attempt to fix broken dependencies
    --no-install-recommends: Do not install recommended packages
    --install-suggests: Also install suggested packages
    --reinstall: Reinstall packages that are already installed
    --only-upgrade: Only upgrade already installed packages
    --no-upgrade: Do not upgrade already installed packages
    -t,--target-release <release>: Install from this release
    --allow-downgrades: Allow downgrading packages
    <package:package>...
  reinstall: Reinstall packages
    -y,--yes,--assume-yes: Assume yes to all prompts
    <package:package>...
  remove: Remove packages
    -y,--yes,--assume-yes: Assume yes to all prompts
    --purge: Also remove configuration files
    --autoremove: Also remove unused dependencies
    -s,--simulate,--dry-run: Simulate without changing the system
    <package:package>...
  purge: Remove packages and their configuration files
    -y,--yes,--assume-yes: Assume yes to all prompts
    <package:package>...
  autoremove: Remove automatically installed unused packages
    -y,--yes,--assume-yes: Assume yes to all prompts
    --purge: Also remove configuration files
  update: Refresh the package index
  upgrade: Upgrade installed packages
    -y,--yes,--assume-yes: Assume yes to all prompts
    -s,--simulate,--dry-run: Simulate without changing the system
    [package:package]...
  full-upgrade: Upgrade, removing packages if needed
    -y,--yes,--assume-yes: Assume yes to all prompts
    -s,--simulate,--dry-run: Simulate without changing the system
  dist-upgrade: Upgrade, removing packages if needed
    -y,--yes,--assume-yes: Assume yes to all prompts
  search: Search package names and descriptions
    --names-only: Search only package names
    --full: Show full package records
    <regex>...
  show: Show package details
    -a,--all-versions: Show all versions
    <package:package>...
  list: List packages
    --installed: List installed packages
    --upgradable: List upgradable packages
    --manual-installed: List manually installed packages
    -a,--all-versions: List all available versions
    [pattern]...
  policy: Show package versions and priorities
    [package:package]...
  depends: Show package dependencies
    <package:package>...
  rdepends: Show reverse dependencies
    <package:package>...
  download: Download packages into the current directory
    <package:package>...
  source: Download source packages
    <package:package>...
  build-dep: Install build dependencies of a package
    <package:package>...
  changelog: Show a package's changelog
    <package:package>...
  showsrc: Show source package records
    <package:package>...
  edit-sources: Edit the sources list
  satisfy: Satisfy dependency strings
    <dependency>...
  clean: Clear the downloaded package cache
  autoclean: Remove obsolete downloaded packages

apt-get @linux: APT package handling utility
  -h,--help: Show help
  -v,--version: Show the version
  -o,--option <option>: Set an arbitrary configuration option
  -c,--config-file <file:file>: Read this configuration file
  update: Refresh the package index
  upgrade: Upgrade installed packages
    &use pkgl_aptget_install
    [package:package]...
  dist-upgrade: Upgrade, removing packages if needed
    &use pkgl_aptget_install
  install: Install packages
    &use pkgl_aptget_install
    <package:package>...
  reinstall: Reinstall packages
    &use pkgl_aptget_install
    <package:package>...
  remove: Remove packages
    &use pkgl_aptget_install
    --purge: Also remove configuration files
    --autoremove,--auto-remove: Also remove unused dependencies
    <package:package>...
  purge: Remove packages and their configuration files
    &use pkgl_aptget_install
    <package:package>...
  autoremove,auto-remove: Remove automatically installed unused packages
    &use pkgl_aptget_install
    --purge: Also remove configuration files
  source: Download source packages
    --compile,-b: Build the source package after download
    --download-only: Do not unpack the source package
    <package:package>...
  build-dep: Install build dependencies of a package
    -y,--yes,--assume-yes: Assume yes to all prompts
    <package:package>...
  download: Download packages into the current directory
    <package:package>...
  changelog: Show a package's changelog
    <package:package>...
  satisfy: Satisfy dependency strings
    <dependency>...
  check: Verify that there are no broken dependencies
  clean: Clear the downloaded package cache
  autoclean,auto-clean: Remove obsolete downloaded packages

apt-cache @linux: Query the APT package cache
  search: Search package names and descriptions
    -n,--names-only: Search only package names
    -f,--full: Show full package records
    <regex>...
  show: Show package records
    <package:package>...
  showpkg: Show general package information
    <package:package>...
  showsrc: Show source package records
    <package:package>...
  policy: Show package versions and priorities
    [package:package]...
  madison: Show available versions in a tabular format
    <package:package>...
  depends: Show package dependencies
    --recurse: Show dependencies recursively
    --installed: Limit output to installed packages
    <package:package>...
  rdepends: Show reverse dependencies
    --recurse: Show dependencies recursively
    --installed: Limit output to installed packages
    <package:package>...
  pkgnames: List all package names
    [prefix]
  stats: Show cache statistics
  unmet: Show unmet dependencies
  dump: Show a short listing of every package

dpkg @linux: Debian package manager
  -i,--install <deb:file>: Install a .deb package file
  -r,--remove <package:package>: Remove an installed package
  -P,--purge <package:package>: Remove a package and its config files
  --configure <package:package>: Configure an unpacked package
  -a,--pending: Act on all pending packages
  --unpack <deb:file>: Unpack a package without configuring it
  -l,--list [pattern]: List packages matching a pattern
  -L,--listfiles <package:package>: List files installed by a package
  -s,--status <package:package>: Show the status of a package
  -S,--search <pattern>: Find which package owns a file
  -p,--print-avail <package:package>: Show available details of a package
  -c,--contents <deb:file>: List the contents of a .deb file
  -I,--info <deb:file>: Show information about a .deb file
  -x,--extract <deb:file>: Extract files from a .deb file
  -b,--build <dir:dir>: Build a .deb from a directory
  -R,--recursive: Recurse into directories
  -C,--audit: Check for broken packages
  -V,--verify: Verify the integrity of packages
  --get-selections: List package selections
  --set-selections: Set package selections from stdin
  --add-architecture <arch>: Add a foreign architecture
  --remove-architecture <arch>: Remove a foreign architecture
  --print-architecture: Print the native architecture
  --print-foreign-architectures: Print enabled foreign architectures
  --force-depends: Turn dependency errors into warnings
  --force-overwrite: Overwrite files owned by other packages
  --force-all: Turn on all force options
  --ignore-depends <package:package>: Ignore dependencies on a package
  --no-act,--dry-run,--simulate: Do not actually change anything
  --version: Show the version
  -?,--help: Show help

dpkg-query @linux: Query the dpkg database
  -l,--list [pattern]: List packages matching a pattern
  -L,--listfiles <package:package>: List files installed by a package
  -s,--status <package:package>: Show the status of a package
  -S,--search <pattern>: Find which package owns a file
  -W,--show [package:package]: Show installed packages
  -f,--showformat <format>: Output format for --show
  -p,--print-avail <package:package>: Show available details of a package

dpkg-reconfigure @linux: Reconfigure an already installed package
  -f,--frontend <frontend:{dialog|readline|noninteractive|gnome|kde|editor|web}>: Debconf frontend to use
  -p,--priority <priority:{low|medium|high|critical}>: Minimum priority of questions
  -u,--unseen-only: Only show unseen questions
  --default-priority: Use the default priority
  --force: Reconfigure even broken packages
  <package:package>...

# ---------------------------------------------------------------- RHEL/Fedora
dnf @linux: Package manager for Fedora and RHEL
  -y,--assumeyes: Assume yes to all prompts
  --assumeno: Assume no to all prompts
  -q,--quiet: Produce less output
  -v,--verbose: Produce verbose output
  -C,--cacheonly: Run entirely from the system cache
  --refresh: Mark metadata as expired before running
  --enablerepo <repo>: Enable a repository for this run
  --disablerepo <repo>: Disable a repository for this run
  --repo,--repoid <repo>: Use only this repository
  --nogpgcheck: Skip GPG signature checks
  --allowerasing: Allow erasing installed packages
  --skip-broken: Skip packages with broken dependencies
  --best: Try the best available package versions
  -x,--exclude <package:package>: Exclude packages by name or glob
  --setopt <option=value>: Set a configuration option
  --releasever <version>: Override the release version
  --installroot <dir:dir>: Set the install root
  --downloadonly: Only download packages
  --nodocs: Do not install documentation
  -h,--help: Show help
  --version: Show the version
  install,in: Install packages
    <package:package>...
  remove,rm,erase: Remove packages
    <package:package>...
  reinstall,rei: Reinstall packages
    <package:package>...
  upgrade,update,up: Upgrade packages
    --security: Only security updates
    [package:package]...
  downgrade,dg: Downgrade packages
    <package:package>...
  distro-sync,dsync: Synchronize packages to the latest available
    [package:package]...
  autoremove: Remove unneeded dependencies
  check-update,check-upgrade: Check for available upgrades
  search,se: Search package metadata
    --all: Also search descriptions and URLs
    <keyword>...
  info,if: Show package details
    [package:package]...
  list,ls: List packages
    --installed: List installed packages
    --available: List available packages
    --upgrades: List available upgrades
    --extras: List packages not in any repository
    --recent: List recently added packages
    --all: List all packages
    [package:package]...
  provides,whatprovides,prov: Find the package that provides a file
    <path:path>
  repolist: List repositories
    --all: Show all repositories
    --enabled: Show enabled repositories
    --disabled: Show disabled repositories
  repoquery,rq: Query packages in repositories
    --installed: Query installed packages
    --requires: Show package requirements
    --whatrequires <capability>: Show packages requiring a capability
    -l,--list: List files in the package
    [package:package]...
  group: Manage package groups
    list: List package groups
    info: Show group details
      <group>
    install: Install a package group
      <group>
    remove: Remove a package group
      <group>
    upgrade: Upgrade a package group
      <group>
  module: Manage modular content
    list: List modules
    info: Show module details
      <module>
    enable: Enable a module stream
      <module>
    disable: Disable a module
      <module>
    install: Install a module profile
      <module>
    reset: Reset a module to its initial state
      <module>
  history,hist: View and manage transaction history
    list: List transactions
    info: Show transaction details
      [id]
    undo: Undo a transaction
      <id>
    redo: Repeat a transaction
      <id>
    rollback: Undo all transactions after one
      <id>
  clean: Remove cached data
    <what:{all|metadata|packages|dbcache|expire-cache}>
  makecache,mc: Generate the metadata cache
  mark: Change the reason a package was installed
    install: Mark packages as user-installed
      <package:package>...
    remove: Mark packages as dependencies
      <package:package>...
  swap: Remove one package and install another
    <remove:package> <install:package>
  builddep: Install build dependencies
    <package:package>...
  download: Download packages to the current directory
    --resolve: Also download dependencies
    --source: Download the source package
    <package:package>...
  config-manager: Manage repository configuration
    --add-repo <url:url>: Add a repository from a URL or file
    --set-enabled <repo>: Enable a repository
    --set-disabled <repo>: Disable a repository
  copr: Manage Copr repositories
    enable: Enable a Copr repository
      <project>
    disable: Disable a Copr repository
      <project>
    list: List enabled Copr repositories
  updateinfo: Show advisory information
  repoinfo: Show repository details

yum @linux: Package manager for RHEL and CentOS
  &copy dnf
  groupinstall: Install a package group
    <group>
  groupremove: Remove a package group
    <group>
  grouplist: List package groups
  groupinfo: Show group details
    <group>
  localinstall: Install local package files
    <rpm:file>...

rpm @linux: RPM package manager
  -i: Install (or with -q, show package info)
  --install <rpm:file>: Install a package file
  -U,--upgrade <rpm:file>: Upgrade or install a package file
  -F,--freshen <rpm:file>: Upgrade only already installed packages
  -e,--erase <package:package>: Remove a package
  -q,--query: Query packages
  -a,--all: Query all installed packages
  --info: Show package information
  -l,--list: List files in a package
  -f,--file <file:path>: Find the package owning a file
  -p,--package <rpm:file>: Query an uninstalled package file
  -c,--configfiles: List only configuration files
  -d,--docfiles: List only documentation files
  -R,--requires: List package dependencies
  --provides: List capabilities the package provides
  --whatprovides <capability>: Find packages providing a capability
  --whatrequires <capability>: Find packages requiring a capability
  --changelog: Show the package changelog
  --scripts: Show package scriptlets
  --last: Order packages by install time
  --qf,--queryformat <format>: Use this query output format
  -V,--verify: Verify installed packages
  -K,--checksig: Check package signatures
  --import <key:file>: Import a GPG public key
  --nodeps: Skip dependency checks
  --force: Replace packages and files
  --test: Do not install, only check
  --replacepkgs: Reinstall already installed packages
  --oldpackage: Allow downgrading
  -h,--hash: Print hash marks as progress
  -v,--verbose: Verbose output
  --root <dir:dir>: Use this directory as the root
  --rebuilddb: Rebuild the RPM database
  --version: Show the version

# ---------------------------------------------------------------- Arch
pacman @linux: Arch Linux package manager
  -S,--sync: Install or sync packages from repositories
  -R,--remove: Remove packages
  -Q,--query: Query the local package database
  -U,--upgrade: Install local or remote package files
  -F,--files: Query the files database
  -D,--database: Modify the package database
  -T,--deptest: Check dependencies
  -V,--version: Show the version
  -h,--help: Show help
  -y,--refresh: Download fresh package databases
  -u,--sysupgrade: Upgrade all out-of-date packages
  -s: Search with -S/-Q, or remove dependencies with -R
  --search: Search package names and descriptions
  --recursive: Also remove unneeded dependencies
  -n,--nosave: Also remove configuration files
  -i,--info: Show package information
  -l,--list: List files owned by a package
  -e,--explicit: List explicitly installed packages
  --deps: List packages installed as dependencies
  --nodeps: Skip dependency checks
  -t,--unrequired: List packages not required by others
  -m,--foreign: List packages not in the sync database
  -o,--owns <file:path>: Find the package that owns a file
  -k,--check: Check that package files exist
  -g,--groups: List packages in a group
  -c: Clean cache with -S, or cascade removal with -R
  --clean: Remove old packages from the cache
  --cascade: Remove packages and all that depend on them
  -w,--downloadonly: Download packages without installing
  -q,--quiet: Show less information
  -v,--verbose: Be verbose
  --needed: Do not reinstall up-to-date packages
  --noconfirm: Do not ask for confirmation
  --overwrite <glob>: Overwrite conflicting files
  --asdeps: Mark packages as dependencies
  --asexplicit: Mark packages as explicitly installed
  --print: Print targets instead of performing the operation
  -r,--root <dir:dir>: Set an alternate install root
  -b,--dbpath <dir:dir>: Set an alternate database location
  --color <when:{always|never|auto}>: Colorize the output
  [package:package]...

# ---------------------------------------------------------------- openSUSE / Alpine
zypper @linux: Package manager for openSUSE and SLES
  -n,--non-interactive: Do not ask anything
  --gpg-auto-import-keys: Trust and import new repository keys
  -q,--quiet: Suppress normal output
  -v,--verbose: Increase verbosity
  -h,--help: Show help
  -V,--version: Show the version
  install,in: Install packages
    -y,--no-confirm: Do not ask for confirmation
    --no-recommends: Do not install recommended packages
    -f,--force: Reinstall the package
    -d,--download-only: Only download packages
    <package:package>...
  remove,rm: Remove packages
    -u,--clean-deps: Also remove unneeded dependencies
    <package:package>...
  update,up: Update installed packages
    [package:package]...
  dist-upgrade,dup: Perform a distribution upgrade
  patch: Install needed patches
  list-updates,lu: List available updates
  list-patches,lp: List available patches
  search,se: Search for packages
    -i,--installed-only: Show only installed packages
    <term>...
  info,if: Show package information
    <package:package>...
  refresh,ref: Refresh repositories
  repos,lr: List repositories
  addrepo,ar: Add a repository
    <uri:url> <alias>
  removerepo,rr: Remove a repository
    <alias>
  modifyrepo,mr: Modify a repository
    -e,--enable: Enable the repository
    -d,--disable: Disable the repository
    <alias>
  clean,cc: Clean local caches
  verify,ve: Verify package dependencies
  what-provides,wp: Find packages providing a capability
    <capability>
  packages,pa: List all available packages
  locks,ll: List package locks
  addlock,al: Lock a package
    <package:package>
  removelock,rl: Remove a package lock
    <package:package>

apk @linux: Alpine Linux package manager
  -q,--quiet: Print less information
  -v,--verbose: Print more information
  -U,--update-cache: Update the index before running
  --no-cache: Do not use a local cache
  -X,--repository <url:url>: Use an additional repository
  --allow-untrusted: Install packages with untrusted signatures
  -h,--help: Show help
  -V,--version: Show the version
  add: Install packages
    -t,--virtual <name>: Install as a named virtual package
    -u,--upgrade: Upgrade packages and dependencies
    <package:package>...
  del: Remove packages
    -r,--rdepends: Also remove reverse dependencies
    <package:package>...
  update: Update repository indexes
  upgrade: Upgrade installed packages
    -a,--available: Allow downgrading to repository versions
  search: Search for packages
    -d,--description: Also search descriptions
    <pattern>...
  info: Show package information
    -L,--contents: List files in the package
    -d,--description: Show the description
    -R,--depends: List dependencies
    -r,--rdepends: List reverse dependencies
    -W,--who-owns <file:path>: Find the package owning a file
    [package:package]...
  list: List packages
    -I,--installed: List installed packages
    -u,--upgradable: List upgradable packages
  fix: Repair or upgrade installed packages
    <package:package>...
  cache: Manage the local package cache
    clean: Remove stale cached packages
    download: Download missing packages to the cache
    sync: Clean and download the cache
  version: Compare package versions
  policy: Show repository policy for packages
    <package:package>...
  stats: Show statistics about repositories and installs

# ---------------------------------------------------------------- Homebrew / Snap / Flatpak
brew @linux,macos: Homebrew package manager for macOS and Linux
  -v,--version: Show the Homebrew version
  -h,--help: Show help
  --prefix [formula:package]: Print the Homebrew prefix
  --cellar: Print the Homebrew Cellar path
  --cache: Print the Homebrew cache path
  --repository: Print the Homebrew repository path
  --caskroom: Print the Homebrew Caskroom path
  --env: Show the build environment Homebrew uses
  install: Install a formula or cask
    --cask: Treat arguments as casks
    --formula: Treat arguments as formulae
    -s,--build-from-source: Compile from source
    --HEAD: Install the HEAD version
    -f,--force: Install even if already installed
    -v,--verbose: Print verification and post-install steps
    -n,--dry-run: Show what would be installed
    -q,--quiet: Make some output quieter
    -d,--debug: Open a debug shell if the install fails
    -i,--interactive: Download and open a shell to build manually
    --ignore-dependencies: Skip installing dependencies
    --only-dependencies: Install only the dependencies
    --overwrite: Delete files that conflict when linking
    --appdir <dir:dir>: Target directory for cask applications
    --no-quarantine: Do not quarantine downloaded casks
    --adopt: Adopt existing app artifacts for casks
    <formula:package>...
  uninstall,remove,rm: Uninstall a formula or cask
    --cask: Treat arguments as casks
    --formula: Treat arguments as formulae
    --zap: Remove all files associated with a cask
    -f,--force: Remove all installed versions
    --ignore-dependencies: Ignore dependent formulae
    <formula:package>...
  reinstall: Uninstall and reinstall a formula or cask
    --cask: Treat arguments as casks
    --formula: Treat arguments as formulae
    -s,--build-from-source: Compile from source
    <formula:package>...
  update: Fetch the newest Homebrew and formulae
    -f,--force: Always do a slower, full update check
    -q,--quiet: Make some output quieter
    -v,--verbose: Print the directories checked and git output
  upgrade: Upgrade outdated formulae and casks
    --cask: Treat arguments as casks
    --formula: Treat arguments as formulae
    --greedy: Also upgrade auto-updating casks
    -s,--build-from-source: Compile from source
    -f,--force: Install even if checks fail
    -q,--quiet: Make some output quieter
    -v,--verbose: Print verification and post-install steps
    -n,--dry-run: Show what would be upgraded
    [formula:package]...
  outdated: List outdated formulae and casks
    --cask: Only list casks
    --formula: Only list formulae
    --greedy: Include auto-updating casks
    -q,--quiet: List only names of outdated packages
    -v,--verbose: Include detailed version information
    --json: Print output in JSON format
    [formula:package]...
  list,ls: List installed formulae and casks
    --cask: Only list casks
    --formula: Only list formulae
    --versions: Show version numbers
    --pinned: List only pinned formulae
    --full-name: Print fully-qualified formula names
    -1: Force one entry per line
    -l: List in long format
    -t: Sort by modification time
    -r: Reverse the sort order
    [formula:package]...
  search: Search for formulae and casks
    --cask: Only search casks
    --formula: Only search formulae
    --desc: Search descriptions as well as names
    <text>
  info,abv: Show information about a formula or cask
    --json: Print JSON output
    --installed: Show info for all installed formulae
    --cask: Treat arguments as casks
    --formula: Treat arguments as formulae
    --analytics: Show install analytics
    --github: Open the formula's source on GitHub
    [formula:package]...
  deps: Show dependencies of a formula
    --tree: Show dependencies as a tree
    --installed: Only list installed dependencies
    --direct: Show only direct dependencies
    --include-build: Include build-time dependencies
    --include-test: Include test dependencies
    <formula:package>...
  uses: Show formulae that depend on a formula
    --installed: Only list installed formulae
    --recursive: Resolve more than one level of dependencies
    <formula:package>...
  leaves: List installed formulae that nothing depends on
  autoremove: Remove unused dependency formulae
    -n,--dry-run: Show what would be removed
  cleanup: Remove stale lock files and old versions
    -n,--dry-run: Show what would be removed
    -s: Also scrub the cache
    --prune <days>: Remove cache older than this many days, or all
    [formula:package]...
  doctor,dr: Check the system for potential problems
  desc: Show a formula's description
    -s,--search: Search names and descriptions
    -n,--name: Search names only
    -d,--description: Search descriptions only
    <formula:package>...
  missing: Check installed formulae for missing dependencies
    [formula:package]...
  options: Show install options for a formula
    <formula:package>...
  livecheck: Check for newer upstream versions
    --installed: Check installed formulae and casks
    --newer-only: Show only outdated results
    [formula:package]...
  analytics: Control Homebrew's anonymous analytics
    [state:{on|off|state}]
  cat: Print a formula or cask's source
    <formula:package>
  tap-info: Show information about taps
    --installed: Show all installed taps
    [user/repo]...
  config: Show Homebrew and system configuration
  tap: Add a third-party repository
    [user/repo]
  untap: Remove a tapped repository
    -f,--force: Untap even if formulae from it are installed
    <user/repo>
  link,ln: Symlink a formula's files into the prefix
    --overwrite: Delete conflicting files
    -n,--dry-run: List files that would be linked
    -f,--force: Allow keg-only formulae to be linked
    <formula:package>...
  unlink: Remove a formula's symlinks from the prefix
    <formula:package>...
  pin: Prevent a formula from being upgraded
    <formula:package>...
  unpin: Allow a pinned formula to be upgraded
    <formula:package>...
  services: Manage background services
    list: List managed services
      --json: Print output in JSON format
    run: Run a service without registering it at login
      --all: Run all available services
      [formula:package]
    start: Start a service and register it at login
      --all: Start all available services
      [formula:package]
    stop: Stop a service and unregister it
      --all: Stop all running services
      [formula:package]
    restart: Restart a service
      --all: Restart all services
      [formula:package]
    info: Show information about a service
      --all: Show all services
      --json: Print output in JSON format
      [formula:package]
    cleanup: Remove unused services
  bundle: Install or manage dependencies from a Brewfile
    --file <file:file>: Use this Brewfile
    --global: Use the global Brewfile in your home directory
    install: Install everything in the Brewfile
      --no-upgrade: Do not upgrade outdated dependencies
    dump: Write installed packages to a Brewfile
      -f,--force: Overwrite an existing Brewfile
      --describe: Add a description comment for each entry
    check: Check whether the Brewfile is satisfied
    cleanup: Uninstall packages not in the Brewfile
      --force: Actually uninstall
    list: List entries in the Brewfile
    exec: Run a command in the Brewfile's environment
      <command:command> [args]...
  fetch: Download source packages for formulae
    <formula:package>...
  home,homepage: Open a formula's homepage
    [formula:package]
  edit: Open a formula in the editor
    [formula:package]
  log: Show the git log for a formula
    -n,--max-count <n:number>: Show at most this many commits
    --oneline: Show each commit on one line
    <formula:package>
  commands: List built-in and external commands
  shellenv: Print export statements for the shell

snap @linux: Manage snap packages
  --version: Show the snapd version
  -h,--help: Show help
  install: Install snaps
    --classic: Install with classic confinement
    --channel <channel>: Install from this channel
    --edge: Install from the edge channel
    --beta: Install from the beta channel
    --candidate: Install from the candidate channel
    --stable: Install from the stable channel
    --devmode: Install in development mode
    --dangerous: Install an unsigned local snap
    <snap:package>...
  remove: Remove snaps
    --purge: Do not save a snapshot of the data
    --revision <rev>: Remove only this revision
    <snap:package>...
  refresh: Update snaps
    --list: Show available updates
    --channel <channel>: Switch to this channel
    --hold [duration]: Hold automatic refreshes
    --unhold: Remove a refresh hold
    [snap:package]...
  revert: Revert a snap to its previous revision
    <snap:package>
  list: List installed snaps
    --all: Show all revisions
  find,search: Find snaps in the store
    <query>
  info: Show detailed information about a snap
    <snap:package>...
  run: Run a snap command
    <app>
  enable: Enable a snap
    <snap:package>
  disable: Disable a snap
    <snap:package>
  services: List services of installed snaps
    [snap:package]...
  start: Start services
    --enable: Also enable at boot
    <service:service>...
  stop: Stop services
    --disable: Also disable at boot
    <service:service>...
  restart: Restart services
    <service:service>...
  logs: Show logs of snap services
    -n <lines>: Number of lines to show
    -f: Follow the log
    <service:service>...
  connections: List interface connections
    [snap:package]
  connect: Connect a plug to a slot
    <plug> [slot]
  disconnect: Disconnect a plug from a slot
    <plug> [slot]
  changes: List system changes
  get: Print snap configuration
    <snap:package> [key]
  set: Change snap configuration
    <snap:package> <key=value>...
  alias: Set up a manual alias
    <app> <alias>
  aliases: List aliases
  version: Show version details

flatpak @linux: Manage Flatpak applications and runtimes
  --version: Show the version
  -h,--help: Show help
  --user: Work on the user installation
  --system: Work on the system installation
  -v,--verbose: Show debug information
  install: Install applications or runtimes
    -y,--assumeyes: Assume yes to all prompts
    --user: Install for the current user
    --system: Install system-wide
    --noninteractive: Produce minimal output
    [remote] <ref>...
  uninstall: Uninstall applications or runtimes
    -y,--assumeyes: Assume yes to all prompts
    --unused: Remove unused runtimes and extensions
    --delete-data: Delete application data
    --all: Remove everything
    [ref]...
  update: Update applications and runtimes
    -y,--assumeyes: Assume yes to all prompts
    [ref]...
  list: List installed applications and runtimes
    --app: List only applications
    --runtime: List only runtimes
  search: Search for applications in remotes
    <text>
  run: Run an application
    --command <command>: Command to run instead of the default
    <app> [args]...
  info: Show information about an installed app
    <ref>
  remotes: List remote repositories
  remote-add: Add a remote repository
    --if-not-exists: Do nothing if the remote exists
    <name> <location:url>
  remote-delete: Delete a remote repository
    <name>
  override: Override permissions for an application
    --reset: Remove existing overrides
    --show: Show existing overrides
    [app]
  ps: List running sandboxes
  kill: Stop a running application
    <app>
  history: Show the change history
  repair: Repair a Flatpak installation

# ---------------------------------------------------------------- JavaScript
npm: Node.js package manager
  -v,--version: Show the npm version
  -h,--help: Show help
  -w,--workspace <name>: Run in the context of a workspace
  -ws,--workspaces: Run in the context of all workspaces
  install,i,add: Install a package and its dependencies
    -D,--save-dev: Save as a devDependency
    -P,--save-prod: Save as a dependency (default)
    -O,--save-optional: Save as an optionalDependency
    -E,--save-exact: Save an exact version
    -g,--global: Install globally
    --no-save: Do not save to package.json
    --omit <type:{dev|optional|peer}>: Omit a dependency type
    --legacy-peer-deps: Ignore peer dependency conflicts
    -f,--force: Force fetching and overwriting
    --ignore-scripts: Do not run lifecycle scripts
    --dry-run: Show what would be done
    --prefer-offline: Prefer cached data
    [package:package]...
  ci,clean-install: Clean install from the lockfile
    --omit <type:{dev|optional|peer}>: Omit a dependency type
    --ignore-scripts: Do not run lifecycle scripts
    --legacy-peer-deps: Ignore peer dependency conflicts
  uninstall,remove,rm,r,un,unlink: Remove a package
    -g,--global: Remove a global package
    -D,--save-dev: Remove from devDependencies
    --no-save: Do not update package.json
    <package:package>...
  update,up,upgrade: Update packages
    -g,--global: Update global packages
    --save: Also update package.json
    [package:package]...
  outdated: Check for outdated packages
    -g,--global: Check global packages
    -a,--all: Show all outdated dependencies
    --long: Show extended information
    --json: Output JSON
    [package:package]...
  ls,list: List installed packages
    -g,--global: List global packages
    -a,--all: Show all dependencies
    --depth <depth:number>: Max depth of the tree
    --json: Output JSON
    --omit <type:{dev|optional|peer}>: Omit a dependency type
    [package:package]...
  run,run-script: Run a package.json script
    --if-present: Do not fail if the script is missing
    --silent: Suppress npm output
    -ws,--workspaces: Run in all workspaces
    <script> [args]...
  start: Run the start script
  stop: Run the stop script
  restart: Run the restart script
  test,t,tst: Run the test script
  init,create: Create a package.json file
    -y,--yes: Accept all defaults
    --scope <scope>: Create a scoped package
    [initializer]
  exec,x: Run a command from a package
    -c,--call <command>: Run a custom command
    --package <package:package>: Package to install
    -y,--yes: Install without prompting
    <command> [args]...
  publish: Publish a package to the registry
    --access <access:{public|restricted}>: Package access level
    --tag <tag>: Publish under this dist-tag
    --dry-run: Show what would be published
    --otp <code>: One-time password for 2FA
    [folder:dir]
  unpublish: Remove a package from the registry
    -f,--force: Allow unpublishing the whole package
    <package:package>
  pack: Create a tarball from a package
    --dry-run: Show what would be packed
    --pack-destination <dir:dir>: Directory to save the tarball
    [package:package]
  version: Bump the package version
    --no-git-tag-version: Do not create a git commit and tag
    --preid <id>: Prerelease identifier
    <newversion:{major|minor|patch|premajor|preminor|prepatch|prerelease|from-git}>
  audit: Run a security audit
    --audit-level <level:{info|low|moderate|high|critical}>: Minimum level to fail on
    --json: Output JSON
    --omit <type:{dev|optional|peer}>: Omit a dependency type
    fix: Install compatible updates for vulnerabilities
      --force: Allow breaking changes
      --dry-run: Show what would be done
    signatures: Verify registry signatures
  view,info,show,v: Show registry info about a package
    --json: Output JSON
    <package:package> [field]...
  search,find,s,se: Search the registry for packages
    --json: Output JSON
    <term>...
  link,ln: Symlink a package folder
    -g,--global: Link globally
    [package:package]
  explain,why: Explain why a package is installed
    <package:package>
  dedupe,ddp: Reduce duplication in the dependency tree
  prune: Remove extraneous packages
    --omit <type:{dev|optional|peer}>: Omit a dependency type
  rebuild,rb: Rebuild native packages
    [package:package]...
  cache: Manipulate the package cache
    clean: Delete all data from the cache
      --force: Required to clean the cache
    verify: Verify the cache contents
    ls: List cache entries
  config,c: Manage npm configuration
    set: Set a config value
      -g,--global: Set in the global config
      <key=value>...
    get: Print a config value
      <key>...
    delete: Delete a config key
      <key>...
    list,ls: Show all config values
      -l,--long: Show defaults too
      --json: Output JSON
    edit: Edit the config file
  login,adduser,add-user: Log in to a registry
    --registry <url:url>: Registry URL
    --scope <scope>: Associate with a scope
  logout: Log out of a registry
  whoami: Display the npm username
  doctor: Check the npm environment
  fund: Show funding information
  root: Print the node_modules folder
    -g,--global: Print the global folder
  prefix: Print the prefix folder
    -g,--global: Print the global prefix
  dist-tag: Manage distribution tags
    add: Add a tag to a version
      <package@version> <tag>
    rm: Remove a tag
      <package:package> <tag>
    ls: List tags
      [package:package]
  deprecate: Deprecate a version of a package
    <package:package> <message>
  owner: Manage package owners
    ls: List package owners
      <package:package>
    add: Add a package owner
      <user> <package:package>
    rm: Remove a package owner
      <user> <package:package>
  pkg: Manage package.json
    get: Print a field
      <field>...
    set: Set a field
      <field=value>...
    delete: Delete a field
      <field>...
  docs,home: Open package documentation
    [package:package]
  repo: Open the package repository page
    [package:package]
  bugs,issues: Open the package bug tracker
    [package:package]
  query: Query dependencies with CSS-like selectors
    <selector>
  sbom: Generate a software bill of materials
    --sbom-format <format:{cyclonedx|spdx}>: SBOM format
  shrinkwrap: Lock down dependency versions for publishing
  ping: Ping the npm registry
  token: Manage authentication tokens
    list: List tokens
    revoke: Revoke a token
      <id>
  help: Get help on npm
    [term]

npx: Run a command from a local or remote npm package
  -y,--yes: Install packages without prompting
  --no: Refuse to install missing packages
  -p,--package <package:package>: Package to install
  -c,--call <command>: Run a custom shell command
  -q,--quiet: Suppress output
  <command:package> [args]...

yarn: Yarn package manager
  -v,--version: Show the Yarn version
  -h,--help: Show help
  --cwd <dir:dir>: Run in this directory
  install: Install all dependencies
    --frozen-lockfile: Fail if the lockfile needs updating (v1)
    --immutable: Fail if the lockfile would change (Berry)
    --production: Do not install devDependencies (v1)
    --ignore-scripts: Do not run lifecycle scripts (v1)
    --check-cache: Verify cached archives (Berry)
  add: Add packages to dependencies
    -D,--dev: Add to devDependencies
    -P,--peer: Add to peerDependencies
    -O,--optional: Add to optionalDependencies
    -E,--exact: Use an exact version
    -T,--tilde: Use a tilde range
    <package:package>...
  remove: Remove packages
    <package:package>...
  upgrade: Upgrade packages (v1)
    -L,--latest: Ignore the version range in package.json
    [package:package]...
  up: Upgrade packages (Berry)
    -i,--interactive: Choose versions interactively
    <package:package>...
  upgrade-interactive: Interactively upgrade packages
    --latest: Use the latest versions (v1)
  run: Run a package.json script
    <script> [args]...
  dlx: Run a package in a temporary environment (Berry)
    -p,--package <package:package>: Package to install
    <command:package> [args]...
  create: Create a project from a create-* starter kit
    <starter-kit:package> [args]...
  init: Create a new package
    -y,--yes: Skip the questions (v1)
    -2: Initialize a Berry project (v1)
  why: Explain why a package is installed
    <package:package>
  info: Show information about a package
    <package:package> [field]
  list: List installed packages (v1)
    --depth <depth:number>: Max depth of the tree
    --pattern <pattern>: Filter by pattern
  outdated: Check for outdated packages (v1)
    [package:package]...
  audit: Run a security audit
  global: Manage global packages (v1)
    add: Install packages globally
      <package:package>...
    remove: Remove global packages
      <package:package>...
    list: List global packages
    upgrade: Upgrade global packages
      [package:package]...
    bin: Print the global bin folder
    dir: Print the global installation folder
  workspace: Run a command in a workspace
    <workspace> <command> [args]...
  workspaces: Manage workspaces
    info: Show workspace dependency tree (v1)
    foreach: Run a command in each workspace (Berry)
      -A,--all: Run on all workspaces
      -p,--parallel: Run in parallel
      -t,--topological: Run in topological order
      <command> [args]...
    list: List workspaces (Berry)
  cache: Manage the package cache
    clean: Clear the cache
    list: List cached packages (v1)
    dir: Print the cache folder (v1)
  config: Manage Yarn configuration
    get: Print a config value
      <key>
    set: Set a config value
      <key> <value>
    list: List config values (v1)
    delete: Delete a config value (v1)
      <key>
    unset: Unset a config value (Berry)
      <key>
  set: Configure Yarn itself (Berry)
    version: Set the Yarn version for the project
      <version:{stable|canary|classic}>
  link: Link a package folder
    [package:package]
  unlink: Unlink a package folder
    [package:package]
  pack: Create a tarball of the package
  publish: Publish a package to the registry
  version: Update the package version
  dedupe: Deduplicate dependencies (Berry)
  bin: Print the bin folder
  test: Run the test script
  exec: Run a shell command (Berry)
    <command> [args]...
  node: Run node with the Yarn environment (Berry)
    [args]...
  plugin: Manage Yarn plugins (Berry)
    import: Download and activate a plugin
      <name>
    list: List available plugins
    remove: Remove a plugin
      <name>

pnpm: Fast, disk-efficient package manager
  -v,--version: Show the pnpm version
  -h,--help: Show help
  -r,--recursive: Run in every workspace package
  -F,--filter <selector>: Restrict to matching packages
  -w,--workspace-root: Run on the workspace root
  -C,--dir <dir:dir>: Run as if started in this directory
  install,i: Install all dependencies
    -P,--prod: Install only production dependencies
    -D,--dev: Install only devDependencies
    --no-optional: Skip optionalDependencies
    --frozen-lockfile: Fail if the lockfile needs updating
    --lockfile-only: Only update the lockfile
    --offline: Use only packages in the store
    --prefer-offline: Prefer cached data
    --force: Force reinstall dependencies
  add: Add packages to dependencies
    -D,--save-dev: Add to devDependencies
    -P,--save-prod: Add to dependencies
    -O,--save-optional: Add to optionalDependencies
    -E,--save-exact: Use an exact version
    --save-peer: Add to peerDependencies
    -g,--global: Install globally
    <package:package>...
  remove,rm,uninstall,un: Remove packages
    -g,--global: Remove global packages
    -D,--save-dev: Remove only from devDependencies
    <package:package>...
  update,up,upgrade: Update packages
    -L,--latest: Ignore the version range in package.json
    -i,--interactive: Choose updates interactively
    -g,--global: Update global packages
    [package:package]...
  run: Run a package.json script
    --if-present: Do not fail if the script is missing
    --parallel: Run in all packages ignoring order
    <script> [args]...
  exec: Run a shell command in the project
    <command> [args]...
  dlx: Run a package in a temporary environment
    <command:package> [args]...
  create: Create a project from a create-* starter kit
    <starter-kit:package> [args]...
  test,t: Run the test script
  start: Run the start script
  init: Create a package.json file
  list,ls: List installed packages
    --depth <depth:number>: Max depth of the tree
    -P,--prod: Show only production dependencies
    -D,--dev: Show only devDependencies
    -g,--global: List global packages
    --json: Output JSON
    [package:package]...
  outdated: Check for outdated packages
    [package:package]...
  why: Explain why a package is installed
    <package:package>
  audit: Run a security audit
    --fix: Add overrides to fix vulnerabilities
    --audit-level <level:{low|moderate|high|critical}>: Minimum level to fail on
  link,ln: Link a local package
    <dir:dir>
  unlink: Unlink a package
    [package:package]...
  rebuild,rb: Rebuild packages
    [package:package]...
  prune: Remove extraneous packages
  dedupe: Deduplicate dependencies
  publish: Publish a package to the registry
    --access <access:{public|restricted}>: Package access level
    --tag <tag>: Publish under this dist-tag
    --dry-run: Show what would be published
    --no-git-checks: Skip git checks
  pack: Create a tarball from a package
  store: Manage the package store
    path: Print the store path
    status: Check for modified packages in the store
    prune: Remove unreferenced packages
    add: Add packages to the store
      <package:package>...
  env: Manage Node.js versions
    use: Install and activate a Node.js version
      -g,--global: Set the version globally
      <version>
    remove: Remove a Node.js version
      -g,--global: Remove a global version
      <version>
    list: List installed Node.js versions
  import: Generate a lockfile from another manager's lockfile
  deploy: Deploy a package from a workspace
    <target:dir>
  patch: Prepare a package for patching
    <package:package>
  patch-commit: Commit a prepared patch
    <dir:dir>
  fetch: Fetch packages from the lockfile into the store
  root: Print the node_modules folder
  bin: Print the bin folder
  setup: Set up pnpm in the shell

bun: Fast JavaScript runtime, bundler and package manager
  -v,--version: Show the Bun version
  -h,--help: Show help
  --watch: Restart when files change
  --hot: Enable hot reloading
  run: Run a file or package.json script
    --watch: Restart when files change
    --hot: Enable hot reloading
    --bun: Force the Bun runtime for node scripts
    <script:file> [args]...
  install,i: Install all dependencies
    -p,--production: Skip devDependencies
    --frozen-lockfile: Fail if the lockfile needs updating
    -g,--global: Install globally
    --dry-run: Show what would be done
    --force: Reinstall all dependencies
  add,a: Add packages to dependencies
    -d,--dev: Add to devDependencies
    --optional: Add to optionalDependencies
    --exact: Use an exact version
    -g,--global: Install globally
    <package:package>...
  remove,rm: Remove packages
    -g,--global: Remove global packages
    <package:package>...
  update: Update packages
    --latest: Ignore the version range in package.json
    [package:package]...
  outdated: Check for outdated packages
  link: Link a local package
    [package:package]
  unlink: Unlink a local package
  pm: Package manager utilities
    ls: List installed packages
    bin: Print the bin folder
    cache: Print or clear the cache
  test: Run tests
    --watch: Rerun when files change
    -t,--test-name-pattern <pattern>: Run tests matching a pattern
    --coverage: Generate a coverage report
    --bail: Stop after the first failure
    --timeout <ms:number>: Per-test timeout
    [path:path]...
  build: Bundle files
    --outdir <dir:dir>: Output directory
    --outfile <file:path>: Output file
    --target <target:{browser|bun|node}>: Target environment
    --minify: Minify the output
    --sourcemap: Generate source maps
    --compile: Compile a standalone executable
    --watch: Rebuild when files change
    <entrypoint:file>...
  x: Run a package binary, installing it if needed
    <command:package> [args]...
  init: Start an empty Bun project
    -y,--yes: Accept all defaults
  create,c: Create a project from a template
    <template> [dir:dir]
  upgrade: Upgrade Bun itself
    --canary: Upgrade to the canary build
  publish: Publish a package to the registry
  repl: Start an interactive REPL
  exec: Run a shell script with the Bun shell
    <script>
  [file:file]

bunx: Run an npm package binary with Bun
  <command:package> [args]...

deno: Secure JavaScript and TypeScript runtime
  -V,--version: Show the Deno version
  -h,--help: Show help
  run: Run a JavaScript or TypeScript program
    -A,--allow-all: Allow all permissions
    -R,--allow-read: Allow file system read access
    -W,--allow-write: Allow file system write access
    -N,--allow-net: Allow network access
    -E,--allow-env: Allow environment access
    --allow-run: Allow running subprocesses
    --allow-ffi: Allow loading dynamic libraries
    --allow-sys: Allow system information access
    --watch: Restart when files change
    --check: Type-check modules
    --env-file <file:file>: Load environment variables from a file
    --inspect: Enable the inspector
    <script:file> [args]...
  serve: Run a server defined by a default export
    --port <port:port>: Port to listen on
    --host <host:host>: Host to listen on
    --watch: Restart when files change
    <script:file>
  task: Run a task from deno.json or package.json
    <task> [args]...
  test: Run tests
    -A,--allow-all: Allow all permissions
    --filter <pattern>: Run tests matching a pattern
    --watch: Rerun when files change
    --coverage <dir:dir>: Collect coverage into a directory
    --fail-fast: Stop after the first failure
    [files:path]...
  fmt: Format source files
    --check: Check if files are formatted
    [files:path]...
  lint: Lint source files
    --fix: Fix lint problems
    [files:path]...
  check: Type-check without running
    [files:file]...
  compile: Compile a script into an executable
    -o,--output <file:path>: Output file
    --target <target>: Target platform triple
    -A,--allow-all: Allow all permissions
    <script:file>
  install,i: Install dependencies or a global script
    -g,--global: Install a script globally
    [package:package]...
  add: Add dependencies to deno.json
    -D,--dev: Add as a dev dependency
    <package:package>...
  remove,rm: Remove dependencies
    <package:package>...
  uninstall: Uninstall a dependency or global script
    -g,--global: Uninstall a global script
    <name:package>
  outdated: Check for outdated dependencies
    -u,--update: Update outdated dependencies
  info: Show module information
    [module]
  doc: Show documentation for a module
    [module]
  repl: Start an interactive REPL
  eval: Evaluate a script
    <code>
  bench: Run benchmarks
    [files:path]...
  coverage: Print a coverage report
    <dir:dir>
  init: Initialize a new project
    --lib: Generate a library project
    --serve: Generate a server project
  upgrade: Upgrade Deno itself
  publish: Publish to the JSR registry
    --dry-run: Show what would be published
  jupyter: Deno kernel for Jupyter notebooks
    --install: Install the kernel
  clean: Remove the cache directory
  completions: Generate shell completions
    <shell:{bash|fish|powershell|zsh|fig}>

node: Server-side JavaScript runtime
  -v,--version: Print the Node.js version
  -h,--help: Show help
  -e,--eval <script>: Evaluate a script
  -p,--print <script>: Evaluate a script and print the result
  -c,--check: Check syntax without executing
  -i,--interactive: Open the REPL even if stdin is not a terminal
  -r,--require <module>: Preload a CommonJS module
  --import <module>: Preload an ES module
  --inspect: Enable the inspector
  --inspect-brk: Enable the inspector and break on start
  --watch: Restart when files change
  --env-file <file:file>: Load environment variables from a file
  --test: Run the built-in test runner
  --run <script>: Run a package.json script
  --input-type <type:{module|commonjs}>: Module type for --eval or stdin
  --enable-source-maps: Use source maps for stack traces
  --no-warnings: Silence all process warnings
  --trace-warnings: Print stack traces for warnings
  --max-old-space-size <mb:number>: Max V8 old space size in MB
  [script:file] [args]...

nvm @linux,macos: Node Version Manager
  install: Download and install a Node.js version
    --lts: Install the latest LTS version
    --latest-npm: Also install the latest npm
    --reinstall-packages-from <version>: Reinstall global packages from a version
    [version]
  uninstall: Uninstall a Node.js version
    <version>
  use: Use a Node.js version in this shell
    --lts: Use the latest LTS version
    --silent: Silence output
    [version]
  ls,list: List installed versions
  ls-remote,list-remote: List versions available to install
    --lts: Show only LTS versions
  current: Print the active version
  alias: Set an alias for a version
    <name> <version>
  unalias: Remove an alias
    <name>
  run: Run a script with a Node.js version
    <version> [args]...
  exec: Run a command with a Node.js version
    <version> <command:command> [args]...
  which: Print the path to a version's node
    [version]
  deactivate: Undo nvm effects on the shell
  version: Resolve a version description
    <version>
  cache: Manage the nvm cache
    dir: Print the cache directory
    clear: Clear the cache

tsc: TypeScript compiler
  -p,--project <path:path>: Compile the project in this tsconfig
  -b,--build: Build a project and its references
  -w,--watch: Watch input files
  --init: Create a tsconfig.json
  --noEmit: Do not emit output files
  --outDir <dir:dir>: Output directory
  --target <target>: ECMAScript target version
  --module <module>: Module system for generated code
  --strict: Enable all strict type-checking options
  -d,--declaration: Generate .d.ts files
  --sourceMap: Generate source map files
  --listFiles: Print files read during compilation
  --showConfig: Print the final configuration
  --pretty: Stylize errors and messages
  -v,--version: Print the compiler version
  -h,--help: Show help
  [files:file]...

eslint: Pluggable JavaScript linter
  --fix: Automatically fix problems
  --fix-dry-run: Show fixes without saving them
  -c,--config <file:file>: Use this configuration file
  -f,--format <format>: Output format
  -o,--output-file <file:path>: Write the report to a file
  --max-warnings <n:number>: Fail when warnings exceed this
  --quiet: Report errors only
  --cache: Only check changed files
  --no-ignore: Disable ignore files and patterns
  --print-config <file:file>: Print the config for a file
  --debug: Output debugging information
  -v,--version: Print the version
  -h,--help: Show help
  [files:path]...

prettier: Opinionated code formatter
  -w,--write: Format files in place
  -c,--check: Check whether files are formatted
  -l,--list-different: Print files that differ from formatting
  --config <file:file>: Path to a configuration file
  --ignore-path <file:file>: Path to an ignore file
  --cache: Only format changed files
  --log-level <level:{silent|error|warn|log|debug}>: Log level
  -v,--version: Print the version
  -h,--help: Show help
  [files:path]...

pm2: Production process manager for Node.js
  start: Start an app or ecosystem file
    -n,--name <name>: Name of the process
    -i,--instances <n:number>: Number of instances to launch
    --watch: Restart on file changes
    --interpreter <path:file>: Interpreter to use
    --env <env>: Ecosystem environment to use
    <script:file> [args]...
  stop: Stop a process
    <app>
  restart: Restart a process
    <app>
  reload: Zero-downtime reload of a process
    <app>
  delete,del: Stop and remove a process
    <app>
  list,ls,l,status: List processes
  logs: Stream process logs
    --lines <n:number>: Number of lines to show
    --err: Show only error logs
    --out: Show only standard output
    [app]
  flush: Empty all log files
  monit: Open the terminal monitor
  describe,show: Show process details
    <app>
  save: Save the process list for resurrection
  resurrect: Restore saved processes
  startup: Generate a boot startup script
  unstartup: Remove the boot startup script
  kill: Kill the pm2 daemon
  update: Update the in-memory pm2

# ---------------------------------------------------------------- Python
pip,pip3: Python package installer
  -V,--version: Show the pip version
  -h,--help: Show help
  -q,--quiet: Give less output
  -v,--verbose: Give more output
  --proxy <proxy:url>: Use a proxy server
  --python <python:file>: Run pip against this Python
  --no-cache-dir: Disable the cache
  install: Install packages
    -r,--requirement <file:file>: Install from a requirements file
    -U,--upgrade: Upgrade packages to the newest version
    -e,--editable <path:path>: Install a project in editable mode
    --user: Install into the user site directory
    --no-deps: Do not install dependencies
    --force-reinstall: Reinstall packages even if up to date
    -t,--target <dir:dir>: Install packages into this directory
    -i,--index-url <url:url>: Base URL of the package index
    --extra-index-url <url:url>: Additional package index URL
    -c,--constraint <file:file>: Constrain versions using a file
    --pre: Include pre-release versions
    --dry-run: Do not actually install anything
    --break-system-packages: Allow modifying an externally managed Python
    --upgrade-strategy <strategy:{eager|only-if-needed}>: How to upgrade dependencies
    --no-build-isolation: Disable build isolation
    --no-binary <packages>: Do not use binary wheels
    --only-binary <packages>: Only use binary wheels
    --prefix <dir:dir>: Installation prefix
    [package:package]...
  uninstall: Uninstall packages
    -y,--yes: Do not ask for confirmation
    -r,--requirement <file:file>: Uninstall packages in a requirements file
    --break-system-packages: Allow modifying an externally managed Python
    <package:package>...
  list: List installed packages
    -o,--outdated: List outdated packages
    -u,--uptodate: List up-to-date packages
    -e,--editable: List editable projects
    -l,--local: Skip globally installed packages in a virtualenv
    --user: Only list user-site packages
    --not-required: List packages no others depend on
    --format <format:{columns|freeze|json}>: Output format
  show: Show information about installed packages
    -f,--files: Show the full list of installed files
    <package:package>...
  freeze: Output installed packages in requirements format
    --all: Include pip, setuptools and wheel
    -l,--local: Skip globally installed packages in a virtualenv
    --user: Only list user-site packages
    --exclude <package:package>: Exclude a package from the output
  download: Download packages
    -d,--dest <dir:dir>: Download into this directory
    -r,--requirement <file:file>: Download from a requirements file
    --no-deps: Do not download dependencies
    [package:package]...
  wheel: Build wheels from requirements
    -w,--wheel-dir <dir:dir>: Build wheels into this directory
    -r,--requirement <file:file>: Build from a requirements file
    --no-deps: Do not build dependencies
    [package:package]...
  check: Verify installed packages have compatible dependencies
  config: Manage pip configuration
    --global: Use the system-wide config file
    --user: Use the user config file
    --site: Use the environment config file
    list: List active configuration
    get: Get a configuration value
      <name>
    set: Set a configuration value
      <name> <value>
    unset: Unset a configuration value
      <name>
    edit: Edit the configuration file
    debug: List config files and values
  cache: Inspect and manage the wheel cache
    dir: Show the cache directory
    info: Show cache information
    list: List cached wheels
      [pattern]
    remove: Remove matching wheels from the cache
      <pattern>
    purge: Remove all items from the cache
  index: Inspect package index information
    versions: List available versions of a package
      <package:package>
  inspect: Report the Python environment as JSON
  hash: Compute hashes of package archives
    <file:file>...
  debug: Show information useful for debugging
  completion: Print a shell completion script
    -b,--bash: Bash completion
    -z,--zsh: Zsh completion
    -f,--fish: Fish completion
    -p,--powershell: PowerShell completion
  help: Show help for commands
    [command]

pipx: Install and run Python applications in isolated environments
  --version: Print the pipx version
  -h,--help: Show help
  install: Install a package in an isolated environment
    --force: Reinstall even if already installed
    --python <python:file>: Python to use for the environment
    --include-deps: Also expose apps of dependencies
    --pip-args <args>: Arguments to pass to pip
    <package:package>...
  uninstall: Uninstall a package
    <package:package>
  upgrade: Upgrade a package
    <package:package>
  upgrade-all: Upgrade all packages
  reinstall: Reinstall a package
    <package:package>
  reinstall-all: Reinstall all packages
  uninstall-all: Uninstall all packages
  list: List installed packages
    --short: Show only names and versions
    --json: Output JSON
  run: Run an app in a temporary environment
    --spec <spec>: Package to install the app from
    --python <python:file>: Python to use for the environment
    <app:package> [args]...
  inject: Install packages into an existing environment
    <package:package> <dependencies:package>...
  runpip: Run pip in a package's environment
    <package:package> [args]...
  ensurepath: Add the pipx bin directory to PATH
  environment: Print pipx environment variables
  completions: Print shell completion instructions

python,python3: Python interpreter
  -c <command>: Run a program passed as a string
  -m <module>: Run a library module as a script
  -V,--version: Print the Python version
  -h,--help: Show help
  -i: Inspect interactively after running the script
  -u: Unbuffered stdout and stderr
  -B: Do not write .pyc files
  -O: Remove assert and __debug__ statements
  -OO: Also remove docstrings
  -E: Ignore PYTHON* environment variables
  -I: Run in isolated mode
  -s: Do not add the user site directory to sys.path
  -S: Do not import the site module
  -q: Do not print version messages in interactive mode
  -v: Trace import statements
  -W <arg>: Set a warning control
  -X <option>: Set an implementation-specific option
  -b: Warn about str and bytes comparisons
  -P: Do not prepend the script directory to sys.path
  [script:file] [args]...

pyenv @linux,macos: Simple Python version management
  install: Install a Python version
    -l,--list: List available versions
    -f,--force: Install even if already installed
    -s,--skip-existing: Skip if already installed
    -v,--verbose: Verbose mode
    [version]...
  uninstall: Uninstall a Python version
    -f,--force: Do not prompt
    <version>...
  versions: List installed Python versions
    --bare: List only version names
  version: Show the active Python version
  global: Set or show the global Python version
    [version]...
  local: Set or show the local Python version
    --unset: Remove the local version
    [version]...
  shell: Set or show the shell-specific Python version
    --unset: Remove the shell version
    [version]
  which: Show the full path to an executable
    <command:command>
  whence: List versions that contain an executable
    <command:command>
  exec: Run an executable with the selected Python
    <command:command> [args]...
  rehash: Rehash pyenv shims
  root: Print the pyenv root directory
  prefix: Print the prefix of a Python version
    [version]
  init: Configure the shell environment for pyenv
  commands: List all pyenv commands
  update: Update pyenv and its plugins
  virtualenv: Create a virtualenv from a Python version
    [version] <name>
  virtualenvs: List virtualenvs
  activate: Activate a virtualenv
    <name>

poetry: Python dependency management and packaging
  -V,--version: Print the Poetry version
  -h,--help: Show help
  -q,--quiet: Do not output any message
  -v,--verbose: Increase verbosity
  -n,--no-interaction: Do not ask any interactive question
  -C,--directory <dir:dir>: Run as if started in this directory
  --no-ansi: Disable ANSI output
  new: Create a new Python project
    --src: Use the src layout
    --name <name>: Package name
    <path:dir>
  init: Create a pyproject.toml interactively
    --name <name>: Package name
  install: Install project dependencies
    --no-root: Do not install the root package
    --with <groups>: Include optional dependency groups
    --without <groups>: Exclude dependency groups
    --only <groups>: Only install these dependency groups
    --sync: Remove packages not in the lock file
    -E,--extras <extras>: Install extras
    --all-extras: Install all extras
    --dry-run: Show what would be done
  sync: Sync the environment with the lock file
    --with <groups>: Include optional dependency groups
    --without <groups>: Exclude dependency groups
    --only <groups>: Only sync these dependency groups
  add: Add dependencies to pyproject.toml
    -G,--group <group>: Add to this dependency group
    -D,--dev: Add to the dev group
    --optional: Add as an optional dependency
    -E,--extras <extras>: Extras to activate
    --dry-run: Show what would be done
    --lock: Only update the lock file
    <package:package>...
  remove,rm: Remove dependencies
    -G,--group <group>: Remove from this dependency group
    -D,--dev: Remove from the dev group
    --dry-run: Show what would be done
    <package:package>...
  update: Update dependencies to the latest versions
    --dry-run: Show what would be done
    --lock: Only update the lock file
    --with <groups>: Include optional dependency groups
    --only <groups>: Only update these dependency groups
    [package:package]...
  lock: Lock dependencies without installing
    --regenerate: Ignore the existing lock file
  show: Show information about packages
    -t,--tree: Show dependencies as a tree
    -o,--outdated: Show only outdated packages
    -l,--latest: Show the latest version
    -T,--top-level: Show only top-level dependencies
    --only <groups>: Only show these dependency groups
    [package:package]
  run: Run a command in the virtualenv
    <command:command> [args]...
  shell: Spawn a shell in the virtualenv (plugin in 2.x)
  build: Build source and wheel archives
    -f,--format <format:{sdist|wheel}>: Limit to a format
  publish: Publish the package to a repository
    -r,--repository <repo>: Repository to publish to
    --build: Build before publishing
    --dry-run: Do everything except upload
    -u,--username <user>: Repository username
    -p,--password <password>: Repository password
  check: Validate pyproject.toml
  config: Manage Poetry configuration
    --list: List configuration settings
    --unset: Remove a setting
    --local: Set the config for this project only
    [key] [value]...
  env: Interact with Poetry virtualenvs
    info: Show environment information
      -p,--path: Show only the environment path
    list: List environments for the project
      --full-path: Show full paths
    remove: Remove environments
      --all: Remove all environments
      [python]...
    use: Activate or create an environment
      <python>
    activate: Print the command to activate the environment
  version: Show or bump the project version
    -s,--short: Print only the version
    --dry-run: Do not update pyproject.toml
    [rule:{patch|minor|major|prepatch|preminor|premajor|prerelease}]
  export: Export the lock file to another format
    -f,--format <format:{requirements.txt|constraints.txt}>: Export format
    -o,--output <file:path>: Output file
    --without-hashes: Exclude hashes
    --with <groups>: Include optional dependency groups
  search: Search for packages on remote repositories
    <tokens>...
  self: Manage the Poetry installation
    update: Update Poetry
      --preview: Allow prerelease versions
    add: Add a plugin to Poetry
      <package:package>...
    remove: Remove a plugin from Poetry
      <package:package>...
    show: Show packages in Poetry's environment
  cache: Manage Poetry's cache
    list: List cache sources
    clear: Clear a cache
      --all: Clear all entries
      <cache>
  source: Manage package sources
    add: Add a package source
      --priority <priority:{primary|supplemental|explicit}>: Source priority
      <name> <url:url>
    remove: Remove a package source
      <name>
    show: Show configured sources
      [name]...

uv: Fast Python package and project manager
  -V,--version: Print the uv version
  -h,--help: Show help
  -q,--quiet: Use quiet output
  -v,--verbose: Use verbose output
  -n,--no-cache: Avoid reading from or writing to the cache
  --offline: Disable network access
  --directory <dir:dir>: Change to this directory first
  --project <dir:dir>: Run within this project directory
  init: Create a new project
    --lib: Create a library project
    --app: Create an application project
    --package: Set up the project as a package
    --script: Create a script with inline metadata
    -p,--python <version>: Python version to use
    --name <name>: Project name
    [path:dir]
  add: Add dependencies to the project
    --dev: Add to the development dependency group
    --group <group>: Add to this dependency group
    --optional <extra>: Add to an optional extra
    -r,--requirements <file:file>: Add from a requirements file
    --editable: Add as an editable dependency
    --frozen: Do not update the lock file
    --script <file:file>: Add to a script's inline metadata
    <package:package>...
  remove: Remove dependencies from the project
    --dev: Remove from the development dependency group
    --group <group>: Remove from this dependency group
    <package:package>...
  sync: Update the environment to match the lock file
    --frozen: Sync without updating the lock file
    --locked: Assert the lock file is up to date
    --no-dev: Omit the development dependency group
    --all-extras: Include all optional extras
    --extra <extra>: Include an optional extra
    --group <group>: Include a dependency group
    --all-groups: Include all dependency groups
    -p,--python <version>: Python interpreter to use
  lock: Update the lock file
    -U,--upgrade: Allow package upgrades
    -P,--upgrade-package <package:package>: Allow upgrading one package
    --check: Check if the lock file is up to date
  run: Run a command or script in the project environment
    --with <package:package>: Run with additional packages
    -p,--python <version>: Python interpreter to use
    --no-project: Do not use the project environment
    --script: Run as a PEP 723 script
    --frozen: Run without updating the lock file
    --env-file <file:file>: Load environment variables from a file
    <command:command> [args]...
  tree: Display the project's dependency tree
    -d,--depth <depth:number>: Maximum display depth
    --outdated: Show the latest available version
    --invert: Show reverse dependencies
  venv: Create a virtual environment
    -p,--python <version>: Python interpreter to use
    --seed: Install seed packages like pip
    --prompt <prompt>: Prompt prefix for the environment
    [path:dir]
  export: Export the lock file to another format
    --format <format:{requirements-txt|pylock.toml}>: Export format
    -o,--output-file <file:path>: Write output to a file
    --no-hashes: Omit hashes
  build: Build source and wheel distributions
    --sdist: Build only a source distribution
    --wheel: Build only a wheel
    -o,--out-dir <dir:dir>: Output directory
    [src:dir]
  publish: Upload distributions to an index
    --index <index>: Index to publish to
    -t,--token <token>: Token for the upload
    [files:file]...
  version: Read or update the project version
    --bump <part:{major|minor|patch|alpha|beta|rc|post|dev|stable}>: Bump the version
  python: Manage Python installations
    install: Install Python versions
      [version]...
    uninstall: Uninstall Python versions
      <version>...
    list: List available Python installations
      --only-installed: Only show installed versions
    find: Find an installed Python interpreter
      [version]
    pin: Pin the project's Python version
      <version>
    dir: Show the Python installation directory
  pip: Pip-compatible interface
    install: Install packages into an environment
      -r,--requirements <file:file>: Install from a requirements file
      -e,--editable <path:path>: Install a project in editable mode
      -U,--upgrade: Allow package upgrades
      --system: Install into the system Python
      -p,--python <version>: Python interpreter to use
      [package:package]...
    uninstall: Uninstall packages
      --system: Use the system Python
      <package:package>...
    list: List installed packages
      --outdated: List outdated packages
      --format <format:{columns|freeze|json}>: Output format
    freeze: List packages in requirements format
    show: Show information about packages
      <package:package>...
    tree: Show the dependency tree
    check: Verify installed packages are compatible
    compile: Compile requirements into a lock file
      -o,--output-file <file:path>: Write output to a file
      -U,--upgrade: Allow package upgrades
      --universal: Resolve for all platforms
      <src:file>...
    sync: Sync an environment with a requirements file
      <src:file>...
  tool: Run and install Python command-line tools
    run: Run a tool in a temporary environment
      --from <package:package>: Package that provides the tool
      --with <package:package>: Run with additional packages
      <command:package> [args]...
    install: Install a tool
      --with <package:package>: Install additional packages
      --force: Overwrite existing executables
      <package:package>
    uninstall: Uninstall tools
      --all: Uninstall all tools
      [name:package]...
    upgrade: Upgrade installed tools
      --all: Upgrade all tools
      [name:package]...
    list: List installed tools
    update-shell: Add the tool bin directory to PATH
    dir: Show the tools directory
  cache: Manage the uv cache
    clean: Clear the cache
      [package:package]...
    prune: Remove unused cache entries
    dir: Show the cache directory
  self: Manage the uv executable
    update: Update uv to the latest version
  generate-shell-completion: Generate shell completion
    <shell:{bash|elvish|fish|nushell|powershell|zsh}>
  help: Show help for a command
    [command]

uvx: Run a Python tool in a temporary environment
  --from <package:package>: Package that provides the tool
  --with <package:package>: Run with additional packages
  -p,--python <version>: Python interpreter to use
  <command:package> [args]...

conda: Package and environment manager
  -V,--version: Show the conda version
  -h,--help: Show help
  create: Create a new environment
    -n,--name <env>: Name of the environment
    -p,--prefix <path:dir>: Full path to the environment
    -c,--channel <channel>: Additional channel to search
    -y,--yes: Do not ask for confirmation
    --clone <env>: Clone an existing environment
    --file <file:file>: Read packages from a file
    --override-channels: Do not search default channels
    [package:package]...
  install: Install packages into an environment
    -n,--name <env>: Name of the environment
    -p,--prefix <path:dir>: Full path to the environment
    -c,--channel <channel>: Additional channel to search
    -y,--yes: Do not ask for confirmation
    --file <file:file>: Read packages from a file
    --update-deps: Update dependencies
    --dry-run: Show what would be done
    [package:package]...
  remove,uninstall: Remove packages from an environment
    -n,--name <env>: Name of the environment
    -p,--prefix <path:dir>: Full path to the environment
    --all: Remove all packages, i.e. the environment
    -y,--yes: Do not ask for confirmation
    [package:package]...
  update,upgrade: Update packages
    -n,--name <env>: Name of the environment
    --all: Update all installed packages
    -y,--yes: Do not ask for confirmation
    [package:package]...
  list: List installed packages
    -n,--name <env>: Name of the environment
    -e,--export: Output a requirements string
    --explicit: List explicitly with URLs
    [regex]
  search: Search for packages
    -c,--channel <channel>: Additional channel to search
    <spec>
  info: Display information about the installation
    -e,--envs: List all environments
    -a,--all: Show all information
  activate: Activate an environment
    [env]
  deactivate: Deactivate the current environment
  run: Run a command in an environment
    -n,--name <env>: Name of the environment
    -p,--prefix <path:dir>: Full path to the environment
    --live-stream: Display output live
    <command:command> [args]...
  env: Manage environments
    list: List environments
    create: Create an environment from a file
      -f,--file <file:file>: Environment definition file
      -n,--name <env>: Name of the environment
    export: Export an environment
      -n,--name <env>: Name of the environment
      --from-history: Only include explicitly requested packages
      --no-builds: Remove build specifications
      -f,--file <file:path>: Write to this file
    remove: Remove an environment
      -n,--name <env>: Name of the environment
    update: Update an environment from a file
      -f,--file <file:file>: Environment definition file
      --prune: Remove packages not in the file
  config: Modify configuration values
    --show [key]: Show configuration values
    --get [key]: Get a configuration value
    --set <key>: Set a key to a value
    --add <key>: Add a value to a list key
    --append <key>: Append a value to a list key
    --prepend <key>: Prepend a value to a list key
    --remove <key>: Remove a value from a list key
    --remove-key <key>: Remove a configuration key
  clean: Remove unused packages and caches
    -a,--all: Remove everything
    -p,--packages: Remove unused packages
    -t,--tarballs: Remove cached tarballs
    -i,--index-cache: Remove the index cache
    -y,--yes: Do not ask for confirmation
  init: Initialize conda for shell interaction
    [shell:{bash|fish|powershell|tcsh|xonsh|zsh}]

pytest: Python testing framework
  -k <expression>: Run tests matching an expression
  -m <markexpr>: Run tests matching a mark expression
  -x,--exitfirst: Stop after the first failure
  --maxfail <n:number>: Stop after this many failures
  -v,--verbose: Increase verbosity
  -q,--quiet: Decrease verbosity
  -s: Disable output capturing
  --lf,--last-failed: Rerun only tests that failed last time
  --ff,--failed-first: Run failed tests first
  --pdb: Start the debugger on failures
  --tb <style:{auto|long|short|line|native|no}>: Traceback print mode
  --co,--collect-only: Only collect tests, do not run them
  --durations <n:number>: Show the slowest test durations
  -r <chars>: Show an extra test summary
  -p <plugin>: Load or disable a plugin
  -c <file:file>: Load configuration from a file
  --rootdir <dir:dir>: Set the root directory
  --junitxml,--junit-xml <path:path>: Write a JUnit XML report
  -V,--version: Show the version
  -h,--help: Show help
  [path:path]...

black: Uncompromising Python code formatter
  --check: Do not write files, return status
  --diff: Show a diff instead of writing files
  -l,--line-length <n:number>: Maximum line length
  -t,--target-version <version>: Python versions to support
  -S,--skip-string-normalization: Do not normalize string quotes
  --exclude <regex>: Exclude matching paths
  --include <regex>: Include matching paths
  --preview: Enable preview style
  --fast: Skip AST safety checks
  -q,--quiet: Only print errors
  -v,--verbose: Print more information
  --version: Show the version
  -h,--help: Show help
  [src:path]...

ruff: Fast Python linter and formatter
  -V,--version: Show the version
  -h,--help: Show help
  check: Lint files
    --fix: Apply fixes
    --unsafe-fixes: Include unsafe fixes
    --select <rules>: Enable these rule codes
    --ignore <rules>: Disable these rule codes
    --diff: Show fixes as a diff
    -w,--watch: Rerun when files change
    --statistics: Show counts for each rule
    --output-format <format:{concise|full|json|json-lines|junit|grouped|github|gitlab|pylint|rdjson|azure|sarif}>: Output format
    --exit-zero: Exit zero even with violations
    [files:path]...
  format: Format files
    --check: Check whether files are formatted
    --diff: Show changes as a diff
    --line-length <n:number>: Maximum line length
    [files:path]...
  rule: Explain a rule
    --all: Explain all rules
    [rule]
  clean: Clear the cache
  config: List or describe settings
    [option]
  version: Display the version
  server: Run the language server

mypy: Optional static type checker for Python
  --strict: Enable all optional checks
  --ignore-missing-imports: Silence missing import errors
  --config-file <file:file>: Use this configuration file
  -p,--package <package>: Type-check a package
  -m,--module <module>: Type-check a module
  --python-version <version>: Type-check for this Python version
  --follow-imports <mode:{normal|silent|skip|error}>: How to follow imports
  --install-types: Install missing stub packages
  --non-interactive: Do not prompt when installing types
  --pretty: Use visually nicer output
  --no-incremental: Disable incremental mode
  -V,--version: Show the version
  -h,--help: Show help
  [files:path]...

flask: Flask web framework CLI
  -A,--app <app>: The Flask application to load
  -e,--env-file <file:file>: Load environment variables from a file
  --debug: Enable debug mode
  --version: Show the version
  run: Run a development server
    -h,--host <host:host>: Interface to bind to
    -p,--port <port:port>: Port to bind to
    --reload: Enable the reloader
    --debugger: Enable the debugger
    --cert <file:file>: TLS certificate file
    --key <file:file>: TLS key file
  shell: Run a shell in the app context
  routes: Show the routes for the app

django-admin: Django administrative utility
  --version: Show the Django version
  -h,--help: Show help
  startproject: Create a Django project
    <name> [directory:dir]
  startapp: Create a Django app
    <name> [directory:dir]
  runserver: Start the development server
    --noreload: Disable the auto-reloader
    --nothreading: Disable threading
    [addrport]
  migrate: Apply database migrations
    --fake: Mark migrations as run without running them
    --plan: Show the migration plan
    --database <db>: Database to migrate
    [app] [migration]
  makemigrations: Create new migrations from model changes
    --dry-run: Show what migrations would be made
    --empty: Create an empty migration
    -n,--name <name>: Name of the migration
    --check: Exit non-zero if migrations are missing
    [app]...
  showmigrations: Show all migrations
    [app]...
  sqlmigrate: Print the SQL for a migration
    <app> <migration>
  createsuperuser: Create a superuser account
    --username <name>: Username for the superuser
    --email <email>: Email for the superuser
    --noinput: Do not prompt for input
  shell: Start an interactive Python shell
    -c,--command <command>: Run a command and exit
  dbshell: Open the database command-line client
  collectstatic: Collect static files into STATIC_ROOT
    --noinput: Do not prompt for input
    --clear: Clear existing files first
  test: Run tests
    --parallel [n:number]: Run tests in parallel
    -k <pattern>: Run tests matching a pattern
    --keepdb: Preserve the test database
    [label]...
  check: Inspect the project for common problems
    --deploy: Check deployment settings
  flush: Remove all data from the database
    --noinput: Do not prompt for input
  dumpdata: Output database contents as a fixture
    -o,--output <file:path>: Write to this file
    --indent <n:number>: Indentation level
    [app]...
  loaddata: Load fixtures into the database
    <fixture:file>...
  changepassword: Change a user's password
    [username]

gunicorn: Python WSGI HTTP server
  -b,--bind <address>: Socket to bind, e.g. 0.0.0.0:8000
  -w,--workers <n:number>: Number of worker processes
  -k,--worker-class <class>: Worker class, e.g. uvicorn workers
  -c,--config <file:file>: Configuration file
  -t,--timeout <seconds:number>: Worker timeout
  --reload: Restart workers on code changes
  -D,--daemon: Daemonize the process
  --access-logfile <file:path>: Access log file
  --error-logfile <file:path>: Error log file
  --log-level <level:{debug|info|warning|error|critical}>: Log level
  -n,--name <name>: Process name
  --chdir <dir:dir>: Change to this directory first
  -v,--version: Show the version
  -h,--help: Show help
  <app>

uvicorn: ASGI web server for Python
  --host <host:host>: Bind socket to this host
  --port <port:port>: Bind socket to this port
  --reload: Enable auto-reload
  --workers <n:number>: Number of worker processes
  --log-level <level:{critical|error|warning|info|debug|trace}>: Log level
  --app-dir <dir:dir>: Look for the app in this directory
  --root-path <path>: ASGI root path
  --proxy-headers: Trust X-Forwarded headers
  --env-file <file:file>: Environment configuration file
  --ssl-keyfile <file:file>: SSL key file
  --ssl-certfile <file:file>: SSL certificate file
  --uds <path:path>: Bind to a Unix domain socket
  --version: Show the version
  --help: Show help
  <app>

# ---------------------------------------------------------------- Rust
%pkgl_cargo_build:
  -r,--release: Build with the release profile
  -p,--package <spec>: Package to build
  --workspace: Build all workspace members
  --exclude <spec>: Exclude packages from the workspace
  -F,--features <features>: Space or comma separated features
  --all-features: Activate all available features
  --no-default-features: Do not activate the default feature
  --bin <name>: Build only this binary
  --bins: Build all binaries
  --lib: Build only the library
  --example <name>: Build only this example
  --examples: Build all examples
  --tests: Build all tests
  --all-targets: Build all targets
  --target <triple>: Build for the target triple
  --target-dir <dir:dir>: Directory for generated artifacts
  --profile <name>: Build with this profile
  -j,--jobs <n:number>: Number of parallel jobs
  --manifest-path <path:file>: Path to Cargo.toml
  --message-format <format:{human|short|json|json-diagnostic-short|json-render-diagnostics}>: Error format
  --locked: Assert that Cargo.lock is unchanged
  --offline: Run without accessing the network
  --frozen: Equivalent to --locked and --offline
  --timings: Output build timing information
  -v,--verbose: Use verbose output
  -q,--quiet: Do not print cargo log messages

cargo: Rust package manager
  -V,--version: Print version info
  -h,--help: Show help
  --list: List installed commands
  -v,--verbose: Use verbose output
  -q,--quiet: Do not print cargo log messages
  --color <when:{auto|always|never}>: Coloring
  -Z <flag>: Unstable nightly-only flags
  +stable: Use the stable toolchain
  +beta: Use the beta toolchain
  +nightly: Use the nightly toolchain
  build,b: Compile the current package
    &use pkgl_cargo_build
  check,c: Check a package for errors without building
    &use pkgl_cargo_build
  run,r: Build and run a binary or example
    -r,--release: Build with the release profile
    -p,--package <spec>: Package with the target to run
    --bin <name>: Name of the binary to run
    --example <name>: Name of the example to run
    -F,--features <features>: Space or comma separated features
    --all-features: Activate all available features
    --no-default-features: Do not activate the default feature
    --target <triple>: Build for the target triple
    --profile <name>: Build with this profile
    --manifest-path <path:file>: Path to Cargo.toml
    --locked: Assert that Cargo.lock is unchanged
    --offline: Run without accessing the network
    -q,--quiet: Do not print cargo log messages
    [args]...
  test,t: Run the tests
    &use pkgl_cargo_build
    --no-run: Compile, but do not run tests
    --no-fail-fast: Run all tests regardless of failure
    --doc: Test only the library's documentation
    --test <name>: Test only this integration test
    [testname] [args]...
  bench: Run the benchmarks
    &use pkgl_cargo_build
    --bench <name>: Benchmark only this target
    --no-run: Compile, but do not run benchmarks
    [benchname] [args]...
  clippy: Check a package with the Clippy linter
    &use pkgl_cargo_build
    --fix: Automatically apply lint suggestions
    --allow-dirty: Fix even with uncommitted changes
    [args]...
  doc,d: Build documentation
    --open: Open the docs in a browser
    --no-deps: Do not build docs for dependencies
    --document-private-items: Document private items
    -p,--package <spec>: Package to document
    --workspace: Document all workspace members
    -r,--release: Build with the release profile
    -F,--features <features>: Space or comma separated features
    --all-features: Activate all available features
  clean: Remove generated artifacts
    -r,--release: Remove release artifacts only
    -p,--package <spec>: Clean only this package
    --doc: Remove only documentation
    -n,--dry-run: Show what would be deleted
    --target-dir <dir:dir>: Directory for generated artifacts
  new: Create a new cargo package
    --bin: Create a binary package (default)
    --lib: Create a library package
    --name <name>: Package name
    --edition <year:{2015|2018|2021|2024}>: Rust edition
    --vcs <vcs:{git|hg|pijul|fossil|none}>: Initialize a VCS repository
    <path:dir>
  init: Create a new cargo package in an existing directory
    --bin: Create a binary package (default)
    --lib: Create a library package
    --name <name>: Package name
    --edition <year:{2015|2018|2021|2024}>: Rust edition
    --vcs <vcs:{git|hg|pijul|fossil|none}>: Initialize a VCS repository
    [path:dir]
  add: Add dependencies to Cargo.toml
    --dev: Add as a development dependency
    --build: Add as a build dependency
    -F,--features <features>: Features to activate
    --no-default-features: Disable the default features
    --optional: Mark the dependency as optional
    -p,--package <spec>: Package to modify
    --path <path:dir>: Local crate path
    --git <url:url>: Git repository URL
    --branch <branch>: Git branch
    --tag <tag>: Git tag
    --rev <rev>: Git revision
    --rename <name>: Rename the dependency
    --target <target>: Add as a target-specific dependency
    -n,--dry-run: Do not write the manifest
    <dep>...
  remove,rm: Remove dependencies from Cargo.toml
    --dev: Remove a development dependency
    --build: Remove a build dependency
    -p,--package <spec>: Package to modify
    -n,--dry-run: Do not write the manifest
    <dep>...
  update: Update dependencies in Cargo.lock
    -p,--package <spec>: Update only this package
    --precise <version>: Update to exactly this version
    -w,--workspace: Only update workspace packages
    --recursive: Also update dependencies of the packages
    -n,--dry-run: Show what would be updated
    [spec]...
  install: Install a Rust binary
    --path <path:dir>: Install from a local path
    --git <url:url>: Install from a Git repository
    --branch <branch>: Git branch
    --tag <tag>: Git tag
    --rev <rev>: Git revision
    --version,--vers <version>: Version to install
    -f,--force: Overwrite existing binaries
    --locked: Use the crate's Cargo.lock
    --root <dir:dir>: Installation root directory
    --list: List installed packages
    -F,--features <features>: Features to activate
    --all-features: Activate all available features
    --no-default-features: Do not activate the default feature
    --bin <name>: Install only this binary
    --debug: Build in debug mode
    [crate]...
  uninstall: Remove a Rust binary
    --bin <name>: Only uninstall this binary
    --root <dir:dir>: Installation root directory
    [spec]...
  search: Search packages on crates.io
    --limit <n:number>: Number of results to show
    <query>...
  publish: Upload a package to the registry
    -n,--dry-run: Perform all checks without uploading
    --allow-dirty: Allow uncommitted VCS changes
    --token <token>: Registry token
    -p,--package <spec>: Package to publish
    --registry <registry>: Registry to publish to
    --no-verify: Do not verify the package contents
  package: Assemble the package into a crate file
    -l,--list: Print files included in the package
    --allow-dirty: Allow uncommitted VCS changes
    --no-verify: Do not verify the package contents
  fmt: Format the code with rustfmt
    --all: Format all packages
    --check: Check formatting without writing
    -p,--package <spec>: Format only this package
  fix: Apply compiler suggestions automatically
    --edition: Fix code for the next edition
    --edition-idioms: Fix edition idioms
    --allow-dirty: Fix even with uncommitted changes
    --allow-staged: Fix even with staged changes
    --broken-code: Fix code even if it already has errors
  tree: Display the dependency tree
    -i,--invert <spec>: Show reverse dependencies of a package
    -d,--duplicates: Show packages with multiple versions
    -e,--edges <kinds>: Dependency kinds to display
    --depth <n:number>: Maximum display depth
    -p,--package <spec>: Package to start from
    --prefix <prefix:{depth|indent|none}>: Line prefix style
  metadata: Output package metadata as JSON
    --format-version <n:{1}>: Format version
    --no-deps: Only output workspace members
  vendor: Vendor all dependencies locally
    [path:dir]
  login: Log in to a registry
    --registry <registry>: Registry to log in to
  logout: Remove a registry token
  owner: Manage crate owners
    -a,--add <login>: Add an owner
    -r,--remove <login>: Remove an owner
    -l,--list: List owners
    [crate]
  yank: Remove a pushed crate from the index
    --version,--vers <version>: Version to yank
    --undo: Undo a yank
    [crate]
  generate-lockfile: Generate Cargo.lock
  locate-project: Print the path to Cargo.toml
  pkgid: Print a fully qualified package specification
    [spec]
  rustc: Compile a package with extra compiler options
    [args]...
  rustdoc: Build docs with extra rustdoc options
    [args]...
  report: Generate and display reports
    future-incompatibilities: Report future-incompatible warnings
  info: Show information about a package
    <spec>
  help: Display help for a cargo command
    [command]
  version: Show version information

rustup: Rust toolchain installer
  -V,--version: Print version info
  -h,--help: Show help
  -v,--verbose: Enable verbose output
  -q,--quiet: Disable progress output
  update: Update toolchains and rustup
    --no-self-update: Do not update rustup itself
    --force: Force an update
    [toolchain]...
  install: Install a toolchain
    --profile <profile:{minimal|default|complete}>: Component profile
    [toolchain]...
  uninstall: Uninstall a toolchain
    <toolchain>...
  default: Set the default toolchain
    [toolchain]
  check: Check for updates
  show: Show the active and installed toolchains
    active-toolchain: Show the active toolchain
    home: Show the rustup home directory
    profile: Show the default profile
  toolchain: Manage installed toolchains
    list: List installed toolchains
      -v,--verbose: Show toolchain paths
    install: Install a toolchain
      --profile <profile:{minimal|default|complete}>: Component profile
      -c,--component <component>: Add a component
      -t,--target <target>: Add a target
      <toolchain>...
    uninstall: Uninstall a toolchain
      <toolchain>...
    link: Create a custom toolchain from a directory
      <name> <path:dir>
  target: Modify a toolchain's supported targets
    list: List installed and available targets
      --installed: Only list installed targets
    add: Add a target to a toolchain
      --toolchain <toolchain>: Toolchain to modify
      <target>...
    remove: Remove a target from a toolchain
      --toolchain <toolchain>: Toolchain to modify
      <target>...
  component: Modify a toolchain's installed components
    list: List installed and available components
      --installed: Only list installed components
    add: Add a component to a toolchain
      --toolchain <toolchain>: Toolchain to modify
      <component>...
    remove: Remove a component from a toolchain
      --toolchain <toolchain>: Toolchain to modify
      <component>...
  override: Modify directory toolchain overrides
    list: List directory overrides
    set: Set the override toolchain for a directory
      --path <path:dir>: Directory to override
      <toolchain>
    unset: Remove the override for a directory
      --path <path:dir>: Directory to clear
  run: Run a command with a toolchain
    <toolchain> <command:command> [args]...
  which: Show the binary that a command would run
    --toolchain <toolchain>: Toolchain to look in
    <command:command>
  doc: Open the documentation for the toolchain
    --std: The standard library API
    --book: The Rust Programming Language book
    --cargo: The Cargo book
    --reference: The Rust Reference
  man: View the man page for a command
    <command:command>
  self: Modify the rustup installation
    update: Update rustup
    uninstall: Uninstall rustup
    upgrade-data: Upgrade internal data format
  set: Alter rustup settings
    default-host: Set the default host triple
      <triple>
    profile: Set the default profile
      <profile:{minimal|default|complete}>
    auto-self-update: Configure automatic self-updates
      <mode:{enable|disable|check-only}>
  completions: Generate shell completions
    <shell:{bash|elvish|fish|powershell|zsh}> [command:{rustup|cargo}]

rustc: The Rust compiler
  -o <file:path>: Write output to this file
  --out-dir <dir:dir>: Write output into this directory
  --edition <year:{2015|2018|2021|2024}>: Rust edition
  --crate-type <type:{bin|lib|rlib|dylib|cdylib|staticlib|proc-macro}>: Type of crate to build
  --crate-name <name>: Name of the crate
  -O: Optimize, same as -C opt-level=3
  -g: Emit debug info, same as -C debuginfo=2
  -C,--codegen <opt>: Set a codegen option
  --target <triple>: Target triple to build for
  -L <path:dir>: Add a library search path
  -l <lib>: Link against a native library
  --emit <types>: Types of output to emit
  --cfg <spec>: Configure the compilation environment
  --test: Build a test harness
  --explain <code>: Explain an error code
  --print <info>: Print compiler information
  -W,--warn <lint>: Set a lint to warn
  -A,--allow <lint>: Set a lint to allow
  -D,--deny <lint>: Set a lint to deny
  -F,--forbid <lint>: Set a lint to forbid
  -V,--version: Print version info
  -h,--help: Show help
  <input:file>

# ---------------------------------------------------------------- Go
%pkgl_go_build:
  -o <output:path>: Output file or directory
  -v: Print package names as they are compiled
  -x: Print the commands being run
  -n: Print commands without running them
  -a: Force rebuilding of all packages
  -race: Enable data race detection
  -ldflags <flags>: Arguments for the linker
  -gcflags <flags>: Arguments for the compiler
  -tags <tags>: Build tags to satisfy
  -trimpath: Remove file system paths from the binary
  -mod <mode:{readonly|vendor|mod}>: Module download mode
  -p <n:number>: Number of parallel builds

go: Tool for managing Go source code
  version: Print the Go version
    -m: Print module build info of binaries
    [file:file]...
  build: Compile packages and dependencies
    &use pkgl_go_build
    [packages:path]...
  run: Compile and run a Go program
    -race: Enable data race detection
    -tags <tags>: Build tags to satisfy
    -ldflags <flags>: Arguments for the linker
    -exec <cmd:command>: Run the binary using this command
    <files:file>... [args]...
  test: Test packages
    -v: Verbose output
    -run <regex>: Run only matching tests
    -skip <regex>: Skip matching tests
    -bench <regex>: Run matching benchmarks
    -benchmem: Print memory allocation statistics
    -count <n:number>: Run each test this many times
    -cover: Enable coverage analysis
    -coverprofile <file:path>: Write a coverage profile
    -race: Enable data race detection
    -timeout <duration>: Panic if tests exceed this duration
    -short: Tell long-running tests to shorten
    -failfast: Stop after the first failure
    -json: Output JSON
    -parallel <n:number>: Maximum parallel tests
    -tags <tags>: Build tags to satisfy
    -c: Compile the test binary but do not run it
    [packages:path]...
  get: Add dependencies to the current module
    -u: Update to newer minor or patch versions
    -t: Also consider test dependencies
    -x: Print the commands being run
    <packages>...
  install: Compile and install packages
    &use pkgl_go_build
    <packages>...
  mod: Module maintenance
    init: Initialize a new module
      [module]
    tidy: Add missing and remove unused modules
      -v: Print information about removed modules
      -go <version>: Set the expected Go version
      -e: Proceed despite errors
    download: Download modules to the local cache
      -x: Print the commands being run
      -json: Output JSON
      [modules]...
    vendor: Make a vendored copy of dependencies
      -v: Print the names of vendored modules
      -o <dir:dir>: Create the vendor directory here
    verify: Verify dependencies have expected content
    why: Explain why packages or modules are needed
      -m: Treat arguments as modules
      <packages>...
    graph: Print the module requirement graph
    edit: Edit go.mod from tools or scripts
      -fmt: Reformat go.mod
      -require <path@version>: Add a requirement
      -droprequire <path>: Drop a requirement
      -replace <old=new>: Add a replacement
      -dropreplace <old>: Drop a replacement
      -go <version>: Set the Go version
      -json: Print go.mod as JSON
  work: Workspace maintenance
    init: Initialize a workspace
      [dirs:dir]...
    use: Add modules to the workspace
      -r: Search for modules recursively
      [dirs:dir]...
    sync: Sync workspace build list to modules
    edit: Edit go.work
    vendor: Make a vendored copy of dependencies
  fmt: Gofmt package sources
    -n: Print commands without running them
    -x: Print the commands being run
    [packages:path]...
  vet: Report likely mistakes in packages
    [packages:path]...
  generate: Generate Go files by processing source
    -run <regex>: Run only matching directives
    -n: Print commands without running them
    -v: Print package and file names
    [packages:path]...
  clean: Remove object files and cached files
    -cache: Remove the build cache
    -modcache: Remove the module download cache
    -testcache: Expire test results
    -fuzzcache: Remove fuzz testing files
    -i: Remove installed archives or binaries
    -n: Print commands without running them
    [packages:path]...
  env: Print Go environment information
    -w: Set default values for variables
    -u: Unset default values for variables
    -json: Output JSON
    [var]...
  list: List packages or modules
    -m: List modules instead of packages
    -u: Add information about available upgrades
    -json: Output JSON
    -f <format>: Use a custom format template
    -deps: Also list dependencies
    [packages:path]...
  doc: Show documentation for a package or symbol
    -all: Show all documentation
    -src: Show the full source code
    -u: Show unexported symbols too
    [symbol]
  fix: Update packages to use new APIs
    [packages:path]...
  tool: Run a specified Go tool
    <tool> [args]...
  bug: Start a bug report
  telemetry: Manage telemetry data and settings
    [mode:{on|off|local}]
  help: Show help about a topic
    [topic]

gofmt: Format Go source code
  -l: List files whose formatting differs
  -w: Write the result to the source file
  -d: Display diffs instead of rewriting
  -s: Simplify code
  -e: Report all errors
  [path:path]...

# ---------------------------------------------------------------- C / C++
%pkgl_cc:
  -o <file:path>: Write output to this file
  -c: Compile and assemble, but do not link
  -S: Compile only, do not assemble
  -E: Preprocess only
  -g: Produce debugging information
  -O0: Disable optimization
  -O1: Optimize
  -O2: Optimize more
  -O3: Optimize aggressively
  -Os: Optimize for size
  -Ofast: Optimize ignoring strict standards compliance
  -Og: Optimize for the debugging experience
  -Wall: Enable most warning messages
  -Wextra: Enable extra warning messages
  -Werror: Treat warnings as errors
  -Wpedantic,-pedantic: Warn on non-ISO code
  -w: Inhibit all warnings
  -I <dir:dir>: Add a directory to the include search path
  -L <dir:dir>: Add a directory to the library search path
  -l <library>: Link with a library
  -D <macro>: Define a preprocessor macro
  -U <macro>: Undefine a preprocessor macro
  -include <file:file>: Include a file before the source
  -x <language:{c|c++|assembler|none}>: Specify the input language
  -shared: Produce a shared library
  -static: Link statically
  -fPIC: Generate position-independent code
  -pthread: Link with POSIX threads support
  -march=native: Optimize for the local CPU
  -fsanitize=address: Enable AddressSanitizer
  -fsanitize=undefined: Enable UndefinedBehaviorSanitizer
  -flto: Enable link-time optimization
  -M: Output make dependency rules
  -MM: Output dependency rules without system headers
  -MD: Write dependency rules as a side effect
  -save-temps: Keep intermediate files
  -nostdlib: Do not link the standard libraries
  -v: Print the commands executed
  --version: Print the compiler version
  --help: Show help
  <files:file>...

%pkgl_cstd:
  -std=c89: Use the C89 standard
  -std=c99: Use the C99 standard
  -std=c11: Use the C11 standard
  -std=c17: Use the C17 standard
  -std=gnu11: Use C11 with GNU extensions
  -std=gnu17: Use C17 with GNU extensions

%pkgl_cxxstd:
  -std=c++11: Use the C++11 standard
  -std=c++14: Use the C++14 standard
  -std=c++17: Use the C++17 standard
  -std=c++20: Use the C++20 standard
  -std=gnu++17: Use C++17 with GNU extensions

gcc,cc: GNU C compiler
  &use pkgl_cstd
  &use pkgl_cxxstd
  &use pkgl_cc

g++,c++: GNU C++ compiler
  &use pkgl_cxxstd
  &use pkgl_cc

clang: LLVM C compiler
  --target <triple>: Generate code for the target triple
  &use pkgl_cstd
  &use pkgl_cxxstd
  &use pkgl_cc

clang++: LLVM C++ compiler
  --target <triple>: Generate code for the target triple
  &use pkgl_cxxstd
  &use pkgl_cc

gdb: GNU debugger
  --args: Pass arguments after the program to it
  -p,--pid <pid:process>: Attach to a running process
  -c,--core <file:file>: Analyze a core dump
  -q,--quiet: Do not print the introduction
  -batch: Exit after processing options
  -ex <command>: Execute a gdb command
  -x <file:file>: Execute gdb commands from a file
  -tui: Use the text user interface
  -nx: Do not read any .gdbinit files
  --version: Print version information
  --help: Show help
  [program:file] [core:file]

lldb: LLVM debugger
  -p,--attach-pid <pid:process>: Attach to a running process
  -n,--attach-name <name>: Attach to a process by name
  -c,--core <file:file>: Analyze a core dump
  -o,--one-line <command>: Run a command after loading the file
  -s,--source <file:file>: Run commands from a file
  -b,--batch: Run commands then exit
  -v,--version: Print version information
  -h,--help: Show help
  [program:file] [args]...

valgrind @linux,macos: Dynamic analysis and memory debugging tool
  --tool <tool:{memcheck|cachegrind|callgrind|helgrind|drd|massif|dhat}>: Tool to use
  --leak-check <mode:{no|summary|yes|full}>: Search for memory leaks
  --show-leak-kinds <kinds>: Leak kinds to show
  --track-origins <bool:{yes|no}>: Track origins of uninitialized values
  --log-file <file:path>: Write output to a file
  -q,--quiet: Run silently
  -v,--verbose: Be more verbose
  --version: Show the version
  -h,--help: Show help
  <program:file> [args]...

make: Build automation tool for Makefiles
  -f,--file,--makefile <file:file>: Read this file as the makefile
  -C,--directory <dir:dir>: Change to this directory first
  -j,--jobs [n:number]: Run this many jobs in parallel
  -k,--keep-going: Keep going after errors
  -n,--just-print,--dry-run,--recon: Print commands without running them
  -B,--always-make: Unconditionally make all targets
  -s,--silent,--quiet: Do not echo commands
  -i,--ignore-errors: Ignore errors from commands
  -e,--environment-overrides: Environment overrides makefile variables
  -p,--print-data-base: Print the internal database
  -q,--question: Run nothing; exit status says if up to date
  -t,--touch: Touch targets instead of remaking them
  -w,--print-directory: Print the current directory
  --no-print-directory: Turn off directory printing
  -r,--no-builtin-rules: Disable built-in implicit rules
  -l,--load-average [n:number]: Limit jobs by load average
  -O,--output-sync [type:{none|line|target|recurse}]: Synchronize output of parallel jobs
  --debug [flags]: Print debugging information
  -v,--version: Print the version
  -h,--help: Show help
  [target]...

cmake: Cross-platform build system generator
  -S <dir:dir>: Source directory
  -B <dir:dir>: Build directory
  -G <generator>: Build system generator
  -D <var=value>: Set a cache entry
  -U <glob>: Remove matching cache entries
  -C <file:file>: Pre-load a cache script
  -T <toolset>: Toolset specification for the generator
  -A <platform>: Platform name for the generator
  --toolchain <file:file>: CMake toolchain file
  --install-prefix <dir:dir>: Installation directory
  --preset <name>: Use a configure preset
  --list-presets: List available presets
  --fresh: Configure a fresh build tree
  --build <dir:dir>: Build a configured project
  -t,--target <target>: Target to build
  -j,--parallel [n:number]: Maximum parallel build jobs
  --config <config:{Debug|Release|RelWithDebInfo|MinSizeRel}>: Configuration to build
  --clean-first: Build the clean target first
  --install <dir:dir>: Install a built project
  --prefix <dir:dir>: Override the installation prefix
  -E <command>: Run a CMake command-line tool
  -P <file:file>: Process a script
  -Wdev: Enable developer warnings
  -Wno-dev: Suppress developer warnings
  --trace: Trace script execution
  --log-level <level:{ERROR|WARNING|NOTICE|STATUS|VERBOSE|DEBUG|TRACE}>: Log message level
  --graphviz <file:path>: Generate a dependency graph
  --version: Print the version
  -h,--help: Show help
  [path:dir]

ctest: CMake test driver
  -R,--tests-regex <regex>: Run tests matching a regex
  -E,--exclude-regex <regex>: Exclude tests matching a regex
  -L,--label-regex <regex>: Run tests with matching labels
  -j,--parallel [n:number]: Run tests in parallel
  -C,--build-config <config>: Configuration to test
  -V,--verbose: Enable verbose output
  -N,--show-only: List tests without running them
  --output-on-failure: Show output of failing tests
  --rerun-failed: Run only previously failed tests
  --test-dir <dir:dir>: Directory with the tests
  --stop-on-failure: Stop after the first failure
  --timeout <seconds:number>: Default test timeout
  --version: Print the version

ninja: Small build system focused on speed
  -C <dir:dir>: Change to this directory first
  -f <file:file>: Use this build file
  -j <n:number>: Run this many jobs in parallel
  -k <n:number>: Keep going until this many jobs fail
  -l <n:number>: Do not start jobs above this load average
  -n: Dry run
  -v,--verbose: Show all command lines
  -d <mode:{stats|explain|keepdepfile|keeprsp}>: Enable debugging
  -t <tool:{browse|clean|commands|compdb|deps|graph|inputs|query|recompact|restat|rules|targets|cleandead|missingdeps}>: Run a subtool
  --version: Print the version
  -h,--help: Show help
  [targets]...

meson: Meson build system
  -v,--version: Print the version
  -h,--help: Show help
  setup: Configure a build directory
    --prefix <dir:dir>: Installation prefix
    --buildtype <type:{plain|debug|debugoptimized|release|minsize|custom}>: Build type
    -D <option=value>: Set a project option
    --reconfigure: Reconfigure an existing build directory
    --wipe: Wipe and reconfigure the build directory
    <builddir:dir> [sourcedir:dir]
  compile: Build the project
    -C <dir:dir>: Build directory
    -j,--jobs <n:number>: Number of parallel jobs
    --clean: Clean the build directory
    [targets]...
  test: Run tests
    -C <dir:dir>: Build directory
    --suite <suite>: Run only this suite
    -v,--verbose: Show test output
    [tests]...
  install: Install the project
    -C <dir:dir>: Build directory
    --destdir <dir:dir>: Staging directory
  configure: Show or change project options
    -D <option=value>: Set a project option
    [builddir:dir]
  init: Create a new project
    -l,--language <lang>: Project language
    -n,--name <name>: Project name
  dist: Create a release archive
    -C <dir:dir>: Build directory
  introspect: Introspect the project
    [builddir:dir]
  wrap: Manage WrapDB dependencies
    install: Install a wrap
      <name>
    list: List available wraps
    search: Search wraps
      <name>
    update: Update wraps
      [name]...

pkg-config @linux,macos: Return metainformation about installed libraries
  --cflags: Print the compiler flags
  --libs: Print the linker flags
  --static: Output flags for static linking
  --modversion: Print the version of the module
  --exists: Return success if the module exists
  --list-all: List all known modules
  --variable <name>: Print a variable defined in the module
  --print-requires: List modules required by the module
  --version: Print pkg-config's version
  <module>...

objdump @linux,macos: Display information from object files
  -d,--disassemble: Disassemble executable sections
  -D,--disassemble-all: Disassemble all sections
  -h,--section-headers: Display section headers
  -x,--all-headers: Display all headers
  -t,--syms: Display the symbol table
  -T,--dynamic-syms: Display the dynamic symbol table
  -r,--reloc: Display relocation entries
  -s,--full-contents: Display the full contents of sections
  -S,--source: Intermix source code with disassembly
  -C,--demangle: Demangle C++ symbol names
  -M,--disassembler-options <options>: Options for the disassembler
  --version: Show the version
  -H,--help: Show help
  <file:file>...

readelf @linux,macos: Display information about ELF files
  -a,--all: Display all information
  -h,--file-header: Display the ELF file header
  -l,--program-headers: Display the program headers
  -S,--section-headers: Display the section headers
  -s,--syms: Display the symbol table
  -d,--dynamic: Display the dynamic section
  -r,--relocs: Display relocations
  -n,--notes: Display the notes
  -W,--wide: Allow output wider than 80 characters
  -C,--demangle: Demangle C++ symbol names
  -v,--version: Show the version
  -H,--help: Show help
  <file:file>...

nm @linux,macos: List symbols from object files
  -a,--debug-syms: Display debugger-only symbols
  -C,--demangle: Demangle C++ symbol names
  -D,--dynamic: Display dynamic symbols
  -g,--extern-only: Display only external symbols
  -u,--undefined-only: Display only undefined symbols
  --defined-only: Display only defined symbols
  -n,--numeric-sort: Sort symbols by address
  -S,--print-size: Print the size of defined symbols
  -A,-o,--print-file-name: Print the file name on each line
  -V,--version: Show the version
  -h,--help: Show help
  [file:file]...

# ---------------------------------------------------------------- JVM
java: Launch a Java application
  -jar <file:file>: Run a program packaged in a JAR file
  -cp,-classpath,--class-path <path>: Class search path
  -p,--module-path <path>: Module search path
  -m,--module <module>: Main module to run
  --add-modules <modules>: Root modules to resolve
  --source <version:number>: Run a single source file in this release mode
  --enable-preview: Allow preview language features
  -D: Set a system property, e.g. -Dkey=value
  -Xmx: Set maximum heap size, e.g. -Xmx2g
  -Xms: Set initial heap size, e.g. -Xms512m
  -Xss: Set thread stack size, e.g. -Xss1m
  -ea,-enableassertions: Enable assertions
  -da,-disableassertions: Disable assertions
  -verbose: Enable verbose output
  -version: Print the version to stderr and exit
  --version: Print the version to stdout and exit
  -showversion: Print the version and continue
  -h,-?,-help,--help: Show help
  [mainclass] [args]...

javac: Java programming language compiler
  -d <dir:dir>: Destination for class files
  -cp,-classpath,--class-path <path>: Where to find user class files
  -sourcepath,--source-path <path>: Where to find source files
  -p,--module-path <path>: Where to find modules
  --release <release:number>: Compile for a specific Java release
  -source,--source <release:number>: Source language version
  -target,--target <release:number>: Target class file version
  -g: Generate all debugging info
  -Xlint: Enable recommended warnings
  -Werror: Terminate compilation if warnings occur
  -nowarn: Disable warnings
  -deprecation: Show where deprecated APIs are used
  -encoding <encoding>: Source file encoding
  -parameters: Store method parameter names
  -h <dir:dir>: Where to place generated native headers
  -s <dir:dir>: Where to place generated source files
  -verbose: Output messages about what the compiler is doing
  -version,--version: Print the version
  -help,--help: Show help
  <source:file>...

jar: Create and manage Java archives
  -c,--create: Create an archive
  -t,--list: List the archive contents
  -x,--extract: Extract files from the archive
  -u,--update: Update an existing archive
  -f,--file <file:file>: Archive file name
  -v,--verbose: Generate verbose output
  -e,--main-class <class>: Application entry point
  -m,--manifest <file:file>: Include manifest info from a file
  -C <dir:dir>: Change to this directory for the next file
  [files:path]...

mvn: Apache Maven build tool
  -D,--define <property=value>: Define a system property
  -DskipTests: Compile tests but do not run them
  -P,--activate-profiles <profiles>: Profiles to activate
  -pl,--projects <projects>: Build only these projects
  -am,--also-make: Also build required projects
  -amd,--also-make-dependents: Also build dependent projects
  -rf,--resume-from <project>: Resume reactor from this project
  -f,--file <file:file>: Alternate POM file
  -s,--settings <file:file>: Alternate user settings file
  -o,--offline: Work offline
  -U,--update-snapshots: Force a check for updated snapshots
  -T,--threads <n>: Thread count, e.g. 4 or 1C
  -B,--batch-mode: Run in non-interactive mode
  -q,--quiet: Only show errors
  -X,--debug: Produce debug output
  -e,--errors: Produce error stack traces
  -N,--non-recursive: Do not recurse into sub-projects
  -fae,--fail-at-end: Fail the build at the end
  -ff,--fail-fast: Stop at the first failure
  -ntp,--no-transfer-progress: Do not show transfer progress
  -v,--version: Display version information
  -h,--help: Show help
  clean: Remove build output
  validate: Validate the project is correct
  compile: Compile the source code
  test: Run unit tests
  package: Package compiled code, e.g. into a JAR
  verify: Run integration test checks
  install: Install the package into the local repository
  deploy: Copy the package to the remote repository
  site: Generate the project site
  dependency:tree: Display the dependency tree
  dependency:resolve: Resolve all dependencies
  dependency:analyze: Analyze used and declared dependencies
  dependency:purge-local-repository: Purge dependencies from the local repo
  versions:display-dependency-updates: Show available dependency updates
  versions:set: Set the project version
  help:effective-pom: Display the effective POM
  exec:java: Execute a Java program
  spring-boot:run: Run a Spring Boot application
  archetype:generate: Generate a project from an archetype

gradle,gradlew: Gradle build tool
  -x,--exclude-task <task>: Exclude a task from execution
  --offline: Work offline
  --refresh-dependencies: Refresh the dependency cache
  -i,--info: Set log level to info
  -d,--debug: Set log level to debug
  -q,--quiet: Log errors only
  -s,--stacktrace: Print stack traces for exceptions
  -S,--full-stacktrace: Print full stack traces
  --scan: Create a build scan
  --daemon: Use the Gradle daemon
  --no-daemon: Do not use the Gradle daemon
  --stop: Stop the Gradle daemon
  --status: Show status of Gradle daemons
  --parallel: Build projects in parallel
  --build-cache: Enable the build cache
  --configuration-cache: Enable the configuration cache
  -t,--continuous: Rebuild when inputs change
  --continue: Continue after a task failure
  -p,--project-dir <dir:dir>: Project directory
  -P,--project-prop <prop=value>: Set a project property
  -D,--system-prop <prop=value>: Set a system property
  -m,--dry-run: Run with all task actions disabled
  --console <type:{plain|auto|rich|verbose}>: Console output type
  --warning-mode <mode:{all|fail|summary|none}>: Warning display mode
  -v,--version: Print version info
  -h,-?,--help: Show help
  build: Assemble and test the project
  clean: Delete the build directory
  assemble: Assemble the outputs of the project
  check: Run all checks
  test: Run the unit tests
  run: Run the project as an application
  jar: Assemble a JAR archive
  javadoc: Generate Javadoc API documentation
  bootRun: Run a Spring Boot application
  bootJar: Assemble an executable Spring Boot JAR
  tasks: Display runnable tasks
    --all: Show all tasks
  dependencies: Display the dependency tree
    --configuration <name>: Only show this configuration
  dependencyInsight: Explain why a dependency is selected
    --dependency <name>: Dependency to investigate
  projects: Display the sub-projects
  properties: Display project properties
  buildEnvironment: Display buildscript dependencies
  init: Initialize a new Gradle build
    --type <type>: Type of build to create
    --dsl <dsl:{groovy|kotlin}>: Build script DSL
  wrapper: Generate Gradle wrapper files
    --gradle-version <version>: Gradle version for the wrapper
  publish: Publish all publications
  publishToMavenLocal: Publish to the local Maven repository
  installDist: Install the project as a distribution
  help: Display help information
    --task <task>: Show help for a task

# ---------------------------------------------------------------- .NET
dotnet: .NET command-line interface
  --info: Display .NET information
  --version: Display the SDK version in use
  --list-sdks: List installed SDKs
  --list-runtimes: List installed runtimes
  -h,--help: Show help
  new: Create a project from a template
    -o,--output <dir:dir>: Output location
    -n,--name <name>: Name for the output
    -f,--framework <framework>: Target framework
    --force: Overwrite existing files
    --dry-run: Show what would be created
    list: List available templates
      [name]
    search: Search templates on NuGet
      <name>
    install: Install a template package
      <package:package>
    uninstall: Uninstall a template package
      <package:package>
    [template]
  build: Build a project and its dependencies
    -c,--configuration <config:{Debug|Release}>: Build configuration
    -f,--framework <framework>: Target framework
    -r,--runtime <rid>: Target runtime
    -o,--output <dir:dir>: Output directory
    --no-restore: Do not restore before building
    -v,--verbosity <level:{q|quiet|m|minimal|n|normal|d|detailed|diag|diagnostic}>: MSBuild verbosity
    [project:path]
  run: Build and run a project
    -c,--configuration <config:{Debug|Release}>: Build configuration
    -f,--framework <framework>: Target framework
    -p,--project <file:file>: Project file to run
    --no-build: Do not build before running
    --no-restore: Do not restore before running
    --launch-profile <name>: Launch profile to use
    [args]...
  test: Run unit tests
    -c,--configuration <config:{Debug|Release}>: Build configuration
    --filter <expression>: Run tests matching an expression
    --no-build: Do not build before testing
    -l,--logger <logger>: Logger for test results
    -v,--verbosity <level:{q|quiet|m|minimal|n|normal|d|detailed|diag|diagnostic}>: MSBuild verbosity
    [project:path]
  publish: Publish an app for deployment
    -c,--configuration <config:{Debug|Release}>: Build configuration
    -r,--runtime <rid>: Target runtime
    -o,--output <dir:dir>: Output directory
    --self-contained: Include the .NET runtime
    --no-self-contained: Depend on a shared runtime
    [project:path]
  restore: Restore project dependencies
    [project:path]
  clean: Clean build outputs
    -c,--configuration <config:{Debug|Release}>: Build configuration
    [project:path]
  pack: Create a NuGet package
    -c,--configuration <config:{Debug|Release}>: Build configuration
    -o,--output <dir:dir>: Output directory
    [project:path]
  watch: Rebuild and rerun on file changes
    [command]
  format: Format code to match editorconfig
    --verify-no-changes: Fail if formatting changes are needed
  add: Add a package or reference to a project
    package: Add a NuGet package reference
      -v,--version <version>: Package version
      --prerelease: Allow prerelease packages
      <package:package>
    reference: Add a project reference
      <project:file>...
  remove: Remove a package or reference from a project
    package: Remove a NuGet package reference
      <package:package>
    reference: Remove a project reference
      <project:file>...
  list: List package or project references
    package: List package references
      --outdated: Show outdated packages
      --vulnerable: Show vulnerable packages
      --include-transitive: Include transitive packages
    reference: List project references
  sln: Modify a solution file
    add: Add projects to a solution
      <project:file>...
    remove: Remove projects from a solution
      <project:file>...
    list: List projects in a solution
  nuget: NuGet commands
    push: Push a package to a server
      -s,--source <source>: Package source
      -k,--api-key <key>: API key for the server
      <package:file>
    delete: Delete a package from a server
      <package:package> <version>
    locals: Manage local NuGet caches
      -l,--list: List cache locations
      -c,--clear: Clear the caches
      <cache:{all|http-cache|global-packages|temp|plugins-cache}>
    add: Add a NuGet source
      source: Add a NuGet source
        -n,--name <name>: Source name
        <url:url>
    list: List NuGet sources
      source: List NuGet sources
  tool: Manage .NET tools
    install: Install a tool
      -g,--global: Install for the current user
      --version <version>: Tool version
      <package:package>
    uninstall: Uninstall a tool
      -g,--global: Uninstall a global tool
      <package:package>
    update: Update a tool
      -g,--global: Update a global tool
      <package:package>
    list: List installed tools
      -g,--global: List global tools
    run: Run a local tool
      <command> [args]...
    restore: Restore local tools
  workload: Manage optional workloads
    install: Install workloads
      <workload>...
    list: List installed workloads
    update: Update workloads
    uninstall: Uninstall workloads
      <workload>...
    restore: Restore workloads required by a project
  dev-certs: Manage development certificates
    https: Manage the HTTPS development certificate
      --trust: Trust the certificate
      --clean: Remove all development certificates
      -c,--check: Check for an existing certificate
  user-secrets: Manage development user secrets
    init: Enable secrets for a project
    set: Set a secret
      <key> <value>
    list: List secrets
    remove: Remove a secret
      <key>
    clear: Remove all secrets
  help: Show documentation for a command
    [command]

# ---------------------------------------------------------------- Ruby / PHP / Perl
ruby: Ruby interpreter
  -e <code>: Run a line of code
  -c: Check syntax only
  -w: Turn warnings on
  -v: Print the version and turn on verbose mode
  --version: Print the version
  -I <dir:dir>: Add a directory to the load path
  -r <library>: Require a library before running
  -n: Wrap the script in a gets loop
  -p: Like -n, but print each line
  -a: Autosplit mode with -n or -p
  -d,--debug: Set debugging flags
  --yjit: Enable the YJIT compiler
  -h,--help: Show help
  [script:file] [args]...

irb: Interactive Ruby shell
  -r <library>: Require a library
  -I <dir:dir>: Add a directory to the load path
  -v,--version: Print the version

gem: RubyGems package manager
  -v,--version: Show the RubyGems version
  -h,--help: Show help
  install,i: Install a gem
    -v,--version <version>: Version to install
    -N,--no-document: Do not generate documentation
    --user-install: Install in the user's home directory
    -i,--install-dir <dir:dir>: Gem repository directory
    --pre,--prerelease: Allow prerelease versions
    -f,--force: Force installation
    <gem:package>...
  uninstall: Uninstall a gem
    -a,--all: Uninstall all matching versions
    -x,--executables: Remove executables without confirmation
    -v,--version <version>: Version to uninstall
    -I,--ignore-dependencies: Ignore dependency requirements
    <gem:package>...
  list: List installed gems
    -l,--local: Restrict to local gems
    -r,--remote: Restrict to remote gems
    -a,--all: Show all versions
    -d,--details: Show detailed information
    [regexp]
  search: Search for gems
    -l,--local: Search local gems
    -r,--remote: Search remote gems
    -a,--all: Show all versions
    -d,--details: Show detailed information
    [regexp]
  update: Update installed gems
    --system: Update RubyGems itself
    [gem:package]...
  info: Show information about a gem
    <gem:package>
  outdated: List gems that can be updated
  cleanup: Remove old versions of gems
    -n,--dry-run: Show what would be removed
    [gem:package]...
  env: Show RubyGems environment information
  sources: Manage gem sources
    -a,--add <url:url>: Add a source
    -r,--remove <url:url>: Remove a source
    -l,--list: List sources
    -c,--clear-all: Clear the source cache
  build: Build a gem from a gemspec
    <gemspec:file>
  push: Push a gem to the gem server
    <gem:file>
  yank: Remove a pushed gem from the index
    -v,--version <version>: Version to yank
    <gem:package>
  contents: List the files in an installed gem
    <gem:package>
  dependency: Show gem dependencies
    -R,--reverse-dependencies: Show gems that depend on this one
    [gem:package]
  which: Find the location of a library file
    <file>
  pristine: Restore gems to their pristine condition
    --all: Restore all gems
    [gem:package]...
  fetch: Download a gem to the current directory
    <gem:package>
  owner: Manage gem owners
    <gem:package>
  help: Show help for a command
    [command]

bundle,bundler: Ruby dependency manager
  -v,--version: Show the Bundler version
  -h,--help: Show help
  install: Install the gems in the Gemfile
    -j,--jobs <n:number>: Install gems in parallel
    --local: Do not fetch gems from rubygems.org
    --retry <n:number>: Retry network requests this many times
    --gemfile <file:file>: Use this Gemfile
    --quiet: Only output warnings and errors
  update: Update gems to the latest versions
    --all: Update all gems
    --bundler: Update Bundler itself
    --conservative: Do not update shared dependencies
    -g,--group <group>: Only update gems in this group
    --patch: Prefer patch updates
    --minor: Prefer minor updates
    --major: Prefer major updates
    [gem:package]...
  exec !wrap: Run a command in the context of the bundle
    <command:command> [args]...
  add: Add a gem to the Gemfile
    -v,--version <version>: Version requirement
    -g,--group <group>: Add to this group
    --skip-install: Do not run bundle install
    <gem:package>...
  remove: Remove gems from the Gemfile
    <gem:package>...
  init: Generate a Gemfile in the current directory
  check: Check whether dependencies are satisfied
  list: List gems in the bundle
  info: Show information about a gem in the bundle
    --path: Print only the gem's path
    <gem:package>
  outdated: List outdated gems
  config: Manage Bundler configuration
    list: List configuration
    get: Get a configuration value
      <name>
    set: Set a configuration value
      --local: Set for this application
      --global: Set for the user
      <name> <value>
    unset: Unset a configuration value
      <name>
  lock: Create or update the lockfile
    --update: Update gems in the lockfile
  clean: Remove unused gems
    --dry-run: Show what would be removed
  binstubs: Install binstubs for a gem
    <gem:package>...
  cache: Package gems into vendor/cache
  open: Open a gem's source in the editor
    <gem:package>
  doctor: Check for common problems
  gem: Create a new gem skeleton
    <name>

rails: Ruby on Rails command line
  new: Create a new Rails application
    -d,--database <db:{sqlite3|mysql|postgresql|trilogy|oracle|sqlserver|jdbc}>: Database to preconfigure
    --api: Create an API-only application
    -T,--skip-test: Skip test files
    -j,--javascript <js:{importmap|bun|webpack|esbuild|rollup}>: JavaScript approach
    -c,--css <css:{tailwind|bootstrap|bulma|postcss|sass}>: CSS processor
    <path:dir>
  server,s: Start the Rails server
    -p,--port <port:port>: Port to listen on
    -b,--binding <host:host>: Address to bind to
    -e,--environment <env>: Environment to run in
    -d,--daemon: Run as a daemon
  console,c: Start the Rails console
    -e,--environment <env>: Environment to load
    --sandbox: Roll back changes on exit
  generate,g: Generate new code
    <generator> [args]...
  destroy,d: Undo code generated by generate
    <generator> [args]...
  dbconsole,db: Start a database console
  routes: List all defined routes
    -g,--grep <pattern>: Filter routes by pattern
    -c,--controller <name>: Filter routes by controller
  runner,r: Run Ruby code in the app context
    <code>
  test,t: Run tests
    [path:path]...
  db:migrate: Run pending migrations
  db:rollback: Roll back the last migration
  db:seed: Load seed data
  db:create: Create the database
  db:drop: Drop the database
  db:reset: Drop, recreate and seed the database
  db:prepare: Create or migrate the database as needed
  credentials:edit: Edit encrypted credentials
  assets:precompile: Compile assets for production

rake: Ruby build program
  -T,--tasks [pattern]: List tasks with descriptions
  -f,--rakefile <file:file>: Use this Rakefile
  -n,--dry-run: Do a dry run without executing actions
  -t,--trace: Turn on invoke and execute tracing
  -P,--prereqs: Display tasks and dependencies
  -j,--jobs <n:number>: Maximum number of parallel tasks
  -V,--version: Display the version
  -h,-H,--help: Show help
  [task]...

php: PHP command-line interpreter
  -r <code>: Run PHP code without script tags
  -f <file:file>: Parse and execute a file
  -S <address>: Run the built-in web server, e.g. localhost:8000
  -t <docroot:dir>: Document root for the built-in server
  -a: Run as an interactive shell
  -l: Syntax check only
  -m: Show compiled-in modules
  -i: Show PHP information
  -c <path:path>: Look for php.ini here
  -n: Do not use any php.ini file
  -d <key=value>: Set an INI entry
  --ini: Show configuration file names
  -v,--version: Show the version
  -h,--help: Show help
  [script:file] [args]...

composer: PHP dependency manager
  -n,--no-interaction: Do not ask interactive questions
  -q,--quiet: Do not output any message
  -v,--verbose: Increase verbosity
  -d,--working-dir <dir:dir>: Use this working directory
  --no-plugins: Disable plugins
  --no-ansi: Disable ANSI output
  -V,--version: Show the version
  -h,--help: Show help
  install,i: Install dependencies from the lock file
    --no-dev: Skip require-dev packages
    --prefer-dist: Prefer distribution archives
    --prefer-source: Prefer source checkouts
    -o,--optimize-autoloader: Optimize the autoloader
    --no-scripts: Skip scripts
    --ignore-platform-reqs: Ignore platform requirements
    --dry-run: Show what would be done
    --no-progress: Hide the progress display
  update,u,upgrade: Update dependencies
    --no-dev: Skip require-dev packages
    -w,--with-dependencies: Also update dependencies
    -W,--with-all-dependencies: Update all dependencies too
    --lock: Only update the lock file hash
    --dry-run: Show what would be done
    --prefer-lowest: Prefer the lowest versions
    [packages:package]...
  require,r: Add packages to composer.json
    --dev: Add to require-dev
    --no-update: Do not update dependencies
    -W,--with-all-dependencies: Update dependencies too
    <packages:package>...
  remove,rm: Remove packages
    --dev: Remove from require-dev
    --no-update: Do not update dependencies
    <packages:package>...
  dump-autoload,dumpautoload: Regenerate the autoloader
    -o,--optimize: Optimize for production
    -a,--classmap-authoritative: Only load classes from the classmap
    --no-dev: Exclude autoload-dev rules
  create-project: Create a project from a package
    --prefer-dist: Prefer distribution archives
    --no-dev: Skip require-dev packages
    <package:package> [directory:dir] [version]
  show,info: Show information about packages
    -i,--installed: List installed packages
    -t,--tree: Show the dependency tree
    -l,--latest: Show the latest version
    -o,--outdated: Show only outdated packages
    -D,--direct: Show only direct dependencies
    -s,--self: Show the root package
    [package:package]
  outdated: Show outdated packages
    -D,--direct: Show only direct dependencies
    --minor-only: Show only minor updates
  search: Search for packages
    <tokens>...
  validate: Validate composer.json
  diagnose: Diagnose common problems
  self-update,selfupdate: Update Composer itself
    -r,--rollback: Roll back to the previous version
    --stable: Use the stable channel
    --preview: Use the preview channel
    --snapshot: Use the snapshot channel
  run-script,run: Run a script from composer.json
    --dev: Enable dev mode
    <script> [args]...
  exec: Run a vendored binary
    <binary> [args]...
  global: Run a command in the global directory
    <command> [args]...
  config: Set configuration options
    -g,--global: Use the global config file
    -l,--list: List configuration
    --unset: Remove a setting
    [key] [value]...
  init: Create a composer.json interactively
  why,depends: Show why a package is installed
    -t,--tree: Show as a recursive tree
    <package:package>
  why-not,prohibits: Show what prevents a version from installing
    <package:package> [version]
  audit: Check for security vulnerabilities
    --no-dev: Skip require-dev packages
  licenses: Show licenses of dependencies
  clear-cache,clearcache,cc: Clear the package cache
  check-platform-reqs: Check that platform requirements are met
  fund: Show funding information
  bump: Raise version constraints to installed versions
  reinstall: Reinstall packages
    <packages:package>...
  status: Show local modifications to packages
  suggests: Show package suggestions
  archive: Create an archive of a package

perl: Practical Extraction and Report Language
  -e <code>: Run one line of program
  -E <code>: Like -e, but enable all optional features
  -n: Wrap the script in a while (<>) loop
  -p: Like -n, but print each line
  -i: Edit files in place (optional backup extension)
  -l: Enable automatic line-ending processing
  -a: Autosplit mode with -n or -p
  -F <pattern>: Split pattern for -a
  -w: Enable many useful warnings
  -W: Enable all warnings
  -c: Check syntax only
  -d: Run under the debugger
  -I <dir:dir>: Add a directory to @INC
  -M: Load a module, e.g. -MData::Dumper
  -s: Enable switch parsing for script arguments
  -T: Enable taint checks
  -x: Ignore text before the #!perl line
  -v: Print the version
  -V: Print configuration summary
  -h: Show help
  [script:file] [args]...

cpan: Install Perl modules from CPAN
  -i: Install modules
  -f: Force the operation
  -T: Do not run tests
  -l: List installed modules
  -O: Show out-of-date modules
  -u: Upgrade all installed modules
  -v: Print the version
  [module]...

# ---------------------------------------------------------------- Databases
sqlite3: Command-line interface for SQLite
  -header: Turn headers on
  -noheader: Turn headers off
  -csv: Set output mode to csv
  -json: Set output mode to json
  -line: Set output mode to line
  -column: Set output mode to column
  -box: Set output mode to box
  -table: Set output mode to table
  -markdown: Set output mode to markdown
  -html: Set output mode to HTML
  -list: Set output mode to list
  -separator <sep>: Set the column separator
  -nullvalue <text>: Set the text for NULL values
  -cmd <command>: Run a command before reading stdin
  -init <file:file>: Read and process a file first
  -batch: Force batch I/O
  -bail: Stop after the first error
  -echo: Print commands before execution
  -interactive: Force interactive I/O
  -readonly: Open the database read-only
  -version: Show the SQLite version
  -help: Show help
  [database:file] [sql]

mysql,mariadb: MySQL and MariaDB command-line client
  -u,--user <user>: Database user to connect as
  -p,--password: Prompt for a password (or give it joined)
  -h,--host <host:host>: Host to connect to
  -P,--port <port:port>: TCP port to connect to
  -D,--database <db>: Database to use
  -e,--execute <sql>: Execute a statement and quit
  -S,--socket <socket:file>: Socket file to connect through
  -B,--batch: Print results with tab separators
  -N,--skip-column-names: Do not write column names
  -t,--table: Output in table format
  -E,--vertical: Print query output rows vertically
  -s,--silent: Produce less output
  -v,--verbose: Produce more output
  -f,--force: Continue even after an SQL error
  -A,--no-auto-rehash: Disable automatic rehashing
  -X,--xml: Produce XML output
  -H,--html: Produce HTML output
  --ssl-mode <mode:{DISABLED|PREFERRED|REQUIRED|VERIFY_CA|VERIFY_IDENTITY}>: Desired security state
  --protocol <protocol:{TCP|SOCKET|PIPE|MEMORY}>: Transport protocol
  --defaults-file <file:file>: Read options only from this file
  -V,--version: Show the version
  -?,--help: Show help
  [database]

mysqldump,mariadb-dump: Dump MySQL databases as SQL
  -u,--user <user>: Database user to connect as
  -p,--password: Prompt for a password (or give it joined)
  -h,--host <host:host>: Host to connect to
  -P,--port <port:port>: TCP port to connect to
  -A,--all-databases: Dump all databases
  -B,--databases: Treat all arguments as database names
  --single-transaction: Dump inside a single transaction
  -R,--routines: Include stored routines
  --triggers: Include triggers
  -E,--events: Include events
  -d,--no-data: Do not dump table contents
  -t,--no-create-info: Do not write CREATE TABLE statements
  --add-drop-table: Add DROP TABLE before each CREATE
  --add-drop-database: Add DROP DATABASE before each CREATE
  -r,--result-file <file:path>: Write output to a file
  -w,--where <condition>: Dump only rows matching a condition
  -l,--lock-tables: Lock all tables for read
  --skip-lock-tables: Do not lock tables
  -q,--quick: Retrieve rows one at a time
  --compact: Produce more compact output
  --hex-blob: Dump binary columns in hexadecimal
  --no-tablespaces: Do not write tablespace statements
  [database] [tables]...

mysqladmin: Administer a MySQL server
  -u,--user <user>: Database user to connect as
  -p,--password: Prompt for a password (or give it joined)
  -h,--host <host:host>: Host to connect to
  -P,--port <port:port>: TCP port to connect to
  status: Show a short server status message
  ping: Check whether the server is alive
  version: Show server version information
  processlist: Show active server threads
  variables: Show server system variables
  extended-status: Show server status variables
  create: Create a database
    <db>
  drop: Drop a database
    <db>
  flush-privileges: Reload the grant tables
  kill: Kill server threads
    <id>...
  password: Set a new password
    <new-password>
  shutdown: Shut down the server

psql: PostgreSQL interactive terminal
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: Database user name
  -d,--dbname <db>: Database name to connect to
  -c,--command <sql>: Run a single command and exit
  -f,--file <file:file>: Execute commands from a file
  -W,--password: Force a password prompt
  -w,--no-password: Never prompt for a password
  -l,--list: List available databases and exit
  -v,--set,--variable <name=value>: Set a psql variable
  -X,--no-psqlrc: Do not read the startup file
  -1,--single-transaction: Run as a single transaction
  -A,--no-align: Unaligned table output mode
  -t,--tuples-only: Print rows only
  -x,--expanded: Turn on expanded table output
  -q,--quiet: Run quietly
  -o,--output <file:path>: Send query results to a file
  -F,--field-separator <sep>: Field separator for unaligned output
  -a,--echo-all: Echo all input from script
  -e,--echo-queries: Echo commands sent to the server
  -E,--echo-hidden: Display queries that internal commands generate
  -b,--echo-errors: Echo failed commands
  -L,--log-file <file:path>: Log the session to a file
  -s,--single-step: Single-step mode
  -H,--html: HTML table output mode
  --csv: CSV table output mode
  -V,--version: Show the version
  -?,--help: Show help
  [dbname] [username]

pg_dump: Dump a PostgreSQL database
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: Database user name
  -W,--password: Force a password prompt
  -w,--no-password: Never prompt for a password
  -d,--dbname <db>: Database to dump
  -f,--file <file:path>: Output file or directory
  -F,--format <format:{p|c|d|t|plain|custom|directory|tar}>: Output format
  -j,--jobs <n:number>: Dump this many tables in parallel
  -a,--data-only: Dump only the data
  -s,--schema-only: Dump only the schema
  -n,--schema <pattern>: Dump only matching schemas
  -N,--exclude-schema <pattern>: Do not dump matching schemas
  -t,--table <pattern>: Dump only matching tables
  -T,--exclude-table <pattern>: Do not dump matching tables
  -c,--clean: Drop objects before recreating them
  -C,--create: Include commands to create the database
  --if-exists: Use IF EXISTS when dropping objects
  -O,--no-owner: Skip restoration of object ownership
  -x,--no-privileges: Do not dump privileges
  -Z,--compress <level>: Compression level
  --inserts: Dump data as INSERT commands
  --column-inserts: Dump data as INSERTs with column names
  -v,--verbose: Verbose mode
  -V,--version: Show the version
  [dbname]

pg_dumpall: Dump all databases of a PostgreSQL cluster
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: Database user name
  -f,--file <file:path>: Output file
  -g,--globals-only: Dump only roles and tablespaces
  -r,--roles-only: Dump only roles
  -s,--schema-only: Dump only the schema
  -a,--data-only: Dump only the data
  -c,--clean: Drop databases before recreating them
  -v,--verbose: Verbose mode

pg_restore: Restore a PostgreSQL database from an archive
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: Database user name
  -d,--dbname <db>: Database to restore into
  -F,--format <format:{c|d|t|custom|directory|tar}>: Archive format
  -j,--jobs <n:number>: Restore in parallel
  -l,--list: Print the archive's table of contents
  -L,--use-list <file:file>: Restore only items in this list
  -a,--data-only: Restore only the data
  -s,--schema-only: Restore only the schema
  -n,--schema <name>: Restore only this schema
  -t,--table <name>: Restore only this table
  -c,--clean: Drop objects before recreating them
  -C,--create: Create the target database
  --if-exists: Use IF EXISTS when dropping objects
  -O,--no-owner: Skip restoration of object ownership
  -x,--no-privileges: Skip restoration of privileges
  -1,--single-transaction: Restore as a single transaction
  -e,--exit-on-error: Exit on the first error
  -v,--verbose: Verbose mode
  <file:path>

pg_isready: Check the connection status of a PostgreSQL server
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: Database user name
  -d,--dbname <db>: Database name
  -t,--timeout <seconds:number>: Seconds to wait
  -q,--quiet: Run quietly

createdb: Create a new PostgreSQL database
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: User name to connect as
  -O,--owner <owner>: Database user to own the new database
  -E,--encoding <encoding>: Character encoding
  -T,--template <template>: Template database to copy
  <dbname> [description]

dropdb: Remove a PostgreSQL database
  -h,--host <host:host>: Database server host
  -p,--port <port:port>: Database server port
  -U,--username <user>: User name to connect as
  --if-exists: Do not error if the database does not exist
  -i,--interactive: Prompt before deleting
  -f,--force: Terminate existing connections first
  <dbname>

redis-cli: Redis command-line client
  -h <host:host>: Server hostname
  -p <port:port>: Server port
  -a <password>: Password to use when connecting
  --user <username>: ACL username
  -n <db:number>: Database number
  -u <uri:url>: Server URI
  -s <socket:file>: Server socket
  -c: Enable cluster mode
  -r <repeat:number>: Execute the command this many times
  -i <interval:number>: Wait seconds between repeats
  -x: Read the last argument from stdin
  --tls: Establish a secure TLS connection
  --cacert <file:file>: CA certificate file
  --cert <file:file>: Client certificate file
  --key <file:file>: Client private key file
  --raw: Use raw formatting for replies
  --no-raw: Force formatted output
  --csv: Output in CSV format
  --stat: Print rolling server stats
  --latency: Enter a continuous latency sampling mode
  --latency-history: Sample latency over time
  --bigkeys: Sample keys looking for big keys
  --memkeys: Sample keys looking for memory-heavy keys
  --hotkeys: Sample keys looking for hot keys
  --scan: List all keys using SCAN
  --pattern <pattern>: Key pattern for --scan
  --pipe: Transfer raw Redis protocol from stdin
  --rdb <file:path>: Transfer an RDB dump to a file
  --eval <file:file>: Send an EVAL command using a Lua script
  --cluster <command>: Cluster manager command
  -v,--version: Show the version
  --help: Show help
  [command] [args]...

mongosh: MongoDB shell
  --host <host:host>: Server to connect to
  --port <port:port>: Port to connect to
  -u,--username <user>: Username for authentication
  -p,--password <password>: Password for authentication
  --authenticationDatabase <db>: Authentication database
  --eval <javascript>: Evaluate JavaScript
  -f,--file <file:file>: Load and run a JavaScript file
  --quiet: Suppress extraneous output
  --norc: Do not run the .mongoshrc.js file
  --nodb: Start without a database connection
  --shell: Run the shell after executing files
  --tls: Use TLS for the connection
  --tlsCAFile <file:file>: CA file for TLS
  --tlsCertificateKeyFile <file:file>: Client certificate for TLS
  --version: Show the version
  -h,--help: Show help
  [connection:url]

# ---------------------------------------------------------------- Web servers
nginx: HTTP and reverse proxy server
  -t: Test the configuration and exit
  -T: Test the configuration and dump it
  -s <signal:{stop|quit|reload|reopen}>: Send a signal to the master process
  -c <file:file>: Use this configuration file
  -p <prefix:dir>: Set the prefix path
  -g <directives>: Set global directives
  -e <file:path>: Set the error log file
  -q: Suppress non-error messages during testing
  -v: Show the version
  -V: Show the version and configure options
  -h,-?: Show help

apachectl,apache2ctl @linux,macos: Apache HTTP server control interface
  -t: Run a configuration syntax test
  -S: Show parsed virtual host settings
  -M: List loaded modules
  -v: Show the version
  -V: Show the version and build parameters
  -k <action:{start|stop|restart|graceful|graceful-stop}>: Signal the server
  start: Start the server
  stop: Stop the server
  restart: Restart the server
  graceful: Gracefully restart the server
  graceful-stop: Gracefully stop the server
  configtest: Run a configuration syntax test
  status: Show a brief status report

a2ensite @linux: Enable an Apache site
  -q,--quiet: Do not show informative messages
  <site>...

a2dissite @linux: Disable an Apache site
  -q,--quiet: Do not show informative messages
  <site>...

a2enmod @linux: Enable an Apache module
  -q,--quiet: Do not show informative messages
  <module>...

a2dismod @linux: Disable an Apache module
  -q,--quiet: Do not show informative messages
  <module>...

%pkgl_certbot:
  -d,--domains <domain:host>: Domain names to include
  --cert-name <name>: Certificate name
  --nginx: Use the nginx plugin
  --apache: Use the Apache plugin
  --standalone: Run a standalone webserver
  --webroot: Place files in a server's webroot
  -w,--webroot-path <dir:dir>: Webroot directory
  --manual: Obtain certificates interactively
  --preferred-challenges <type:{http|dns|http-01|dns-01}>: Preferred challenge types
  -m,--email <email>: Email for account notifications
  --agree-tos: Agree to the ACME terms of service
  -n,--non-interactive: Run without asking for input
  --dry-run: Test without saving certificates
  --staging,--test-cert: Use the staging server
  --force-renewal: Renew even if not near expiry
  --expand: Add domains to an existing certificate
  --key-type <type:{rsa|ecdsa}>: Type of key to generate
  --rsa-key-size <bits:number>: Size of the RSA key
  --redirect: Redirect HTTP traffic to HTTPS

certbot @linux,macos: Obtain and install Let's Encrypt certificates
  &use pkgl_certbot
  -c,--config <file:file>: Path to a config file
  -v,--verbose: Increase verbosity
  -q,--quiet: Silence all output except errors
  --version: Show the version
  -h,--help: Show help
  run: Obtain and install a certificate
    &use pkgl_certbot
  certonly: Obtain a certificate without installing it
    &use pkgl_certbot
  renew: Renew all certificates near expiry
    --dry-run: Test renewal without saving certificates
    --force-renewal: Renew even if not near expiry
    --cert-name <name>: Renew only this certificate
    --deploy-hook <cmd:command>: Command to run after each renewal
    --pre-hook <cmd:command>: Command to run before renewing
    --post-hook <cmd:command>: Command to run after renewing
    --no-random-sleep-on-renew: Do not sleep before renewing
    -q,--quiet: Silence all output except errors
  certificates: List certificates managed by Certbot
    --cert-name <name>: Show only this certificate
  delete: Delete a certificate
    --cert-name <name>: Certificate to delete
  revoke: Revoke a certificate
    --cert-path <file:file>: Path to the certificate
    --cert-name <name>: Certificate to revoke
    --reason <reason:{unspecified|keycompromise|affiliationchanged|superseded|cessationofoperation}>: Revocation reason
  install: Install an existing certificate
    --cert-name <name>: Certificate to install
    --nginx: Use the nginx plugin
    --apache: Use the Apache plugin
  register: Create an ACME account
    -m,--email <email>: Email for account notifications
    --agree-tos: Agree to the ACME terms of service
  unregister: Deactivate an ACME account
  reconfigure: Change a certificate's renewal settings
    --cert-name <name>: Certificate to change
  enhance: Add security enhancements to a configuration
  plugins: List installed plugins
  update_account: Update account information
    -m,--email <email>: New email address

# ---------------------------------------------------------------- Data tools / editors
jq: Command-line JSON processor
  -r,--raw-output: Output strings without quotes
  -j,--join-output: Like -r, without newlines
  --raw-output0: Like -r, with NUL separators
  -c,--compact-output: Compact instead of pretty output
  -n,--null-input: Use null as the single input
  -s,--slurp: Read all inputs into an array
  -R,--raw-input: Read each line as a string
  -e,--exit-status: Set exit status from the last output
  -S,--sort-keys: Sort object keys
  -C,--color-output: Colorize JSON output
  -M,--monochrome-output: Disable colored output
  -a,--ascii-output: Escape non-ASCII characters
  --tab: Indent with tabs
  --indent <n:number>: Indent with this many spaces
  --arg <name>: Bind a string variable (takes name and value)
  --argjson <name>: Bind a JSON variable (takes name and value)
  --slurpfile <name>: Bind a file's JSON values as an array
  --rawfile <name>: Bind a file's contents as a string
  --args: Treat remaining arguments as string arguments
  --jsonargs: Treat remaining arguments as JSON arguments
  -f,--from-file <file:file>: Read the filter from a file
  -L <dir:dir>: Add a directory to the module search path
  --seq: Use the application/json-seq MIME type
  --stream: Parse input in streaming fashion
  -V,--version: Show the version
  -h,--help: Show help
  <filter> [files:file]...

yq: Command-line YAML, JSON and XML processor
  -i,--inplace: Update the file in place
  -o,--output-format <format:{yaml|json|props|csv|tsv|xml|base64|uri|shell}>: Output format
  -p,--input-format <format:{auto|yaml|json|props|csv|tsv|xml|base64|uri|toml}>: Input format
  -P,--prettyPrint: Pretty print
  -I,--indent <n:number>: Indentation spaces
  -n,--null-input: Do not read input
  -e,--exit-status: Set exit status if there are no matches
  -C,--colors: Force colored output
  -M,--no-colors: Force non-colored output
  -N,--no-doc: Do not print document separators
  -s,--split-exp <expression>: Split results into files
  --from-file <file:file>: Load the expression from a file
  -V,--version: Show the version
  -h,--help: Show help
  eval,e: Apply an expression to each document
    <expression> [files:file]...
  eval-all,ea: Apply an expression to all documents at once
    <expression> [files:file]...

code: Visual Studio Code command-line interface
  -n,--new-window: Open a new window
  -r,--reuse-window: Open in the last active window
  -g,--goto <location>: Open a file at a line, e.g. file:line
  -d,--diff: Compare two files
  -m,--merge: Perform a three-way merge
  -a,--add <folder:dir>: Add folders to the last active window
  -w,--wait: Wait for the files to be closed
  --locale <locale>: Display language
  --user-data-dir <dir:dir>: User data directory
  --profile <name>: Open with this profile
  --extensions-dir <dir:dir>: Extensions directory
  --list-extensions: List installed extensions
  --show-versions: Show extension versions with --list-extensions
  --install-extension <ext>: Install or update an extension
  --uninstall-extension <ext>: Uninstall an extension
  --disable-extensions: Disable all installed extensions
  --disable-extension <ext>: Disable an extension
  --disable-gpu: Disable GPU hardware acceleration
  -s,--status: Print diagnostics information
  --verbose: Print verbose output
  -v,--version: Print the version
  -h,--help: Show help
  [paths:path]...
