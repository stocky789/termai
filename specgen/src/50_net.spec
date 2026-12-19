# Networking: SSH family, HTTP clients, iproute2, diagnostics, DNS, capture, TLS

ssh: OpenSSH remote login client
  -4: Use IPv4 addresses only
  -6: Use IPv6 addresses only
  -A: Enable agent forwarding
  -a: Disable agent forwarding
  -C: Compress all data
  -f: Go to background before command execution
  -G: Print the evaluated configuration and exit
  -g: Allow remote hosts to connect to forwarded ports
  -K: Enable GSSAPI authentication and forwarding
  -k: Disable GSSAPI credential forwarding
  -M: Put the client into control master mode
  -N: Do not execute a remote command
  -n: Redirect stdin from /dev/null
  -q: Quiet mode; suppress warnings
  -s: Request a subsystem on the remote system
  -T: Disable pseudo-terminal allocation
  -t: Force pseudo-terminal allocation
  -V: Print the version and exit
  -v: Verbose mode; repeat for more detail
  -X: Enable X11 forwarding
  -x: Disable X11 forwarding
  -Y: Enable trusted X11 forwarding
  -B <interface:interface>: Bind to the address of this interface
  -b <address>: Use this local source address
  -c <cipher_spec>: Ciphers to use for encryption
  -D <port:port>: Dynamic SOCKS port forwarding
  -E <log_file:file>: Append debug logs to this file
  -e <escape_char>: Set the escape character
  -F <configfile:file>: Use this per-user config file
  -I <pkcs11>: PKCS#11 shared library to use
  -i <identity_file:file>: Private key file for authentication
  -J <destination:host>: Connect via this jump host
  -L <forward>: Forward a local port, e.g. 8080:localhost:80
  -l <login_name:user>: User to log in as
  -m <mac_spec>: MAC algorithms to use
  -O <ctl_cmd:{check|forward|cancel|exit|stop}>: Control an active master process
  -o <option>: Set a config option, e.g. StrictHostKeyChecking=no
  -p <port:port>: Port to connect to on the remote host
  -Q <query_option>: Query supported algorithms
  -R <forward>: Forward a remote port to the local side
  -S <ctl_path:file>: Control socket for connection sharing
  -W <host_port>: Forward stdin and stdout to host:port
  -w <tunnel>: Request tun device forwarding
  <destination:host> [command:command] [args]...

scp: OpenSSH secure file copy
  -3: Copy between two remote hosts via the local host
  -4: Use IPv4 addresses only
  -6: Use IPv6 addresses only
  -A: Enable agent forwarding
  -B: Batch mode; do not ask for passwords
  -C: Enable compression
  -O: Use the legacy SCP protocol instead of SFTP
  -p: Preserve modification times and modes
  -q: Quiet mode; disable the progress meter
  -R: Copy between remotes by running scp on the origin host
  -r: Recursively copy directories
  -T: Disable strict filename checking
  -v: Verbose mode
  -c <cipher>: Cipher to use for encryption
  -D <sftp_server_path:file>: Connect directly to a local SFTP server
  -F <ssh_config:file>: Use this per-user config file
  -i <identity_file:file>: Private key file for authentication
  -J <destination:host>: Connect via this jump host
  -l <limit:number>: Limit bandwidth in Kbit/s
  -o <ssh_option>: Pass an option to ssh
  -P <port:port>: Port to connect to on the remote host
  -S <program:command>: Program to use for the connection
  <source:path>... <target:path>

sftp: OpenSSH secure file transfer program
  -4: Use IPv4 addresses only
  -6: Use IPv6 addresses only
  -A: Enable agent forwarding
  -a: Attempt to resume interrupted transfers
  -C: Enable compression
  -f: Flush files to disk after transfer
  -N: Disable quiet mode
  -p: Preserve modification times and modes
  -q: Quiet mode; disable the progress meter
  -r: Recursively copy directories
  -v: Raise the logging level
  -B <buffer_size:number>: Buffer size for transfers
  -b <batchfile:file>: Run commands from a batch file
  -c <cipher>: Cipher to use for encryption
  -D <sftp_server_command:command>: Connect directly to a local SFTP server
  -F <ssh_config:file>: Use this per-user config file
  -i <identity_file:file>: Private key file for authentication
  -J <destination:host>: Connect via this jump host
  -l <limit:number>: Limit bandwidth in Kbit/s
  -o <ssh_option>: Pass an option to ssh
  -P <port:port>: Port to connect to on the remote host
  -R <num_requests:number>: Maximum outstanding requests
  -S <program:command>: Program to use for the connection
  -s <subsystem>: SSH2 subsystem or server path
  <destination:host>

rsync @linux,macos: Fast, versatile remote and local file copying
  -v,--verbose: Increase verbosity
  -q,--quiet: Suppress non-error messages
  -c,--checksum: Skip files based on checksum, not time and size
  -a,--archive: Archive mode; recursive and preserve almost everything
  -r,--recursive: Recurse into directories
  -R,--relative: Use relative path names
  -b,--backup: Make backups of replaced files
  --backup-dir <dir:dir>: Store backups in this directory
  --suffix <suffix>: Backup suffix
  -u,--update: Skip files that are newer on the receiver
  --inplace: Update destination files in place
  --append: Append data onto shorter files
  --append-verify: Append and verify the whole file checksum
  -d,--dirs: Transfer directories without recursing
  -l,--links: Copy symlinks as symlinks
  -L,--copy-links: Transform symlinks into referent files
  --safe-links: Ignore symlinks that point outside the tree
  -k,--copy-dirlinks: Transform symlinks to dirs into dirs
  -K,--keep-dirlinks: Treat symlinked dirs on receiver as dirs
  -H,--hard-links: Preserve hard links
  -p,--perms: Preserve permissions
  -E,--executability: Preserve executability
  --chmod <chmod>: Affect file and directory permissions
  -A,--acls: Preserve ACLs
  -X,--xattrs: Preserve extended attributes
  -o,--owner: Preserve owner
  -g,--group: Preserve group
  --devices: Preserve device files
  --specials: Preserve special files
  -D: Same as --devices --specials
  -t,--times: Preserve modification times
  -O,--omit-dir-times: Omit directories from --times
  -S,--sparse: Handle sparse files efficiently
  -n,--dry-run: Perform a trial run with no changes made
  -W,--whole-file: Copy files whole, without the delta algorithm
  -x,--one-file-system: Do not cross filesystem boundaries
  -e,--rsh <command:command>: Remote shell to use, e.g. "ssh -p 2222"
  --rsync-path <program>: Path to rsync on the remote machine
  --existing: Skip creating new files on the receiver
  --ignore-existing: Skip updating files that exist on the receiver
  --remove-source-files: Remove synchronized files from the sender
  --delete: Delete extraneous files from destination dirs
  --delete-before: Delete on the receiver before transfer
  --delete-during: Delete on the receiver during transfer
  --delete-after: Delete on the receiver after transfer
  --delete-excluded: Also delete excluded files on the receiver
  --max-delete <num:number>: Do not delete more than this many files
  --max-size <size>: Skip files larger than this size
  --min-size <size>: Skip files smaller than this size
  --partial: Keep partially transferred files
  --partial-dir <dir:dir>: Put partially transferred files here
  --progress: Show progress during transfer
  -P: Same as --partial --progress
  -z,--compress: Compress file data during transfer
  --compress-level <num:number>: Explicitly set the compression level
  -C,--cvs-exclude: Auto-ignore files the way CVS does
  -f,--filter <rule>: Add a file-filtering rule
  -F: Same as --filter='dir-merge /.rsync-filter'
  --exclude <pattern>: Exclude files matching a pattern
  --exclude-from <file:file>: Read exclude patterns from a file
  --include <pattern>: Do not exclude files matching a pattern
  --include-from <file:file>: Read include patterns from a file
  --files-from <file:file>: Read the list of source files from a file
  -0,--from0: Filenames in lists are NUL-terminated
  --link-dest <dir:dir>: Hardlink to unchanged files in this dir
  --compare-dest <dir:dir>: Compare destination files relative to dir
  --copy-dest <dir:dir>: Like --compare-dest but copy unchanged files
  --numeric-ids: Do not map uid and gid values by name
  --chown <owner>: Set the owner and group of files
  --timeout <seconds:number>: Set the I/O timeout in seconds
  --contimeout <seconds:number>: Set the daemon connection timeout
  --port <port:port>: Port to use for the rsync daemon
  --password-file <file:file>: Read the daemon password from a file
  --bwlimit <rate>: Limit socket I/O bandwidth
  --list-only: List the files instead of copying them
  --stats: Give file-transfer statistics
  -h,--human-readable: Output numbers in a human-readable format
  -i,--itemize-changes: Output a change summary for all updates
  --info <flags>: Fine-grained informational verbosity
  --log-file <file:file>: Log what is being done to a file
  -4,--ipv4: Prefer IPv4
  -6,--ipv6: Prefer IPv6
  --version: Print the version number
  <source:path>... <destination:path>

