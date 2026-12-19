# Core Unix utilities: coreutils, findutils, procps, text tools, archivers,
# editors, terminal multiplexers and shell builtins.

# ---------------------------------------------------------------- fragments
%core_sum:
  -b,--binary: Read in binary mode
  -c,--check: Read checksums from files and check them
  -t,--text: Read in text mode
  --tag: Create a BSD-style checksum
  -z,--zero: End each output line with NUL, not newline
  --ignore-missing: Don't fail or report status for missing files
  --quiet: Don't print OK for each successfully verified file
  --status: Don't output anything, status code shows success
  --strict: Exit non-zero for improperly formatted lines
  -w,--warn: Warn about improperly formatted checksum lines
  [file:file]...

%core_pgrep:
  -f,--full: Match against the full command line
  -x,--exact: Require an exact match of the process name
  -i,--ignore-case: Match case-insensitively
  -n,--newest: Select only the newest matching process
  -o,--oldest: Select only the oldest matching process
  -u,--euid <user:user>: Match by effective user
  -U,--uid <user:user>: Match by real user
  -G,--group <group:group>: Match by real group
  -g,--pgroup <pgid:number>: Match by process group ID
  -P,--parent <ppid:process>: Match children of this parent process
  -s,--session <sid:number>: Match by session ID
  -t,--terminal <tty>: Match by controlling terminal
  -c,--count: Count matching processes
  -v,--inverse: Negate the matching
  <pattern>

%core_dos2unix:
  -k,--keepdate: Keep the input file's date stamp
  -q,--quiet: Suppress all warnings and messages
  -o,--oldfile: Write output to the input file (default)
  -f,--force: Force conversion of binary files
  -c,--convmode <mode:{ascii|7bit|iso|mac}>: Set the conversion mode
  <file:file>...

%core_wrapped:
  <command:command> [args]...

# ---------------------------------------------------------------- files
ls @linux,macos: List directory contents
  -a,--all: Show all entries, including hidden dotfiles
  -A,--almost-all: Show hidden entries except the . and .. entries
  -l: Use a long listing format
  -h,--human-readable: Print human-readable sizes, e.g. 1K 234M 2G
  -R,--recursive: List subdirectories recursively
  -t: Sort by modification time, newest first
  -S: Sort by file size, largest first
  -X: Sort alphabetically by extension
  -v: Natural sort of version numbers within names
  -U: Do not sort; list in directory order
  -r,--reverse: Reverse the sort order
  -c: Sort by, or show, status change time
  -u: Sort by, or show, access time
  --sort <word:{none|size|time|version|extension}>: Sort by this key
  -d,--directory: List directories themselves, not their contents
  -1: List one file per line
  -m: List entries as a comma-separated list
  -x: List entries by lines instead of columns
  -C: List entries by columns
  -i,--inode: Print the inode number of each file
  -s,--size: Print the allocated size of each file
  -F,--classify: Append an indicator (*/=>@|) to entries
  -p: Append / to directories
  -n,--numeric-uid-gid: Long listing with numeric user and group IDs
  -g: Long listing without the owner
  -o: Long listing without the group
  -G,--no-group: Don't print group names in a long listing
  -L,--dereference: Show info for the targets of symlinks
  -Z,--context: Print the SELinux security context
  -Q,--quote-name: Enclose entry names in double quotes
  -q,--hide-control-chars: Print ? instead of nongraphic characters
  -k,--kibibytes: Use 1024-byte blocks for sizes
  --si: Use powers of 1000, not 1024
  -I,--ignore <pattern>: Do not list entries matching a pattern
  --hide <pattern>: Hide entries matching a pattern unless -a
  --color [when:{always|auto|never}]: Colorize the output
  --group-directories-first: List directories before files
  --time-style <style:{full-iso|long-iso|iso|locale}>: Time format for long listings
  --full-time: Long listing with full ISO timestamps
  [file:path]...

cp @linux,macos: Copy files and directories
  -a,--archive: Copy recursively, preserving all attributes
  -r,-R,--recursive: Copy directories recursively
  -i,--interactive: Prompt before overwriting
  -n,--no-clobber: Do not overwrite an existing file
  -f,--force: Remove destinations that cannot be opened
  -u,--update: Copy only when the source is newer
  -v,--verbose: Explain what is being done
  -p: Preserve mode, ownership and timestamps
  --preserve [attrs]: Preserve these attributes, e.g. mode,ownership
  -l,--link: Hard link files instead of copying
  -s,--symbolic-link: Make symbolic links instead of copying
  -L,--dereference: Always follow symlinks in the source
  -P,--no-dereference: Never follow symlinks in the source
  -d: Copy symlinks as symlinks and preserve links
  -b: Back up each existing destination file
  -S,--suffix <suffix>: Override the usual backup suffix
  -t,--target-directory <dir:dir>: Copy all sources into this directory
  -T,--no-target-directory: Treat the destination as a normal file
  -x,--one-file-system: Stay on this file system
  --parents: Use the full source path under the target directory
  --reflink [when:{always|auto|never}]: Use copy-on-write clones when possible
  --sparse <when:{always|auto|never}>: Control creation of sparse files
  --remove-destination: Remove each destination before copying
  --attributes-only: Copy only the attributes, not the data
  <source:path>... <dest:path>

mv @linux,macos: Move or rename files
  -i,--interactive: Prompt before overwriting
  -n,--no-clobber: Do not overwrite an existing file
  -f,--force: Do not prompt before overwriting
  -u,--update: Move only when the source is newer
  -v,--verbose: Explain what is being done
  -b: Back up each existing destination file
  -S,--suffix <suffix>: Override the usual backup suffix
  -t,--target-directory <dir:dir>: Move all sources into this directory
  -T,--no-target-directory: Treat the destination as a normal file
  --strip-trailing-slashes: Remove trailing slashes from sources
  -Z,--context: Set the SELinux context of the destination
  <source:path>... <dest:path>

rm @linux,macos: Remove files or directories
  -f,--force: Ignore nonexistent files, never prompt
  -i: Prompt before every removal
  -I: Prompt once before removing more than three files
  --interactive [when:{never|once|always}]: Prompt according to WHEN
  -r,-R,--recursive: Remove directories and their contents
  -d,--dir: Remove empty directories
  -v,--verbose: Explain what is being done
  --one-file-system: Skip directories on other file systems
  --preserve-root: Do not remove / (default)
  --no-preserve-root: Do not treat / specially
  <file:path>...

mkdir @linux,macos: Make directories
  -p,--parents: Make parent directories as needed, no error if existing
  -m,--mode <mode>: Set the file mode, as in chmod
  -v,--verbose: Print a message for each created directory
  -Z: Set the default SELinux security context
  <directory:dir>...

rmdir @linux,macos: Remove empty directories
  -p,--parents: Remove the directory and its empty ancestors
  -v,--verbose: Print a message for each removed directory
  --ignore-fail-on-non-empty: Ignore failures on non-empty directories
  <directory:dir>...

touch @linux,macos: Change file timestamps or create empty files
  -a: Change only the access time
  -m: Change only the modification time
  -c,--no-create: Do not create any files
  -d,--date <string>: Use this time instead of now
  -t <stamp>: Use [[CC]YY]MMDDhhmm[.ss] instead of now
  -r,--reference <file:path>: Use this file's times instead of now
  -h,--no-dereference: Affect symlinks instead of their targets
  <file:path>...

chmod @linux,macos: Change file mode bits
  -R,--recursive: Change files and directories recursively
  -v,--verbose: Output a diagnostic for every file processed
  -c,--changes: Report only when a change is made
  -f,--silent,--quiet: Suppress most error messages
  --reference <file:path>: Use this file's mode
  --preserve-root: Fail to operate recursively on /
  --no-preserve-root: Do not treat / specially
  <mode> <file:path>...

chown @linux,macos: Change file owner and group
  -R,--recursive: Operate on files and directories recursively
  -v,--verbose: Output a diagnostic for every file processed
  -c,--changes: Report only when a change is made
  -f,--silent,--quiet: Suppress most error messages
  -h,--no-dereference: Affect symlinks instead of their targets
  --from <owner>: Change only if the current owner matches
  --reference <file:path>: Use this file's owner and group
  -H: With -R, follow command-line symlinks to directories
  -L: With -R, follow every symlink to a directory
  -P: With -R, do not follow any symlinks (default)
  <owner:user> <file:path>...

chgrp @linux,macos: Change group ownership
  -R,--recursive: Operate on files and directories recursively
  -v,--verbose: Output a diagnostic for every file processed
  -c,--changes: Report only when a change is made
  -f,--silent,--quiet: Suppress most error messages
  -h,--no-dereference: Affect symlinks instead of their targets
  --reference <file:path>: Use this file's group
  <group:group> <file:path>...

ln @linux,macos: Make links between files
  -s,--symbolic: Make symbolic links instead of hard links
  -f,--force: Remove existing destination files
  -i,--interactive: Prompt whether to remove destinations
  -n,--no-dereference: Treat a symlink to a directory as a file
  -r,--relative: Create symlinks relative to the link location
  -v,--verbose: Print the name of each linked file
  -b: Back up each existing destination file
  -t,--target-directory <dir:dir>: Create links in this directory
  -T,--no-target-directory: Treat the link name as a normal file
  -L,--logical: Dereference targets that are symlinks
  -P,--physical: Make hard links directly to symlinks
  <target:path> [link-name:path]

install @linux,macos: Copy files and set attributes
  -d,--directory: Create the listed directories
  -D: Create all leading components of the destination
  -m,--mode <mode>: Set the permission mode
  -o,--owner <owner:user>: Set ownership (super-user only)
  -g,--group <group:group>: Set group ownership
  -t,--target-directory <dir:dir>: Copy all sources into this directory
  -T,--no-target-directory: Treat the destination as a normal file
  -s,--strip: Strip symbol tables
  -p,--preserve-timestamps: Keep source access and modification times
  -C,--compare: Don't copy if source and destination are identical
  -b: Back up each existing destination file
  -v,--verbose: Print the name of each created file or directory
  <source:path>... <dest:path>

dd @linux,macos: Convert and copy a file block by block
  --help: Display help and exit
  --version: Output version information and exit
  <operand:{if=|of=|bs=|ibs=|obs=|count=|skip=|seek=|conv=|status=progress|iflag=|oflag=}>...

sync @linux,macos: Flush cached writes to persistent storage
  -d,--data: Sync only file data, not metadata
  -f,--file-system: Sync the file systems containing the files
  [file:path]...

shred @linux,macos: Overwrite a file to hide its contents
  -n,--iterations <n:number>: Overwrite this many times (default 3)
  -u: Deallocate and remove the file after overwriting
  -z,--zero: Add a final overwrite with zeros
  -f,--force: Change permissions to allow writing if needed
  -s,--size <bytes>: Shred only this many bytes
  -x,--exact: Do not round file sizes up to a full block
  -v,--verbose: Show progress
  <file:file>...

truncate @linux,macos: Shrink or extend a file to a given size
  -s,--size <size>: Set or adjust the size, e.g. 10M, +1G, -5K
  -r,--reference <file:file>: Base the size on this file
  -c,--no-create: Do not create any files
  -o,--io-blocks: Treat SIZE as a number of IO blocks
  <file:file>...

mktemp @linux,macos: Create a temporary file or directory
  -d,--directory: Create a directory, not a file
  -u,--dry-run: Do not create anything; just print a name
  -q,--quiet: Suppress diagnostics about failures
  -p,--tmpdir <dir:dir>: Interpret the template relative to DIR
  --suffix <suffix>: Append a suffix to the template
  [template]

mkfifo @linux,macos: Make named pipes (FIFOs)
  -m,--mode <mode>: Set the file permission bits
  <name:path>...

mknod @linux,macos: Make block or character special files
  -m,--mode <mode>: Set the file permission bits
  <name:path> <type:{b|c|u|p}> [major] [minor]

link @linux,macos: Create a hard link to a file
  <file:file> <link:path>

unlink @linux,macos: Remove a single file with the unlink call
  <file:path>

file @linux,macos: Determine file type
  -b,--brief: Do not prepend file names to output lines
  -i,--mime: Output MIME type strings
  --mime-type: Output only the MIME type
  --mime-encoding: Output only the MIME encoding
  -L,--dereference: Follow symlinks
  -h,--no-dereference: Don't follow symlinks
  -z,--uncompress: Try to look inside compressed files
  -s,--special-files: Read block or character special files
  -k,--keep-going: Don't stop at the first match
  -f,--files-from <file:file>: Read file names to examine from a file
  <file:path>...

stat @linux,macos: Display file or file system status
  -c,--format <format>: Use this format instead of the default
  --printf <format>: Like --format, but interpret backslash escapes
  -f,--file-system: Display file system status instead
  -L,--dereference: Follow links
  -t,--terse: Print the information in terse form
  <file:path>...

