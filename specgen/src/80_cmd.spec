# cmd.exe built-ins and Windows executables
@platforms windows

winget: Windows Package Manager
  -v,--version: Show the winget version
  --info: Show general info and paths
  -?,--help: Show help
  install,add: Install a package
    -q,--query <query>: Search query for the package
    --id <id:package>: Filter by package ID
    --name <name>: Filter by package name
    --moniker <moniker>: Filter by package moniker
    -v,--version <version>: Install a specific version
    -s,--source <source>: Use this source, e.g. winget or msstore
    -e,--exact: Match the query exactly
    -i,--interactive: Request interactive installation
    -h,--silent: Request silent installation
    --scope <scope:{user|machine}>: Install for the user or the machine
    -a,--architecture <arch:{x86|x64|arm|arm64}>: Architecture to install
    -l,--location <dir:dir>: Install location
    --override <args>: Replace the installer arguments
    --custom <args>: Append to the installer arguments
    --force: Override the installer hash check
    --skip-dependencies: Do not install dependencies
    --no-upgrade: Skip if a version is already installed
    -m,--manifest <file:file>: Install from a local manifest
    --accept-package-agreements: Accept package license agreements
    --accept-source-agreements: Accept source agreements
    -o,--log <file:file>: Write installer logs here
    [query:package]
  search,find: Find packages
    -q,--query <query>: Search query
    --id <id>: Filter by package ID
    --name <name>: Filter by package name
    --moniker <moniker>: Filter by package moniker
    --tag <tag>: Filter by tag
    --cmd,--command <command>: Filter by command
    -s,--source <source>: Search this source
    -n,--count <n:number>: Show at most n results
    -e,--exact: Match the query exactly
    --accept-source-agreements: Accept source agreements
    [query]
  list,ls: Show installed packages
    -q,--query <query>: Search query
    --id <id:package>: Filter by package ID
    --name <name>: Filter by package name
    -s,--source <source>: Filter by source
    -n,--count <n:number>: Show at most n results
    -e,--exact: Match the query exactly
    --upgrade-available: Only packages with upgrades
    --include-unknown,-u: Include packages of unknown version
    [query:package]
  upgrade,update: Upgrade installed packages
    -q,--query <query>: Search query for the package
    --id <id:package>: Filter by package ID
    --name <name>: Filter by package name
    -r,--recurse,--all: Upgrade all installed packages
    -u,--include-unknown: Include packages of unknown version
    --include-pinned: Also upgrade pinned packages
    -v,--version <version>: Upgrade to a specific version
    -s,--source <source>: Use this source
    -e,--exact: Match the query exactly
    -i,--interactive: Request interactive installation
    -h,--silent: Request silent installation
    --force: Override the installer hash check
    --accept-package-agreements: Accept package license agreements
    --accept-source-agreements: Accept source agreements
    [query:package]
  uninstall,remove,rm: Uninstall a package
    -q,--query <query>: Search query for the package
    --id <id:package>: Filter by package ID
    --name <name>: Filter by package name
    -v,--version <version>: Uninstall a specific version
    -s,--source <source>: Use this source
    -e,--exact: Match the query exactly
    -i,--interactive: Request interactive uninstall
    -h,--silent: Request silent uninstall
    --force: Uninstall even if checks fail
    --purge: Delete all package files, including data
    --preserve: Keep package data files
    [query:package]
  show,view: Show information about a package
    -q,--query <query>: Search query for the package
    --id <id:package>: Filter by package ID
    --name <name>: Filter by package name
    -v,--version <version>: Show a specific version
    -s,--source <source>: Use this source
    -e,--exact: Match the query exactly
    --versions: List available versions
    [query:package]
  source: Manage package sources
    add: Add a new source
      -n,--name <name>: Name of the source
      -a,--arg <url:url>: Argument for the source, e.g. a URL
      -t,--type <type>: Type of the source
      [name] [arg:url]
    list,ls: List sources
      -n,--name <name>: Show this source
    update,refresh: Update sources
      -n,--name <name>: Update this source
    remove,rm: Remove a source
      -n,--name <name>: Source to remove
      <name>
    reset: Reset sources to the default
      --force: Reset without prompting
    export: Export current sources
  settings,config: Open settings or set administrator settings
    --enable <setting>: Enable an administrator setting
    --disable <setting>: Disable an administrator setting
    export: Export settings as JSON
  features: Show the status of experimental features
  export: Export a list of installed packages
    -o,--output <file:file>: File to write the list to
    -s,--source <source>: Export packages from this source
    --include-versions: Include package versions
    --accept-source-agreements: Accept source agreements
    <output:file>
  import: Install all packages in a list
    -i,--import-file <file:file>: File listing the packages
    --ignore-unavailable: Ignore unavailable packages
    --ignore-versions: Ignore versions in the import file
    --no-upgrade: Skip packages already installed
    --accept-package-agreements: Accept package license agreements
    --accept-source-agreements: Accept source agreements
    <file:file>
  pin: Manage package pins
    add: Pin a package
      --id <id:package>: Package ID to pin
      -v,--version <version>: Pin to this version
      --blocking: Block all upgrades of the package
      [query:package]
    remove: Unpin a package
      --id <id:package>: Package ID to unpin
      [query:package]
    list: List pinned packages
    reset: Remove all pins
      --force: Reset without prompting
  download: Download a package installer
    --id <id:package>: Package ID to download
    -d,--download-directory <dir:dir>: Directory to download into
    [query:package]
  hash: Compute the hash of an installer file
    -f,--file <file:file>: File to hash
    <file:file>
  validate: Validate a manifest file
    --manifest <file:file>: Manifest to validate
    <manifest:file>
  configure: Apply a WinGet configuration file
    -f,--file <file:file>: Configuration file
    --accept-configuration-agreements: Accept configuration agreements
    [file:file]
  repair: Repair a package
    --id <id:package>: Package ID to repair
    [query:package]

choco: Chocolatey package manager for Windows
  -y,--yes,--confirm: Answer yes to all prompts
  -f,--force: Force the behavior
  -v,--verbose: Show verbose messages
  -d,--debug: Show debug messages
  --noop,--whatif: Show what would happen without doing it
  -r,--limit-output: Limit output to essential information
  --no-progress: Do not show download progress
  -?,-h,--help: Show help
  --version: Show the Chocolatey version
  install: Install packages
    -s,--source <source>: Package source to use
    --version <version>: Install a specific version
    --pre,--prerelease: Include prerelease versions
    -y,--yes,--confirm: Answer yes to all prompts
    -f,--force: Reinstall even if already installed
    --ia,--installargs,--install-arguments <args>: Arguments for the native installer
    -o,--override,--overrideargs,--overridearguments: Replace native installer arguments
    --params,--parameters,--pkgparameters,--packageparameters,--package-parameters <params>: Parameters for the package
    -x,--forcedependencies,--force-dependencies: Reinstall dependencies too
    -i,--ignoredependencies,--ignore-dependencies: Ignore dependencies
    --ignore-checksums: Skip checksum verification
    --allow-downgrade: Allow installing a lower version
    --no-progress: Do not show download progress
    <package:package>...
  upgrade: Upgrade packages (use 'all' for everything)
    -s,--source <source>: Package source to use
    --version <version>: Upgrade to a specific version
    --pre,--prerelease: Include prerelease versions
    -y,--yes,--confirm: Answer yes to all prompts
    --except <packages>: Packages to skip with 'all'
    --ignore-checksums: Skip checksum verification
    --allow-downgrade: Allow installing a lower version
    --params,--parameters,--pkgparameters,--packageparameters,--package-parameters <params>: Parameters for the package
    <package:package>...
  uninstall: Uninstall packages
    --version <version>: Uninstall a specific version
    -a,--allversions,--all-versions: Uninstall all versions
    -x,--forcedependencies,--force-dependencies: Also uninstall dependencies
    -y,--yes,--confirm: Answer yes to all prompts
    <package:package>...
  search,find: Search remote packages
    -s,--source <source>: Package source to search
    -e,--exact: Match the package ID exactly
    --by-id-only: Match only on package IDs
    --pre,--prerelease: Include prerelease versions
    -a,--allversions,--all-versions: Show all versions
    --page <n:number>: Page of results to show
    --page-size <n:number>: Results per page
    <query>
  list: List installed packages
    -e,--exact: Match the package ID exactly
    --id-only: Show only package IDs
    [filter:package]
  outdated: List packages with available upgrades
    -s,--source <source>: Package source to check
    --ignore-pinned: Ignore pinned packages
    --ignore-unfound: Ignore packages not found in sources
    --pre,--prerelease: Include prerelease versions
  info: Show information about a package
    -s,--source <source>: Package source to query
    --version <version>: Show a specific version
    --pre,--prerelease: Include prerelease versions
    <package:package>
  pin: Pin packages to suppress upgrades
    list: List pinned packages
    add: Pin a package
      -n,--name <package:package>: Package to pin
      --version <version>: Pin to this version
    remove: Unpin a package
      -n,--name <package:package>: Package to unpin
  source: Manage package sources
    list: List sources
    add: Add a source
      -n,--name <name>: Name of the source
      -s,--source <url:url>: Source location
      --priority <n:number>: Priority of the source
      -u,--user <user>: User name for the source
      -p,--password <password>: Password for the source
    remove: Remove a source
      -n,--name <name>: Source to remove
    enable: Enable a source
      -n,--name <name>: Source to enable
    disable: Disable a source
      -n,--name <name>: Source to disable
  config: View and change Chocolatey settings
    list: List settings
    get: Get a setting
      --name <name>: Setting to get
    set: Set a setting
      --name <name>: Setting to set
      --value <value>: Value of the setting
    unset: Reset a setting
      --name <name>: Setting to reset
  feature: View and toggle Chocolatey features
    list: List features
    enable: Enable a feature
      -n,--name <name>: Feature to enable
    disable: Disable a feature
      -n,--name <name>: Feature to disable
  export: Export installed packages to a packages.config file
    -o,--output-file-path <file:file>: File to write
    --include-version-numbers: Include package versions
  new: Generate files for a new package
    <name>
  pack: Package a nuspec into a nupkg
    --outputdirectory,--output-directory <dir:dir>: Where to write the package
    [nuspec:file]
  push: Push a package to a source
    -s,--source <source>: Source to push to
    -k,--key,--apikey,--api-key <key>: API key for the source
    [nupkg:file]
  apikey: Manage API keys for sources
    -s,--source <source>: Source the key is for
    -k,--key,--apikey,--api-key <key>: API key to save
  cache: Manage the Chocolatey HTTP cache
    list: List cached items
    remove: Remove cached items
  help: Show help for a command
    [command]