ssh-keygen: Generate and manage OpenSSH authentication keys
  -A: Generate host keys of all default types
  -a <rounds:number>: KDF rounds for the private key
  -B: Show the bubblebabble digest of a key
  -b <bits:number>: Number of bits in the key
  -C <comment>: Comment for the key
  -c: Change the comment of a key
  -D <pkcs11>: Download public keys from a PKCS#11 library
  -E <hash:{md5|sha256}>: Fingerprint hash algorithm
  -e: Export a key in another format
  -F <hostname:host>: Find a host in known_hosts
  -f <filename:file>: Key file name
  -H: Hash a known_hosts file
  -I <certificate_identity>: Key identity when signing a certificate
  -i: Import a key from another format
  -K: Download resident keys from a FIDO authenticator
  -L: Print the contents of a certificate
  -l: Show the fingerprint of a key
  -m <format:{RFC4716|PKCS8|PEM}>: Key format for import or export
  -N <new_passphrase>: New passphrase
  -n <principals>: Principals for a certificate
  -O <option>: Key creation or certificate option
  -P <passphrase>: Old passphrase
  -p: Change the passphrase of a private key
  -q: Silence ssh-keygen
  -R <hostname:host>: Remove a host from known_hosts
  -s <ca_key:file>: Sign a public key with this CA key
  -t <type:{dsa|ecdsa|ecdsa-sk|ed25519|ed25519-sk|rsa}>: Type of key to create
  -V <validity_interval>: Validity interval for a certificate
  -v: Verbose mode
  -Y <op:{find-principals|check-novalidate|sign|verify}>: Sign or verify data with a key
  -y: Print the public key of a private key file

ssh-copy-id @linux,macos: Install your public key on a remote machine
  -f: Force mode; do not check for existing keys
  -i <identity_file:file>: Public key file to copy
  -n: Dry run; print keys that would be installed
  -o <ssh_option>: Pass an option to ssh
  -p <port:port>: Port to connect to on the remote host
  -s: Use sftp to install the key
  <destination:host>

ssh-agent: OpenSSH authentication agent
  -a <bind_address:file>: Bind the agent to this socket path
  -c: Print C-shell commands to stdout
  -D: Run in the foreground
  -d: Debug mode
  -E <hash:{md5|sha256}>: Fingerprint hash algorithm
  -k: Kill the current agent
  -s: Print Bourne shell commands to stdout
  -t <life>: Default maximum lifetime for added identities
  [command:command] [args]...

ssh-add: Add private key identities to the SSH agent
  -c: Require confirmation before each use
  -D: Delete all identities from the agent
  -d: Remove identities from the agent
  -E <hash:{md5|sha256}>: Fingerprint hash algorithm
  -e <pkcs11>: Remove keys provided by a PKCS#11 library
  -K: Load resident keys from a FIDO authenticator
  -k: Load only keys, not certificates
  -L: List public key parameters of all identities
  -l: List fingerprints of all identities
  -q: Be quiet after a successful operation
  -s <pkcs11>: Add keys provided by a PKCS#11 library
  -T: Test whether private keys are usable
  -t <life>: Maximum lifetime for the identities
  -v: Verbose mode
  -X: Unlock the agent
  -x: Lock the agent with a password
  [file:file]...

ssh-keyscan: Gather SSH public host keys from servers
  -4: Use IPv4 addresses only
  -6: Use IPv6 addresses only
  -c: Request certificates instead of plain keys
  -D: Print keys as SSHFP DNS records
  -f <file:file>: Read hosts from a file
  -H: Hash hostnames in the output
  -p <port:port>: Port to connect to
  -T <timeout:number>: Connection timeout in seconds
  -t <type>: Key types to fetch, e.g. rsa,ed25519
  -v: Verbose mode
  <host:host>...

sshd: OpenSSH server daemon
  -4: Use IPv4 addresses only
  -6: Use IPv6 addresses only
  -C <connection_spec>: Connection parameters for -T tests
  -D: Do not detach and become a daemon
  -d: Debug mode
  -E <log_file:file>: Append debug logs to this file
  -e: Write debug logs to stderr
  -f <config_file:file>: Use this configuration file
  -h <host_key_file:file>: Read a host key from this file
  -o <option>: Set a configuration option
  -p <port:port>: Port to listen on
  -q: Quiet mode
  -T: Extended test mode; print effective configuration
  -t: Test mode; check config validity and keys

sshpass !wrap @linux,macos: Non-interactive SSH password provider
  -p <password>: Provide the password as an argument
  -f <filename:file>: Read the password from a file
  -d <fd:number>: Read the password from a file descriptor
  -e: Read the password from the SSHPASS variable
  -P <prompt>: Password prompt to look for
  -v: Be verbose
  <command:command> [args]...

autossh @linux,macos: Automatically restart SSH sessions and tunnels
  -M <port:port>: Monitoring port, or 0 to disable
  -f: Run in the background
  -V: Print the version and exit
  <destination:host> [ssh-args]...

mosh @linux,macos: Mobile shell with roaming and local echo
  -a: Always use local echo prediction
  -n: Never use local echo prediction
  -p,--port <port:port>: Server-side UDP port or range
  --predict <mode:{adaptive|always|never|experimental}>: Local echo prediction mode
  --ssh <command:command>: SSH command to use
  --server <command:command>: Remote mosh-server command
  -4: Use IPv4 only
  -6: Use IPv6 only
  --no-init: Do not set the terminal init strings
  <host:host> [command:command] [args]...

curl: Transfer data from or to a server
  -X,--request <method:{GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS}>: HTTP method to use
  -H,--header <header>: Add a request header
  -d,--data <data>: Send data in a POST request
  --data-raw <data>: Send data without @file interpretation
  --data-binary <data>: Send data exactly as specified
  --data-urlencode <data>: URL-encode and send data
  --json <data>: Send JSON data with JSON headers
  -F,--form <name=content>: Send multipart form data
  -G,--get: Send -d data in the URL query with GET
  -o,--output <file:file>: Write output to a file
  -O,--remote-name: Save with the remote file name
  -J,--remote-header-name: Use the Content-Disposition file name
  --create-dirs: Create local directories as needed
  -L,--location: Follow redirects
  --max-redirs <num:number>: Maximum number of redirects
  -I,--head: Fetch headers only
  -i,--include: Include response headers in the output
  -D,--dump-header <file:file>: Write response headers to a file
  -v,--verbose: Make the operation more talkative
  -s,--silent: Silent mode
  -S,--show-error: Show errors even in silent mode
  -f,--fail: Fail silently on HTTP errors
  --fail-with-body: Fail on HTTP errors but save the body
  -k,--insecure: Allow insecure TLS connections
  -u,--user <credentials>: Server user and password
  --oauth2-bearer <token>: OAuth 2 bearer token
  -A,--user-agent <name>: Send this User-Agent header
  -e,--referer <url:url>: Send this Referer header
  -b,--cookie <data>: Send cookies from a string or file
  -c,--cookie-jar <file:file>: Write cookies to this file
  -x,--proxy <proxy:url>: Use this proxy
  --noproxy <hosts>: Hosts that bypass the proxy
  -U,--proxy-user <credentials>: Proxy user and password
  -m,--max-time <seconds:number>: Maximum time for the whole transfer
  --connect-timeout <seconds:number>: Maximum time to connect
  --retry <num:number>: Retry on transient errors
  --retry-delay <seconds:number>: Wait time between retries
  -C,--continue-at <offset>: Resume at this offset, - for auto
  -T,--upload-file <file:file>: Upload this file
  -r,--range <range>: Retrieve only a byte range
  -w,--write-out <format>: Print this info after completion
  --compressed: Request a compressed response
  --http1.1: Use HTTP 1.1
  --http2: Use HTTP 2
  --http3: Use HTTP 3
  -4,--ipv4: Resolve names to IPv4 addresses only
  -6,--ipv6: Resolve names to IPv6 addresses only
  --cacert <file:file>: CA certificate bundle to verify with
  -E,--cert <certificate:file>: Client certificate file
  --key <key:file>: Private key file
  --resolve <host-port-addr>: Resolve a host to this address
  --interface <name:interface>: Use this network interface
  --unix-socket <path:file>: Connect through a Unix socket
  --limit-rate <speed>: Limit transfer speed
  -#,--progress-bar: Display a progress bar
  -Z,--parallel: Perform transfers in parallel
  -n,--netrc: Read credentials from ~/.netrc
  -z,--time-cond <time>: Transfer based on a time condition
  -K,--config <file:file>: Read options from a config file
  -N,--no-buffer: Disable output buffering
  --trace <file:file>: Write a full trace to a file
  --trace-ascii <file:file>: Write a trace without hex output
  --tlsv1.2: Use TLS 1.2 or later
  --tlsv1.3: Use TLS 1.3 or later
  -l,--list-only: List names only (FTP)
  -V,--version: Show version info
  <url:url>...