readlink @linux,macos: Print resolved symbolic links or canonical file names
  -f,--canonicalize: Canonicalize; all but the last component must exist
  -e,--canonicalize-existing: Canonicalize; all components must exist
  -m,--canonicalize-missing: Canonicalize without requirements on existence
  -n,--no-newline: Do not output the trailing delimiter
  -z,--zero: End each output line with NUL
  -q,--quiet: Suppress most error messages
  -v,--verbose: Report error messages
  <file:path>...

realpath @linux,macos: Print the resolved absolute file name
  -e,--canonicalize-existing: All components of the path must exist
  -m,--canonicalize-missing: No path components need exist
  -s,--strip,--no-symlinks: Don't expand symlinks
  -L,--logical: Resolve .. components before symlinks
  -P,--physical: Resolve symlinks as encountered (default)
  --relative-to <dir:dir>: Print the path relative to DIR
  --relative-base <dir:dir>: Print relative paths only under DIR
  -q,--quiet: Suppress most error messages
  -z,--zero: End each output line with NUL
  <file:path>...

basename @linux,macos: Strip directory and suffix from file names
  -a,--multiple: Support multiple arguments
  -s,--suffix <suffix>: Remove a trailing suffix
  -z,--zero: End each output line with NUL
  <name:path> [suffix]

dirname @linux,macos: Strip the last component from a file name
  -z,--zero: End each output line with NUL
  <name:path>...

tree @linux,macos: List contents of directories in a tree-like format
  -a: Show hidden files
  -d: List directories only
  -L <level:number>: Descend at most this many levels
  -f: Print the full path prefix for each file
  -i: Don't print indentation lines
  -l: Follow symlinks to directories
  -x: Stay on the current file system
  -P <pattern>: List only files matching the pattern
  -I <pattern>: Do not list files matching the pattern
  --gitignore: Filter by .gitignore files
  --prune: Remove empty directories from the output
  --filelimit <n:number>: Skip directories with more entries than this
  -o <file:file>: Send output to a file
  -s: Print the size of each file in bytes
  -h: Print sizes in a human-readable way
  --du: Report directory sizes as the sum of their contents
  -p: Print file type and permissions
  -u: Print the file owner
  -g: Print the file group
  -D: Print the last modification date
  -F: Append an indicator (*/=>@|) to entries
  -t: Sort by last modification time
  -r: Sort in reverse order
  --dirsfirst: List directories before files
  -C: Always colorize output
  -n: Turn colorization off
  -J: Print a JSON representation
  -X: Print an XML representation
  --noreport: Omit the file and directory report
  --charset <charset>: Use this charset for line drawing
  [directory:dir]...

lsattr @linux: List file attributes on a Linux file system
  -R: Recursively list attributes of directories
  -a: List all files, including hidden ones
  -d: List directories like other files
  -l: Print long attribute names
  -v: List the file's version or generation number
  -p: List the file's project number
  [file:path]...

chattr @linux: Change file attributes on a Linux file system
  -R: Recursively change attributes of directories
  -V: Be verbose
  -f: Suppress most error messages
  -v <version>: Set the file's version or generation number
  -p <project:number>: Set the file's project number
  <mode> <file:path>...

getfacl @linux: Get file access control lists
  -a,--access: Display the file access control list only
  -d,--default: Display the default access control list only
  -R,--recursive: List ACLs of all files and directories recursively
  -c,--omit-header: Do not display the comment header
  -e,--all-effective: Print all effective rights comments
  -E,--no-effective: Do not print effective rights comments
  -n,--numeric: List numeric user and group IDs
  -p,--absolute-names: Do not strip leading slash characters
  -s,--skip-base: Skip files with only the base ACL entries
  -t,--tabular: Use an alternative tabular output format
  -L,--logical: Follow symlinks to directories with -R
  -P,--physical: Do not follow symlinks with -R
  <file:path>...

setfacl @linux: Set file access control lists
  -m,--modify <acl>: Modify the ACL, e.g. u:alice:rw
  -M,--modify-file <file:file>: Read ACL entries to modify from a file
  -x,--remove <acl>: Remove ACL entries
  -X,--remove-file <file:file>: Read ACL entries to remove from a file
  -b,--remove-all: Remove all extended ACL entries
  -k,--remove-default: Remove the default ACL
  -d,--default: Apply operations to the default ACL
  -R,--recursive: Apply operations to all files recursively
  -n,--no-mask: Do not recalculate the effective rights mask
  --mask: Do recalculate the effective rights mask
  --set <acl>: Replace the ACL of the file
  --set-file <file:file>: Read the replacement ACL from a file
  --restore <file:file>: Restore a permission backup from getfacl -R
  --test: Test mode; list resulting ACLs without changing them
  -L,--logical: Follow symlinks to directories with -R
  -P,--physical: Do not follow symlinks with -R
  <file:path>...

rename @linux,macos: Rename multiple files by expression
  -v,--verbose: Print the names of renamed files
  -n,--no-act: Show what would be renamed without doing it
  <expression> <file:path>...

# ---------------------------------------------------------------- processes
ps @linux,macos: Report a snapshot of the current processes
  -e,-A: Select all processes
  -a: Select processes with a terminal, except session leaders
  -d: Select all processes except session leaders
  -N,--deselect: Negate the selection
  -f: Do full-format listing
  -F: Extra full-format listing
  -l: Long-format listing
  -j: Jobs format
  -u,--user <user:user>: Select by effective user
  -U,--User <user:user>: Select by real user
  -G,--Group <group:group>: Select by real group
  -p,--pid <pid:process>: Select by process ID
  --ppid <pid:process>: Select by parent process ID
  -C <command:command>: Select by command name
  -t,--tty <tty>: Select by terminal
  -o,--format <format>: User-defined output format, e.g. pid,cmd
  --sort <spec>: Sort order, e.g. -%cpu or -rss
  -H: Show the process hierarchy
  --forest: Show an ASCII-art process tree
  -L: Show threads, with LWP and NLWP columns
  -T: Show threads, with a SPID column
  -w: Wide output
  -y: Do not show flags; show rss in place of addr
  -Z,--context: Show the security context
  --no-headers: Do not print a header line
  --headers: Repeat header lines, one per page
  [bsd-options:{aux|auxf|axjf|ax}]

kill @linux,macos: Send a signal to a process
  -s,--signal <signal:signal>: Signal to send, by name or number
  -n <signum:number>: Signal to send, by number
  -l,--list [signal:signal]: List signal names
  -L,--table: List signal names and numbers in a table
  -9: Send SIGKILL (cannot be caught)
  -15: Send SIGTERM (the default)
  <pid:process>...

pgrep @linux,macos: Find processes by name and other attributes
  &use core_pgrep
  -l,--list-name: List the process name as well as the ID
  -a,--list-full: List the full command line as well as the ID
  -d,--delimiter <delim>: Separator between process IDs
  -w,--lightweight: List all thread IDs instead of process IDs

pkill @linux,macos: Signal processes by name and other attributes
  &use core_pgrep
  --signal <signal:signal>: Signal to send instead of SIGTERM
  -9: Send SIGKILL (cannot be caught)
  -e,--echo: Display what is killed

killall @linux,macos: Kill processes by name
  -e,--exact: Require an exact match for very long names
  -I,--ignore-case: Match process names case-insensitively
  -g,--process-group: Kill the process group of each process
  -i,--interactive: Ask for confirmation before killing
  -l,--list: List all known signal names
  -q,--quiet: Do not complain if no processes were killed
  -r,--regexp: Interpret names as extended regular expressions
  -s,--signal <signal:signal>: Send this signal instead of SIGTERM
  -9: Send SIGKILL (cannot be caught)
  -u,--user <user:user>: Kill only processes owned by this user
  -v,--verbose: Report if the signal was successfully sent
  -w,--wait: Wait for all killed processes to die
  -o,--older-than <time>: Match only processes older than this
  -y,--younger-than <time>: Match only processes younger than this
  <name:process>...

top @linux,macos: Display Linux processes
  -b: Batch mode, for output to other programs or files
  -n <iterations:number>: Exit after this many updates
  -d <seconds:number>: Delay between screen updates
  -p <pid:process>: Monitor only these process IDs
  -u <user:user>: Show only processes of this effective user
  -U <user:user>: Show only processes matching any user ID
  -H: Show individual threads
  -c: Show full command lines instead of names
  -i: Hide idle processes
  -o <field>: Sort by this field, e.g. %MEM
  -O: Print available sort field names
  -s: Secure mode
  -S: Cumulative time mode
  -w [columns:number]: Set the output width in batch mode
  -1: Show individual CPU states
  -E <scale:{k|m|g|t|p|e}>: Scale for summary memory values
  -e <scale:{k|m|g|t|p}>: Scale for task memory values

htop @linux,macos: Interactive process viewer
  -d,--delay <tenths:number>: Delay between updates, in tenths of a second
  -u,--user [user:user]: Show only processes of this user
  -p,--pid <pid:process>: Show only these process IDs
  -s,--sort-key <column>: Sort by this column
  -t,--tree: Show the process tree
  -C,--no-color: Use a monochrome color scheme
  -H,--highlight-changes: Highlight new and old processes
  -M,--no-mouse: Disable mouse support
  -F,--filter <filter>: Filter commands by this string
  --readonly: Disable all system and process changing features
  -h,--help: Show help
  -V,--version: Show the version

btop @linux,macos: Resource monitor showing CPU, memory, disks and network
  -h,--help: Show help
  -v,--version: Show the version
  -lc,--low-color: Disable truecolor, use 256 colors
  -t,--tty_on: Force TTY mode with ANSI graph symbols
  +t,--tty_off: Force disable TTY mode
  -p,--preset <id:number>: Start with this preset (0-9)
  -u,--update <ms:number>: Set the update interval in milliseconds
  --utf-force: Force start even without a UTF-8 locale
  --debug: Start in debug mode with extra logging

renice @linux,macos: Alter the priority of running processes
  -n,--priority <priority:number>: Set the priority or increment
  -p,--pid: Interpret the arguments as process IDs (default)
  -g,--pgrp: Interpret the arguments as process group IDs
  -u,--user: Interpret the arguments as user names or IDs
  <pid:process>...

nproc @linux,macos: Print the number of processing units available
  --all: Print the number of installed processors
  --ignore <n:number>: Exclude this many processing units

# ---------------------------------------------------------------- disk usage
df @linux,macos: Report file system disk space usage
  -h,--human-readable: Print sizes in powers of 1024, e.g. 1023M
  -H,--si: Print sizes in powers of 1000, e.g. 1.1G
  -T,--print-type: Print the file system type
  -t,--type <type>: Limit listing to this file system type
  -x,--exclude-type <type>: Exclude this file system type
  -i,--inodes: List inode information instead of block usage
  -a,--all: Include pseudo, duplicate and inaccessible file systems
  -l,--local: Limit listing to local file systems
  -k: Use 1K blocks
  -B,--block-size <size>: Scale sizes by SIZE, e.g. -BM
  -P,--portability: Use the POSIX output format
  --total: Produce a grand total
  --sync: Invoke sync before getting usage info
  [file:path]...

du @linux,macos: Estimate file space usage
  -h,--human-readable: Print sizes in a human-readable format
  -s,--summarize: Display only a total for each argument
  -a,--all: Write counts for all files, not just directories
  -c,--total: Produce a grand total
  -d,--max-depth <n:number>: Print totals only this many levels deep
  -x,--one-file-system: Skip directories on other file systems
  --exclude <pattern>: Exclude files matching a pattern
  -X,--exclude-from <file:file>: Exclude files matching patterns in a file
  -k: Use 1K blocks
  -m: Use 1M blocks
  -b,--bytes: Print apparent sizes in bytes
  --apparent-size: Print apparent sizes rather than disk usage
  -B,--block-size <size>: Scale sizes by SIZE
  -L,--dereference: Dereference all symlinks
  -t,--threshold <size>: Exclude entries smaller than SIZE
  --time: Show the time of the last modification
  --inodes: List inode usage instead of block usage
  -0,--null: End each output line with NUL
  [file:path]...

ncdu @linux,macos: NCurses disk usage analyzer
  -x: Stay on the same file system
  -e: Enable extended information mode
  -r: Read-only mode; disable deletion
  -o <file:file>: Export the scanned tree to a file
  -f <file:file>: Load a previously exported file
  -q: Slower screen refresh, for SSH connections
  --exclude <pattern>: Exclude files matching a pattern
  -X,--exclude-from <file:file>: Exclude files matching patterns in a file
  --color <scheme:{off|dark|dark-bg}>: Set the color scheme
  [directory:dir]