scoop: Command-line installer for Windows
  install: Install apps
    -g,--global: Install the app globally
    -i,--independent: Do not install dependencies
    -k,--no-cache: Do not use the download cache
    -u,--no-update-scoop: Do not update Scoop first
    -s,--skip-hash-check: Skip hash validation
    -a,--arch <arch:{32bit|64bit|arm64}>: Use this architecture
    <app:package>...
  uninstall: Uninstall apps
    -g,--global: Uninstall a globally installed app
    -p,--purge: Also remove persisted data
    <app:package>...
  update: Update apps, or Scoop itself
    -f,--force: Force update even without a new version
    -g,--global: Update globally installed apps
    -i,--independent: Do not install dependencies
    -k,--no-cache: Do not use the download cache
    -s,--skip-hash-check: Skip hash validation
    -q,--quiet: Hide extraneous messages
    -a,--all: Update all apps
    [app:package]...
  search: Search available apps
    [query]
  list: List installed apps
    [query]
  info: Display information about an app
    <app:package>
  status: Show status and check for new app versions
  bucket: Manage Scoop buckets
    add: Add a bucket
      <name> [repo:url]
    list: List added buckets
    known: List known buckets
    rm: Remove a bucket
      <name>
  cleanup: Remove old versions of apps
    -a,--all: Clean up all apps
    -g,--global: Clean up global apps
    -k,--cache: Also remove outdated downloads
    [app:package]...
  cache: Show or clear the download cache
    show: Show the download cache
    rm: Remove cached downloads
  hold: Hold an app to disable updates
    <app:package>...
  unhold: Unhold an app to enable updates
    <app:package>...
  reset: Switch to an app version or re-create shims
    <app:package>...
  which: Locate a shim or executable
    <command:command>
  home: Open an app's homepage
    <app:package>
  prefix: Return the path to an app
    <app:package>
  checkup: Check for potential problems
  config: Get or set configuration values
    [name] [value]
  export: Export installed apps and buckets as JSON
  import: Import apps and buckets from a JSON file
    <file:file>
  download: Download apps into the cache
    <app:package>...
  depends: List the dependencies of an app
    <app:package>
  cat: Show the manifest of an app
    <app:package>
  alias: Manage Scoop aliases
  shim: Manage Scoop shims
  help: Show help for a command
    [command]

wsl !wrap: Windows Subsystem for Linux
  -d,--distribution <distro>: Run the specified distribution
  -u,--user <user:user>: Run as the specified user
  -e,--exec <command:command>: Run a command without the Linux shell
  --cd <dir:dir>: Start in this directory
  --shell-type <type:{standard|login|none}>: Shell type for the command
  --system: Run a shell for the system distribution
  --install: Install WSL or a distribution
  --web-download: Download from the internet, not the Store
  --no-launch: Do not launch the distribution after install
  --no-distribution: Install WSL without a distribution
  -l,--list: List installed distributions
  --verbose: Show detailed information with --list
  -q,--quiet: Show only distribution names with --list
  --all: List all distributions, including ones in use
  --running: List only running distributions
  -o,--online: List distributions available to install
  -s,--set-default <distro>: Set the default distribution
  --set-version <distro>: Change a distribution's WSL version
  --set-default-version <version:{1|2}>: WSL version for new distributions
  --shutdown: Terminate all distributions and the WSL 2 VM
  -t,--terminate <distro>: Terminate a distribution
  --unregister <distro>: Unregister and delete a distribution
  --export <distro>: Export a distribution to a tar file
  --import <distro>: Import a tar file as a distribution
  --import-in-place <distro>: Import an existing .vhdx
  --vhd: Export or import a .vhdx instead of a tar
  --update: Update WSL
  --pre-release: Update to a pre-release version
  --status: Show the status of WSL
  -v,--version: Show version information
  --mount <disk>: Attach and mount a physical or virtual disk
  --unmount [disk]: Unmount and detach disks
  --bare: Attach the disk without mounting it
  --manage <distro>: Change distribution-specific options
  --help: Show usage information
  [command:command] [args]...

# --- Shared fragments (names prefixed cmd_ because fragments are global) -------

%cmd_remote:
  /s <computer:host>: Remote computer to connect to
  /u <user:user>: Run with this user's credentials
  /p <password>: Password for the /u user

%cmd_regview:
  /reg:32: Use the 32-bit registry view
  /reg:64: Use the 64-bit registry view

%cmd_wmic_verbs:
  get: Get property values, e.g. get name,processid
    /value: Show each property as name=value
    /all: Show all properties as a table
    /format:list: Format output as a list
    /format:csv: Format output as CSV
    /format:table: Format output as a table
    [properties]
  list: List instances
    [format:{brief|full|instance|status|system|writeable}]
  where: Filter instances, e.g. where name='notepad.exe'
    <condition> [verb:{get|list|call|delete|set}] [args]...
  call: Call a method, e.g. call terminate
    <method> [args]...
  set: Set property values
    <assignment>...
  delete: Delete the instances
  assoc: Show associated instances

%cmd_fw_rule_params:
  [param:{name=|dir=in|dir=out|action=allow|action=block|action=bypass|protocol=TCP|protocol=UDP|protocol=ICMPv4|protocol=ICMPv6|protocol=any|localport=|remoteport=|localip=|remoteip=|program=|service=|enable=yes|enable=no|profile=domain|profile=private|profile=public|profile=any|description=|interfacetype=|edge=yes|edge=no|security=}]...

%cmd_portproxy_params:
  [param:{listenport=|listenaddress=|connectport=|connectaddress=|protocol=tcp}]...

# --- cmd.exe built-in commands ----------------------------------------------------

dir @cmd: List files and subdirectories in a directory
  /a: Show files with any attributes, including hidden
  /a:d: Show only directories
  /a:-d: Show only files, not directories
  /a:h: Show only hidden files
  /a:s: Show only system files
  /a:r: Show only read-only files
  /a:l: Show only reparse points (links)
  /b: Bare format: names only
  /s: Include files in all subdirectories
  /w: Wide list format
  /d: Wide format sorted by column
  /p: Pause after each screen of output
  /q: Show the owner of each file
  /l: Show names in lowercase
  /n: Long list format with names on the far right
  /x: Show 8.3 short names
  /c: Show thousands separators in sizes (default)
  /-c: Hide thousands separators in sizes
  /r: Show alternate data streams
  /4: Show four-digit years
  /o: Sort the listing (directories first, by name)
  /o:n: Sort by name
  /o:e: Sort by extension
  /o:s: Sort by size, smallest first
  /o:-s: Sort by size, largest first
  /o:d: Sort by date, oldest first
  /o:-d: Sort by date, newest first
  /o:g: Group directories first
  /t:c: Use the creation time for display and sort
  /t:a: Use the last access time for display and sort
  /t:w: Use the last write time for display and sort
  [path:path]...

cd,chdir @cmd: Show or change the current directory
  /d: Also change the current drive
  [path:dir]

pushd @cmd: Save the current directory and change to another
  [path:dir]

popd @cmd: Change to the directory saved by pushd

md,mkdir @cmd: Create a directory, including parent directories
  <path:dir>...

rd,rmdir @cmd: Remove a directory
  /s: Remove the directory tree and all its files
  /q: Quiet mode, do not confirm /s
  <path:dir>...