wget: Non-interactive network downloader
  -V,--version: Display the version
  -b,--background: Go to background after startup
  -e,--execute <command>: Execute a .wgetrc-style command
  -o,--output-file <file:file>: Log messages to this file
  -a,--append-output <file:file>: Append messages to this file
  -q,--quiet: Turn off output
  -v,--verbose: Be verbose
  -nv,--no-verbose: Turn off verbose without being quiet
  -i,--input-file <file:file>: Download URLs listed in a file
  -O,--output-document <file:file>: Write the document to this file
  -nc,--no-clobber: Do not overwrite existing files
  -c,--continue: Resume a partially downloaded file
  -N,--timestamping: Only download files newer than local
  -S,--server-response: Print server response headers
  --spider: Check that pages exist without downloading
  -t,--tries <num:number>: Number of retries
  -T,--timeout <seconds:number>: Network timeout in seconds
  -w,--wait <seconds:number>: Wait between retrievals
  --limit-rate <rate>: Limit download speed
  -Q,--quota <quota>: Download quota
  --progress <type:{bar|dot}>: Progress indicator type
  --show-progress: Display the progress bar in any verbosity
  -4,--inet4-only: Connect only to IPv4 addresses
  -6,--inet6-only: Connect only to IPv6 addresses
  -P,--directory-prefix <prefix:dir>: Save files under this directory
  -nd,--no-directories: Do not create directories
  -x,--force-directories: Force creation of directories
  -nH,--no-host-directories: Do not create host directories
  --cut-dirs <num:number>: Ignore this many remote directory levels
  --content-disposition: Honor the Content-Disposition header
  -E,--adjust-extension: Save HTML/CSS with proper extensions
  --user <user>: Username for FTP and HTTP
  --password <password>: Password for FTP and HTTP
  --ask-password: Prompt for a password
  --header <header>: Add a request header
  -U,--user-agent <agent>: Identify as this user agent
  --referer <url:url>: Send this Referer header
  --post-data <data>: Send data in a POST request
  --post-file <file:file>: Send a file's contents in a POST request
  --method <method>: HTTP method to use
  --body-data <data>: Send data as the request body
  --load-cookies <file:file>: Load cookies from a file
  --save-cookies <file:file>: Save cookies to a file
  --no-check-certificate: Do not validate the server certificate
  --https-only: Only follow secure HTTPS links
  -r,--recursive: Turn on recursive retrieving
  -l,--level <depth:number>: Maximum recursion depth
  -k,--convert-links: Make links in downloaded HTML local
  -p,--page-requisites: Get all images etc. needed for a page
  -m,--mirror: Shortcut for mirroring options
  -np,--no-parent: Do not ascend to the parent directory
  -H,--span-hosts: Go to foreign hosts when recursive
  -D,--domains <list>: Comma-separated list of accepted domains
  -A,--accept <list>: Accepted file extensions or patterns
  -R,--reject <list>: Rejected file extensions or patterns
  <url:url>...

http,https: HTTPie command-line HTTP client
  -j,--json: Serialize data items as JSON (default)
  -f,--form: Serialize data items as form fields
  --multipart: Send a multipart form request
  --raw <data>: Send raw request body data
  --pretty <style:{all|colors|format|none}>: Control output processing
  -s,--style <style>: Output color scheme
  -p,--print <what>: What to print: H, B, h, b, m
  -h,--headers: Print only the response headers
  -b,--body: Print only the response body
  -v,--verbose: Print the whole request and response
  -q,--quiet: Do not print the response
  -a,--auth <credentials>: Credentials for authentication
  -A,--auth-type <type:{basic|digest|bearer}>: Authentication mechanism
  -F,--follow: Follow redirects
  --max-redirects <num:number>: Maximum number of redirects
  --timeout <seconds:number>: Connection timeout in seconds
  --check-status: Exit with an error on 3xx, 4xx and 5xx
  --verify <verify>: Verify TLS certificates: yes, no or CA path
  --cert <file:file>: Client certificate file
  --cert-key <file:file>: Client private key file
  -d,--download: Download the body to a file
  -o,--output <file:file>: Save output to this file
  -c,--continue: Resume an interrupted download
  --session <name>: Create or reuse a session
  --session-read-only <name>: Use a session without updating it
  --offline: Build the request and print it without sending
  --proxy <protocol:url>: Proxy to use for a protocol
  -x,--compress: Compress the request body
  -S,--stream: Stream the response body
  -I,--ignore-stdin: Do not read data from stdin
  <url:url> [request-item]...

aria2c: Lightweight multi-protocol download utility
  -d,--dir <dir:dir>: Directory to store downloaded files
  -o,--out <file>: File name of the downloaded file
  -x,--max-connection-per-server <num:number>: Max connections to one server
  -s,--split <num:number>: Download a file using this many connections
  -k,--min-split-size <size>: Minimum size of each split
  -c,--continue: Continue a partially downloaded file
  -j,--max-concurrent-downloads <num:number>: Maximum parallel downloads
  -i,--input-file <file:file>: Download URIs listed in a file
  -l,--log <file:file>: Log to this file
  -q,--quiet: Make aria2 quiet
  -T,--torrent-file <file:file>: Path to a .torrent file
  -M,--metalink-file <file:file>: Path to a .metalink file
  -S,--show-files: Print the files in a torrent or metalink
  --select-file <index>: Download only these files by index
  --seed-time <minutes:number>: Seed for this many minutes
  --max-download-limit <speed>: Max speed per download
  --max-overall-download-limit <speed>: Max overall download speed
  -V,--check-integrity: Check file integrity with hashes
  -U,--user-agent <agent>: User agent for HTTP(S)
  --header <header>: Add a request header
  --http-user <user>: HTTP user
  --http-passwd <password>: HTTP password
  --all-proxy <proxy:url>: Proxy for all protocols
  --file-allocation <method:{none|prealloc|trunc|falloc}>: File allocation method
  -Z,--force-sequential: Download each URI as a separate item
  --enable-rpc: Enable the JSON-RPC and XML-RPC server
  <uri:url>...

ip @linux: Show and manipulate routing, devices and tunnels
  -V,-Version: Print the version and exit
  -h,-human: Output human-readable statistics
  -s,-statistics: Output more information; repeat for more
  -d,-details: Output more detailed information
  -r,-resolve: Use DNS names instead of addresses
  -f,-family <family:{inet|inet6|link|bridge|mpls}>: Protocol family to use
  -4: Shortcut for -family inet
  -6: Shortcut for -family inet6
  -0: Shortcut for -family link
  -o,-oneline: Output each record on a single line
  -n,-netns <netns>: Run in this network namespace
  -a,-all: Execute the command over all objects
  -c,-color: Use color output
  -br,-brief: Print only basic information in a table
  -j,-json: Output results in JSON
  -p,-pretty: Pretty-print JSON output
  -b,-batch <file:file>: Read commands from a file
  -force: Do not stop on errors in batch mode
  address,addr,a: Protocol address management
    show,list,lst: Show protocol addresses
      [dev:interface]
    add: Add a new protocol address
      <address> <keyword:{dev}> <device:interface>
    del,delete: Delete a protocol address
      <address> <keyword:{dev}> <device:interface>
    replace: Add or update a protocol address
      <address> <keyword:{dev}> <device:interface>
    flush: Flush protocol addresses
      <keyword:{dev}> <device:interface>
    showdump: Show addresses from a saved dump
  link,l: Network device configuration
    show,list,lst: Display device attributes
      [dev:interface]
    set: Change device attributes
      <device:interface> [setting:{up|down|mtu|name|address|promisc|master|nomaster|alias|txqueuelen|netns|arp|multicast}] [value]...
    add: Add a virtual link
      <name> [keyword:{type}] [type:{bridge|bond|vlan|veth|vxlan|dummy|macvlan|ipvlan|wireguard|gre|ipip|vrf|geneve}] [args]...
    del,delete: Delete a virtual link
      <device:interface>
    property: Manage alternative names of a device
  route,r: Routing table management
    show,list: List routes
      [selector]...
    add: Add a new route
      <prefix> [keyword:{via|dev|src|metric|table|proto|scope|mtu}] [value]...
    del,delete: Delete a route
      <prefix> [keyword:{via|dev|src|metric|table|proto|scope}] [value]...
    change: Change a route
      <prefix> [keyword:{via|dev|src|metric|table|proto|scope|mtu}] [value]...
    replace: Change or add a route
      <prefix> [keyword:{via|dev|src|metric|table|proto|scope|mtu}] [value]...
    append: Append a route
      <prefix> [keyword:{via|dev|src|metric|table|proto|scope|mtu}] [value]...
    get: Get a single route to a destination
      <address:host>
    flush: Flush routing tables
      [selector]...
  neighbour,neighbor,neigh,n: Neighbour (ARP/NDISC) table management
    show,list: List neighbour entries
      [dev:interface]
    add: Add a new neighbour entry
      <address> [keyword:{lladdr|dev|nud}] [value]...
    del,delete: Delete a neighbour entry
      <address> [keyword:{dev}] [device:interface]
    change: Change an existing entry
      <address> [keyword:{lladdr|dev|nud}] [value]...
    replace: Add a new or change an existing entry
      <address> [keyword:{lladdr|dev|nud}] [value]...
    flush: Flush neighbour entries
      [keyword:{dev}] [device:interface]
    get: Look up a neighbour entry
      <address> [keyword:{dev}] [device:interface]
  rule: Routing policy database management
    list,show: List rules
    add: Insert a new rule
      [selector]...
    del,delete: Delete a rule
      [selector]...
    flush: Flush rules
    save: Save rules to stdout
    restore: Restore rules from stdin
  netns: Process network namespace management
    list: Show all named network namespaces
    add: Create a new named network namespace
      <name>
    del,delete: Delete a named network namespace
      <name>
    exec: Run a command in a network namespace
      <name> <command:command> [args]...
    identify: Report the network namespace of a process
      [pid:process]
    pids: Report processes in a network namespace
      <name>
    set: Assign an id to a peer network namespace
      <name> <netnsid:number>
    monitor: Report as namespaces are added and deleted
    list-id: List network namespace ids
  tunnel,tun: Tunnel configuration
    show,list: List tunnels
      [name]
    add: Add a new tunnel
      <name> [args]...
    del,delete: Destroy a tunnel
      <name>
    change: Change an existing tunnel
      <name> [args]...
  tuntap: Manage TUN/TAP devices
    add: Add a TUN/TAP device
      <keyword:{dev}> <name> <keyword:{mode}> <mode:{tun|tap}>
    del,delete: Delete a TUN/TAP device
      <keyword:{dev}> <name:interface> <keyword:{mode}> <mode:{tun|tap}>
    show,list: Show TUN/TAP devices
  maddress,maddr: Multicast addresses management
    show,list: List multicast addresses
      [dev:interface]
    add: Add a multicast link-layer address
      <address> <keyword:{dev}> <device:interface>
    del,delete: Delete a multicast address
      <address> <keyword:{dev}> <device:interface>
  mroute: Multicast routing cache management
    show,list: List multicast routing cache entries
  monitor: Watch for netlink messages
    [object:{all|address|link|mroute|neigh|netconf|nsid|prefix|route|rule}]...
  xfrm: Manage IPsec policies and states
    state: Manage security associations
    policy: Manage security policies
    monitor: Watch for IPsec changes
  vrf: Manage virtual routing and forwarding devices
    show: Show VRF devices
    exec: Run a command against a VRF
      <name> <command:command> [args]...
    identify: Show the VRF of a process
      [pid:process]
    pids: Show processes bound to a VRF
      <name>
  nexthop: Manage nexthop objects
    show,list: List nexthops
    add: Add a nexthop
      <keyword:{id}> <id:number> [args]...
    del: Delete a nexthop
      <keyword:{id}> <id:number>
    flush: Flush nexthops
  help: Show help