# ---------------------------------------------------------------- search
find @linux,macos: Search for files in a directory hierarchy
  -name <pattern>: Base name matches a shell pattern
  -iname <pattern>: Like -name, but case-insensitive
  -path <pattern>: Path matches a shell pattern
  -ipath <pattern>: Like -path, but case-insensitive
  -regex <pattern>: Path matches a regular expression
  -type <type:{f|d|l|b|c|p|s}>: File is of this type
  -size <n>: File uses N units, e.g. +100M or -1k
  -mtime <n>: Data was modified N*24 hours ago
  -mmin <n>: Data was modified N minutes ago
  -atime <n>: File was accessed N*24 hours ago
  -amin <n>: File was accessed N minutes ago
  -ctime <n>: Status was changed N*24 hours ago
  -cmin <n>: Status was changed N minutes ago
  -newer <file:path>: File was modified more recently than FILE
  -user <user:user>: File is owned by this user
  -group <group:group>: File belongs to this group
  -nouser: No user corresponds to the file's UID
  -nogroup: No group corresponds to the file's GID
  -perm <mode>: File's permission bits match MODE
  -empty: File or directory is empty
  -readable: File is readable by the current user
  -writable: File is writable by the current user
  -executable: File is executable by the current user
  -links <n:number>: File has N hard links
  -inum <n:number>: File has this inode number
  -samefile <file:path>: File refers to the same inode as FILE
  -maxdepth <levels:number>: Descend at most this many levels
  -mindepth <levels:number>: Skip tests at levels less than this
  -depth: Process directory contents before the directory
  -xdev,-mount: Don't descend into other file systems
  -L: Follow symbolic links
  -H: Follow symlinks only in command-line arguments
  -P: Never follow symbolic links (default)
  -not: Negate the following expression
  -o,-or: Logical OR of two expressions
  -a,-and: Logical AND of two expressions
  -prune: Don't descend into this directory
  -exec <command:command>: Run a command for each match, ended by ;
  -execdir <command:command>: Like -exec, run from the file's directory
  -ok <command:command>: Like -exec, but ask the user first
  -delete: Delete matching files
  -print: Print the full file name (default)
  -print0: Print names followed by NUL
  -printf <format>: Print using a format string
  -fprint <file:file>: Print the full file name into a file
  -ls: List matches in ls -dils format
  -quit: Exit immediately after the first match
  [starting-point:dir]...

locate @linux,macos: Find files by name in a prebuilt database
  -i,--ignore-case: Ignore case distinctions
  -c,--count: Print only the number of matches
  -l,--limit <n:number>: Exit after this many matches
  -b,--basename: Match only the base name
  -r,--regexp <regex>: Search for a basic regular expression
  -e,--existing: Print only files that exist now
  -0,--null: Separate output entries with NUL
  -S,--statistics: Print database statistics
  -d,--database <file:file>: Use this database
  <pattern>...

updatedb @linux: Update the database used by locate
  -U,--database-root <path:dir>: Index only this directory tree
  -o,--output <file:file>: Write the database to this file
  -v,--verbose: Print paths of files as they are found

grep,egrep,fgrep @linux,macos: Print lines that match patterns
  -i,--ignore-case: Ignore case distinctions
  -v,--invert-match: Select non-matching lines
  -r,--recursive: Read all files under each directory
  -R,--dereference-recursive: Like -r, but follow all symlinks
  -n,--line-number: Prefix each line with its line number
  -l,--files-with-matches: Print only names of matching files
  -L,--files-without-match: Print only names of non-matching files
  -c,--count: Print only a count of matching lines per file
  -w,--word-regexp: Match only whole words
  -x,--line-regexp: Match only whole lines
  -E,--extended-regexp: Patterns are extended regular expressions
  -F,--fixed-strings: Patterns are fixed strings
  -P,--perl-regexp: Patterns are Perl-compatible regexes
  -G,--basic-regexp: Patterns are basic regular expressions
  -e,--regexp <pattern>: Use this pattern for matching
  -f,--file <file:file>: Take patterns from a file
  -o,--only-matching: Print only the matched parts of lines
  -q,--quiet,--silent: Suppress all normal output
  -s,--no-messages: Suppress error messages
  -h,--no-filename: Suppress the file name prefix
  -H,--with-filename: Print the file name for each match
  -A,--after-context <n:number>: Print lines of trailing context
  -B,--before-context <n:number>: Print lines of leading context
  -C,--context <n:number>: Print lines of context around matches
  -m,--max-count <n:number>: Stop after this many matching lines
  --color,--colour [when:{always|never|auto}]: Highlight matches
  --include <glob>: Search only files matching a glob
  --exclude <glob>: Skip files matching a glob
  --exclude-dir <glob>: Skip directories matching a glob
  -a,--text: Process a binary file as if it were text
  -I: Ignore binary files
  -z,--null-data: Lines are terminated by NUL, not newline
  -Z,--null: Print NUL after file names
  -b,--byte-offset: Print the byte offset of each match
  --line-buffered: Flush output on every line
  <pattern> [file:path]...

rg: Recursively search the current directory for a regex
  -i,--ignore-case: Search case-insensitively
  -S,--smart-case: Case-insensitive if the pattern is all lowercase
  -s,--case-sensitive: Search case-sensitively (default)
  -v,--invert-match: Show lines that don't match
  -w,--word-regexp: Match only whole words
  -x,--line-regexp: Match only whole lines
  -F,--fixed-strings: Treat the pattern as a literal string
  -e,--regexp <pattern>: Search for this pattern
  -l,--files-with-matches: Print only paths with at least one match
  --files-without-match: Print only paths with no matches
  -c,--count: Show the number of matching lines per file
  -o,--only-matching: Print only the matched parts of lines
  -n,--line-number: Show line numbers
  -N,--no-line-number: Suppress line numbers
  -A,--after-context <n:number>: Show lines after each match
  -B,--before-context <n:number>: Show lines before each match
  -C,--context <n:number>: Show lines before and after each match
  -g,--glob <glob>: Include or exclude files matching a glob
  --iglob <glob>: Like --glob, but case-insensitive
  -t,--type <type>: Search only files of this type, e.g. rust
  -T,--type-not <type>: Do not search files of this type
  --type-list: Show all supported file types
  --hidden: Search hidden files and directories
  -u,--unrestricted: Reduce smart filtering; repeat for more
  --no-ignore: Don't respect .gitignore and other ignore files
  -L,--follow: Follow symbolic links
  -d,--max-depth <n:number>: Limit the directory traversal depth
  -m,--max-count <n:number>: Limit the number of matching lines per file
  --files: Print files that would be searched, then exit
  -r,--replace <text>: Replace every match with this text in output
  -p,--pretty: Alias for --color always --heading --line-number
  --json: Show results in JSON Lines format
  -U,--multiline: Allow matches to span multiple lines
  -P,--pcre2: Use the PCRE2 regex engine
  -z,--search-zip: Search inside compressed files
  --sort <by:{none|path|modified|accessed|created}>: Sort results in ascending order
  -j,--threads <n:number>: Number of threads to use
  --color <when:{never|auto|always|ansi}>: When to use colors
  -H,--with-filename: Print the file path with each match
  -I,--no-filename: Never print the file path
  -0,--null: Follow each file path with NUL
  --stats: Print aggregate statistics
  -q,--quiet: Don't print anything; exit on first match
  -a,--text: Search binary files as if they were text
  -M,--max-columns <n:number>: Omit lines longer than this
  <pattern> [path:path]...

ag @linux,macos: The Silver Searcher, a fast code search tool
  -i,--ignore-case: Match case-insensitively
  -s,--case-sensitive: Match case-sensitively
  -S,--smart-case: Case-insensitive unless the pattern has uppercase
  -w,--word-regexp: Match only whole words
  -v,--invert-match: Invert the match
  -Q,--literal: Don't parse the pattern as a regex
  -l,--files-with-matches: Print only names of matching files
  -L,--files-without-matches: Print only names of non-matching files
  -c,--count: Print only the number of matches per file
  -o,--only-matching: Print only the matching part of lines
  -A,--after <n:number>: Print lines after each match
  -B,--before <n:number>: Print lines before each match
  -C,--context <n:number>: Print lines before and after each match
  -G,--file-search-regex <pattern>: Search only files matching a pattern
  -g <pattern>: Print file names matching a pattern
  --hidden: Search hidden files
  -u,--unrestricted: Search all files, ignoring ignore files
  -U,--skip-vcs-ignores: Ignore VCS ignore files
  --ignore <pattern>: Ignore files and directories matching a pattern
  --ignore-dir <name>: Ignore directories with this name
  -f,--follow: Follow symlinks
  --depth <n:number>: Search up to this many directories deep
  -z,--search-zip: Search inside compressed files
  --nocolor: Don't print color codes
  --stats: Print search statistics
  --vimgrep: Print every match on its own line, like vim
  <pattern> [path:path]...

fd: A simple, fast alternative to find
  -H,--hidden: Include hidden files and directories
  -I,--no-ignore: Don't respect .gitignore and other ignore files
  -u,--unrestricted: Search hidden and ignored files
  -s,--case-sensitive: Search case-sensitively
  -i,--ignore-case: Search case-insensitively
  -g,--glob: Treat the pattern as a glob
  -F,--fixed-strings: Treat the pattern as a literal string
  -p,--full-path: Match the pattern against the full path
  -a,--absolute-path: Show absolute paths
  -l,--list-details: Use a long listing format with file metadata
  -L,--follow: Follow symbolic links
  -0,--print0: Separate results with NUL
  -d,--max-depth <n:number>: Limit the directory traversal depth
  --min-depth <n:number>: Only show results at least this deep
  -t,--type <type:{f|d|l|x|e|s|p|file|directory|symlink|executable|empty|socket|pipe}>: Filter by file type
  -e,--extension <ext>: Filter by file extension
  -E,--exclude <glob>: Exclude entries matching a glob
  -x,--exec <command:command>: Run a command for each search result
  -X,--exec-batch <command:command>: Run a command once with all results
  -S,--size <size>: Filter by size, e.g. +10m or -1k
  --changed-within <date>: Filter by modification time, e.g. 2weeks
  --changed-before <date>: Filter by modification time, e.g. 1year
  -o,--owner <user:user>: Filter by owning user and/or group
  -j,--threads <n:number>: Number of threads to use
  -c,--color <when:{auto|always|never}>: When to use colors
  -1: Stop after the first result
  --max-results <n:number>: Limit the number of results
  -q,--quiet: Print nothing; exit 0 if there is a match
  [pattern] [path:dir]...

fzf: Command-line fuzzy finder
  -m,--multi: Enable multi-select with Tab
  +m,--no-multi: Disable multi-select
  -e,--exact: Enable exact matching
  -i: Case-insensitive matching
  +i: Case-sensitive matching
  +s,--no-sort: Do not sort the results
  --tac: Reverse the order of the input
  --cycle: Enable cyclic scrolling
  --reverse: Show the prompt at the top
  --layout <layout:{default|reverse|reverse-list}>: Choose the layout
  --height <height>: Display below the cursor with this height
  --border: Draw a border around the finder
  --prompt <str>: Input prompt string
  --header <str>: Sticky header text
  --preview <command:command>: Command to preview the highlighted line
  --preview-window <opts>: Preview window layout, e.g. right:50%
  -q,--query <str>: Start with this query
  -1,--select-1: Select automatically if there is only one match
  -0,--exit-0: Exit immediately if there is no match
  -f,--filter <str>: Filter mode; print matches without the UI
  --print-query: Print the query as the first line
  --expect <keys>: Keys that complete fzf, printed first
  --ansi: Interpret ANSI color codes in the input
  -d,--delimiter <str>: Field delimiter regex
  -n,--nth <fields>: Limit search scope to these fields
  --with-nth <fields>: Transform the presentation of each line
  --bind <bindings>: Custom key bindings
  --print0: Print output delimited by NUL
  --read0: Read input delimited by NUL

# ---------------------------------------------------------------- text
sed @linux,macos: Stream editor for filtering and transforming text
  -n,--quiet,--silent: Suppress automatic printing of pattern space
  -e,--expression <script>: Add the script to the commands to run
  -f,--file <file:file>: Add the contents of a script file
  -i,--in-place: Edit files in place (-iSUFFIX makes a backup)
  -E,-r,--regexp-extended: Use extended regular expressions
  -s,--separate: Consider files as separate, not one stream
  -z,--null-data: Separate lines by NUL characters
  -u,--unbuffered: Load minimal input and flush output often
  -l,--line-length <n:number>: Line-wrap length for the l command
  --posix: Disable all GNU extensions
  --debug: Annotate program execution
  --follow-symlinks: Follow symlinks when processing in place
  [script] [file:file]...

awk,gawk @linux,macos: Pattern scanning and text processing language
  -F,--field-separator <fs>: Use FS as the input field separator
  -v,--assign <var=val>: Assign a value to a variable before running
  -f,--file <file:file>: Read the program from a file
  -e,--source <program>: Use program text from the argument
  -i,--include <file:file>: Load an awk source library
  -l,--load <lib>: Load a dynamic extension library
  -b,--characters-as-bytes: Treat all input data as single-byte
  -c,--traditional: Run in compatibility mode
  -P,--posix: Run in strict POSIX mode
  -M,--bignum: Use arbitrary-precision arithmetic
  -S,--sandbox: Disable system(), redirection and extensions
  [program] [file:file]...

cat @linux,macos: Concatenate files and print on the standard output
  -n,--number: Number all output lines
  -b,--number-nonblank: Number non-empty output lines
  -s,--squeeze-blank: Suppress repeated empty output lines
  -A,--show-all: Equivalent to -vET
  -E,--show-ends: Display $ at the end of each line
  -T,--show-tabs: Display TAB characters as ^I
  -v,--show-nonprinting: Show nonprinting characters with ^ and M-
  -e: Equivalent to -vE
  -t: Equivalent to -vT
  [file:file]...