copy @cmd: Copy one or more files
  /y: Overwrite existing files without prompting
  /-y: Prompt before overwriting existing files
  /v: Verify that new files are written correctly
  /a: Treat the file as ASCII text
  /b: Treat the file as binary
  /d: Allow encrypted files to be saved decrypted
  /n: Use short file names when copying
  /z: Copy network files in restartable mode
  /l: Copy a symbolic link instead of its target
  <source:path>... [destination:path]

move @cmd: Move files and rename files and directories
  /y: Overwrite existing files without prompting
  /-y: Prompt before overwriting existing files
  <source:path>... <destination:path>

del,erase @cmd: Delete one or more files
  /p: Prompt before deleting each file
  /f: Force deletion of read-only files
  /s: Delete matching files in all subdirectories
  /q: Quiet mode, do not confirm wildcard deletes
  /a: Delete by attribute, e.g. /a:h for hidden files
  <name:path>...

ren,rename @cmd: Rename a file or directory
  <source:path> <newname>

type @cmd: Display the contents of text files
  <file:file>...

more @cmd: Display output one screen at a time
  /e: Enable extended features
  /c: Clear the screen before displaying a page
  /p: Expand form-feed characters
  /s: Squeeze multiple blank lines into one
  [file:file]...

set @cmd: Show, set or remove cmd environment variables
  /a: Evaluate the value as a numeric expression
  /p: Prompt the user for the value
  [assignment]

echo @cmd: Display a message or turn command echoing on or off
  [message]...

cls @cmd: Clear the screen

start !wrap @cmd: Start a program or command in a separate window
  /d <path:dir>: Starting directory
  /b: Start without creating a new window
  /wait: Wait for the program to finish
  /min: Start the window minimized
  /max: Start the window maximized
  /i: Use the original cmd.exe environment
  /low: Start with low priority
  /belownormal: Start with below normal priority
  /normal: Start with normal priority
  /abovenormal: Start with above normal priority
  /high: Start with high priority
  /realtime: Start with realtime priority
  /affinity <mask>: Processor affinity as a hex mask
  /node <node:number>: Preferred NUMA node
  [command:command] [args]...

mklink @cmd: Create a symbolic link, hard link or junction
  /d: Create a directory symbolic link
  /h: Create a hard link instead of a symbolic link
  /j: Create a directory junction
  <link:path> <target:path>

call @cmd: Call a batch script or label from a batch script
  <target:file> [args]...

exit @cmd: Quit cmd.exe or the current batch script
  /b: Exit only the current batch script
  [exitcode:number]

title @cmd: Set the window title of the console
  <title>...

ver @cmd: Show the Windows version

vol @cmd: Show the volume label and serial number of a drive
  [drive]

assoc @cmd: Show or change file extension associations
  [assignment]

ftype @cmd: Show or change file type open commands
  [assignment]

path @cmd: Show or set the command search path
  [paths]

color @cmd: Set the console colors, e.g. 0A
  [attr]

pause @cmd: Wait for a key press in a batch script

# --- Windows executables -----------------------------------------------------------

where: Show the location of files matching a pattern
  /r <dir:dir>: Search recursively from this directory
  /q: Quiet mode, return only the exit code
  /f: Show matching file names in double quotes
  /t: Show file size, modification date and time
  <pattern:command>...

tree: Show the folder structure of a drive or path
  /f: Show the names of files in each folder
  /a: Use ASCII instead of extended characters
  [path:dir]

forfiles: Run a command on each file matching a mask
  /p <path:dir>: Directory to start searching from
  /m <mask>: Search mask, e.g. *.log (default *)
  /s: Recurse into subdirectories
  /c <command>: Command to run, e.g. "cmd /c del @file"
  /d <date>: Filter by date, e.g. -30 for older than 30 days

xcopy: Copy files and directory trees
  /s: Copy directories and subdirectories, except empty
  /e: Copy all subdirectories, including empty ones
  /t: Copy the directory tree only, without files
  /i: Assume the destination is a directory
  /h: Copy hidden and system files
  /k: Keep the read-only attribute
  /r: Overwrite read-only files
  /y: Overwrite existing files without prompting
  /-y: Prompt before overwriting existing files
  /d: Copy only newer files, or after a date with /d:m-d-y
  /u: Copy only files that already exist in the destination
  /a: Copy only files with the archive attribute
  /m: Copy archive files and clear the attribute
  /c: Continue copying even if errors occur
  /q: Do not show file names while copying
  /f: Show full source and destination names
  /l: List the files that would be copied
  /v: Verify each new file
  /w: Prompt before starting to copy
  /p: Prompt before creating each destination file
  /g: Copy encrypted files to an unencrypted destination
  /n: Copy using short NTFS names
  /o: Copy file ownership and ACL information
  /x: Copy audit settings, ownership and ACLs
  /z: Copy over a network in restartable mode
  /b: Copy a symbolic link instead of its target
  /j: Copy using unbuffered I/O, for very large files
  /exclude: Exclude files listed in files, e.g. /exclude:x.txt
  /compress: Request network compression where possible
  <source:path> [destination:path]

robocopy: Robust file and directory copy
  /s: Copy subdirectories, excluding empty ones
  /e: Copy subdirectories, including empty ones
  /lev: Copy only the top n levels, e.g. /lev:2
  /z: Copy files in restartable mode
  /b: Copy files in backup mode
  /zb: Use restartable mode, falling back to backup mode
  /j: Copy using unbuffered I/O, for large files
  /efsraw: Copy encrypted files in EFS RAW mode
  /copy: File properties to copy, e.g. /copy:DATSOU
  /dcopy: Directory properties to copy, e.g. /dcopy:DAT
  /sec: Copy files with security, same as /copy:DATS
  /copyall: Copy all file information, same as /copy:DATSOU
  /nocopy: Copy no file information, e.g. with /purge
  /secfix: Fix file security on all files, even skipped ones
  /timfix: Fix file times on all files, even skipped ones
  /purge: Delete destination files missing from the source
  /mir: Mirror a directory tree (/e plus /purge)
  /mov: Move files, deleting them from the source
  /move: Move files and directories
  /a+: Add attributes to copied files, e.g. /a+:R
  /a-: Remove attributes from copied files, e.g. /a-:H
  /create: Create only the directory tree and empty files
  /fat: Create destination files with 8.3 FAT names
  /256: Turn off support for paths over 256 characters
  /mon: Monitor the source and rerun after n changes
  /mot: Monitor the source and rerun after m minutes
  /rh: Run only during these hours, e.g. /rh:1800-0600
  /pf: Check run hours per file rather than per pass
  /ipg: Inter-packet gap in ms, to save bandwidth
  /sj: Copy junctions as junctions, not their targets
  /sl: Copy symbolic links as links, not their targets
  /mt: Multithreaded copy, 8 threads; set n with /mt:n
  /nodcopy: Copy no directory information
  /nooffload: Copy without the Windows copy offload
  /compress: Request network compression during transfer
  /a: Copy only files with the archive attribute set
  /m: Copy only archive files and reset the attribute
  /ia: Include only files with these attributes
  /xa: Exclude files with these attributes, e.g. /xa:SH
  /xf <file>: Exclude files matching these names or wildcards
  /xd <dir:dir>: Exclude directories matching names or paths
  /xc: Exclude changed files
  /xn: Exclude newer files
  /xo: Exclude older files
  /xx: Exclude extra files and directories
  /xl: Exclude lonely files and directories
  /is: Include the same files
  /it: Include modified (tweaked) files
  /max: Exclude files larger than n bytes, e.g. /max:1000
  /min: Exclude files smaller than n bytes
  /maxage: Exclude files older than n days or a date
  /minage: Exclude files newer than n days or a date
  /maxlad: Exclude files not used since n days or a date
  /minlad: Exclude files used since n days or a date
  /xj: Exclude junction points
  /xjd: Exclude junction points for directories
  /xjf: Exclude junction points for files
  /fft: Assume FAT file times (2-second precision)
  /dst: Compensate for one-hour DST time differences
  /r: Retries on failed copies, e.g. /r:3 (default 1M)
  /w: Seconds between retries, e.g. /w:5 (default 30)
  /reg: Save /r and /w as defaults in the registry
  /tbd: Wait for share names to be defined
  /lfsm: Low free space mode, pausing when space is low
  /l: List only; do not copy, delete or timestamp
  /x: Report all extra files
  /v: Verbose output, including skipped files
  /ts: Include source file timestamps in the output
  /fp: Include full path names in the output
  /bytes: Print sizes as bytes
  /ns: Do not log file sizes
  /nc: Do not log file classes
  /nfl: Do not log file names
  /ndl: Do not log directory names
  /np: Do not show the percentage copied
  /eta: Show the estimated time of arrival of copied files
  /log: Write status to a log file, e.g. /log:copy.log
  /log+: Append status to a log file, e.g. /log+:copy.log
  /unilog: Write status to a Unicode log file
  /unilog+: Append status to a Unicode log file
  /tee: Write output to the console as well as the log
  /njh: Do not print the job header
  /njs: Do not print the job summary
  /unicode: Display status output as Unicode
  /job: Read parameters from a job file, e.g. /job:name
  /save: Save parameters to a job file, e.g. /save:name
  /quit: Quit after processing the command line
  /nosd: No source directory is specified
  /nodd: No destination directory is specified
  <source:dir> <destination:dir> [file]...