bridge @linux: Show and manipulate Linux bridge settings
  -V,-Version: Print the version and exit
  -s,-statistics: Output more information
  -d,-details: Output more detailed information
  -n,-netns <netns>: Run in this network namespace
  -c,-color: Use color output
  -j,-json: Output results in JSON
  -p,-pretty: Pretty-print JSON output
  link: Bridge port configuration
    show: List bridge ports
      [dev:interface]
    set: Change bridge port settings
      <keyword:{dev}> <device:interface> [args]...
  fdb: Forwarding database management
    show: List forwarding entries
      [dev:interface]
    add: Add a forwarding entry
      <lladdr> <keyword:{dev}> <device:interface> [args]...
    del: Delete a forwarding entry
      <lladdr> <keyword:{dev}> <device:interface>
    replace: Add or update a forwarding entry
      <lladdr> <keyword:{dev}> <device:interface> [args]...
  mdb: Multicast group database management
    show: List multicast group entries
    add: Add a multicast group entry
      [args]...
    del: Delete a multicast group entry
      [args]...
  vlan: VLAN filter list management
    show: List VLAN configuration
      [dev:interface]
    add: Add a VLAN filter entry
      <keyword:{vid}> <vid:number> <keyword:{dev}> <device:interface> [args]...
    del: Delete a VLAN filter entry
      <keyword:{vid}> <vid:number> <keyword:{dev}> <device:interface>
  monitor: Watch for bridge state changes
    [object:{all|neigh|link|mdb|vlan}]

brctl @linux: Ethernet bridge administration (legacy)
  addbr: Create a bridge
    <bridge>
  delbr: Delete a bridge
    <bridge:interface>
  addif: Add an interface to a bridge
    <bridge:interface> <device:interface>
  delif: Remove an interface from a bridge
    <bridge:interface> <device:interface>
  show: Show bridges and attached interfaces
    [bridge:interface]
  showmacs: Show learned MAC addresses
    <bridge:interface>
  showstp: Show spanning tree information
    <bridge:interface>
  stp: Turn spanning tree on or off
    <bridge:interface> <state:{on|off}>
  setageing: Set the MAC ageing time
    <bridge:interface> <time:number>

tc @linux: Show and manipulate traffic control settings
  -s,-statistics: Output more statistics
  -d,-details: Output more detailed information
  -j,-json: Output results in JSON
  -p,-pretty: Pretty-print output
  -b,-batch <file:file>: Read commands from a file
  -n,-netns <netns>: Run in this network namespace
  qdisc: Manage queueing disciplines
    show: Show queueing disciplines
      [keyword:{dev}] [device:interface]
    add: Add a queueing discipline
      <keyword:{dev}> <device:interface> [args]...
    del: Delete a queueing discipline
      <keyword:{dev}> <device:interface> [args]...
    change: Change a queueing discipline
      <keyword:{dev}> <device:interface> [args]...
    replace: Add or replace a queueing discipline
      <keyword:{dev}> <device:interface> [args]...
  class: Manage traffic classes
    show: Show classes
      <keyword:{dev}> <device:interface>
    add: Add a class
      <keyword:{dev}> <device:interface> [args]...
    del: Delete a class
      <keyword:{dev}> <device:interface> [args]...
    change: Change a class
      <keyword:{dev}> <device:interface> [args]...
  filter: Manage traffic filters
    show: Show filters
      <keyword:{dev}> <device:interface>
    add: Add a filter
      <keyword:{dev}> <device:interface> [args]...
    del: Delete a filter
      <keyword:{dev}> <device:interface> [args]...
  monitor: Watch for traffic control changes

ss @linux: Investigate sockets
  -H,--no-header: Suppress the header line
  -O,--oneline: Print each socket on a single line
  -n,--numeric: Do not resolve service names
  -r,--resolve: Resolve numeric addresses and ports
  -a,--all: Show listening and non-listening sockets
  -l,--listening: Show only listening sockets
  -o,--options: Show timer information
  -e,--extended: Show detailed socket information
  -m,--memory: Show socket memory usage
  -p,--processes: Show the processes using sockets
  -i,--info: Show internal TCP information
  -K,--kill: Forcibly close matching sockets
  -s,--summary: Print summary statistics
  -E,--events: Continually display sockets as they close
  -Z,--context: Show SELinux security contexts
  -N,--net <netns>: Switch to this network namespace
  -b,--bpf: Show socket BPF filters
  -4,--ipv4: Display only IPv4 sockets
  -6,--ipv6: Display only IPv6 sockets
  -0,--packet: Display packet sockets
  -t,--tcp: Display TCP sockets
  -u,--udp: Display UDP sockets
  -M,--mptcp: Display MPTCP sockets
  -S,--sctp: Display SCTP sockets
  -d,--dccp: Display DCCP sockets
  -w,--raw: Display raw sockets
  -x,--unix: Display Unix domain sockets
  -f,--family <family:{unix|inet|inet6|link|netlink|vsock|tipc|xdp}>: Display sockets of this family
  -A,--query,--socket <query>: Socket tables to dump
  -D,--diag <file:file>: Dump raw socket info to a file
  -F,--filter <file:file>: Read the filter from a file
  -V,--version: Print the version
  [filter]...

netstat @linux,macos: Print network connections, routes and statistics
  -a,--all: Show listening and non-listening sockets
  -t,--tcp: Show TCP sockets
  -u,--udp: Show UDP sockets
  -w,--raw: Show raw sockets
  -x,--unix: Show Unix domain sockets
  -l,--listening: Show only listening sockets
  -n,--numeric: Show numerical addresses
  -p,--program: Show the PID and program of each socket
  -e,--extend: Display additional information
  -o,--timers: Include networking timer information
  -r,--route: Display the kernel routing tables
  -i,--interfaces: Display a table of network interfaces
  -g,--groups: Display multicast group memberships
  -s,--statistics: Display summary statistics per protocol
  -M,--masquerade: Display masqueraded connections
  -c,--continuous: Print the information every second
  -W,--wide: Do not truncate IP addresses
  -v,--verbose: Be verbose
  -4,--inet: Show IPv4 sockets
  -6,--inet6: Show IPv6 sockets

ping,ping6 @linux,macos: Send ICMP echo requests to network hosts
  -4: Use IPv4 only
  -6: Use IPv6 only
  -a: Audible ping
  -b: Allow pinging a broadcast address
  -c <count:number>: Stop after sending this many packets
  -D: Print timestamps before each line
  -f: Flood ping
  -I <interface:interface>: Source interface or address
  -i <interval:number>: Seconds between packets
  -M <pmtudisc:{do|want|dont|probe}>: Path MTU discovery strategy
  -n: Numeric output only
  -O: Report outstanding replies before the next packet
  -p <pattern>: Pad bytes to fill the packet with
  -Q <tos>: Quality of service bits
  -q: Quiet output; only print the summary
  -R: Record route
  -s <packetsize:number>: Number of data bytes to send
  -t <ttl:number>: Set the IP time to live
  -v: Verbose output
  -W <timeout:number>: Time to wait for a response
  -w <deadline:number>: Exit after this many seconds
  <destination:host>

traceroute @linux,macos: Print the route packets take to a host
  -4: Use IPv4
  -6: Use IPv6
  -I,--icmp: Use ICMP echo for probes
  -T,--tcp: Use TCP SYN for probes
  -U,--udp: Use UDP to a particular port
  -F,--dont-fragment: Do not fragment probe packets
  -A,--as-path-lookups: Perform AS path lookups
  -e,--extensions: Show ICMP extensions
  -n: Do not resolve addresses to hostnames
  -f,--first <first_ttl:number>: Start from this hop
  -m,--max-hops <max_ttl:number>: Maximum number of hops
  -N,--sim-queries <squeries:number>: Number of simultaneous probes
  -p,--port <port:port>: Destination port
  -q,--queries <nqueries:number>: Probes per hop
  -w,--wait <waittime>: Time to wait for a response
  -i,--interface <device:interface>: Send packets through this interface
  -s,--source <src_addr>: Use this source address
  -t,--tos <tos>: Type of service or traffic class
  -z,--sendwait <sendwait>: Minimal time between probes
  <host:host> [packetlen:number]