tac @linux,macos: Concatenate and print files in reverse
  -b,--before: Attach the separator before instead of after
  -r,--regex: Interpret the separator as a regular expression
  -s,--separator <string>: Use STRING as the separator
  [file:file]...

less @linux,macos: Page through text one screenful at a time
  -N,--LINE-NUMBERS: Show line numbers
  -n,--line-numbers: Suppress line numbers
  -S,--chop-long-lines: Chop long lines instead of wrapping
  -R,--RAW-CONTROL-CHARS: Output ANSI color escapes in raw form
  -r,--raw-control-chars: Output all control characters raw
  -i,--ignore-case: Ignore case in searches without uppercase
  -I,--IGNORE-CASE: Ignore case in all searches
  -F,--quit-if-one-screen: Exit if the file fits on one screen
  -X,--no-init: Don't clear the screen on exit
  -E,--QUIT-AT-EOF: Exit the first time end of file is reached
  -e,--quit-at-eof: Exit the second time end of file is reached
  -K,--quit-on-intr: Exit on Ctrl-C
  -M,--LONG-PROMPT: Show a very verbose prompt
  -m,--long-prompt: Show a verbose prompt with percentage
  -g,--hilite-search: Highlight only the last search match
  -G,--HILITE-SEARCH: Don't highlight search matches
  -p,--pattern <pattern>: Start at the first occurrence of a pattern
  -x,--tabs <n:number>: Set tab stops
  -j,--jump-target <line>: Screen line to position targets on
  -s,--squeeze-blank-lines: Squeeze consecutive blank lines
  -w,--hilite-unread: Highlight the first new line after a move
  --mouse: Enable mouse scrolling
  --follow-name: Follow the file name rather than the descriptor
  +F: Follow the end of the file like tail -f
  +G: Start at the end of the file
  [file:file]...

more @linux,macos: Display text one screenful at a time
  -d,--silent: Prompt with help instead of ringing the bell
  -f,--logical: Count logical lines rather than screen lines
  -l,--no-pause: Don't pause after form feed lines
  -p,--clean-print: Clear the screen before displaying a page
  -c,--print-over: Paint each screen from the top
  -s,--squeeze: Squeeze multiple blank lines into one
  -n,--lines <n:number>: Use this many lines per screenful
  [file:file]...

head @linux,macos: Output the first part of files
  -n,--lines <n>: Print the first N lines; -N prints all but last N
  -c,--bytes <n>: Print the first N bytes
  -q,--quiet,--silent: Never print headers with file names
  -v,--verbose: Always print headers with file names
  -z,--zero-terminated: Line delimiter is NUL, not newline
  [file:file]...

tail @linux,macos: Output the last part of files
  -n,--lines <n>: Print the last N lines; +N starts at line N
  -c,--bytes <n>: Print the last N bytes
  -f,--follow: Output appended data as the file grows
  -F: Follow by name and retry if the file is recreated
  --retry: Keep trying to open a file if it is inaccessible
  -s,--sleep-interval <seconds:number>: Seconds between iterations with -f
  --pid <pid:process>: With -f, exit after this process dies
  -q,--quiet,--silent: Never print headers with file names
  -v,--verbose: Always print headers with file names
  -z,--zero-terminated: Line delimiter is NUL, not newline
  [file:file]...

sort @linux,macos: Sort lines of text files
  -n,--numeric-sort: Compare by string numerical value
  -h,--human-numeric-sort: Compare human-readable numbers, e.g. 2K 1G
  -g,--general-numeric-sort: Compare by general numerical value
  -V,--version-sort: Natural sort of version numbers
  -M,--month-sort: Compare month names, e.g. JAN < DEC
  -R,--random-sort: Shuffle, but group identical keys
  -r,--reverse: Reverse the result of comparisons
  -k,--key <keydef>: Sort by a key, e.g. 2,2 or 3n
  -t,--field-separator <sep>: Use SEP instead of blank-to-nonblank
  -u,--unique: Output only the first of equal lines
  -f,--ignore-case: Fold lower case to upper case
  -b,--ignore-leading-blanks: Ignore leading blanks
  -d,--dictionary-order: Consider only blanks and alphanumerics
  -s,--stable: Disable last-resort comparison
  -o,--output <file:file>: Write the result to a file
  -c,--check: Check whether input is sorted
  -m,--merge: Merge already sorted files
  -z,--zero-terminated: Line delimiter is NUL, not newline
  -S,--buffer-size <size>: Use SIZE for the main memory buffer
  -T,--temporary-directory <dir:dir>: Use DIR for temporary files
  --parallel <n:number>: Number of sorts run concurrently
  [file:file]...

uniq @linux,macos: Report or omit repeated lines
  -c,--count: Prefix lines with the number of occurrences
  -d,--repeated: Print only duplicate lines, one per group
  -D: Print all duplicate lines
  -u,--unique: Print only unique lines
  -i,--ignore-case: Ignore case when comparing
  -f,--skip-fields <n:number>: Skip the first N fields
  -s,--skip-chars <n:number>: Skip the first N characters
  -w,--check-chars <n:number>: Compare no more than N characters
  -z,--zero-terminated: Line delimiter is NUL, not newline
  [input:file] [output:file]

wc @linux,macos: Print newline, word, and byte counts
  -l,--lines: Print the newline counts
  -w,--words: Print the word counts
  -c,--bytes: Print the byte counts
  -m,--chars: Print the character counts
  -L,--max-line-length: Print the maximum display width
  --files0-from <file:file>: Read NUL-terminated file names from a file
  [file:file]...

cut @linux,macos: Remove sections from each line of files
  -d,--delimiter <delim>: Use DELIM instead of TAB as delimiter
  -f,--fields <list>: Select only these fields, e.g. 1,3-5
  -c,--characters <list>: Select only these characters
  -b,--bytes <list>: Select only these bytes
  -s,--only-delimited: Skip lines without delimiters
  --complement: Complement the set of selected fields
  --output-delimiter <string>: Use STRING as the output delimiter
  -z,--zero-terminated: Line delimiter is NUL, not newline
  [file:file]...

tr @linux,macos: Translate or delete characters
  -d,--delete: Delete characters in SET1
  -s,--squeeze-repeats: Squeeze repeated characters into one
  -c,-C,--complement: Use the complement of SET1
  -t,--truncate-set1: Truncate SET1 to the length of SET2
  <set1> [set2]

paste @linux,macos: Merge lines of files
  -d,--delimiters <list>: Use characters from LIST instead of TABs
  -s,--serial: Paste one file at a time instead of in parallel
  -z,--zero-terminated: Line delimiter is NUL, not newline
  [file:file]...

join @linux,macos: Join lines of two files on a common field
  -1 <field:number>: Join on this field of file 1
  -2 <field:number>: Join on this field of file 2
  -j <field:number>: Join on this field of both files
  -t <char>: Use CHAR as the field separator
  -a <filenum:{1|2}>: Also print unpairable lines from this file
  -v <filenum:{1|2}>: Print only unpairable lines from this file
  -e <empty>: Replace missing input fields with EMPTY
  -o <format>: Use this output format
  -i,--ignore-case: Ignore case when comparing fields
  --header: Treat the first line in each file as headers
  --check-order: Check that the input is sorted
  --nocheck-order: Do not check that the input is sorted
  -z,--zero-terminated: Line delimiter is NUL, not newline
  <file1:file> <file2:file>

comm @linux,macos: Compare two sorted files line by line
  -1: Suppress lines unique to file 1
  -2: Suppress lines unique to file 2
  -3: Suppress lines that appear in both files
  --check-order: Check that the input is sorted
  --nocheck-order: Do not check that the input is sorted
  --output-delimiter <str>: Separate columns with STR
  --total: Output a summary
  -z,--zero-terminated: Line delimiter is NUL, not newline
  <file1:file> <file2:file>

diff @linux,macos: Compare files line by line
  -u,--unified: Output 3 lines of unified context
  -U <n:number>: Output N lines of unified context
  -c: Output 3 lines of copied context
  -C <n:number>: Output N lines of copied context
  -y,--side-by-side: Output in two columns
  -W,--width <n:number>: Output at most N columns with -y
  --suppress-common-lines: Do not output common lines with -y
  -r,--recursive: Recursively compare subdirectories
  -N,--new-file: Treat absent files as empty
  -q,--brief: Report only when files differ
  -s,--report-identical-files: Report when two files are the same
  -i,--ignore-case: Ignore case differences in file contents
  -w,--ignore-all-space: Ignore all white space
  -b,--ignore-space-change: Ignore changes in the amount of white space
  -B,--ignore-blank-lines: Ignore changes where lines are all blank
  -E,--ignore-tab-expansion: Ignore changes due to tab expansion
  -Z,--ignore-trailing-space: Ignore white space at line end
  --strip-trailing-cr: Strip trailing carriage return on input
  -a,--text: Treat all files as text
  -x,--exclude <pattern>: Skip files matching a pattern
  -X,--exclude-from <file:file>: Skip files matching patterns in a file
  -p,--show-c-function: Show which C function each change is in
  -t,--expand-tabs: Expand tabs to spaces in output
  -e,--ed: Output an ed script
  -n,--rcs: Output an RCS format diff
  --color [when:{never|always|auto}]: Colorize the output
  <file1:path> <file2:path>

patch @linux,macos: Apply a diff file to an original
  -p,--strip <n:number>: Strip N leading components from file names
  -i,--input <file:file>: Read the patch from a file
  -R,--reverse: Assume patches were created with old and new swapped
  -N,--forward: Ignore patches that seem reversed or already applied
  --dry-run: Print results without changing any files
  -b,--backup: Back up the original contents of each file
  -o,--output <file:file>: Send output to a file
  -d,--directory <dir:dir>: Change to this directory first
  -E,--remove-empty-files: Remove output files that become empty
  -f,--force: Assume the user knows what they are doing
  -t,--batch: Skip patches whose headers are bad
  -s,--silent,--quiet: Work silently unless an error occurs
  -u,--unified: Interpret the patch as a unified diff
  -c,--context: Interpret the patch as a context diff
  -l,--ignore-whitespace: Match patterns loosely about white space
  -r,--reject-file <file:file>: Put rejects into this file
  -F,--fuzz <n:number>: Set the maximum fuzz factor
  --verbose: Output extra information about the work
  [file:file] [patchfile:file]

cmp @linux,macos: Compare two files byte by byte
  -b,--print-bytes: Print differing bytes
  -i,--ignore-initial <skip>: Skip the first bytes of both inputs
  -l,--verbose: Output byte numbers and values of all differences
  -n,--bytes <n:number>: Compare at most N bytes
  -s,--quiet,--silent: Suppress all normal output
  <file1:file> [file2:file]

tee @linux,macos: Copy standard input to files and standard output
  -a,--append: Append to the files, do not overwrite
  -i,--ignore-interrupts: Ignore interrupt signals
  -p: Diagnose errors writing to non-pipes
  [file:file]...

od @linux,macos: Dump files in octal and other formats
  -A,--address-radix <radix:{d|o|x|n}>: Output format for file offsets
  -t,--format <type>: Select output format, e.g. x1 or c
  -j,--skip-bytes <n:number>: Skip N input bytes first
  -N,--read-bytes <n:number>: Limit dump to N input bytes
  -v,--output-duplicates: Do not use * to mark line suppression
  -a: Named characters
  -b: Octal bytes
  -c: Printable characters or backslash escapes
  -d: Unsigned decimal 2-byte units
  -o: Octal 2-byte units
  -x: Hexadecimal 2-byte units
  [file:file]...

hexdump @linux,macos: Display file contents in hexadecimal and other formats
  -C,--canonical: Canonical hex+ASCII display
  -n,--length <n:number>: Interpret only N bytes of input
  -s,--skip <offset>: Skip OFFSET bytes from the beginning
  -v,--no-squeezing: Display all input data
  -e,--format <format>: Use this format string
  -b,--one-byte-octal: One-byte octal display
  -c,--one-byte-char: One-byte character display
  -d,--two-bytes-decimal: Two-byte decimal display
  -o,--two-bytes-octal: Two-byte octal display
  -x,--two-bytes-hex: Two-byte hexadecimal display
  [file:file]...

xxd @linux,macos: Make a hex dump or reverse it
  -r: Reverse: convert a hex dump into binary
  -p: Output a plain continuous hex dump
  -i: Output in C include file style
  -b: Switch to bits (binary digits) dump
  -e: Switch to little-endian hex dump
  -u: Use uppercase hex letters
  -a: Toggle autoskip of null lines
  -l <len:number>: Stop after this many octets
  -s <seek>: Start at this byte offset
  -c <cols:number>: Format this many octets per line
  -g <bytes:number>: Group this many bytes together
  -o <offset>: Add OFFSET to the displayed file position
  [infile:file] [outfile:file]