findstr: Search for strings or regular expressions in files
  /b: Match the pattern at the start of a line
  /e: Match the pattern at the end of a line
  /l: Use search strings literally
  /r: Use search strings as regular expressions
  /s: Search the current directory and subdirectories
  /i: Ignore case
  /x: Print lines that match exactly
  /v: Print only lines that do not match
  /n: Print the line number before each matching line
  /m: Print only the names of matching files
  /o: Print the character offset before each match
  /p: Skip files with non-printable characters
  /offline: Do not skip files with the offline attribute
  /c: Literal search string, e.g. /c:"hello world"
  /g: Read search strings from a file, e.g. /g:words.txt
  /f: Read the list of files from a file, e.g. /f:list.txt
  /d: Search a semicolon-separated list of directories
  /a: Color attribute for output, as two hex digits
  <strings> [file:file]...

setx: Set user or system environment variables permanently
  &use cmd_remote
  /m: Set the variable for the system, not the user
  /k <regpath>: Take the value from a registry value
  /f <file:file>: Take the value from a file
  /x: Show file coordinates, ignoring other options
  /d <delimiters>: Extra delimiters for /f
  <variable> [value]

tasklist: List running processes
  &use cmd_remote
  /m [module]: List tasks that use a DLL module
  /svc: List the services hosted in each process
  /apps: List Store apps and their processes
  /v: Show verbose task information
  /fi <filter>: Filter tasks, e.g. "IMAGENAME eq notepad.exe"
  /fo <format:{table|list|csv}>: Output format
  /nh: Omit the column header row

taskkill: End one or more tasks or processes
  &use cmd_remote
  /pid <pid:process>: Process ID to end
  /im <image:process>: Image name to end, e.g. notepad.exe
  /fi <filter>: Filter tasks, e.g. "STATUS eq NOT RESPONDING"
  /t: End the process and its child processes
  /f: End the process forcefully

sc: Communicate with the Windows Service Control Manager
  query: Show the status of services
    [service:service] [param:{type=|state=|bufsize=|ri=|group=}]...
  queryex: Show extended status, including the PID
    [service:service] [param:{type=|state=|bufsize=|ri=|group=}]...
  qc: Show the configuration of a service
    <service:service>
  qdescription: Show the description of a service
    <service:service>
  qfailure: Show the failure actions of a service
    <service:service>
  qprivs: Show the privileges a service requires
    <service:service>
  start: Start a service
    <service:service> [args]...
  stop: Stop a service
    <service:service>
  pause: Pause a service
    <service:service>
  continue: Resume a paused service
    <service:service>
  interrogate: Ask a service to report its status
    <service:service>
  control: Send a control code to a service
    <service:service> <control>
  config: Change the configuration of a service
    <service:service> [param:{start=|binPath=|DisplayName=|depend=|obj=|password=|type=|error=|group=|tag=}]...
  description: Set the description of a service
    <service:service> <description>
  failure: Set the failure actions of a service
    <service:service> [param:{reset=|reboot=|command=|actions=}]...
  create: Create a service
    <name> [param:{binPath=|start=|DisplayName=|depend=|obj=|password=|type=|error=|group=}]...
  delete: Delete a service
    <service:service>
  enumdepend: List services that depend on a service
    <service:service>
  getdisplayname: Get the display name of a service
    <service:service>
  getkeyname: Get the service name from a display name
    <displayname>
  sdshow: Show the security descriptor of a service
    <service:service>
  sdset: Set the security descriptor of a service
    <service:service> <sddl>

net: Manage Windows users, groups, shares and services
  user: Add, change or show user accounts
    /add: Add the user account
    /delete: Delete the user account
    /domain: Act on the domain instead of this computer
    /active:yes: Enable the account
    /active:no: Disable the account
    /expires:never: Make the account never expire
    /fullname: Set the full name, e.g. /fullname:"Jane Doe"
    /comment: Set a comment, e.g. /comment:"Build user"
    /homedir: Set the home directory, e.g. /homedir:C:\home
    /passwordchg: Allow password changes, e.g. /passwordchg:no
    /passwordreq: Require a password, e.g. /passwordreq:yes
    /logonpasswordchg: Force a change at next logon, e.g. :yes
    /times: Allowed logon times, e.g. /times:all
    [user:user] [password]
  localgroup: Add, change or show local groups
    /add: Add the group, or add members to it
    /delete: Delete the group, or remove members
    /domain: Act on the domain instead of this computer
    /comment: Set a comment, e.g. /comment:"Admins"
    [group:group] [members:user]...
  group: Add, change or show domain global groups
    /add: Add the group, or add members to it
    /delete: Delete the group, or remove members
    /domain: Act on the domain
    /comment: Set a comment, e.g. /comment:"Devs"
    [group:group] [members:user]...
  accounts: Change password and logon requirements
    /forcelogoff: Minutes before forced logoff, or :no
    /minpwlen: Minimum password length, e.g. /minpwlen:12
    /maxpwage: Maximum password age in days, or :unlimited
    /minpwage: Minimum password age in days
    /uniquepw: Number of unique passwords before reuse
    /domain: Act on the domain
  use: Connect to, remove or list shared resources
    /user: Connect as another user, e.g. /user:DOMAIN\name
    /persistent:yes: Restore the connection at next logon
    /persistent:no: Do not restore the connection at logon
    /savecred: Save the credentials for reuse
    /smartcard: Use smart card credentials
    /delete: Cancel the network connection
    [device] [share] [password]
  share: Create, delete or show shared folders
    /grant: Grant access, e.g. /grant:Everyone,READ
    /users: Maximum number of users, e.g. /users:5
    /unlimited: Allow unlimited simultaneous users
    /remark: Set a comment, e.g. /remark:"Team files"
    /cache: Offline caching, e.g. /cache:none
    /delete: Stop sharing the resource
    [share]
  view: Show computers or shared resources
    /domain: List domains, or computers in a domain
    /all: Show all shares, including hidden $ shares
    [computer:host]
  session: Show or disconnect sessions with this computer
    /delete: End the sessions
    /list: Show session details
    [computer:host]
  computer: Add or remove computers from a domain
    /add: Add the computer to the domain
    /del: Remove the computer from the domain
    <computer:host>
  start: Start a service, or list running services
    [service:service]
  stop: Stop a service
    <service:service>
  pause: Pause a service
    <service:service>
  continue: Resume a paused service
    <service:service>
  statistics,stats: Show workstation or server statistics
    [type:{workstation|server}]
  time: Show or synchronize the time with another computer
    /domain: Use the domain controller's time
    /set: Set this computer's clock to match
    [computer:host]
  file: Show or close open shared files
    /close: Close the file and remove its locks
    [id:number]
  config: Show or change workstation and server settings
    [service:{server|workstation}]
  helpmsg: Explain a Windows network error number
    <number:number>