tracepath @linux: Trace the path to a host, discovering MTU
  -4: Use IPv4 only
  -6: Use IPv6 only
  -n: Print numeric addresses
  -b: Print both hostnames and addresses
  -l <pktlen:number>: Initial packet length
  -m <max_hops:number>: Maximum number of hops
  -p <port:port>: Initial destination port
  <destination:host>

mtr @linux,macos: Combined traceroute and ping network diagnostic
  -r,--report: Report mode; print statistics and exit
  -w,--report-wide: Wide report without truncating hostnames
  -c,--report-cycles <count:number>: Number of pings to send
  -n,--no-dns: Do not resolve hostnames
  -b,--show-ips: Show hostnames and IP addresses
  -z,--aslookup: Show AS numbers
  -i,--interval <seconds:number>: Seconds between pings
  -s,--psize <bytes:number>: Packet size
  -4: Use IPv4 only
  -6: Use IPv6 only
  -u,--udp: Use UDP instead of ICMP echo
  -T,--tcp: Use TCP SYN instead of ICMP echo
  -P,--port <port:port>: Target port for TCP, SCTP or UDP
  -f,--first-ttl <ttl:number>: Starting TTL
  -m,--max-ttl <ttl:number>: Maximum number of hops
  -I,--interface <name:interface>: Use this network interface
  -a,--address <address>: Bind to this source address
  -e,--mpls: Display MPLS information
  -Z,--timeout <seconds:number>: Seconds to keep a TCP socket open
  -t,--curses: Use the curses terminal interface
  -j,--json: Output in JSON
  -C,--csv: Output in CSV
  -x,--xml: Output in XML
  <host:host>

dig @linux,macos: DNS lookup utility
  -4: Use IPv4 only
  -6: Use IPv6 only
  -b <address>: Source IP address of the query
  -c <class>: Query class, e.g. IN or CH
  -f <file:file>: Batch mode; read queries from a file
  -k <keyfile:file>: Sign queries with a TSIG key file
  -p <port:port>: Send the query to this port
  -q <name:host>: Domain name to query
  -t <type:{A|AAAA|ANY|AXFR|CAA|CNAME|DNSKEY|DS|MX|NS|PTR|SOA|SRV|TXT}>: Query type
  -x <addr>: Reverse lookup of an IP address
  +short: Print only the answer
  +trace: Trace delegation from the root servers
  +noall: Clear all display flags
  +answer: Display the answer section
  +noanswer: Hide the answer section
  +authority: Display the authority section
  +additional: Display the additional section
  +question: Display the question section
  +noquestion: Hide the question section
  +comments: Display comment lines
  +nocomments: Hide comment lines
  +stats: Display query statistics
  +nostats: Hide query statistics
  +nocmd: Hide the initial command comment
  +multiline: Print long records over multiple lines
  +tcp: Use TCP for queries
  +notcp: Use UDP for queries
  +dnssec: Request DNSSEC records
  +norecurse: Do not request recursion
  +cd: Set the checking disabled bit
  +nssearch: Find authoritative name servers and their SOA
  +yaml: Print responses in YAML
  <name:host> [type:{A|AAAA|ANY|AXFR|CAA|CNAME|DNSKEY|DS|MX|NS|PTR|SOA|SRV|TXT}]

nslookup: Query Internet name servers interactively
  [name:host] [server:host]

host @linux,macos: DNS lookup utility
  -a: Verbose query of type ANY
  -C: Compare SOA records on authoritative servers
  -c <class>: Query class
  -d: Debug output
  -l: List a zone with a zone transfer
  -N <ndots:number>: Number of dots for an absolute name
  -R <retries:number>: Number of UDP retries
  -r: Non-recursive query
  -s: Do not try the next server on SERVFAIL
  -T: Use TCP
  -t <type:{A|AAAA|ANY|AXFR|CAA|CNAME|MX|NS|PTR|SOA|SRV|TXT}>: Query type
  -v: Verbose output
  -W <wait:number>: Seconds to wait for a reply
  -4: Use IPv4 only
  -6: Use IPv6 only
  <name:host> [server:host]

whois @linux,macos: Client for the WHOIS directory service
  -h <host:host>: Connect to this WHOIS server
  -p <port:port>: Connect to this port
  -H: Hide legal disclaimers
  -I: Query whois.iana.org first and follow referrals
  --verbose: Explain what is being done
  <object:host>

nc,netcat @linux,macos: Arbitrary TCP and UDP connections and listeners
  -4: Use IPv4 only
  -6: Use IPv6 only
  -C: Send CRLF as line ending
  -D: Enable socket debugging
  -d: Do not read from stdin
  -k: Keep listening after a connection ends
  -l: Listen for an incoming connection
  -N: Shut down the socket after EOF on input
  -n: Do not resolve hostnames
  -p <port:port>: Source port to use
  -q <seconds:number>: Quit this long after EOF on stdin
  -s <source>: Source IP address to use
  -U: Use Unix domain sockets
  -u: Use UDP instead of TCP
  -v: Verbose output
  -w <timeout:number>: Connection and idle timeout
  -X <proxy_protocol:{4|5|connect}>: Proxy protocol to use
  -x <proxy_address>: Connect through this proxy
  -z: Scan for listening daemons without sending data
  [destination:host] [port:port]

ncat: Concatenate and redirect sockets (Nmap)
  -4: Use IPv4 only
  -6: Use IPv6 only
  -l,--listen: Bind and listen for connections
  -p,--source-port <port:port>: Port to listen on or bind to
  -k,--keep-open: Accept multiple connections in listen mode
  -u,--udp: Use UDP instead of TCP
  -e,--exec <command:command>: Execute a command for each connection
  -c,--sh-exec <command>: Execute a command via /bin/sh
  -C,--crlf: Use CRLF as line ending
  -n,--nodns: Do not resolve hostnames
  -o,--output <file:file>: Dump session data to a file
  -x,--hex-dump <file:file>: Dump session data as hex to a file
  -w,--wait <time>: Connect timeout
  -i,--idle-timeout <time>: Idle read and write timeout
  -m,--max-conns <n:number>: Maximum simultaneous connections
  -z: Zero-I/O mode; report connection status only
  -v,--verbose: Set the verbosity level
  --ssl: Connect or listen with SSL
  --proxy <addr>: Host and port of a proxy to use
  --allow <hosts>: Allow only these hosts to connect
  --deny <hosts>: Deny these hosts from connecting
  --send-only: Only send data
  --recv-only: Only receive data
  --broker: Enable connection brokering mode
  --chat: Start a simple chat server
  [host:host] [port:port]

nmap: Network exploration tool and port scanner
  -sS: TCP SYN scan
  -sT: TCP connect scan
  -sU: UDP scan
  -sA: TCP ACK scan
  -sN: TCP Null scan
  -sF: TCP FIN scan
  -sX: TCP Xmas scan
  -sO: IP protocol scan
  -sn: Ping scan; disable port scanning
  -sL: List scan; only list targets
  -sV: Detect service and version info
  -sC: Run the default scripts
  -O: Enable OS detection
  -A: Enable OS and version detection, scripts and traceroute
  -Pn: Treat all hosts as online; skip discovery
  -PE: ICMP echo discovery probe
  -n: Never do DNS resolution
  -R: Always resolve DNS
  -p <ports>: Scan these ports, e.g. 22,80,1-1024
  -F: Fast mode; scan fewer ports
  -r: Scan ports sequentially
  --top-ports <number:number>: Scan the most common ports
  --open: Show only open ports
  --reason: Show why a port is in its state
  --traceroute: Trace the hop path to each host
  --script <scripts>: Run these NSE scripts
  --script-args <args>: Arguments for NSE scripts
  -T0: Paranoid timing template
  -T1: Sneaky timing template
  -T2: Polite timing template
  -T3: Normal timing template
  -T4: Aggressive timing template
  -T5: Insane timing template
  --min-rate <number:number>: Send at least this many packets per second
  --max-rate <number:number>: Send at most this many packets per second
  --max-retries <tries:number>: Cap the number of port scan retransmissions
  --host-timeout <time>: Give up on a host after this long
  -iL <file:file>: Read targets from a file
  -iR <num:number>: Choose random targets
  --exclude <hosts>: Exclude these hosts
  --excludefile <file:file>: Exclude hosts listed in a file
  -e <iface:interface>: Use this network interface
  -S <address>: Spoof the source address
  -D <decoys>: Cloak the scan with decoys
  -f: Fragment packets
  -6: Enable IPv6 scanning
  -oN <file:file>: Write normal output to a file
  -oX <file:file>: Write XML output to a file
  -oG <file:file>: Write grepable output to a file
  -oA <basename>: Write output in the three major formats
  -v: Increase verbosity
  -d: Increase debugging level
  <target:host>...