strings @linux,macos: Print the printable strings in files
  -a,--all: Scan the entire file
  -n,--bytes <min-len:number>: Minimum string length (default 4)
  -t,--radix <radix:{o|d|x}>: Print the offset of each string
  -e,--encoding <enc:{s|S|b|l|B|L}>: Character size and endianness
  -f,--print-file-name: Print the file name before each string
  <file:file>...

split @linux,macos: Split a file into pieces
  -b,--bytes <size>: Put SIZE bytes per output file
  -l,--lines <n:number>: Put N lines per output file
  -n,--number <chunks>: Generate CHUNKS output files
  -C,--line-bytes <size>: Put at most SIZE bytes of lines per file
  -d: Use numeric suffixes starting at 0
  -x: Use hex suffixes starting at 0
  -a,--suffix-length <n:number>: Generate suffixes of length N
  --additional-suffix <suffix>: Append an additional suffix
  --filter <command:command>: Write to a shell command
  -e,--elide-empty-files: Do not generate empty output files
  -t,--separator <sep>: Use SEP instead of newline as separator
  --verbose: Print a diagnostic before each file is opened
  [file:file] [prefix]

csplit @linux,macos: Split a file into sections determined by context lines
  -f,--prefix <prefix>: Use PREFIX instead of xx
  -b,--suffix-format <format>: Use a sprintf format for suffixes
  -n,--digits <n:number>: Use N digits instead of 2
  -k,--keep-files: Do not remove output files on errors
  -s,--quiet,--silent: Do not print output file sizes
  -z,--elide-empty-files: Remove empty output files
  <file:file> <pattern>...

nl @linux,macos: Number lines of files
  -b,--body-numbering <style>: Body line numbering style, e.g. a or t
  -n,--number-format <format:{ln|rn|rz}>: Insert line numbers in this format
  -w,--number-width <n:number>: Use N columns for line numbers
  -s,--number-separator <string>: Add STRING after the line number
  -v,--starting-line-number <n:number>: First line number
  -i,--line-increment <n:number>: Line number increment
  [file:file]...

fold @linux,macos: Wrap each input line to fit in a width
  -w,--width <n:number>: Use N columns instead of 80
  -s,--spaces: Break at spaces
  -b,--bytes: Count bytes rather than columns
  [file:file]...

fmt @linux,macos: Simple optimal text formatter
  -w,--width <n:number>: Maximum line width (default 75)
  -g,--goal <n:number>: Goal width (default 93% of width)
  -u,--uniform-spacing: One space between words, two after sentences
  -s,--split-only: Split long lines, but do not refill
  -c,--crown-margin: Preserve the indentation of the first two lines
  -t,--tagged-paragraph: Indent the first line differently
  -p,--prefix <string>: Reformat only lines beginning with STRING
  [file:file]...

column @linux,macos: Format input into multiple columns
  -t,--table: Create a table from the input
  -s,--separator <chars>: Input delimiter characters for -t
  -o,--output-separator <string>: Output column separator for -t
  -c,--output-width <n:number>: Output width in characters
  -x,--fillrows: Fill rows before columns
  -N,--table-columns <names>: Comma-separated column names
  -R,--table-right <columns>: Right-align text in these columns
  -J,--json: Use JSON output format for the table
  -n,--table-name <name>: Table name for JSON output
  -d,--table-noheadings: Don't print the header
  -e,--table-header-repeat: Repeat the header on each page
  [file:file]...

rev @linux,macos: Reverse the characters of each line
  [file:file]...

expand @linux,macos: Convert tabs to spaces
  -i,--initial: Do not convert tabs after non-blanks
  -t,--tabs <n>: Set tabs N characters apart, or a list
  [file:file]...

unexpand @linux,macos: Convert spaces to tabs
  -a,--all: Convert all blanks, not just initial blanks
  --first-only: Convert only leading sequences of blanks
  -t,--tabs <n>: Set tabs N characters apart, or a list
  [file:file]...

numfmt @linux: Convert numbers to and from human-readable strings
  --from <unit:{none|si|iec|iec-i|auto}>: Auto-scale input numbers to UNITs
  --to <unit:{none|si|iec|iec-i}>: Auto-scale output numbers to UNITs
  --suffix <suffix>: Add a suffix to output numbers
  --padding <n:number>: Pad the output to N characters
  --field <fields>: Replace numbers in these input fields
  -d,--delimiter <char>: Use this field delimiter
  --header [n:number]: Print the first N header lines without conversion
  --round <method:{up|down|from-zero|towards-zero|nearest}>: Rounding method
  --format <format>: Use a printf-style floating-point format
  --invalid <mode:{abort|fail|warn|ignore}>: Failure mode for invalid numbers
  [number]...

dos2unix @linux,macos: Convert text files from DOS to Unix line endings
  &use core_dos2unix

unix2dos @linux,macos: Convert text files from Unix to DOS line endings
  &use core_dos2unix

iconv @linux,macos: Convert text from one character encoding to another
  -f,--from-code <encoding>: Encoding of the input
  -t,--to-code <encoding>: Encoding of the output
  -l,--list: List all known character encodings
  -c: Omit invalid characters from the output
  -o,--output <file:file>: Write output to a file
  -s,--silent: Suppress warnings
  [file:file]...

envsubst @linux,macos: Substitute environment variables in text
  -v,--variables: Output the variables occurring in SHELL-FORMAT
  [shell-format]

# ---------------------------------------------------------------- shell utilities
xargs !wrap @linux,macos: Build and execute commands from standard input
  -0,--null: Items are separated by NUL, not whitespace
  -a,--arg-file <file:file>: Read items from a file
  -d,--delimiter <delim>: Items are separated by this character
  -I <replace-str>: Replace occurrences of a string with each item
  -n,--max-args <n:number>: Use at most N arguments per command line
  -L,--max-lines <n:number>: Use at most N input lines per command line
  -P,--max-procs <n:number>: Run up to N processes at a time
  -s,--max-chars <n:number>: Limit the command line length
  -E <eof-str>: Set the end-of-file string
  -r,--no-run-if-empty: Don't run the command if input is empty
  -t,--verbose: Print commands before executing them
  -p,--interactive: Prompt before running each command
  -x,--exit: Exit if the size limit is exceeded
  -o,--open-tty: Reopen stdin as /dev/tty in the child
  [command:command] [args]...

env !wrap @linux,macos: Run a program in a modified environment
  -i,--ignore-environment: Start with an empty environment
  -u,--unset <name>: Remove a variable from the environment
  -C,--chdir <dir:dir>: Change the working directory first
  -S,--split-string <string>: Split a string into separate arguments
  -0,--null: End each output line with NUL
  -v,--debug: Print verbose information for each step
  [command:command] [args]...

printenv @linux,macos: Print all or part of the environment
  -0,--null: End each output line with NUL
  [variable]...

export @linux,macos: Set the export attribute for shell variables
  -n: Remove the export property from each name
  -p: Display all exported variables
  -f: Names refer to shell functions
  [name=value]...

history @linux,macos: Display or manipulate the command history
  -c: Clear the history list
  -d <offset:number>: Delete the history entry at OFFSET
  -a: Append new history lines to the history file
  -n: Read history lines not yet read from the file
  -r: Read the history file and append it to the list
  -w: Write the current history to the history file
  -p: Perform history expansion and display the result
  -s: Store the arguments as a single history entry
  [n:number]

fc @linux,macos: Edit and re-execute commands from the history
  -e <editor:command>: Use this editor
  -l: List commands instead of editing them
  -n: Omit line numbers when listing
  -r: Reverse the order of the commands
  -s: Re-execute a command without invoking an editor
  [first] [last]

which @linux,macos: Locate a command in PATH
  -a: Print all matching executables, not just the first
  <command:command>...

whereis @linux,macos: Locate the binary, source and man page for a command
  -b: Search only for binaries
  -m: Search only for manuals
  -s: Search only for sources
  -u: Search for unusual entries
  -B <dir:dir>: Limit where to search for binaries
  -M <dir:dir>: Limit where to search for manuals
  -S <dir:dir>: Limit where to search for sources
  -f: Terminate the directory list given with -B, -M or -S
  -l: Output the effective lookup paths
  <name:command>...

type @linux,macos: Describe how a name would be interpreted as a command
  -a: Display all locations containing the name
  -f: Suppress shell function lookup
  -P: Force a PATH search for each name
  -p: Print the file that would be executed
  -t: Print the kind of name, e.g. alias, builtin or file
  <name:command>...

command !wrap @linux,macos: Run a command, bypassing shell functions
  -p: Use a default PATH that finds the standard utilities
  -v: Print a description of the command
  -V: Print a more verbose description
  &use core_wrapped

builtin !wrap @linux,macos: Run a shell builtin, bypassing functions
  &use core_wrapped

hash @linux,macos: Remember or display program locations
  -r: Forget all remembered locations
  -d: Forget the remembered location of each name
  -l: Display output in a reusable format
  -p <path:file>: Use PATH as the full path of the command
  -t: Print the remembered location of each name
  [name:command]...

man @linux,macos: An interface to the system reference manuals
  -k,--apropos: Search the short descriptions for keywords
  -f,--whatis: Display a short description of a page
  -K,--global-apropos: Search for text in all manual pages
  -a,--all: Display all matching pages in turn
  -w,--where,--path: Print the location of the page
  -l,--local-file: Interpret the argument as a local file
  -S,-s,--sections <list>: Search only these sections, e.g. 1:8
  -P,--pager <pager:command>: Use this pager
  -L,--locale <locale>: Use this locale for the search
  <page:command>...

info @linux,macos: Read Info documents
  -k,--apropos <string>: Look up a string in all indices
  -o,--output <file:file>: Output selected nodes to a file
  -f,--file <manual>: Read this Info manual
  -n,--node <node>: Go to this node
  -a,--all: Use all matching manuals
  -w,--where: Print the physical location of the Info file
  [topic:command]...

apropos @linux,macos: Search the manual page names and descriptions
  -e,--exact: Match each keyword exactly
  -r,--regex: Interpret keywords as regular expressions
  -w,--wildcard: Keywords contain shell-style wildcards
  -a,--and: Match only when all keywords match
  -l,--long: Do not trim output to the terminal width
  -s,--sections <list>: Search only these manual sections
  <keyword>...

whatis @linux,macos: Display one-line manual page descriptions
  -r,--regex: Interpret names as regular expressions
  -w,--wildcard: Names contain shell-style wildcards
  -l,--long: Do not trim output to the terminal width
  -s,--sections <list>: Search only these manual sections
  <name:command>...

tldr: Display simplified, community-driven man pages
  -u,--update: Update the local page cache
  -l,--list: List all available pages
  -p,--platform <platform:{linux|osx|windows|android|sunos|common}>: Show pages for this platform
  <command:command>...

date @linux,macos: Print or set the system date and time
  -d,--date <string>: Display the time described by STRING
  -u,--utc,--universal: Use Coordinated Universal Time
  -I,--iso-8601 [fmt:{date|hours|minutes|seconds|ns}]: Output in ISO 8601 format
  --rfc-3339 <fmt:{date|seconds|ns}>: Output in RFC 3339 format
  -R,--rfc-email: Output in RFC 5322 format
  -r,--reference <file:file>: Display the last modification time of FILE
  -f,--file <file:file>: Like --date, once for each line of FILE
  -s,--set <string>: Set the time described by STRING
  [format]

cal @linux,macos: Display a calendar
  -1: Display only the current month
  -3: Display the previous, current and next month
  -y,--year: Display a calendar for the whole year
  -Y,--twelve: Display the next twelve months
  -m,--monday: Start the week on Monday
  -s,--sunday: Start the week on Sunday
  -j,--julian: Use day-of-year numbering
  -w,--week: Display week numbers
  [month] [year:number]

sleep @linux,macos: Delay for a specified amount of time
  <duration>...

echo @linux,macos: Display a line of text
  -n: Do not output the trailing newline
  -e: Enable interpretation of backslash escapes
  -E: Disable interpretation of backslash escapes
  [string]...

printf @linux,macos: Format and print data
  -v <var>: Assign the output to a shell variable
  <format> [args]...

read @linux,macos: Read a line from standard input into variables
  -r: Do not treat backslashes as escapes
  -p <prompt>: Display a prompt before reading
  -s: Do not echo input (silent mode)
  -t <timeout:number>: Time out after this many seconds
  -n <nchars:number>: Return after reading this many characters
  -a <array>: Assign words to an indexed array
  -d <delim>: Read until this character instead of newline
  -u <fd:number>: Read from this file descriptor
  -e: Use readline to obtain the line
  [name]...

yes @linux,macos: Output a string repeatedly until killed
  [string]

seq @linux,macos: Print a sequence of numbers
  -f,--format <format>: Use a printf-style floating-point format
  -s,--separator <string>: Separate numbers with STRING
  -w,--equal-width: Pad numbers with leading zeros to equal width
  [first:number] [increment:number] <last:number>

shuf @linux,macos: Generate random permutations
  -e,--echo: Treat each argument as an input line
  -i,--input-range <lo-hi>: Treat each number in a range as an input line
  -n,--head-count <n:number>: Output at most N lines
  -o,--output <file:file>: Write the result to a file
  -r,--repeat: Output lines can be repeated
  -z,--zero-terminated: Line delimiter is NUL, not newline
  --random-source <file:file>: Get random bytes from a file
  [file:file]