netsh: Configure Windows networking from the command line
  -f <script:file>: Run commands from a script file
  -r <computer:host>: Configure a remote computer
  -c <context>: Change to this context first
  -u <user:user>: Run as this user
  -p <password>: Password for -u
  interface,int: Configure network interfaces
    show: Show interface information
      interface: Show interfaces and their state
    set: Change interface settings
      interface: Enable, disable or rename an interface
        <name:interface> [admin:{enabled|disabled}]
    ip,ipv4: Configure IPv4
      show: Show IPv4 configuration
        config: Show IP address configuration
          [name:interface]
        addresses: Show IP addresses
          [name:interface]
        dnsservers: Show DNS servers
          [name:interface]
        route: Show the routing table
        interfaces: Show IPv4 interface parameters
        subinterfaces: Show subinterface parameters, e.g. MTU
        excludedportrange: Show reserved port ranges
          <protocol:{tcp|udp}>
      set: Change IPv4 configuration
        address: Set a static or DHCP address on an interface
          <name:interface> <source:{static|dhcp}> [address] [mask] [gateway]
        dnsservers: Set the DNS servers of an interface
          <name:interface> <source:{static|dhcp}> [address] [register:{primary|both|none}]
        subinterface: Change subinterface settings, e.g. mtu=
          <name:interface> [param:{mtu=|store=persistent|store=active}]...
      add: Add IPv4 configuration
        address: Add an IP address to an interface
          <name:interface> <address> [mask]
        dnsservers: Add a DNS server to an interface
          <name:interface> <address> [index]
      delete: Delete IPv4 configuration
        address: Delete an IP address from an interface
          <name:interface> <address>
        dnsservers: Delete DNS servers from an interface
          <name:interface> <address>
        arpcache: Flush the ARP cache
      reset: Reset TCP/IP settings to defaults
        [logfile:file]
    ipv6: Configure IPv6
      show: Show IPv6 configuration
        addresses: Show IPv6 addresses
        route: Show the IPv6 routing table
        interfaces: Show IPv6 interface parameters
        neighbors: Show the neighbor cache
      reset: Reset IPv6 settings to defaults
    tcp: Configure TCP
      show: Show TCP settings
        global: Show global TCP parameters
      set: Change TCP settings
        global: Set global TCP parameters
          [param:{autotuninglevel=normal|autotuninglevel=disabled|ecncapability=enabled|ecncapability=disabled|timestamps=enabled|timestamps=disabled|rss=enabled|rss=disabled}]...
    portproxy: Forward ports between addresses
      show: Show port proxy rules
        all: Show all port proxy rules
        v4tov4: Show IPv4 to IPv4 rules
      add: Add a port proxy rule
        v4tov4: Forward IPv4 to IPv4
          &use cmd_portproxy_params
        v4tov6: Forward IPv4 to IPv6
          &use cmd_portproxy_params
        v6tov4: Forward IPv6 to IPv4
          &use cmd_portproxy_params
        v6tov6: Forward IPv6 to IPv6
          &use cmd_portproxy_params
      delete: Delete a port proxy rule
        v4tov4: Delete an IPv4 to IPv4 rule
          [param:{listenport=|listenaddress=|protocol=tcp}]...
        v6tov4: Delete an IPv6 to IPv4 rule
          [param:{listenport=|listenaddress=|protocol=tcp}]...
      reset: Remove all port proxy rules
  advfirewall: Configure Windows Defender Firewall
    show: Show firewall profiles and settings
      allprofiles: Show all firewall profiles
      currentprofile: Show the active profile
      domainprofile: Show the domain profile
      privateprofile: Show the private profile
      publicprofile: Show the public profile
      global: Show global firewall settings
    set: Change firewall profile settings
      allprofiles: Change all profiles, e.g. state off
        [setting:{state|firewallpolicy|logging|settings}] [value]...
      currentprofile: Change the active profile
        [setting:{state|firewallpolicy|logging|settings}] [value]...
      domainprofile: Change the domain profile
        [setting:{state|firewallpolicy|logging|settings}] [value]...
      privateprofile: Change the private profile
        [setting:{state|firewallpolicy|logging|settings}] [value]...
      publicprofile: Change the public profile
        [setting:{state|firewallpolicy|logging|settings}] [value]...
    firewall: Manage firewall rules
      show: Show firewall rules
        rule: Show rules, e.g. name=all dir=in
          [param:{name=|name=all|dir=in|dir=out|profile=|type=static|type=dynamic|verbose}]...
      add: Add a firewall rule
        rule: Add a rule, e.g. name= dir=in action=allow
          &use cmd_fw_rule_params
      delete: Delete firewall rules
        rule: Delete rules matching name= and filters
          &use cmd_fw_rule_params
      set: Change firewall rules
        rule: Change matching rules, then new followed by values
          [param:{name=|group=|dir=in|dir=out|profile=|new|enable=yes|enable=no|action=allow|action=block}]...
    reset: Restore the default firewall policy
    export: Export the firewall policy to a file
      <file:file>
    import: Import the firewall policy from a file
      <file:file>
  wlan: Manage wireless networks
    show: Show wireless information
      profiles: Show saved profiles, e.g. name="X" key=clear
        [param:{name=|key=clear|interface=}]...
      interfaces: Show wireless interfaces and signal
      networks: Show visible networks
        [param:{mode=bssid|interface=}]...
      drivers: Show wireless driver capabilities
      settings: Show global wireless settings
      wlanreport: Generate a wireless network HTML report
      all: Show all wireless information
    connect: Connect to a wireless network
      [param:{name=|ssid=|interface=}]...
    disconnect: Disconnect from a wireless network
      [param:{interface=}]
    add: Add wireless configuration
      profile: Add a profile from XML, e.g. filename="x.xml"
        [param:{filename=|interface=|user=all|user=current}]...
    delete: Delete wireless configuration
      profile: Delete a saved Wi-Fi profile
        [param:{name=|interface=}]...
    export: Export wireless profiles to XML
      profile: Export saved profiles, e.g. folder=C:\x key=clear
        [param:{name=|folder=|key=clear|interface=}]...
  winsock: Configure Winsock
    reset: Reset the Winsock catalog
    show: Show Winsock information
      catalog: Show the Winsock catalog
  winhttp: Configure the WinHTTP proxy
    show: Show WinHTTP settings
      proxy: Show the WinHTTP proxy
    set: Change WinHTTP settings
      proxy: Set the WinHTTP proxy, e.g. proxy-server="h:8080"
        [param:{proxy-server=|bypass-list=}]...
    reset: Reset WinHTTP settings
      proxy: Remove the WinHTTP proxy
    import: Import WinHTTP settings
      proxy: Import the proxy from Internet Explorer
        [param:{source=ie}]
  http: Configure HTTP.sys
    show: Show HTTP.sys configuration
      urlacl: Show URL reservations
      sslcert: Show SSL certificate bindings
      servicestate: Show HTTP service state
    add: Add HTTP.sys configuration
      urlacl: Reserve a URL, e.g. url=http://+:80/ user=X
        [param:{url=|user=|listen=yes|listen=no|delegate=yes|delegate=no|sddl=}]...
      sslcert: Bind a certificate, e.g. ipport= certhash= appid=
        [param:{ipport=|hostnameport=|certhash=|appid=|certstorename=}]...
    delete: Delete HTTP.sys configuration
      urlacl: Delete a URL reservation
        [param:{url=}]
      sslcert: Delete an SSL certificate binding
        [param:{ipport=|hostnameport=}]
  trace: Capture network traces
    start: Start tracing, e.g. capture=yes tracefile=x.etl
      [param:{capture=yes|capture=no|tracefile=|maxsize=|persistent=yes|scenario=|report=yes}]...
    stop: Stop tracing
    show: Show trace information
      scenarios: Show available scenarios
      status: Show the trace status
  lan: Configure wired networking (802.1X)
  dump: Print the current configuration as a script

ipconfig: Show and manage Windows IP configuration
  /all: Show full configuration for all adapters
  /release [adapter:interface]: Release the IPv4 address
  /release6 [adapter:interface]: Release the IPv6 address
  /renew [adapter:interface]: Renew the IPv4 address
  /renew6 [adapter:interface]: Renew the IPv6 address
  /flushdns: Purge the DNS resolver cache
  /displaydns: Show the DNS resolver cache
  /registerdns: Renew DHCP leases and re-register DNS names
  /showclassid <adapter:interface>: Show the DHCP class IDs
  /setclassid <adapter:interface>: Change the DHCP class ID
  /showclassid6 <adapter:interface>: Show the IPv6 DHCP class IDs
  /setclassid6 <adapter:interface>: Change the IPv6 DHCP class ID
  /allcompartments: Show information for all compartments

ping: Send ICMP echo requests to a host
  -t: Ping until stopped with Ctrl+C
  -a: Resolve addresses to host names
  -n <count:number>: Number of echo requests to send
  -l <size:number>: Size of the send buffer in bytes
  -f: Set the Don't Fragment flag (IPv4)
  -i <ttl:number>: Time to live
  -r <count:number>: Record the route for count hops (IPv4)
  -s <count:number>: Timestamp for count hops (IPv4)
  -j <hosts>: Loose source route along a host list (IPv4)
  -k <hosts>: Strict source route along a host list (IPv4)
  -w <ms:number>: Timeout to wait for each reply in ms
  -R: Use the routing header to test the reverse route
  -S <address>: Source address to use
  -4: Force IPv4
  -6: Force IPv6
  <target:host>

tracert: Trace the route packets take to a host
  -d: Do not resolve addresses to host names
  -h <hops:number>: Maximum number of hops
  -j <hosts>: Loose source route along a host list (IPv4)
  -w <ms:number>: Timeout to wait for each reply in ms
  -R: Trace the round-trip path (IPv6)
  -S <address>: Source address to use (IPv6)
  -4: Force IPv4
  -6: Force IPv6
  <target:host>

pathping: Trace a route and measure loss at each hop
  -g <hosts>: Loose source route along a host list
  -h <hops:number>: Maximum number of hops
  -i <address>: Source address to use
  -n: Do not resolve addresses to host names
  -p <ms:number>: Wait between pings in ms
  -q <count:number>: Number of queries per hop
  -w <ms:number>: Timeout to wait for each reply in ms
  -4: Force IPv4
  -6: Force IPv6
  <target:host>

netstat: Show TCP/IP connections and network statistics
  -a: Show all connections and listening ports
  -b: Show the executable behind each connection
  -e: Show Ethernet statistics
  -f: Show fully qualified names of remote addresses
  -n: Show addresses and ports numerically
  -o: Show the owning process ID of each connection
  -p <protocol:{TCP|UDP|TCPv6|UDPv6|IP|IPv6|ICMP|ICMPv6}>: Show connections for a protocol
  -q: Show all connections, listening and bound ports
  -r: Show the routing table
  -s: Show statistics per protocol
  -t: Show the offload state of connections
  -x: Show NetworkDirect connections and listeners
  -y: Show the TCP connection template
  [interval:number]