tcpdump @linux,macos: Dump traffic on a network
  -A: Print each packet in ASCII
  -B,--buffer-size <size:number>: Capture buffer size in KiB
  -c <count:number>: Exit after this many packets
  -C <file_size:number>: Rotate the savefile at this size in MB
  -D,--list-interfaces: List available capture interfaces
  -e: Print link-level headers
  -F <file:file>: Read the filter expression from a file
  -G <seconds:number>: Rotate the savefile every N seconds
  -I,--monitor-mode: Put the interface in monitor mode
  -i,--interface <interface:interface>: Listen on this interface
  -K,--dont-verify-checksums: Do not verify checksums
  -L,--list-data-link-types: List the interface's data link types
  -l: Line-buffer stdout
  -n: Do not convert addresses to names
  -nn: Do not convert addresses or ports to names
  -p,--no-promiscuous-mode: Do not use promiscuous mode
  -Q,--direction <direction:{in|out|inout}>: Capture direction
  -q: Quick output; print less protocol info
  -r <file:file>: Read packets from a savefile
  -S,--absolute-tcp-sequence-numbers: Print absolute TCP sequence numbers
  -s,--snapshot-length <snaplen:number>: Bytes of each packet to capture
  -t: Do not print timestamps
  -tttt: Print timestamps with the date
  -U,--packet-buffered: Write each packet as it is saved
  --immediate-mode: Deliver packets immediately
  -v: Verbose output
  -vv: Even more verbose output
  -vvv: Most verbose output
  -W <filecount:number>: Limit the number of rotated files
  -w <file:file>: Write raw packets to a file
  -X: Print packet data in hex and ASCII
  -XX: Print packet data including link header in hex and ASCII
  -y,--linktype <datalinktype>: Data link type to use
  -Z,--relinquish-privileges <user:user>: Drop privileges to this user
  -z <postrotate-command:command>: Run a command after each rotation
  [expression]...

tshark: Dump and analyze network traffic (Wireshark CLI)
  -i,--interface <interface:interface>: Capture on this interface
  -D,--list-interfaces: List capture interfaces
  -f <filter>: Capture filter expression
  -Y,--display-filter <filter>: Display filter expression
  -R,--read-filter <filter>: Read filter for two-pass analysis
  -2: Perform a two-pass analysis
  -r,--read-file <file:file>: Read packets from a file
  -w <file:file>: Write raw packets to a file
  -c <count:number>: Stop after this many packets
  -a,--autostop <cond>: Stop after a duration, size or file count
  -b,--ring-buffer <opt>: Use a ring buffer of capture files
  -s,--snapshot-length <snaplen:number>: Bytes of each packet to capture
  -p,--no-promiscuous-mode: Do not use promiscuous mode
  -I,--monitor-mode: Capture in monitor mode
  -n: Disable all name resolution
  -V: Print the packet details tree
  -x: Print hex and ASCII dump of packet data
  -O <protocols>: Show details only for these protocols
  -T <format:{fields|json|jsonraw|ek|pdml|ps|psml|tabs|text}>: Output format for decoded packets
  -e <field>: Field to print with -T fields
  -E <option>: Field print option, e.g. separator=,
  -P,--print: Print a packet summary while writing a file
  -q: Be more quiet on output
  -l: Flush stdout after each packet
  -z <statistics>: Collect statistics, e.g. io,phs
  -o <pref>: Override a preference
  -v,--version: Print the version and exit

ifconfig @linux,macos: Configure a network interface (legacy)
  -a: Display all interfaces, even if down
  -s: Display a short list
  -v: Be more verbose
  [interface:interface] [setting:{up|down|netmask|broadcast|mtu|promisc|-promisc|arp|-arp|hw|add|del|txqueuelen}] [value]...

route @linux,macos: Show or manipulate the IP routing table (legacy)
  -n: Show numerical addresses
  -e: Use netstat-style output
  -ee: Output a very long line with all parameters
  -v: Be verbose
  -F: Operate on the kernel FIB routing table
  -C: Operate on the kernel routing cache
  -A <family>: Use this address family
  -4: Use IPv4
  -6: Use IPv6
  add: Add a new route
    -net <target>: The target is a network
    -host <target>: The target is a host
    [keyword:{default|netmask|gw|metric|mss|window|irtt|reject|dev}] [value]...
  del: Delete a route
    -net <target>: The target is a network
    -host <target>: The target is a host
    [keyword:{default|netmask|gw|metric|dev}] [value]...

arp @linux,macos: Manipulate the system ARP cache (legacy)
  -a: Show entries in BSD style
  -e: Show entries in Linux style
  -n,--numeric: Show numerical addresses
  -v,--verbose: Be verbose
  -d,--delete <host:host>: Remove an entry
  -s,--set <host:host>: Manually create an entry
  -i,--device <interface:interface>: Select an interface
  -H,--hw-type <type>: Class of entries to check for
  -f,--file <file:file>: Read entries from a file
  [hostname:host]

arping @linux: Send ARP requests to a neighbour host
  -A: Send unsolicited ARP replies
  -b: Send only MAC-level broadcasts
  -c <count:number>: Stop after this many requests
  -D: Duplicate address detection mode
  -f: Finish after the first reply
  -I <interface:interface>: Interface to send requests on
  -q: Quiet output
  -s <source>: Source IP address
  -U: Unsolicited ARP mode to update neighbours
  -w <deadline:number>: Exit after this many seconds
  <destination:host>

ethtool @linux: Query or control network driver and hardware settings
  -i,--driver: Show driver information
  -S,--statistics: Show NIC and driver statistics
  -k,--show-features: Show offload and other features
  -K,--features: Change offload and other features
  -a,--show-pause: Show pause parameters
  -A,--pause: Change pause parameters
  -g,--show-ring: Show RX/TX ring parameters
  -G,--set-ring: Change RX/TX ring parameters
  -c,--show-coalesce: Show coalescing settings
  -C,--coalesce: Change coalescing settings
  -l,--show-channels: Show channel counts
  -L,--set-channels: Change channel counts
  -s,--change: Change speed, duplex, autoneg and more
  -r,--negotiate: Restart autonegotiation
  -p,--identify: Blink the port LED to identify it
  -t,--test: Run adapter self-tests
  -P,--show-permaddr: Show the permanent hardware address
  -m,--dump-module-eeprom,--module-info: Show transceiver module info
  -T,--show-time-stamping: Show time stamping capabilities
  -d,--register-dump: Dump registers
  -e,--eeprom-dump: Dump the EEPROM
  --show-eee: Show Energy-Efficient Ethernet settings
  --set-eee: Change Energy-Efficient Ethernet settings
  <device:interface> [settings]...

iw @linux: Show and manipulate wireless devices
  --version: Show the version
  --debug: Enable netlink debugging
  dev: List wireless devices or act on one
    [device:interface] [command:{info|link|scan|station|set|connect|disconnect|del|interface|survey}] [args]...
  phy: Act on a wireless hardware device
    [phy] [args]...
  list: List wireless hardware capabilities
  reg: Query or set the regulatory domain
    get: Print the current regulatory domain
    set: Set the regulatory domain
      <country>
  event: Monitor events from the kernel
    -t: Print timestamps
    -f: Print full frame details
  help: Show help

iwconfig @linux: Configure a wireless network interface (legacy)
  --version: Show the version
  [interface:interface] [setting:{essid|mode|freq|channel|ap|rate|txpower|key|power|retry}] [value]...

iwlist @linux: Get detailed wireless information (legacy)
  [interface:interface] [command:{scan|scanning|frequency|channel|bitrate|rate|encryption|keys|power|txpower|retry|ap|accesspoints|peers|event}]

telnet: User interface to the TELNET protocol
  -4: Use IPv4 only
  -6: Use IPv6 only
  -8: Use an 8-bit data path
  -a: Attempt automatic login
  -d: Turn on socket debugging
  -E: Disable the escape character
  -e <escapechar>: Set the escape character
  -l <user:user>: User to log in as
  <host:host> [port:port]

ftp @linux,macos: Internet file transfer program
  -p: Use passive mode
  -i: Turn off interactive prompting during transfers
  -n: Do not attempt auto-login
  -v: Verbose mode
  -d: Enable debugging
  -g: Disable filename globbing
  [host:host] [port:port]

socat @linux,macos: Multipurpose bidirectional data relay
  -V: Print the version and exit
  -h: Print help
  -d: Increase verbosity; repeat for more
  -v: Write transferred data to stderr as text
  -x: Write transferred data to stderr as hex
  -b <size:number>: Data transfer block size
  -s: Sloppy mode; continue on errors
  -t <timeout:number>: Seconds to wait after EOF on one side
  -T <timeout:number>: Total inactivity timeout
  -u: Unidirectional mode, left to right
  -U: Unidirectional mode, right to left
  -lf <logfile:file>: Write messages to a log file
  -ls: Write messages to stderr
  -4: Prefer IPv4
  -6: Prefer IPv6
  <address1> <address2>

iperf3: Network bandwidth measurement tool
  -s,--server: Run in server mode
  -c,--client <host:host>: Run in client mode, connecting to host
  -p,--port <port:port>: Server port to listen on or connect to
  -f,--format <format:{k|m|g|t|K|M|G|T}>: Format to report bandwidth in
  -i,--interval <seconds:number>: Seconds between periodic reports
  -t,--time <seconds:number>: Seconds to transmit for
  -n,--bytes <bytes>: Number of bytes to transmit
  -k,--blockcount <blocks:number>: Number of blocks to transmit
  -l,--length <length>: Length of the buffer to read or write
  -P,--parallel <streams:number>: Number of parallel streams
  -R,--reverse: Server sends, client receives
  --bidir: Test in both directions at once
  -u,--udp: Use UDP instead of TCP
  -b,--bitrate <rate>: Target bitrate in bits/sec
  -w,--window <size>: Socket buffer size
  -M,--set-mss <mss:number>: TCP maximum segment size
  -N,--no-delay: Set TCP no-delay
  -C,--congestion <algo>: TCP congestion control algorithm
  -4,--version4: Use IPv4 only
  -6,--version6: Use IPv6 only
  -B,--bind <host>: Bind to this address
  -O,--omit <seconds:number>: Omit the first N seconds
  -T,--title <title>: Prefix every output line with this string
  -Z,--zerocopy: Use a zero-copy method of sending data
  -J,--json: Output in JSON format
  -V,--verbose: More detailed output
  -d,--debug: Emit debugging output
  -D,--daemon: Run the server as a daemon
  -1,--one-off: Handle one client connection, then exit
  -A,--affinity <n>: Set CPU affinity
  --logfile <file:file>: Send output to a log file
  --get-server-output: Get results from the server