md5sum @linux,macos: Compute and check MD5 message digests
  &use core_sum

sha1sum @linux,macos: Compute and check SHA1 message digests
  &use core_sum

sha256sum @linux,macos: Compute and check SHA256 message digests
  &use core_sum

sha512sum @linux,macos: Compute and check SHA512 message digests
  &use core_sum

b2sum @linux,macos: Compute and check BLAKE2 message digests
  &use core_sum

cksum @linux,macos: Compute and verify file checksums
  -a,--algorithm <type:{sysv|bsd|crc|md5|sha1|sha224|sha256|sha384|sha512|blake2b|sm3}>: Select the digest type
  [file:file]...

base64 @linux,macos: Base64 encode or decode data
  -d,--decode: Decode data
  -i,--ignore-garbage: Ignore non-alphabet characters when decoding
  -w,--wrap <cols:number>: Wrap encoded lines after N characters
  [file:file]

bc @linux,macos: Arbitrary precision calculator language
  -l,--mathlib: Load the standard math library
  -q,--quiet: Do not print the welcome banner
  -s,--standard: Process exactly the POSIX bc language
  -w,--warn: Warn about extensions to POSIX bc
  -i,--interactive: Force interactive mode
  [file:file]...

expr @linux,macos: Evaluate expressions
  <expression>...

factor @linux,macos: Print the prime factors of numbers
  [number:number]...

pv @linux,macos: Monitor the progress of data through a pipe
  -p,--progress: Show a progress bar
  -t,--timer: Show the elapsed time
  -e,--eta: Show the estimated time remaining
  -r,--rate: Show the rate of data transfer
  -a,--average-rate: Show the average rate of data transfer
  -b,--bytes: Show the total bytes transferred
  -n,--numeric: Output percentages, one per line
  -q,--quiet: No output
  -s,--size <size>: Assume the total data size is SIZE
  -L,--rate-limit <rate>: Limit the transfer rate, e.g. 1M
  -l,--line-mode: Count lines instead of bytes
  -c,--cursor: Use cursor positioning escape sequences
  -N,--name <name>: Prefix the output with a name
  -W,--wait: Wait until the first byte before showing progress
  -i,--interval <seconds:number>: Seconds between updates
  [file:file]...

watch !wrap @linux,macos: Execute a program periodically, showing output
  -n,--interval <seconds:number>: Seconds between updates
  -d,--differences: Highlight changes between updates
  -t,--no-title: Turn off the header
  -g,--chgexit: Exit when the output changes
  -e,--errexit: Freeze on command error and exit after a key
  -b,--beep: Beep if the command has a non-zero exit
  -c,--color: Interpret ANSI color sequences
  -x,--exec: Pass the command to exec instead of sh -c
  -p,--precise: Attempt to run the command at precise intervals
  &use core_wrapped

time !wrap @linux,macos: Run a command and report the time it took
  -p,--portability: Use the POSIX output format
  -v,--verbose: Print detailed resource usage (GNU time)
  -f,--format <format>: Use this output format (GNU time)
  -o,--output <file:file>: Write the statistics to a file
  -a,--append: Append to the output file with -o
  &use core_wrapped

nohup !wrap @linux,macos: Run a command immune to hangups
  &use core_wrapped

nice !wrap @linux,macos: Run a program with modified scheduling priority
  -n,--adjustment <n:number>: Add N to the niceness (default 10)
  &use core_wrapped

exec !wrap @linux,macos: Replace the shell with a command
  -c: Execute the command with an empty environment
  -l: Place a dash at the start of argv[0]
  -a <name>: Pass NAME as the zeroth argument
  [command:command] [args]...

eval !wrap @linux,macos: Run arguments as a shell command
  [args]...

timeout !wrap @linux,macos: Run a command with a time limit
  -s,--signal <signal:signal>: Signal to send on timeout
  -k,--kill-after <duration>: Send KILL if still running after this
  --preserve-status: Exit with the same status as the command
  --foreground: Allow the command to read from the TTY
  -v,--verbose: Diagnose the signal sent on timeout
  <duration> <command:command> [args]...

stdbuf !wrap @linux,macos: Run a command with modified stream buffering
  -i,--input <mode>: Adjust standard input buffering
  -o,--output <mode>: Adjust standard output buffering, e.g. L or 0
  -e,--error <mode>: Adjust standard error buffering
  &use core_wrapped

flock @linux: Manage locks from shell scripts
  -s,--shared: Obtain a shared lock
  -x,-e,--exclusive: Obtain an exclusive lock (default)
  -u,--unlock: Remove a lock
  -n,--nb,--nonblock: Fail rather than wait
  -w,--timeout <seconds:number>: Fail if the lock is not acquired in time
  -o,--close: Close the lock file descriptor before running
  -E,--conflict-exit-code <n:number>: Exit code when the lock is held
  -c,--command <command>: Run a single command string via the shell
  -F,--no-fork: Execute the command without forking
  --verbose: Report how long it took to acquire the lock
  <lockfile:file> [command:command] [args]...

parallel @linux,macos: Build and run shell commands in parallel
  -j,--jobs <n>: Run N jobs in parallel, e.g. 4 or 200%
  -k,--keep-order: Keep the output in the order of the input
  --dry-run: Print the jobs without running them
  -a,--arg-file <file:file>: Read arguments from a file
  -0,--null: Arguments are separated by NUL
  -q,--quote: Quote the command
  -X: Insert as many arguments as the line length allows
  -n,--max-args <n:number>: Use at most N arguments per command line
  -I <replace-str>: Use this string instead of {}
  --colsep <regex>: Column separator for input
  --pipe: Spread standard input to jobs
  --line-buffer: Buffer output by line
  --tag: Prefix each output line with its argument
  --progress: Show progress of computations
  --bar: Show progress as a progress bar
  --eta: Show the estimated time remaining
  --halt <when>: When to stop, e.g. soon,fail=1
  --joblog <file:file>: Log executed jobs to a file
  --results <dir:dir>: Save output into files in this directory
  --retries <n:number>: Retry failing jobs N times
  --timeout <duration>: Kill jobs that run longer than this
  --delay <seconds:number>: Delay between starting jobs
  -S,--sshlogin <host:host>: Distribute jobs to remote computers
  -v: Print each job before running it
  [command:command] [args]...

entr !wrap @linux,macos: Run a command when files change
  -a: Respond to all events that occur while running
  -c: Clear the screen before running the command
  -d: Track directories and exit when a file is added
  -n: Run in non-interactive mode
  -p: Postpone the first execution until a file changes
  -r: Reload a persistent child process on change
  -s: Evaluate the first argument using the shell
  -z: Exit after the command exits
  &use core_wrapped

script @linux,macos: Make a typescript of a terminal session
  -a,--append: Append to the output file
  -c,--command <command>: Run this command rather than a shell
  -e,--return: Return the exit code of the child process
  -f,--flush: Flush output after each write
  -q,--quiet: Be quiet; no start and done messages
  [file:file]

tput @linux,macos: Query terminfo capabilities and control the terminal
  -T <type>: Use this terminal type
  -S: Read capabilities from standard input
  -x: Do not clear the scrollback with clear
  <capname:{clear|cols|lines|colors|bold|sgr0|setaf|setab|smcup|rmcup|civis|cnorm|cup|reset|init|longname}> [params]...

stty @linux,macos: Change and print terminal line settings
  -a,--all: Print all current settings
  -g,--save: Print settings in a form stty can read back
  -F,--file <device:file>: Use this device instead of stdin
  [setting:{sane|raw|-raw|echo|-echo|size|rows|cols|ixon|-ixon}]...

tty @linux,macos: Print the file name of the terminal on standard input
  -s,--silent,--quiet: Print nothing; only return an exit status

dircolors @linux: Output commands to set the LS_COLORS variable
  -b,--sh,--bourne-shell: Output Bourne shell code
  -c,--csh,--c-shell: Output C shell code
  -p,--print-database: Output the default configuration
  [file:file]

# ---------------------------------------------------------------- archives
tar: Create, list or extract tar archives
  -c,--create: Create a new archive
  -x,--extract,--get: Extract files from an archive
  -t,--list: List the contents of an archive
  -r,--append: Append files to the end of an archive
  -u,--update: Append files newer than the archive copy
  -A,--catenate,--concatenate: Append tar files to an archive
  -d,--diff,--compare: Find differences between archive and file system
  --delete: Delete members from the archive
  -f,--file <archive:file>: Use this archive file or device
  -v,--verbose: Verbosely list files processed
  -z,--gzip: Filter the archive through gzip
  -j,--bzip2: Filter the archive through bzip2
  -J,--xz: Filter the archive through xz
  --zstd: Filter the archive through zstd
  -Z,--compress: Filter the archive through compress
  -a,--auto-compress: Choose compression from the archive suffix
  -I,--use-compress-program <prog:command>: Filter through this program
  -C,--directory <dir:dir>: Change to this directory first
  -p,--preserve-permissions: Extract file permission information
  --same-owner: Extract files with the archived ownership
  --no-same-owner: Extract files as yourself
  --numeric-owner: Use numbers for user and group names
  --owner <name:user>: Force NAME as owner for added files
  --group <name:group>: Force NAME as group for added files
  --mode <changes>: Force symbolic mode changes for added files
  --exclude <pattern>: Exclude files matching a pattern
  -X,--exclude-from <file:file>: Exclude patterns listed in a file
  -T,--files-from <file:file>: Get names to extract or create from a file
  --strip-components <n:number>: Strip N leading path components
  --transform <expression>: Rename files with a sed expression
  --wildcards: Use wildcards in member names
  -k,--keep-old-files: Don't replace existing files when extracting
  --overwrite: Overwrite existing files when extracting
  -O,--to-stdout: Extract files to standard output
  -h,--dereference: Follow symlinks; archive their targets
  -P,--absolute-names: Don't strip leading slashes from file names
  -W,--verify: Verify the archive after writing it
  -g,--listed-incremental <file:file>: Handle new GNU-format incremental backups
  -m,--touch: Don't extract file modification times
  -S,--sparse: Handle sparse files efficiently
  --remove-files: Remove files after adding them to the archive
  --one-file-system: Stay in the local file system
  --totals: Print total bytes after processing
  -w,--interactive: Ask for confirmation for every action
  [file:path]...

zip @linux,macos: Package and compress files into a zip archive
  -r,--recurse-paths: Travel the directory structure recursively
  -q,--quiet: Quiet operation
  -v,--verbose: Verbose operation
  -0: Store only, without compression
  -9: Compress better
  -e,--encrypt: Encrypt the contents with a password
  -P,--password <password>: Use this password to encrypt (insecure)
  -u,--update: Replace entries only if newer
  -f,--freshen: Replace existing entries only if newer
  -d,--delete: Delete entries from the archive
  -m,--move: Move files into the archive (delete originals)
  -j,--junk-paths: Store only file names, not directories
  -x,--exclude <pattern>: Exclude files matching a pattern
  -i,--include <pattern>: Include only files matching a pattern
  -y,--symlinks: Store symbolic links as links
  -T,--test: Test the integrity of the new archive
  -s,--split-size <size>: Create a split archive of this size
  -z,--archive-comment: Prompt for a multi-line archive comment
  -@,--names-stdin: Read names to add from standard input
  <zipfile:file> [file:path]...

unzip @linux,macos: List, test and extract files from a zip archive
  -l: List archive files
  -v: List archive files verbosely
  -t: Test archive files
  -d <exdir:dir>: Extract files into this directory
  -o: Overwrite existing files without prompting
  -n: Never overwrite existing files
  -q: Perform operations quietly
  -j: Junk paths; extract all files into one directory
  -x <file>: Exclude these archive members
  -p: Extract files to standard output
  -P <password>: Use this password to decrypt (insecure)
  -u: Update existing files and create new ones
  -f: Freshen existing files only
  -a: Auto-convert text files
  -C: Match file names case-insensitively
  -L: Convert names to lowercase
  -Z: Use zipinfo mode
  <zipfile:file> [file]...

gzip @linux,macos: Compress or expand files with gzip
  -d,--decompress: Decompress
  -c,--stdout: Write to standard output, keep the original
  -k,--keep: Keep input files
  -f,--force: Force overwrite and compress links
  -r,--recursive: Operate recursively on directories
  -l,--list: List compressed file contents
  -t,--test: Test the compressed file integrity
  -v,--verbose: Verbose mode
  -q,--quiet: Suppress all warnings
  -n,--no-name: Don't save or restore the name and timestamp
  -N,--name: Save or restore the name and timestamp
  -1,--fast: Compress faster
  -9,--best: Compress better
  -S,--suffix <suffix>: Use this suffix instead of .gz
  --rsyncable: Make an rsync-friendly archive
  [file:file]...