arp: Show and modify the ARP cache
  -a: Show the ARP cache entries
  -g: Same as -a
  -v: Show verbose entries, including invalid ones
  -N <interface-address>: Show entries for one interface
  -d <address>: Delete an entry, or * for all
  -s <address>: Add a static entry with a MAC address
  [args]...

route: Show and change the IP routing table
  -f: Clear all gateway entries from the routing table
  -p: Make a route persistent across reboots
  -4: Use IPv4
  -6: Use IPv6
  print: Show the routing table
    [destination]
  add: Add a route, e.g. 10.0.0.0 mask 255.0.0.0 10.0.0.1
    <destination> [keyword:{mask|metric|if}] [value]...
  delete: Delete a route
    <destination> [keyword:{mask}] [value]...
  change: Change an existing route
    <destination> [keyword:{mask|metric|if}] [value]...

nbtstat: Show NetBIOS over TCP/IP statistics
  -a <name:host>: Show the name table of a remote computer
  -A <address:host>: Show the name table of a remote IP
  -c: Show the NetBIOS name cache
  -n: Show local NetBIOS names
  -r: Show names resolved by broadcast and WINS
  -R: Purge and reload the remote name cache
  -RR: Release and refresh names with the WINS server
  -s: Show sessions, resolving IPs to names
  -S: Show sessions with remote IP addresses
  [interval:number]

getmac: Show the MAC addresses of network adapters
  &use cmd_remote
  /fo <format:{table|list|csv}>: Output format
  /nh: Omit the column header row
  /v: Show verbose output

hostname: Print the name of the computer

whoami: Show the current user, groups and privileges
  /upn: Show the user principal name
  /fqdn: Show the fully qualified domain name
  /logonid: Show the logon ID
  /user: Show the user name and SID
  /groups: Show group memberships
  /priv: Show privileges
  /all: Show user, groups, privileges and SIDs
  /fo <format:{table|list|csv}>: Output format
  /nh: Omit the column header row

systeminfo: Show detailed Windows configuration
  &use cmd_remote
  /fo <format:{table|list|csv}>: Output format
  /nh: Omit the column header row

driverquery: List installed device drivers
  &use cmd_remote
  /fo <format:{table|list|csv}>: Output format
  /nh: Omit the column header row
  /v: Show verbose output
  /si: Show information about signed drivers

shutdown: Shut down, restart or log off the computer
  /s: Shut down the computer
  /r: Restart the computer
  /g: Restart and restart registered apps
  /sg: Shut down and restart registered apps at next boot
  /l: Log off the current user
  /h: Hibernate the computer
  /hybrid: Shut down and prepare for fast startup
  /p: Turn off immediately with no warning
  /a: Abort a pending shutdown
  /i: Show the remote shutdown dialog
  /e: Document the reason for an unexpected shutdown
  /o: Restart to the advanced boot options menu
  /fw: Restart into the firmware user interface
  /f: Force running applications to close
  /t <seconds:number>: Delay before shutdown in seconds
  /m <computer:host>: Target computer, e.g. \\server
  /d <reason>: Reason code, e.g. p:4:1
  /c <comment>: Comment for the shutdown, in quotes

schtasks: Create and manage scheduled tasks
  /create: Create a scheduled task
  /delete: Delete scheduled tasks
  /query: List scheduled tasks
  /run: Run a scheduled task now
  /end: Stop a running scheduled task
  /change: Change a scheduled task
  /showsid: Show the SID for a task's name
  &use cmd_remote
  /tn <taskname>: Task name (for /delete, * means all)
  /tr <command>: Program or command the task runs
  /sc <schedule:{MINUTE|HOURLY|DAILY|WEEKLY|MONTHLY|ONCE|ONSTART|ONLOGON|ONIDLE|ONEVENT}>: Schedule type (/create)
  /mo <modifier>: Schedule modifier, e.g. 5 with MINUTE
  /d <days>: Days to run, e.g. MON,FRI or 15
  /m <months>: Months to run, e.g. JAN,JUL
  /i: Idle minutes (/create), or ignore constraints (/run)
  /st <time>: Start time, HH:mm
  /sd <date>: Start date
  /ed <date>: End date
  /et <time>: End time, HH:mm
  /ri <minutes:number>: Repetition interval in minutes
  /du <duration>: Repetition duration, HHHH:mm
  /k: Stop the task at the end time or duration
  /ru <user:user>: Run the task as this user, e.g. SYSTEM
  /rp <password>: Password for the /ru user
  /it: Run only while the /ru user is logged on
  /np: Do not store a password
  /z: Delete the task after its final run
  /rl <level:{LIMITED|HIGHEST}>: Run level of the task
  /delay <time>: Delay after the trigger, mmmm:ss
  /ec <channel>: Event channel for ONEVENT triggers
  /xml [file:file]: Create from XML, or show tasks as XML
  /enable: Enable the task (/change)
  /disable: Disable the task (/change)
  /fo <format:{TABLE|LIST|CSV}>: Output format (/query)
  /nh: Omit the column header row (/query)
  /v: Show verbose task information (/query)
  /f: Force: overwrite (/create) or skip confirmation

reg: Read and edit the Windows registry
  query: Show registry keys and values
    &use cmd_regview
    /v <value>: Query a specific value
    /ve: Query the default (unnamed) value
    /s: Query all subkeys and values recursively
    /se <separator>: Separator for REG_MULTI_SZ values
    /f <data>: Search for this data or pattern
    /k: Search in key names only
    /d: Search in data only
    /c: Make the search case-sensitive
    /e: Return only exact matches
    /t <type:{REG_SZ|REG_MULTI_SZ|REG_EXPAND_SZ|REG_DWORD|REG_QWORD|REG_BINARY|REG_NONE}>: Value types to search
    /z: Show the numeric value type
    <key>
  add: Add a registry key or value
    &use cmd_regview
    /v <value>: Name of the value to add
    /ve: Add the default (unnamed) value
    /t <type:{REG_SZ|REG_MULTI_SZ|REG_EXPAND_SZ|REG_DWORD|REG_QWORD|REG_BINARY|REG_NONE}>: Data type of the value
    /s <separator>: Separator for REG_MULTI_SZ data
    /d <data>: Data to assign
    /f: Overwrite without prompting
    <key>
  delete: Delete a registry key or value
    &use cmd_regview
    /v <value>: Delete this value
    /ve: Delete the default (unnamed) value
    /va: Delete all values under the key
    /f: Delete without prompting
    <key>
  copy: Copy a registry key
    &use cmd_regview
    /s: Copy all subkeys and values
    /f: Copy without prompting
    <source> <destination>
  save: Save a registry key to a hive file
    &use cmd_regview
    /y: Overwrite the file without prompting
    <key> <file:file>
  restore: Write a saved hive file back to a key
    <key> <file:file>
  load: Load a hive file under a key
    &use cmd_regview
    <key> <file:file>
  unload: Unload a hive loaded with reg load
    <key>
  compare: Compare registry keys or values
    &use cmd_regview
    /v <value>: Compare this value
    /ve: Compare the default (unnamed) value
    /s: Compare all subkeys and values
    /oa: Output all differences and matches
    /od: Output only differences (default)
    /os: Output only matches
    /on: Output nothing
    <key1> <key2>
  export: Export a registry key to a .reg file
    &use cmd_regview
    /y: Overwrite the file without prompting
    <key> <file:file>
  import: Import a .reg file into the registry
    &use cmd_regview
    <file:file>

icacls: Show or change file and folder ACLs
  /grant <ace>: Grant rights, e.g. Users:(OI)(CI)F
  /grant:r <ace>: Grant rights, replacing explicit grants
  /deny <ace>: Deny rights, e.g. Guest:W
  /remove <sid:user>: Remove all grants and denies for a user
  /remove:g <sid:user>: Remove all grants for a user
  /remove:d <sid:user>: Remove all denies for a user
  /setowner <user:user>: Change the owner
  /findsid <sid:user>: Find files whose ACLs mention a user
  /save <file:file>: Save ACLs to a file
  /restore <file:file>: Apply ACLs saved with /save
  /reset: Replace ACLs with default inherited ones
  /verify: Find files with non-canonical ACLs
  /inheritance:e: Enable inheritance
  /inheritance:d: Disable inheritance and copy the ACEs
  /inheritance:r: Remove all inherited ACEs
  /setintegritylevel <level>: Set the integrity level, e.g. H
  /t: Act on matching files and subdirectories
  /c: Continue on file errors
  /l: Act on a symbolic link rather than its target
  /q: Suppress success messages
  <path:path>...

takeown: Take ownership of files and folders
  &use cmd_remote
  /f <path:path>: File or directory, wildcards allowed
  /a: Give ownership to the Administrators group
  /r: Recurse into subdirectories
  /d <answer:{Y|N}>: Default answer for folders you cannot list
  /skipsl: Do not follow symbolic links