nethogs @linux: Net top tool grouping bandwidth by process
  -V: Print the version
  -d <seconds:number>: Delay between refreshes
  -v <mode:{0|1|2|3}>: View mode: KB/s, total KB, total B, total MB
  -t: Trace mode; print one line per update
  -c <count:number>: Number of updates before exiting
  -p: Sniff in promiscuous mode
  -a: Monitor all devices, even loopback
  -s: Sort by sent traffic
  [device:interface]...

iftop @linux,macos: Display bandwidth usage on an interface by host
  -h: Print a summary of usage
  -n: Do not do hostname lookups
  -N: Do not resolve port numbers to service names
  -p: Run in promiscuous mode
  -P: Show ports as well as hosts
  -b: Do not display bar graphs of traffic
  -B: Display bandwidth in bytes
  -i <interface:interface>: Listen on this interface
  -f <filter>: Filter packets with a pcap expression
  -F <net/mask>: Show traffic flows in and out of a network
  -c <config:file>: Use this config file
  -t: Text output mode without ncurses
  -s <seconds:number>: Print one text report after N seconds

dhclient @linux: Dynamic Host Configuration Protocol client
  -4: Use DHCPv4 (default)
  -6: Use DHCPv6
  -r: Release the current lease
  -x: Stop the client without releasing the lease
  -v: Verbose log messages
  -d: Run in the foreground
  -1: Try once to get a lease
  -cf <config:file>: Use this configuration file
  -lf <lease-file:file>: Use this lease database file
  [interface:interface]...

ifup @linux: Bring a network interface up (ifupdown)
  -a,--all: Act on all interfaces marked auto
  -v,--verbose: Show commands as they are executed
  -n,--no-act: Print what would be done without doing it
  --force: Force configuration or deconfiguration
  -i,--interfaces <file:file>: Read interface definitions from file
  --allow <class>: Only act on interfaces in this class
  -X,--exclude <pattern>: Exclude matching interfaces
  [interface:interface]...

ifdown @linux: Take a network interface down (ifupdown)
  -a,--all: Act on all interfaces marked auto
  -v,--verbose: Show commands as they are executed
  -n,--no-act: Print what would be done without doing it
  --force: Force configuration or deconfiguration
  -i,--interfaces <file:file>: Read interface definitions from file
  --allow <class>: Only act on interfaces in this class
  -X,--exclude <pattern>: Exclude matching interfaces
  [interface:interface]...

speedtest-cli: Test internet bandwidth using speedtest.net
  --simple: Show only ping, download and upload
  --json: Output in JSON
  --csv: Output in CSV
  --list: List servers sorted by distance
  --server <id:number>: Test against this server ID
  --share: Generate a shareable results image URL
  --no-download: Do not perform a download test
  --no-upload: Do not perform an upload test
  --secure: Use HTTPS to communicate with servers
  --bytes: Display values in bytes instead of bits