gunzip @linux,macos: Decompress gzip files
  -c,--stdout: Write to standard output, keep the original
  -k,--keep: Keep input files
  -f,--force: Force overwrite of output files
  -r,--recursive: Operate recursively on directories
  -l,--list: List compressed file contents
  -t,--test: Test the compressed file integrity
  -v,--verbose: Verbose mode
  -q,--quiet: Suppress all warnings
  [file:file]...

zcat @linux,macos: Print the contents of gzip files
  -f,--force: Pass through files that are not compressed
  [file:file]...

bzip2 @linux,macos: Compress or expand files with bzip2
  -d,--decompress: Force decompression
  -z,--compress: Force compression
  -k,--keep: Keep input files
  -f,--force: Overwrite existing output files
  -t,--test: Check the integrity of compressed files
  -c,--stdout: Write to standard output
  -q,--quiet: Suppress non-essential warnings
  -v,--verbose: Verbose mode
  -s,--small: Reduce memory usage
  -1,--fast: Use the smallest block size
  -9,--best: Use the largest block size
  [file:file]...

xz @linux,macos: Compress or decompress .xz and .lzma files
  -z,--compress: Compress
  -d,--decompress,--uncompress: Decompress
  -t,--test: Test the integrity of compressed files
  -l,--list: Print information about .xz files
  -k,--keep: Keep input files
  -f,--force: Force overwrite and compress links
  -c,--stdout,--to-stdout: Write to standard output
  -0: Use the fastest compression preset
  -9: Use the best compression preset
  -e,--extreme: Use a slower variant of the preset
  -T,--threads <n:number>: Use N worker threads (0 = all cores)
  -F,--format <format:{auto|xz|lzma|raw}>: File format to use
  -v,--verbose: Be verbose
  -q,--quiet: Suppress warnings
  [file:file]...

zstd @linux,macos: Compress or decompress .zst files
  -z,--compress: Compress (default)
  -d,--decompress: Decompress
  -c,--stdout: Write to standard output
  -o <file:file>: Write output to a single file
  -k,--keep: Keep input files (default)
  --rm: Remove source files after success
  -f,--force: Overwrite output without prompting
  -l,--list: Print information about .zst files
  -t,--test: Test the integrity of compressed files
  -r: Operate recursively on directories
  -1: Use the fastest standard compression level
  -19: Use the highest standard compression level
  --ultra: Unlock compression levels up to 22
  -T0: Use as many threads as there are cores
  -q,--quiet: Suppress warnings
  -v,--verbose: Be verbose
  [file:file]...

7z,7za,7zz: 7-Zip file archiver with a high compression ratio
  a: Add files to an archive
    -r: Recurse subdirectories
    -y: Assume yes on all queries
    <archive:file> [file:path]...
  x: Extract files with full paths
    -y: Assume yes on all queries
    <archive:file> [file]...
  e: Extract files without directory structure
    -y: Assume yes on all queries
    <archive:file> [file]...
  l: List the contents of an archive
    <archive:file>
  t: Test the integrity of an archive
    <archive:file>
  d: Delete files from an archive
    <archive:file> <file>...
  u: Update files in an archive
    <archive:file> [file:path]...
  rn: Rename files in an archive
    <archive:file> <old> <new>
  h: Calculate hash values for files
    [file:file]...
  b: Benchmark

# ---------------------------------------------------------------- terminal multiplexers
tmux @linux,macos: Terminal multiplexer
  -2: Force 256 colours
  -C: Start in control mode
  -c <shell-command>: Execute a command using the default shell
  -f <file:file>: Use an alternative configuration file
  -L <socket-name>: Use a socket with this name
  -S <socket-path:file>: Use this full path for the socket
  -u: Force UTF-8 mode
  -v: Request verbose logging
  -V: Print the version
  new-session,new: Create a new session
    -s <session-name>: Name of the new session
    -n <window-name>: Name of the initial window
    -d: Do not attach the new session
    -A: Attach to the session if it already exists
    -D: With -A, detach other clients
    -c <start-directory:dir>: Working directory of the session
    -t <group-name>: Add the session to a session group
    -x <width:number>: Width of the session when detached
    -y <height:number>: Height of the session when detached
    -e <environment>: Set an environment variable, e.g. VAR=value
    [shell-command:command]
  attach-session,attach,a: Attach to an existing session
    -t <target-session>: Session to attach to
    -d: Detach other clients attached to the session
    -r: Attach in read-only mode
    -c <working-directory:dir>: Set the session working directory
  detach-client,detach: Detach the current client
    -s <target-session>: Detach all clients attached to a session
    -t <target-client>: Client to detach
    -a: Detach all clients except the target
  list-sessions,ls: List all sessions
    -F <format>: Output format
    -f <filter>: Show only sessions matching a filter
  kill-session: Destroy a session
    -t <target-session>: Session to destroy
    -a: Kill all sessions except the target
  kill-server: Kill the server and all sessions
  has-session,has: Check whether a session exists
    -t <target-session>: Session to check
  rename-session,rename: Rename a session
    -t <target-session>: Session to rename
    <new-name>
  switch-client,switchc: Switch the client to another session
    -t <target-session>: Session to switch to
    -l: Switch to the last session
    -n: Switch to the next session
    -p: Switch to the previous session
  new-window,neww: Create a new window
    -n <window-name>: Name of the new window
    -t <target-window>: Index for the new window
    -c <start-directory:dir>: Working directory of the window
    -d: Do not make the new window current
    [shell-command:command]
  kill-window,killw: Destroy a window
    -t <target-window>: Window to destroy
    -a: Kill all windows except the target
  rename-window,renamew: Rename a window
    -t <target-window>: Window to rename
    <new-name>
  select-window,selectw: Select a window
    -t <target-window>: Window to select
    -l: Select the last window
    -n: Select the next window
    -p: Select the previous window
  list-windows,lsw: List windows
    -a: List all windows on the server
    -t <target-session>: Session whose windows to list
  move-window,movew: Move a window to another index
    -s <src-window>: Window to move
    -t <dst-window>: Destination index
    -r: Renumber all windows in the session
  last-window,last: Select the previously selected window
  next-window,next: Move to the next window
  previous-window,prev: Move to the previous window
  split-window,splitw: Split a pane into two
    -h: Split horizontally (side by side)
    -v: Split vertically (top and bottom)
    -t <target-pane>: Pane to split
    -c <start-directory:dir>: Working directory of the new pane
    -l <size>: Size of the new pane, in lines or a percentage
    -b: Create the new pane left of or above the target
    -f: Create a full-height or full-width pane
    -d: Do not make the new pane active
    [shell-command:command]
  kill-pane,killp: Destroy a pane
    -t <target-pane>: Pane to destroy
    -a: Kill all panes except the target
  select-pane,selectp: Make a pane the active pane
    -t <target-pane>: Pane to select
    -L: Select the pane to the left
    -R: Select the pane to the right
    -U: Select the pane above
    -D: Select the pane below
    -l: Select the last pane
  list-panes,lsp: List panes
    -a: List all panes on the server
    -s: List all panes in the session
    -t <target>: Window or session whose panes to list
  resize-pane,resizep: Resize a pane
    -t <target-pane>: Pane to resize
    -U: Resize upward
    -D: Resize downward
    -L: Resize to the left
    -R: Resize to the right
    -x <width>: Set the absolute width
    -y <height>: Set the absolute height
    -Z: Toggle zoom of the pane
    [adjustment:number]
  swap-pane,swapp: Swap two panes
    -s <src-pane>: Source pane
    -t <dst-pane>: Destination pane
    -U: Swap with the previous pane
    -D: Swap with the next pane
    -d: Do not change the active pane
  join-pane,joinp: Move a pane into another window
    -s <src-pane>: Pane to move
    -t <dst-pane>: Pane to join next to
    -h: Join side by side
    -v: Join top and bottom
  break-pane,breakp: Break a pane out into its own window
    -s <src-pane>: Pane to break out
    -d: Do not make the new window current
  respawn-pane,respawnp: Restart the command in a pane
    -k: Kill the existing command first
    -t <target-pane>: Pane to respawn
    [shell-command:command]
  capture-pane,capturep: Capture the contents of a pane
    -p: Print to standard output
    -t <target-pane>: Pane to capture
    -S <start-line>: First line to capture, negative for history
    -E <end-line>: Last line to capture
    -J: Join wrapped lines
    -e: Include escape sequences for text attributes
  pipe-pane,pipep: Pipe pane output to a shell command
    -o: Only open a pipe if none is open
    -t <target-pane>: Pane to pipe
    [shell-command:command]
  send-keys,send: Send keys to a pane
    -t <target-pane>: Pane to send keys to
    -l: Send keys literally, without key name lookup
    -R: Reset the terminal state
    -X: Send a command into copy mode
    <key>...
  display-message,display: Display a message or print a format
    -p: Print the message to standard output
    -t <target-pane>: Pane to use for format expansion
    [message]
  display-panes,displayp: Display an indicator on each pane
  copy-mode: Enter copy mode
    -t <target-pane>: Pane to use
    -u: Scroll up one page
  choose-tree: Choose a session, window or pane from a tree
    -s: Start with sessions collapsed
    -w: Start with windows collapsed
  set-option,set: Set a session, window or server option
    -g: Set a global option
    -s: Set a server option
    -w: Set a window option
    -p: Set a pane option
    -u: Unset the option
    -a: Append to the existing value
    -q: Suppress errors about unknown options
    -o: Don't set the option if it is already set
    -t <target>: Target session, window or pane
    <option> [value]
  show-options,show: Show options
    -g: Show global options
    -s: Show server options
    -w: Show window options
    -p: Show pane options
    -v: Show only the option value
    -t <target>: Target session, window or pane
    [option]
  set-environment,setenv: Set an environment variable
    -g: Set in the global environment
    -u: Unset the variable
    -t <target-session>: Target session
    <name> [value]
  show-environment,showenv: Show environment variables
    -g: Show the global environment
    -t <target-session>: Target session
  bind-key,bind: Bind a key to a command
    -n: Bind without the prefix key
    -r: Allow the key to repeat
    -T <key-table>: Key table to bind in
    <key> <command>...
  unbind-key,unbind: Remove a key binding
    -n: Unbind a key bound without the prefix
    -a: Remove all key bindings
    -T <key-table>: Key table to unbind from
    [key]
  list-keys,lsk: List key bindings
    -T <key-table>: List only this key table
  source-file,source: Execute commands from a file
    -q: Don't report errors for missing files
    <path:file>...
  run-shell,run: Run a shell command in the background
    -b: Run the command in the background
    -t <target-pane>: Pane for format expansion and output
    <shell-command:command>
  list-clients,lsc: List attached clients
  list-commands,lscm: List all tmux commands
  start-server,start: Start the tmux server without a session

screen @linux,macos: Terminal multiplexer with VT100/ANSI emulation
  -S <sessionname>: Name the new session
  -r: Reattach to a detached session
  -R: Reattach a session or create a new one
  -RR: Reattach the first session or create a new one
  -d: Detach a running session
  -D: Detach and log out the remote session
  -x: Attach to a session that is already attached
  -ls,-list: List running sessions
  -wipe: Remove dead sessions from the list
  -dm: Start a session in detached mode
  -m: Ignore $STY and create a new session
  -L: Turn on output logging
  -Logfile <file:file>: Write the log to this file
  -c <file:file>: Use this configuration file
  -X <command>: Send a command to a running session
  -p <window>: Preselect a window
  -t <title>: Set the title of the default window
  -h <lines:number>: Set the scrollback buffer size
  -T <term>: Set TERM inside the session
  -e <xy>: Set the command character and its literal
  -U: Run in UTF-8 mode
  -a: Include all capabilities in the termcap
  -A: Adapt window sizes to the current terminal
  -q: Suppress error messages
  -v: Print the version
  [command:command] [args]...

# ---------------------------------------------------------------- editors
vim,vi: Vi IMproved, a programmer's text editor
  -R: Read-only mode
  -M: Disallow modifications
  -m: Disallow writing files
  -d: Start in diff mode
  -b: Binary mode
  -n: Don't use a swap file
  -r: Recover from a swap file
  -o: Open one window per file, stacked
  -O: Open one window per file, side by side
  -p: Open one tab page per file
  -e: Start in Ex mode
  -E: Start in improved Ex mode
  -y: Start in easy mode
  -Z: Restricted mode
  -x: Use encryption when writing files
  -X: Don't connect to the X server
  -N: No-compatible mode
  -V: Verbose mode
  -u <vimrc:file>: Use this vimrc file
  -i <viminfo:file>: Use this viminfo file
  -c <command>: Execute an Ex command after loading the first file
  --cmd <command>: Execute an Ex command before loading any vimrc
  -S <session:file>: Source this file after loading the first file
  -t <tag>: Edit the file containing this tag
  -T <terminal>: Set the terminal type
  --clean: Start without user configuration or plugins
  --noplugin: Skip loading plugins
  -h,--help: Show help
  --version: Print version information
  [file:file]...