attrib: Show or change file attributes
  +r: Set the read-only attribute
  -r: Clear the read-only attribute
  +a: Set the archive attribute
  -a: Clear the archive attribute
  +s: Set the system attribute
  -s: Clear the system attribute
  +h: Set the hidden attribute
  -h: Clear the hidden attribute
  +i: Set the not content indexed attribute
  -i: Clear the not content indexed attribute
  /s: Apply to matching files in subdirectories
  /d: Apply to directories as well
  /l: Apply to a symbolic link rather than its target
  [path:path]...

cipher: Show or change NTFS file encryption
  /e: Encrypt the specified folders
  /d: Decrypt the specified folders
  /s: Act on a folder and its subfolders, e.g. /s:dir
  /a: Act on files as well as directories
  /i: Continue even after errors
  /f: Force encryption of all objects
  /q: Report only the most essential information
  /h: Include hidden and system files
  /k: Create a new EFS certificate and key
  /r: Generate a recovery agent key, e.g. /r:name
  /u: Update encryption keys on encrypted files
  /n: List encrypted files without updating keys
  /w: Wipe deleted data from free space, e.g. /w:C:\
  /x: Back up the EFS certificate and keys
  /y: Show the current EFS certificate thumbprint
  /rekey: Update encrypted files to the configured key
  [path:path]...

chkdsk: Check a volume for file system errors
  /f: Fix errors on the disk
  /r: Locate bad sectors and recover readable data
  /x: Dismount the volume first if needed (implies /f)
  /v: Show the name of each file (FAT) or cleanup messages
  /i: Do a less vigorous check of index entries (NTFS)
  /c: Skip checking cycles within folders (NTFS)
  /b: Re-evaluate bad clusters (NTFS, implies /r)
  /l: Show or change the log file size (NTFS)
  /scan: Run an online scan of the volume (NTFS)
  /forceofflinefix: Queue all repairs for offline repair
  /perf: Use more resources to finish the scan faster
  /spotfix: Run spot fixing on the volume (NTFS)
  /sdcleanup: Clean up unneeded security descriptors
  /offlinescanandfix: Run an offline scan and fix
  /freeorphanedchains: Free orphaned cluster chains (FAT)
  /markclean: Mark the volume clean if no corruption found
  [volume]

sfc: Scan and repair protected Windows system files
  /scannow: Scan and repair all protected system files
  /verifyonly: Scan all protected system files without repair
  /scanfile=: Scan and repair one file, e.g. /scanfile=C:\x.dll
  /verifyfile=: Verify one file without repair
  /offwindir=: Windows directory for offline repair
  /offbootdir=: Boot directory for offline repair
  /offlogfile=: Log file for offline repair

dism: Service and repair Windows images
  /Online: Target the running operating system
  /Image: Offline image directory, e.g. /Image:C:\mount
  /Cleanup-Image: Clean up or repair the image
  /CheckHealth: Check whether corruption has been detected
  /ScanHealth: Scan the component store for corruption
  /RestoreHealth: Scan for corruption and repair it
  /StartComponentCleanup: Clean up superseded components
  /ResetBase: Remove all superseded component versions
  /AnalyzeComponentStore: Report the component store size
  /Source: Repair source, e.g. /Source:wim:D:\x.wim:1
  /LimitAccess: Do not use Windows Update as a source
  /Get-Features: List optional features
  /Get-FeatureInfo: Show a feature, with /FeatureName:x
  /Enable-Feature: Enable a feature, with /FeatureName:x
  /Disable-Feature: Disable a feature, with /FeatureName:x
  /FeatureName: Feature to act on, e.g. /FeatureName:x
  /All: Also enable all parent features
  /Get-Capabilities: List capabilities
  /Add-Capability: Add a capability, with /CapabilityName:x
  /Remove-Capability: Remove a capability
  /CapabilityName: Capability to act on
  /Get-Packages: List installed packages
  /Add-Package: Add a package, with /PackagePath:x
  /Remove-Package: Remove a package
  /PackagePath: Path to a .cab or .msu package
  /Get-Drivers: List third-party drivers
  /Add-Driver: Add a driver, with /Driver:x
  /Remove-Driver: Remove a driver
  /Driver: Driver .inf file or folder
  /Recurse: Search driver folders recursively
  /Get-ImageInfo: Show images in a WIM, with /ImageFile:x
  /Get-WimInfo: Show images in a WIM, with /WimFile:x
  /ImageFile: Path to a WIM or VHD file
  /Index: Image index in a WIM, e.g. /Index:1
  /Mount-Image: Mount a WIM image, with /MountDir:x
  /Unmount-Image: Unmount a mounted image
  /MountDir: Mount directory
  /Commit: Save changes when unmounting
  /Discard: Discard changes when unmounting
  /Get-MountedImageInfo: List mounted images
  /Apply-Image: Apply an image to a partition
  /Capture-Image: Capture a partition into a WIM file
  /Export-Image: Export an image to another file
  /ApplyDir: Directory to apply an image to
  /CaptureDir: Directory to capture into an image
  /Name: Name for a captured image
  /Get-CurrentEdition: Show the current Windows edition
  /Get-TargetEditions: List editions this image can upgrade to
  /Get-Intl: Show international settings
  /LogPath: Log file path, e.g. /LogPath:C:\dism.log
  /NoRestart: Suppress automatic reboots
  /Quiet: Suppress all output except errors
  /English: Show output in English

diskpart: Manage disks, partitions and volumes (interactive)
  /s <script:file>: Run a diskpart script

bcdedit: Edit the Windows boot configuration data
  /enum [type:{all|active|firmware|bootapp|bootmgr|osloader|resume|inherit}]: List boot entries
  /v: Show full entry identifiers
  /store <file:file>: BCD store to use
  /set <id>: Set an option, e.g. /set {current} safeboot minimal
  /deletevalue <id>: Delete an option from an entry
  /copy <id>: Copy an entry, with /d "description"
  /create [id]: Create a new entry
  /delete <id>: Delete an entry
  /default <id>: Set the default boot entry
  /timeout <seconds:number>: Boot manager timeout in seconds
  /displayorder <id>: Set the boot menu display order
  /bootsequence <id>: Set a one-time boot sequence
  /export <file:file>: Export the store to a file
  /import <file:file>: Restore the store from a file
  /debug <id>: Enable or disable kernel debugging
  /bootdebug <id>: Enable or disable boot debugging
  /dbgsettings: Set global debugger settings
  /hypervisorsettings: Set hypervisor debug settings

wmic: WMI command-line utility (deprecated)
  /node: Remote computers, e.g. /node:server1
  /user: User name for /node, e.g. /user:admin
  /password: Password for /user
  /output: Send output to a file, e.g. /output:x.txt
  /namespace: WMI namespace, e.g. /namespace:\\root\cimv2
  process: Manage processes
    &use cmd_wmic_verbs
  service: Manage services
    &use cmd_wmic_verbs
  os: Show operating system information
    &use cmd_wmic_verbs
  cpu: Show processor information
    &use cmd_wmic_verbs
  memorychip: Show memory module information
    &use cmd_wmic_verbs
  logicaldisk: Show local disk information
    &use cmd_wmic_verbs
  diskdrive: Show physical disk information
    &use cmd_wmic_verbs
  partition: Show partition information
    &use cmd_wmic_verbs
  bios: Show BIOS information
    &use cmd_wmic_verbs
  baseboard: Show motherboard information
    &use cmd_wmic_verbs
  csproduct: Show computer product and UUID information
    &use cmd_wmic_verbs
  computersystem: Show computer system information
    &use cmd_wmic_verbs
  product: Manage installed MSI products
    &use cmd_wmic_verbs
  qfe: Show installed updates (hotfixes)
    &use cmd_wmic_verbs
  nic: Show network adapter information
    &use cmd_wmic_verbs
  nicconfig: Show network adapter configuration
    &use cmd_wmic_verbs
  useraccount: Show user accounts
    &use cmd_wmic_verbs
  group: Show group accounts
    &use cmd_wmic_verbs
  startup: Show commands run at user logon
    &use cmd_wmic_verbs
  share: Show shared resources
    &use cmd_wmic_verbs
  environment: Show environment variables
    &use cmd_wmic_verbs
  printer: Show printers
    &use cmd_wmic_verbs

powercfg: Control power plans and power settings
  /list,/l: List the power schemes
  /query,/q [scheme]: Show the contents of a power scheme
  /getactivescheme: Show the active power scheme
  /setactive,/s <scheme>: Make a power scheme active
  /change,/x <setting:{monitor-timeout-ac|monitor-timeout-dc|disk-timeout-ac|disk-timeout-dc|standby-timeout-ac|standby-timeout-dc|hibernate-timeout-ac|hibernate-timeout-dc}>: Change a timeout, in minutes
  /duplicatescheme <scheme>: Duplicate a power scheme
  /delete,/d <scheme>: Delete a power scheme
  /export <file:file>: Export a power scheme to a file
  /import <file:file>: Import a power scheme from a file
  /hibernate,/h <state:{on|off}>: Turn hibernation on or off
  /availablesleepstates,/a: List the available sleep states
  /devicequery <query>: List devices, e.g. wake_armed
  /deviceenablewake <device>: Allow a device to wake the PC
  /devicedisablewake <device>: Stop a device waking the PC
  /lastwake: Show what last woke the computer
  /waketimers: List the active wake timers
  /requests: Show requests that prevent sleep
  /energy: Analyze energy efficiency and write a report
  /batteryreport: Generate a battery usage report
  /sleepstudy: Generate a modern standby sleep report
  /systempowerreport,/spr: Generate a system power report
  /output <file:file>: Output file for a report
  /duration <seconds:number>: Duration of the analysis
  /aliases: List the setting aliases