openssl: OpenSSL cryptography and TLS toolkit
  version: Print OpenSSL version information
    -a: Print all information
    -v: Print the version number
    -b: Print the build date
    -o: Print option information
    -f: Print compilation flags
    -p: Print the platform setting
    -d: Print the OPENSSLDIR setting
  req: Create and process certificate requests
    -new: Generate a new certificate request
    -x509: Output a self-signed certificate instead
    -newkey <spec>: Create a new key, e.g. rsa:4096 or ec
    -key <file:file>: Private key to use
    -keyout <file:file>: Write the new private key here
    -nodes: Do not encrypt the private key
    -noenc: Do not encrypt the private key (3.0+)
    -in <file:file>: Input request file
    -out <file:file>: Output file
    -inform <format:{PEM|DER}>: Input format
    -outform <format:{PEM|DER}>: Output format
    -days <n:number>: Days to certify the certificate for
    -subj <subject>: Set the subject, e.g. /CN=example.com
    -addext <ext>: Add an extension, e.g. subjectAltName=DNS:x
    -extensions <section>: Certificate extension section
    -config <file:file>: Use this config file
    -text: Print the request in text form
    -noout: Do not output the encoded request
    -verify: Verify the request signature
    -pubkey: Output the public key
    -batch: Non-interactive mode
    -sha256: Sign with SHA-256
  x509: Display, convert, and sign certificates
    -in <file:file>: Input certificate file
    -out <file:file>: Output file
    -inform <format:{PEM|DER}>: Input format
    -outform <format:{PEM|DER}>: Output format
    -noout: Do not output the encoded certificate
    -text: Print the certificate in text form
    -subject: Print the subject name
    -issuer: Print the issuer name
    -dates: Print the validity dates
    -startdate: Print the notBefore date
    -enddate: Print the notAfter date
    -serial: Print the serial number
    -fingerprint: Print the certificate fingerprint
    -hash: Print the subject name hash
    -pubkey: Print the public key
    -modulus: Print the public key modulus
    -ext <extensions>: Print these extensions
    -checkend <seconds:number>: Check whether it expires within N seconds
    -req: Input is a certificate request
    -signkey <file:file>: Self-sign with this private key
    -CA <file:file>: CA certificate to sign with
    -CAkey <file:file>: CA private key to sign with
    -CAcreateserial: Create the CA serial number file
    -days <n:number>: Days the certificate is valid for
    -extfile <file:file>: File containing extensions
    -extensions <section>: Extension section to use
    -sha256: Sign with SHA-256
  genrsa: Generate an RSA private key
    -out <file:file>: Output file
    -aes256: Encrypt the key with AES-256
    -aes128: Encrypt the key with AES-128
    -des3: Encrypt the key with triple DES
    -passout <arg>: Output file pass phrase source
    [numbits:number]
  genpkey: Generate a private key or parameters
    -algorithm <alg:{RSA|RSA-PSS|EC|X25519|X448|ED25519|ED448}>: Public key algorithm
    -pkeyopt <opt>: Set an algorithm option, e.g. rsa_keygen_bits:4096
    -out <file:file>: Output file
    -outform <format:{PEM|DER}>: Output format
    -pass <arg>: Output file pass phrase source
    -aes256: Encrypt the key with AES-256
    -paramfile <file:file>: Use parameters from a file
    -genparam: Generate parameters instead of a key
    -text: Print the key in text form
  rsa: Process RSA keys
    -in <file:file>: Input file
    -out <file:file>: Output file
    -inform <format:{PEM|DER}>: Input format
    -outform <format:{PEM|DER}>: Output format
    -passin <arg>: Input file pass phrase source
    -passout <arg>: Output file pass phrase source
    -pubin: Read a public key instead of a private key
    -pubout: Output the public key
    -text: Print the key in text form
    -noout: Do not output the encoded key
    -modulus: Print the key modulus
    -check: Check the consistency of the key
    -aes256: Encrypt the output with AES-256
    -traditional: Use the traditional PKCS#1 format
  pkey: Process public or private keys
    -in <file:file>: Input file
    -out <file:file>: Output file
    -inform <format:{PEM|DER}>: Input format
    -outform <format:{PEM|DER}>: Output format
    -passin <arg>: Input file pass phrase source
    -passout <arg>: Output file pass phrase source
    -pubin: Read a public key
    -pubout: Output the public key
    -text: Print the key in text form
    -noout: Do not output the encoded key
    -check: Check the key pair consistency
    -pubcheck: Check the public key
  s_client: Generic TLS client for testing connections
    -connect <host-port>: Host and port to connect to
    -servername <name:host>: Set the TLS SNI host name
    -showcerts: Show the full certificate chain
    -CAfile <file:file>: CA certificates file
    -CApath <dir:dir>: Directory of CA certificates
    -cert <file:file>: Client certificate
    -key <file:file>: Client private key
    -verify <depth:number>: Turn on peer certificate verification
    -verify_return_error: Fail on verification errors
    -verify_hostname <host:host>: Check the peer certificate host name
    -tls1_2: Only use TLS 1.2
    -tls1_3: Only use TLS 1.3
    -alpn <protocols>: Offer these ALPN protocols
    -starttls <protocol:{smtp|pop3|imap|ftp|xmpp|lmtp|nntp|sieve|ldap|postgres|mysql}>: Upgrade a plaintext protocol to TLS
    -proxy <host-port>: Connect via this HTTP proxy
    -brief: Only print a brief summary
    -quiet: Suppress session and certificate info
    -crlf: Translate line feeds to CRLF
    -ign_eof: Do not shut down on end of input
    -msg: Show protocol messages
    -debug: Print extensive debugging output
    -state: Print the SSL session states
    -status: Request an OCSP response
  s_server: Generic TLS server for testing
    -accept <port:port>: Port to listen on
    -port <port:port>: Port to listen on
    -cert <file:file>: Server certificate
    -key <file:file>: Server private key
    -CAfile <file:file>: CA certificates file
    -verify <depth:number>: Request a client certificate
    -www: Respond with a status page to GET /
    -WWW: Serve files from the current directory
    -tls1_2: Only use TLS 1.2
    -tls1_3: Only use TLS 1.3
    -quiet: Suppress session info
    -msg: Show protocol messages
    -debug: Print extensive debugging output
    -state: Print the SSL session states
  dgst: Compute message digests and signatures
    -sha256: Use SHA-256
    -sha512: Use SHA-512
    -sha1: Use SHA-1
    -md5: Use MD5
    -hex: Output the digest as hex
    -binary: Output the digest in binary
    -r: Output in coreutils format
    -c: Print the digest in colon-separated pairs
    -out <file:file>: Output file
    -sign <file:file>: Sign the digest with this private key
    -verify <file:file>: Verify a signature with this public key
    -prverify <file:file>: Verify a signature with this private key
    -signature <file:file>: Signature file to verify
    -hmac <key>: Create a hashed MAC with this key
    -keyform <format:{PEM|DER|ENGINE}>: Key format
    [file:file]...
  enc: Encrypt and decrypt with symmetric ciphers
    -e: Encrypt (default)
    -d: Decrypt
    -in <file:file>: Input file
    -out <file:file>: Output file
    -pass <arg>: Password source, e.g. pass:secret or env:VAR
    -k <password>: Password to derive the key from
    -pbkdf2: Use PBKDF2 key derivation
    -iter <count:number>: PBKDF2 iteration count
    -md <digest>: Digest for key derivation
    -salt: Use a salt in key derivation (default)
    -nosalt: Do not use a salt
    -a,-base64: Base64-encode or decode the data
    -A: Process base64 data on one line
    -K <key>: Raw key in hex
    -iv <iv>: IV in hex
    -p: Print the key and IV used
    -P: Print the key and IV, then exit
    -list: List supported ciphers
    -aes-256-cbc: Use AES-256 in CBC mode
    -aes-256-gcm: Use AES-256 in GCM mode
    -chacha20: Use ChaCha20
  rand: Generate pseudo-random bytes
    -base64: Base64-encode the output
    -hex: Hex-encode the output
    -out <file:file>: Output file
    <num:number>
  verify: Verify certificate chains
    -CAfile <file:file>: Trusted CA certificates file
    -CApath <dir:dir>: Directory of trusted CA certificates
    -untrusted <file:file>: Untrusted intermediate certificates
    -crl_check: Check the leaf certificate against a CRL
    -purpose <purpose:{sslclient|sslserver|nssslserver|smimesign|smimeencrypt|crlsign|any|ocsphelper|timestampsign}>: Intended certificate use
    -verbose: Print extra information
    -show_chain: Display the verified chain
    [cert:file]...
  pkcs12: Create and parse PKCS#12 files
    -export: Create a PKCS#12 file
    -in <file:file>: Input file
    -out <file:file>: Output file
    -inkey <file:file>: Private key file
    -certfile <file:file>: Additional certificates file
    -CAfile <file:file>: CA certificates file
    -chain: Include the certificate chain
    -name <name>: Friendly name for the certificate and key
    -passin <arg>: Input file pass phrase source
    -passout <arg>: Output file pass phrase source
    -nodes: Do not encrypt private keys
    -noenc: Do not encrypt private keys (3.0+)
    -nokeys: Do not output private keys
    -nocerts: Do not output certificates
    -clcerts: Output only client certificates
    -cacerts: Output only CA certificates
    -info: Print info about the file structure
    -legacy: Use legacy encryption algorithms
  ca: Minimal certificate authority application
    -config <file:file>: Use this config file
    -name <section>: CA section to use
    -in <file:file>: Certificate request to sign
    -out <file:file>: Output file
    -cert <file:file>: CA certificate
    -keyfile <file:file>: CA private key
    -days <n:number>: Days to certify the certificate for
    -startdate <date>: Validity start date
    -enddate <date>: Validity end date
    -policy <section>: CA policy to use
    -extensions <section>: Extension section to use
    -extfile <file:file>: File containing extensions
    -selfsign: Sign with the key of the request itself
    -batch: Do not ask questions
    -notext: Do not print the certificate text
    -revoke <file:file>: Revoke a certificate
    -gencrl: Generate a CRL
    -crldays <n:number>: Days before the next CRL is due
  crl: Process certificate revocation lists
    -in <file:file>: Input file
    -out <file:file>: Output file
    -inform <format:{PEM|DER}>: Input format
    -outform <format:{PEM|DER}>: Output format
    -text: Print the CRL in text form
    -noout: Do not output the encoded CRL
    -hash: Print the issuer name hash
    -issuer: Print the issuer name
    -lastupdate: Print the lastUpdate field
    -nextupdate: Print the nextUpdate field
    -fingerprint: Print the CRL fingerprint
    -CAfile <file:file>: Verify the CRL with these CA certs
  ecparam: EC parameter manipulation and generation
    -name <curve>: Use this named curve, e.g. prime256v1
    -genkey: Generate an EC private key
    -list_curves: List all built-in curves
    -in <file:file>: Input file
    -out <file:file>: Output file
    -text: Print the parameters in text form
    -noout: Do not output the encoded parameters
    -check: Validate the parameters
    -param_enc <enc:{named_curve|explicit}>: How parameters are encoded
    -conv_form <form:{compressed|uncompressed|hybrid}>: Point conversion form
  dhparam: Generate and manage DH parameters
    -out <file:file>: Output file
    -in <file:file>: Input file
    -check: Check the parameters
    -text: Print the parameters in text form
    -noout: Do not output the encoded parameters
    -dsaparam: Use DSA-style parameter generation
    -2: Use generator 2
    -5: Use generator 5
    [numbits:number]
  ciphers: List and describe cipher suites
    -v: Verbose listing
    -V: Verbose listing with cipher suite codes
    -s: Only list supported ciphers
    -stdname: Show the standard RFC cipher names
    -tls1_2: List ciphers for TLS 1.2
    -tls1_3: List ciphers for TLS 1.3
    [cipherlist]
  speed: Benchmark algorithm performance
    -multi <n:number>: Run this many operations in parallel
    -seconds <n:number>: Run each benchmark for N seconds
    -bytes <n:number>: Bytes per block for symmetric ciphers
    -elapsed: Measure wall-clock time instead of CPU time
    -evp <algorithm>: Use this EVP cipher or digest
    [algorithm]...
  passwd: Compute password hashes
    -1: Use the MD5-based BSD algorithm
    -5: Use the SHA-256 crypt algorithm
    -6: Use the SHA-512 crypt algorithm
    -apr1: Use the Apache MD5 variant
    -salt <salt>: Use this salt
    -stdin: Read passwords from stdin
    [password]
  base64: Base64 encode or decode
    -d: Decode
    -in <file:file>: Input file
    -out <file:file>: Output file
    -A: Process data on one line
  list: List algorithms and commands
    -commands: List standard commands
    -digest-commands: List message digest commands
    -cipher-commands: List cipher commands
    -digest-algorithms: List message digest algorithms
    -cipher-algorithms: List cipher algorithms
    -public-key-algorithms: List public key algorithms
  errstr: Look up an OpenSSL error code
    <code>...
  prime: Check or generate prime numbers
    -generate: Generate a prime number
    -bits <n:number>: Bit length of the generated prime
    -hex: Use hex numbers
    [number:number]...
  help: Display information about OpenSSL commands
    [command]

gpg: OpenPGP encryption and signing tool
  -s,--sign: Sign a message
  --clear-sign,--clearsign: Make a cleartext signature
  -b,--detach-sign: Make a detached signature
  -e,--encrypt: Encrypt data to recipients
  -c,--symmetric: Encrypt with a passphrase only
  -d,--decrypt: Decrypt data
  --verify: Verify a signature
  -k,--list-keys: List public keys
  -K,--list-secret-keys: List secret keys
  --list-signatures: List keys with their signatures
  --fingerprint: List keys with their fingerprints
  --generate-key,--gen-key: Generate a new key pair
  --full-generate-key,--full-gen-key: Generate a key pair with all options
  --quick-generate-key <user-id>: Quickly generate a new key pair
  --generate-revocation,--gen-revoke <name>: Generate a revocation certificate
  --edit-key <name>: Edit a key interactively
  --delete-keys <name>: Remove keys from the public keyring
  --delete-secret-keys <name>: Remove keys from the secret keyring
  --import: Import or merge keys
  --export: Export keys
  --export-secret-keys: Export secret keys
  --recv-keys <key-ids>: Import keys from a keyserver
  --send-keys <key-ids>: Send keys to a keyserver
  --search-keys <names>: Search the keyserver for keys
  --refresh-keys: Update keys from a keyserver
  --keyserver <name>: Keyserver to use
  --list-packets: List the packet sequence of a message
  --card-status: Show the content of the smart card
  --card-edit: Edit the smart card interactively
  --import-ownertrust: Import owner trust values
  --export-ownertrust: Export owner trust values
  -a,--armor: Create ASCII-armored output
  -o,--output <file:file>: Write output to this file
  -r,--recipient <name>: Encrypt for this user ID
  -u,--local-user <name>: Use this key for signing
  --homedir <dir:dir>: Use this GnuPG home directory
  --batch: Batch mode; never ask
  --yes: Assume yes to most questions
  --passphrase <string>: Use this passphrase
  --pinentry-mode <mode:{default|ask|cancel|error|loopback}>: Pinentry mode
  --trust-model <model:{pgp|classic|tofu|tofu+pgp|direct|always|auto}>: Trust model
  -v,--verbose: Give more information
  -q,--quiet: Be somewhat more quiet
  --version: Print the version
  [file:file]...