nvim: Neovim, a hyperextensible Vim-based text editor
  -R: Read-only mode
  -M: Disallow modifications
  -m: Disallow writing files
  -d: Start in diff mode
  -b: Binary mode
  -n: Don't use a swap file
  -r: Recover from a swap file
  -o: Open one window per file, stacked
  -O: Open one window per file, side by side
  -p: Open one tab page per file
  -e: Start in Ex mode
  -E: Start in improved Ex mode
  -V: Verbose mode
  -u <config:file>: Use this config file
  -i <shada:file>: Use this ShaDa file
  -c <command>: Execute a command after loading the first file
  --cmd <command>: Execute a command before loading any config
  -S <session:file>: Source this file after loading the first file
  -l <script:file>: Execute a Lua script and exit
  --clean: Start without user configuration or plugins
  --noplugin: Skip loading plugins
  --headless: Start without a UI
  --embed: Use stdin and stdout as an RPC channel
  --listen <address>: Serve RPC API at this address
  --server <address>: Connect to this server for --remote
  --remote: Open files in a remote Neovim server
  --startuptime <file:file>: Write startup timing to a file
  -h,--help: Show help
  -v,--version: Print version information
  [file:file]...

nano: Small and friendly text editor
  -B,--backup: Back up the previous version of the file
  -E,--tabstospaces: Convert typed tabs to spaces
  -T,--tabsize <n:number>: Set the tab width
  -l,--linenumbers: Show line numbers in front of the text
  -m,--mouse: Enable mouse support
  -i,--autoindent: Indent new lines like the previous line
  -v,--view: View mode (read-only)
  -w,--nowrap: Don't hard-wrap long lines
  -$,--softwrap: Display long lines over multiple rows
  -Y,--syntax <name>: Use this syntax definition for coloring
  -c,--constantshow: Constantly show the cursor position
  -k,--cutfromcursor: Cut from the cursor to the end of line
  -x,--nohelp: Don't show the help lines at the bottom
  -R,--restricted: Restricted mode
  -I,--ignorercfiles: Don't read nanorc files
  -u,--unix: Save files in Unix format by default
  -L,--nonewlines: Don't add a newline at the end of the file
  -N,--noconvert: Don't convert DOS or Mac line endings
  -A,--smarthome: Make Home jump to the first non-blank
  -g,--showcursor: Show the cursor in the file browser and help
  -a,--atblanks: Soft-wrap at whitespace
  [file:file]...

emacs: Extensible, customizable text editor
  -nw,--no-window-system: Run in the terminal, without a GUI
  -q,--no-init-file: Do not load an init file
  -Q,--quick: Start with minimal customizations
  --daemon: Start a server in the background
  --batch: Run in batch (noninteractive) mode
  -l,--load <file:file>: Load Lisp code from a file
  -f,--funcall <function>: Call a Lisp function with no arguments
  --eval <expression>: Evaluate a Lisp expression
  -u,--user <user:user>: Load this user's init file
  --debug-init: Enable the debugger while loading init files
  --init-directory <dir:dir>: Use this directory for init files
  -fs,--fullscreen: Start in full-screen mode
  -mm,--maximized: Start maximized
  [file:file]...

micro: Modern and intuitive terminal-based text editor
  -version: Show the version number and exit
  -config-dir <dir:dir>: Use this configuration directory
  -options: Show all option help
  -debug: Enable debug mode
  -clean: Clean the configuration directory
  -plugin <command>: Run a plugin manager command, e.g. install
  [file:file]...

bat,batcat: A cat clone with syntax highlighting and Git integration
  -l,--language <language>: Set the language for syntax highlighting
  -A,--show-all: Show non-printable characters
  -p,--plain: Show plain output without decorations
  -n,--number: Show line numbers only
  -r,--line-range <range>: Print only a range of lines, e.g. 30:40
  -H,--highlight-line <line>: Highlight a line or range
  -d,--diff: Show only lines changed relative to Git
  --style <style>: Components to display, e.g. numbers,changes
  --theme <theme>: Set the color theme
  --list-themes: List available color themes
  -L,--list-languages: List supported languages
  --paging <when:{auto|never|always}>: When to use the pager
  -P: Disable paging
  --color <when:{auto|never|always}>: When to use colors
  -f,--force-colorization: Always use colors and decorations
  --wrap <mode:{auto|never|character}>: Text wrapping mode
  -m,--map-syntax <mapping>: Map a glob to a syntax name
  [file:file]...

eza,exa: A modern replacement for ls
  -l,--long: Display extended file metadata as a table
  -a,--all: Show hidden and dot files
  -1,--oneline: Display one entry per line
  -T,--tree: Recurse into directories as a tree
  -L,--level <depth:number>: Limit the depth of recursion
  -R,--recurse: Recurse into directories
  -G,--grid: Display entries as a grid (default)
  -x,--across: Sort the grid across, not downwards
  -F,--classify: Display type indicators by file names
  -r,--reverse: Reverse the sort order
  -s,--sort <field:{name|size|extension|modified|accessed|created|type|inode|none}>: Sort by this field
  -D,--only-dirs: List only directories
  --group-directories-first: List directories before other files
  -h,--header: Add a header row to each column
  -g,--group: List each file's group
  -H,--links: List each file's number of hard links
  -i,--inode: List each file's inode number
  -m,--modified: Use the modified timestamp field
  -b,--binary: List sizes with binary prefixes
  -B,--bytes: List file sizes in bytes
  --git: List each file's Git status
  --git-ignore: Ignore files mentioned in .gitignore
  -I,--ignore-glob <glob>: Ignore files matching glob patterns
  --icons: Display icons
  --no-permissions: Suppress the permissions field
  --no-user: Suppress the user field
  --no-time: Suppress the time field
  --color <when:{always|auto|never}>: When to use terminal colors
  [path:path]...

# ---------------------------------------------------------------- shell builtins
cd @linux,macos: Change the shell working directory
  -L: Follow symbolic links (default)
  -P: Use the physical directory structure
  -e: With -P, exit non-zero if the directory can't be found
  [dir:dir]

pushd @linux,macos: Add a directory to the stack and change to it
  -n: Don't change directory; only manipulate the stack
  [dir:dir]

popd @linux,macos: Remove a directory from the stack and change to it
  -n: Don't change directory; only manipulate the stack
  [entry]

dirs @linux,macos: Display the directory stack
  -c: Clear the directory stack
  -l: Don't abbreviate the home directory with ~
  -p: Print one entry per line
  -v: Print one entry per line with its index

pwd @linux,macos: Print the name of the current working directory
  -L: Print the logical path, with symlinks
  -P: Print the physical path, without symlinks

alias @linux,macos: Define or display aliases
  -p: Print all defined aliases in a reusable format
  [name=value]...

unalias @linux,macos: Remove alias definitions
  -a: Remove all alias definitions
  <name>...

source,. @linux,macos: Execute commands from a file in the current shell
  <file:file> [args]...

set @linux,macos: Set or unset shell options and positional parameters
  -e: Exit immediately if a command fails
  +e: Don't exit when a command fails
  -u: Treat unset variables as an error
  -x: Print commands as they are executed
  +x: Stop printing commands
  -v: Print shell input lines as they are read
  -n: Read commands but don't execute them
  -f: Disable filename globbing
  -C: Don't overwrite files with > redirection
  -a: Export all variables that are set
  -m: Enable job control
  -o <option:{errexit|nounset|pipefail|xtrace|verbose|noclobber|noglob|allexport|monitor|vi|emacs|posix}>: Enable a named option
  +o <option:{errexit|nounset|pipefail|xtrace|verbose|noclobber|noglob|allexport|monitor|vi|emacs|posix}>: Disable a named option
  [args]...

shopt @linux,macos: Set and unset bash shell options
  -s: Enable each option
  -u: Disable each option
  -q: Suppress output; status shows whether set
  -p: Print options in a reusable format
  -o: Restrict to options defined for set -o
  [optname:{autocd|cdspell|checkwinsize|dotglob|extglob|globstar|histappend|nocaseglob|nullglob|failglob|expand_aliases|lastpipe}]...

unset @linux,macos: Unset values and attributes of shell variables and functions
  -f: Treat each name as a shell function
  -v: Treat each name as a shell variable
  -n: Treat each name as a name reference
  <name>...

declare,typeset @linux,macos: Set variable values and attributes
  -a: Make indexed array variables
  -A: Make associative array variables
  -i: Give variables the integer attribute
  -r: Make variables read-only
  -x: Export variables
  -l: Convert values to lowercase on assignment
  -u: Convert values to uppercase on assignment
  -n: Make a name reference to another variable
  -g: Create global variables inside a function
  -f: Restrict to function names and definitions
  -F: Restrict to function names only
  -p: Display attributes and values of each name
  [name=value]...

local @linux,macos: Define local variables in a function
  [name=value]...

readonly @linux,macos: Mark shell variables as unchangeable
  -a: Refer to indexed array variables
  -A: Refer to associative array variables
  -f: Refer to shell functions
  -p: List all read-only names
  [name=value]...

let @linux,macos: Evaluate arithmetic expressions
  <expression>...

jobs @linux,macos: Display the status of jobs
  -l: List process IDs as well
  -p: List only process IDs
  -r: List only running jobs
  -s: List only stopped jobs
  -n: List only jobs that changed status
  [job]...

fg @linux,macos: Move a job to the foreground
  [job]

bg @linux,macos: Move jobs to the background
  [job]...

disown @linux,macos: Remove jobs from the current shell
  -a: Remove all jobs
  -h: Keep jobs but don't send them SIGHUP
  -r: Remove only running jobs
  [job]...

wait @linux,macos: Wait for jobs to complete
  -n: Wait for the next job to complete
  -f: Wait for each ID to terminate
  -p <var>: Store the ID of the finished job in VAR
  [id]...

trap @linux,macos: Run commands when the shell receives signals
  -l: List signal names and numbers
  -p: Display the trap commands for each signal
  [action] [signal:signal]...

ulimit @linux,macos: Modify shell resource limits
  -a: Report all current limits
  -H: Use the hard limit
  -S: Use the soft limit
  -c: Maximum size of core files
  -f: Maximum size of files written
  -n: Maximum number of open file descriptors
  -s: Maximum stack size
  -t: Maximum CPU time in seconds
  -u: Maximum number of user processes
  -v: Maximum virtual memory size
  -l: Maximum size that may be locked into memory
  [limit]

umask @linux,macos: Display or set the file mode creation mask
  -S: Use symbolic output
  -p: Print the mask in a reusable form
  [mode]

test,[ @linux,macos: Evaluate a conditional expression
  -e <file:path>: True if the file exists
  -f <file:path>: True if the file is a regular file
  -d <file:path>: True if the file is a directory
  -L <file:path>: True if the file is a symbolic link
  -r <file:path>: True if the file is readable
  -w <file:path>: True if the file is writable
  -x <file:path>: True if the file is executable
  -s <file:path>: True if the file is not empty
  -z <string>: True if the string is empty
  -n <string>: True if the string is not empty
  [expression]...

true @linux,macos: Do nothing, successfully

false @linux,macos: Do nothing, unsuccessfully

clear @linux,macos: Clear the terminal screen
  -x: Do not clear the scrollback buffer
  -T <type>: Use this terminal type

reset @linux,macos: Reinitialize the terminal

exit @linux,macos: Exit the shell
  [status:number]

logout @linux,macos: Exit a login shell
  [status:number]

# ---------------------------------------------------------------- shells
bash @linux,macos: GNU Bourne-Again SHell
  -c <command>: Read commands from this string
  -i: Run an interactive shell
  -l,--login: Act as a login shell
  -s: Read commands from standard input
  -x: Print commands as they are executed
  -e: Exit immediately if a command fails
  -n: Read commands but don't execute them
  -v: Print shell input lines as they are read
  -r,--restricted: Run a restricted shell
  --norc: Don't read ~/.bashrc
  --noprofile: Don't read the profile files
  --rcfile <file:file>: Read this file instead of ~/.bashrc
  --posix: Enable POSIX mode
  --version: Show version information
  [script:file] [args]...

zsh @linux,macos: The Z shell
  -c <command>: Read commands from this string
  -i: Run an interactive shell
  -l,--login: Act as a login shell
  -s: Read commands from standard input
  -f,--no-rcs: Don't read startup files
  -x,--xtrace: Print commands as they are executed
  --version: Show version information
  [script:file] [args]...

sh @linux,macos: POSIX command interpreter
  -c <command>: Read commands from this string
  -i: Run an interactive shell
  -s: Read commands from standard input
  -e: Exit immediately if a command fails
  -x: Print commands as they are executed
  -n: Read commands but don't execute them
  -v: Print shell input lines as they are read
  [script:file] [args]...

fish @linux,macos: The friendly interactive shell
  -c,--command <command>: Run these commands
  -C,--init-command <command>: Run these commands before others
  -i,--interactive: Run an interactive shell
  -l,--login: Act as a login shell
  -N,--no-config: Don't read configuration files
  -n,--no-execute: Parse but don't execute commands
  -p,--profile <file:file>: Write profiling information to a file
  -P,--private: Start in private mode
  -d,--debug <categories>: Enable debug output for categories
  -v,--version: Show version information
  [script:file] [args]...

chsh @linux,macos: Change the login shell
  -s,--shell <shell:file>: Use this as the new login shell
  [user:user]