gpupdate: Refresh Group Policy settings
  /target:computer: Refresh only computer settings
  /target:user: Refresh only user settings
  /force: Reapply all policy settings
  /wait: Seconds to wait, e.g. /wait:0
  /logoff: Log off after the refresh if needed
  /boot: Restart after the refresh if needed
  /sync: Apply the next foreground policy synchronously

gpresult: Show Resultant Set of Policy information
  &use cmd_remote
  /user <user:user>: User to show RSoP data for
  /scope <scope:{user|computer}>: Show only user or computer data
  /r: Show RSoP summary data
  /v: Show verbose policy information
  /z: Show all available policy information
  /x <file:file>: Save the report as XML
  /h <file:file>: Save the report as HTML
  /f: Overwrite the file given with /x or /h

msiexec: Install, repair or remove Windows Installer packages
  /i,/package <package:file>: Install or configure a product
  /a <package:file>: Do an administrative install
  /x,/uninstall <package:file>: Uninstall a product
  /f <package:file>: Repair a product
  /p <patch:file>: Apply a patch
  /update <patch:file>: Apply updates
  /quiet: Quiet mode, no user interaction
  /passive: Unattended mode, showing only a progress bar
  /qn: No user interface
  /qb: Basic user interface
  /qr: Reduced user interface
  /qf: Full user interface
  /norestart: Do not restart after installation
  /promptrestart: Prompt the user to restart if needed
  /forcerestart: Always restart after installation
  /l*v <log:file>: Write a verbose log to a file
  /log <log:file>: Write a log to a file

mstsc: Open a Remote Desktop Connection
  /v: Server to connect to, e.g. /v:host:3389
  /admin: Connect to the administrative session
  /f: Start in full-screen mode
  /w: Window width, e.g. /w:1280
  /h: Window height, e.g. /h:720
  /public: Run in public mode
  /span: Span the session across monitors
  /multimon: Use multiple monitors as on the client
  /edit <file:file>: Open an .rdp file for editing
  /restrictedAdmin: Connect in Restricted Admin mode
  /remoteGuard: Connect using Remote Credential Guard
  /prompt: Prompt for credentials
  /shadow: Session ID to shadow, e.g. /shadow:2
  /control: Allow control of the shadowed session
  /noConsentPrompt: Shadow without user consent
  [connection:file]

runas: Run a program as another user
  /user: User to run as, e.g. /user:DOMAIN\name
  /noprofile: Do not load the user's profile
  /profile: Load the user's profile (default)
  /env: Use the current environment
  /netonly: Use the credentials for network access only
  /savecred: Use credentials saved by the user
  /smartcard: Use smart card credentials
  /showtrustlevels: List the available trust levels
  /trustlevel: Trust level to run at, e.g. /trustlevel:0x20000
  <program:command>

quser: Show user sessions on a computer
  /server: Computer to query, e.g. /server:srv1
  [user:user]

logoff: Sign out of a Windows session
  /server: Remote computer, e.g. /server:srv1
  /v: Show information about the actions taken
  [session]

clip: Copy piped command output to the clipboard

explorer: Open File Explorer
  [path:path]

notepad: Open Windows Notepad
  /p: Print the file and exit
  [file:file]

winver: Show the Windows version dialog

w32tm: Configure and diagnose the Windows Time service
  /resync: Resynchronize the clock now
  /query: Query time service information, with /status etc
  /status: Show the time service status (with /query)
  /source: Show the time source (with /query)
  /peers: Show the time peers (with /query)
  /configuration: Show the configuration (with /query)
  /config: Change the configuration, e.g. /manualpeerlist:x
  /update: Notify the service that the config changed
  /tz: Show the current time zone settings
  /stripchart: Show the offset to a computer over time
  /computer: Target computer, e.g. /computer:time.windows.com
  /register: Register the time service
  /unregister: Unregister the time service

wevtutil: Manage Windows event logs
  el,enum-logs: List the names of all logs
  gl,get-log: Show the configuration of a log
    <log>
  sl,set-log: Change the configuration of a log
    <log>
  qe,query-events: Query events, e.g. qe System /c:5 /rd:true
    /c: Maximum number of events, e.g. /c:10
    /rd: Newest events first with /rd:true
    /f: Output format, e.g. /f:text
    /q: XPath query, e.g. /q:"*[System[Level=2]]"
    <log>
  gli,get-loginfo: Show status information about a log
    <log>
  epl,export-log: Export events from a log to a file
    <log> <file:file>
  cl,clear-log: Clear all events from a log
    /bu: Back up the log first, e.g. /bu:backup.evtx
    <log>
  ep,enum-publishers: List event publishers
  gp,get-publisher: Show event publisher configuration
    <publisher>

cmd: Start a new Windows Command Prompt
  /c <command:command>: Run a command and then exit
  /k <command:command>: Run a command and keep the prompt open
  /s: Change how quotes after /c or /k are handled
  /q: Turn echo off
  /d: Skip AutoRun commands from the registry
  /a: Output ANSI text when redirecting
  /u: Output Unicode text when redirecting
  /t: Set colors, e.g. /t:0A
  /e:on: Enable command extensions
  /e:off: Disable command extensions
  /f:on: Enable file and directory name completion
  /f:off: Disable file and directory name completion
  /v:on: Enable delayed variable expansion with !var!
  /v:off: Disable delayed variable expansion

certutil: Manage certificates and certificate services
  -hashfile <file:file>: Compute a file hash (MD5, SHA1, SHA256...)
  -encode <file:file>: Base64-encode a file
  -decode <file:file>: Decode a Base64-encoded file
  -dump <file:file>: Dump certificate or file information
  -store <store>: Show a certificate store
  -addstore <store>: Add a certificate to a store
  -delstore <store>: Delete a certificate from a store
  -viewstore <store>: Show a certificate store in a dialog
  -urlcache: Show or delete URL cache entries
  -verify <file:file>: Verify a certificate and its chain
  -importpfx <file:file>: Import a PFX file into a store
  -repairstore <store>: Repair the key association of a cert
  -user: Use the current user's stores, not the machine's
  -split: Save embedded items to files, e.g. with -urlcache
  -f: Force overwrite

manage-bde: Manage BitLocker drive encryption
  -status [volume]: Show BitLocker status
  -on <volume>: Encrypt a volume and turn on BitLocker
  -off <volume>: Decrypt a volume and turn off BitLocker
  -pause <volume>: Pause encryption or decryption
  -resume <volume>: Resume encryption or decryption
  -lock <volume>: Lock a data volume
  -unlock <volume>: Unlock a data volume
  -protectors <volume>: Manage key protectors

wt: Windows Terminal
  -w,--window <window>: Window to run the command in
  -p,--profile <profile>: Profile to open
  -d,--startingDirectory <dir:dir>: Starting directory
  --title <title>: Tab title
  -M,--maximized: Launch maximized
  -F,--fullscreen: Launch in full screen
  -f,--focus: Launch in focus mode
  -v,--version: Show the version
  -h,--help: Show help
  new-tab,nt: Open a new tab
    -p,--profile <profile>: Profile to open
    -d,--startingDirectory <dir:dir>: Starting directory
    --title <title>: Tab title
    [command:command]
  split-pane,sp: Split the current pane
    -H,--horizontal: Split horizontally
    -V,--vertical: Split vertically
    -p,--profile <profile>: Profile to open
    -d,--startingDirectory <dir:dir>: Starting directory
    -s,--size <fraction>: Size of the new pane, e.g. 0.3
    [command:command]
  focus-tab,ft: Focus a tab
    -t,--target <index:number>: Tab index to focus
    -n,--next: Focus the next tab
    -p,--previous: Focus the previous tab
  move-focus,mf: Move focus to another pane
    <direction:{up|down|left|right}>

pwsh @all: PowerShell 7 (cross-platform)
  &use ps_host
  -WorkingDirectory,-wd <dir:dir>: Initial working directory
  -Login,-l: Start as a login shell (Linux and macOS)
  -SettingsFile <file:file>: Override the settings file
  -CommandWithArgs,-cwa <command>: Run a command with arguments
  -Version,-v: Show the PowerShell version
  -Help: Show help
  [file:file] [args]...

powershell: Windows PowerShell 5.1
  &use ps_host
  -Version <version>: Start a specific PowerShell version
  -PSConsoleFile <file:file>: Load a PowerShell console file
  -Help: Show help
  [args]...
