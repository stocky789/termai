# System administration: systemd, firewalls, storage, LVM, users, kernel, hardware, NetworkManager, VPN

%c_sysd:
  -H,--host <host:host>: Operate on a remote host over SSH
  -M,--machine <container>: Operate on a local container
  --no-pager: Do not pipe output into a pager
  -h,--help: Show help
  --version: Show the package version

systemctl @linux: Control the systemd system and service manager
  &use c_sysd
  --user: Talk to the user service manager
  --system: Talk to the system service manager
  -t,--type <type:{service|socket|target|timer|mount|automount|path|slice|scope|device|swap}>: Only show units of this type
  --state <state:{active|inactive|failed|running|exited|dead|enabled|disabled|masked|static}>: Only show units in this state
  -a,--all: Show all loaded units or properties
  -l,--full: Do not ellipsize unit names and output
  --now: Also start or stop the unit when enabling it
  -q,--quiet: Suppress output
  --no-block: Do not wait for the operation to finish
  -f,--force: Force the operation
  -p,--property <name>: Show only this property
  --failed: List units in failed state
  -r,--recursive: Include units of local containers
  -n,--lines <n:number>: Number of journal lines to show
  -o,--output <mode:{short|short-iso|short-precise|verbose|json|json-pretty|cat}>: Journal output format
  --no-legend: Do not print headers and footers
  --runtime: Make changes only until next reboot
  start: Start one or more units
    <unit:service>...
  stop: Stop one or more units
    <unit:service>...
  restart: Restart one or more units
    <unit:service>...
  reload: Reload configuration of one or more units
    <unit:service>...
  try-restart: Restart units if they are running
    <unit:service>...
  reload-or-restart: Reload units if supported, else restart
    <unit:service>...
  try-reload-or-restart: Reload or restart units if running
    <unit:service>...
  status: Show runtime status of units
    [unit:service]...
  show: Show properties of units or the manager
    [unit:service]...
  cat: Show the unit files of units
    <unit:service>...
  enable: Enable units to start at boot
    --now: Also start the units
    <unit:service>...
  disable: Disable units from starting at boot
    --now: Also stop the units
    <unit:service>...
  reenable: Disable and re-enable units
    <unit:service>...
  mask: Mask units so they cannot be started
    --now: Also stop the units
    <unit:service>...
  unmask: Unmask units
    <unit:service>...
  is-active: Check whether units are active
    <unit:service>...
  is-enabled: Check whether units are enabled
    <unit:service>...
  is-failed: Check whether units have failed
    <unit:service>...
  kill: Send a signal to processes of a unit
    -s,--signal <signal:signal>: Signal to send
    --kill-whom <who:{main|control|all}>: Which processes to signal
    <unit:service>...
  clean: Remove configuration, state, cache or log data
    --what <what:{configuration|state|cache|logs|runtime|fdstore|all}>: What to clean
    <unit:service>...
  freeze: Freeze units using the cgroup freezer
    <unit:service>...
  thaw: Unfreeze frozen units
    <unit:service>...
  edit: Edit a drop-in snippet or the full unit file
    --full: Edit the full unit file instead of a drop-in
    --drop-in <name>: Name of the drop-in file
    <unit:service>...
  revert: Revert unit files to vendor versions
    <unit:service>...
  set-property: Set unit properties at runtime
    <unit:service> <property>...
  list-units: List units currently in memory
    [pattern]...
  list-unit-files: List installed unit files
    [pattern]...
  list-timers: List timer units ordered by next elapse
    [pattern]...
  list-sockets: List socket units ordered by listen address
    [pattern]...
  list-dependencies: Show units required or wanted by a unit
    --reverse: Show reverse dependencies
    [unit:service]
  list-jobs: List jobs in progress
  list-machines: List the host and running containers
  daemon-reload: Reload systemd manager configuration
  daemon-reexec: Re-execute the systemd manager
  reset-failed: Reset the failed state of units
    [unit:service]...
  get-default: Show the default boot target
  set-default: Set the default boot target
    <target:service>
  isolate: Start a unit and stop all others
    <unit:service>
  default: Enter the default boot target
  rescue: Enter rescue mode
  emergency: Enter emergency mode
  reboot: Shut down and reboot the system
  poweroff: Shut down and power off the system
  halt: Shut down and halt the system
  suspend: Suspend the system
  hibernate: Hibernate the system
  hybrid-sleep: Hibernate and suspend the system
  kexec: Shut down and reboot via kexec
  show-environment: Dump the manager environment block
  set-environment: Set manager environment variables
    <variable=value>...
  unset-environment: Unset manager environment variables
    <variable>...
  link: Link a unit file into the search path
    <path:file>...
  preset: Reset units to their preset enablement
    <unit:service>...
  preset-all: Reset all units to their preset enablement
  is-system-running: Check whether the system is fully running
  add-wants: Add Wants= dependencies to a target
    <target:service> <unit:service>...
  add-requires: Add Requires= dependencies to a target
    <target:service> <unit:service>...

journalctl @linux: Query the systemd journal
  &use c_sysd
  -u,--unit <unit:service>: Show messages for this unit
  --user-unit <unit:service>: Show messages for this user unit
  -f,--follow: Follow new journal entries
  -n,--lines <n:number>: Show the most recent n entries
  -b,--boot [id]: Show messages from a boot (default current)
  --list-boots: List boots recorded in the journal
  -k,--dmesg: Show only kernel messages
  -p,--priority <level:{emerg|alert|crit|err|warning|notice|info|debug}>: Filter by priority
  -g,--grep <pattern>: Filter messages matching a regex
  --case-sensitive <bool:{true|false}>: Make --grep case sensitive or not
  -S,--since <date>: Show entries since this date
  -U,--until <date>: Show entries until this date
  -o,--output <mode:{short|short-iso|short-iso-precise|short-precise|short-monotonic|short-unix|verbose|export|json|json-pretty|json-sse|json-seq|cat|with-unit}>: Output format
  -r,--reverse: Show newest entries first
  -x,--catalog: Add explanatory help texts
  -e,--pager-end: Jump to the end of the journal in the pager
  -a,--all: Show all fields in full
  -q,--quiet: Suppress informational messages
  -t,--identifier <id>: Show messages with this syslog identifier
  -F,--field <field>: Print all values of a field
  -N,--fields: List all field names in the journal
  --system: Show system service and kernel messages
  --user: Show messages from the current user's services
  -D,--directory <dir:dir>: Read journal files from this directory
  --file <file:file>: Read this journal file
  -m,--merge: Show entries interleaved from all journals
  --utc: Express time in UTC
  --no-hostname: Do not show the hostname field
  --disk-usage: Show total disk usage of journal files
  --vacuum-size <bytes>: Reduce journal files to below this size
  --vacuum-time <time>: Remove journal files older than this
  --vacuum-files <n:number>: Keep at most this many journal files
  --rotate: Rotate journal files
  --flush: Flush /run journal data to /var
  --sync: Write unwritten journal messages to disk
  --verify: Verify journal file consistency
  --list-catalog: List entries in the message catalog
  [match]...

loginctl @linux: Control the systemd login manager
  &use c_sysd
  -a,--all: Show all properties
  -p,--property <name>: Show only this property
  list-sessions: List current sessions
  session-status: Show status of sessions
    [id]...
  show-session: Show properties of sessions
    [id]...
  activate: Activate a session
    [id]
  lock-session: Lock sessions
    [id]...
  unlock-session: Unlock sessions
    [id]...
  lock-sessions: Lock all current sessions
  unlock-sessions: Unlock all current sessions
  terminate-session: Terminate sessions
    <id>...
  kill-session: Send a signal to processes of a session
    -s,--signal <signal:signal>: Signal to send
    <id>...
  list-users: List currently logged in users
  user-status: Show status of users
    [user:user]...
  show-user: Show properties of users
    [user:user]...
  enable-linger: Keep user services running after logout
    [user:user]...
  disable-linger: Stop lingering for users
    [user:user]...
  terminate-user: Terminate all sessions of a user
    <user:user>...
  kill-user: Send a signal to all processes of a user
    -s,--signal <signal:signal>: Signal to send
    <user:user>...
  list-seats: List currently available seats
  seat-status: Show status of seats
    [seat]...

resolvectl @linux: Resolve names and manage systemd-resolved
  &use c_sysd
  -4: Resolve IPv4 addresses only
  -6: Resolve IPv6 addresses only
  -i,--interface <iface:interface>: Resolve via this interface
  -t,--type <type>: Query this DNS record type
  query: Resolve domain names or IP addresses
    <name:host>...
  service: Resolve DNS-SD and SRV services
    <name>...
  status: Show global and per-link DNS settings
    [link:interface]...
  statistics: Show resolver statistics
  reset-statistics: Reset resolver statistics counters
  flush-caches: Flush all local DNS caches
  reset-server-features: Forget learned DNS server features
  dns: Get or set per-interface DNS servers
    [link:interface] [server:host]...
  domain: Get or set per-interface search domains
    [link:interface] [domain]...
  llmnr: Get or set per-interface LLMNR setting
    [link:interface] [mode:{yes|no|resolve}]
  dnssec: Get or set per-interface DNSSEC setting
    [link:interface] [mode:{yes|no|allow-downgrade}]
  dnsovertls: Get or set per-interface DNS-over-TLS setting
    [link:interface] [mode:{yes|no|opportunistic}]
  revert: Revert per-interface DNS configuration
    <link:interface>

networkctl @linux: Query and control systemd-networkd
  &use c_sysd
  -a,--all: Show all links
  -s,--stats: Show link statistics
  -l,--full: Do not ellipsize output
  list: List existing links
    [pattern:interface]...
  status: Show link status
    [pattern:interface]...
  lldp: Show discovered LLDP neighbors
    [pattern:interface]...
  label: Show address labels
  delete: Delete virtual netdevs
    <device:interface>...
  up: Bring devices up
    <device:interface>...
  down: Bring devices down
    <device:interface>...
  renew: Renew DHCP leases
    <device:interface>...
  forcerenew: Trigger DHCP reconfiguration of clients
    <device:interface>...
  reconfigure: Reconfigure network interfaces
    <device:interface>...
  reload: Reload .network and .netdev files

hostnamectl @linux: Query or change the system hostname
  &use c_sysd
  --static: Operate on the static hostname
  --transient: Operate on the transient hostname
  --pretty: Operate on the pretty hostname
  status: Show the current hostname settings
  hostname: Get or set the system hostname
    [name]
  set-hostname: Set the system hostname
    <name>
  icon-name: Get or set the icon name
    [name]
  chassis: Get or set the chassis type
    [type:{desktop|laptop|convertible|server|tablet|handset|watch|embedded|vm|container}]
  deployment: Get or set the deployment environment
    [environment]
  location: Get or set the location string
    [location]

timedatectl @linux: Control the system time and date
  &use c_sysd
  -a,--all: Show all properties
  -p,--property <name>: Show only this property
  --adjust-system-clock: Also update the system clock
  status: Show current time settings
  show: Show properties of systemd-timedated
  set-time: Set the system clock
    <time>
  set-timezone: Set the system time zone
    <timezone>
  list-timezones: List available time zones
  set-local-rtc: Keep the RTC in local time or UTC
    <bool:{yes|no}>
  set-ntp: Enable or disable network time sync
    <bool:{yes|no}>
  timesync-status: Show status of systemd-timesyncd
  show-timesync: Show properties of systemd-timesyncd
  ntp-servers: Set interface-specific NTP servers
    <interface:interface> <server:host>...
  revert: Revert interface-specific NTP settings
    <interface:interface>

localectl @linux: Control the system locale and keyboard layout
  &use c_sysd
  --no-convert: Do not convert keymaps between console and X11
  status: Show current locale and keyboard settings
  set-locale: Set the system locale
    <locale>...
  list-locales: List available locales
  set-keymap: Set the console keyboard mapping
    <map> [toggle-map]
  list-keymaps: List available console keymaps
  set-x11-keymap: Set the X11 and console keyboard mapping
    <layout> [model] [variant] [options]
  list-x11-keymap-models: List known X11 keyboard models
  list-x11-keymap-layouts: List known X11 keyboard layouts
  list-x11-keymap-variants: List known X11 keyboard variants
  list-x11-keymap-options: List known X11 keyboard options

systemd-analyze @linux: Analyze and debug the system manager
  &use c_sysd
  --user: Operate on the user manager
  --system: Operate on the system manager
  time: Print time spent in kernel and userspace at boot
  blame: List units by initialization time
  critical-chain: Print a tree of the time-critical unit chain
    [unit:service]...
  plot: Output an SVG graph of the boot process
  dot: Output a dependency graph in dot format
    [pattern]...
  dump: Output a serialization of the manager state
  verify: Check unit files for correctness
    <file:file>...
  security: Analyze the security settings of services
    [unit:service]...
  calendar: Normalize and evaluate calendar events
    <spec>...
  timespan: Normalize and evaluate time spans
    <span>...
  timestamp: Normalize and evaluate timestamps
    <timestamp>...
  cat-config: Show a config file and its drop-ins
    <file:file>...
  unit-paths: List unit file search paths
  syscall-filter: List system calls in seccomp filter sets
    [set]...
  log-level: Get or set the manager log level
    [level:{emerg|alert|crit|err|warning|notice|info|debug}]

systemd-run @linux: Run a command as a transient systemd unit
  &use c_sysd
  --user: Talk to the user service manager
  -u,--unit <name>: Name of the transient unit
  -p,--property <assignment>: Set a property on the unit
  -d,--same-dir: Inherit the working directory
  -E,--setenv <var=value>: Set an environment variable
  -t,--pty: Connect the command to a pseudo-terminal
  -P,--pipe: Connect stdin, stdout and stderr to the command
  -S,--shell: Start an interactive shell in the unit
  -q,--quiet: Suppress informational messages
  -r,--remain-after-exit: Keep the service around after exit
  --scope: Create a transient scope unit instead of a service
  --wait: Wait until the service stops
  -G,--collect: Unload the unit after it finishes, even if failed
  --on-calendar <spec>: Run on a calendar schedule
  --on-active <time>: Run after this time from now
  --on-boot <time>: Run this long after boot
  --slice <slice>: Place the unit in this slice
  <command:command> [args]...

systemd-tmpfiles @linux: Create, delete and clean up temporary files
  --create: Create files and directories
  --clean: Clean up old files
  --remove: Remove files and directories
  --boot: Also execute boot-only lines
  --user: Execute user configuration
  [config:file]...

hostname @linux,macos: Show or set the system host name
  -f,--fqdn,--long: Show the fully qualified domain name
  -s,--short: Show the short host name
  -d,--domain: Show the DNS domain name
  -i,--ip-address: Show the network addresses of the host
  -I,--all-ip-addresses: Show all addresses of the host
  -F,--file <file:file>: Read the host name from a file
  [name]

# ---------------------------------------------------------------- firewalls

ufw @linux: Uncomplicated firewall
  --dry-run: Show the changes without applying them
  --force: Do not prompt for confirmation
  --version: Show the version
  enable: Enable the firewall at boot and now
  disable: Disable the firewall
  reload: Reload the firewall rules
  reset: Disable and reset to installation defaults
  status: Show firewall status and rules
    [mode:{verbose|numbered}]
  allow: Add an allow rule
    <rule>...
  deny: Add a deny rule
    <rule>...
  reject: Add a reject rule
    <rule>...
  limit: Add a rate-limiting rule
    <rule>...
  delete: Delete a rule by number or specification
    <rule>...
  insert: Insert a rule at a position
    <num:number> <rule>...
  prepend: Insert a rule at the top of the rule set
    <rule>...
  route: Add a routing (forwarding) rule
    <rule>...
  default: Set the default policy
    <policy:{allow|deny|reject}> [direction:{incoming|outgoing|routed}]
  logging: Set the logging level
    <level:{on|off|low|medium|high|full}>
  show: Show firewall reports
    <report:{raw|builtins|before-rules|user-rules|after-rules|logging-rules|listening|added}>
  app: Manage application profiles
    list: List application profiles
    info: Show information about a profile
      <profile>
    update: Update a profile's rules
      <profile>
    default: Set the default application policy
      <policy:{allow|deny|reject|skip}>
  version: Show the ufw version

%c_nft_family:
  [family:{ip|ip6|inet|arp|bridge|netdev}]

nft @linux: Administer nftables packet filtering rules
  -f,--file <file:file>: Read input from a file
  -c,--check: Check commands without applying them
  -a,--handle: Show rule handles in output
  -n,--numeric: Print addresses and ports numerically
  -s,--stateless: Omit stateful information like counters
  -j,--json: Format output in JSON
  -e,--echo: Print what was added or replaced
  -i,--interactive: Read commands from an interactive shell
  -t,--terse: Omit contents of sets
  -y,--numeric-priority: Print chain priorities numerically
  -v,--version: Show the version
  -h,--help: Show help
  list: List tables, chains, sets or the ruleset
    ruleset: List the whole ruleset
      &use c_nft_family
    tables: List all tables
      &use c_nft_family
    table: List a table
      &use c_nft_family
      <table>
    chains: List all chains
      &use c_nft_family
    chain: List a chain
      &use c_nft_family
      <table> <chain>
    sets: List all sets
      &use c_nft_family
    set: List a set
      &use c_nft_family
      <table> <set>
    maps: List all maps
      &use c_nft_family
    counters: List all named counters
      &use c_nft_family
  flush: Remove all rules from a ruleset, table or chain
    ruleset: Remove the whole ruleset
      &use c_nft_family
    table: Remove all chains' rules in a table
      &use c_nft_family
      <table>
    chain: Remove all rules in a chain
      &use c_nft_family
      <table> <chain>
    set: Remove all elements from a set
      &use c_nft_family
      <table> <set>
  add: Add a table, chain, rule, set or element
    table: Add a table
      &use c_nft_family
      <table>
    chain: Add a chain
      &use c_nft_family
      <table> <chain> [spec]...
    rule: Append a rule to a chain
      &use c_nft_family
      <table> <chain> <statement>...
    set: Add a named set
      &use c_nft_family
      <table> <set> [spec]...
    element: Add elements to a set
      &use c_nft_family
      <table> <set> <elements>
    map: Add a named map
      &use c_nft_family
      <table> <map> [spec]...
  create: Create a table or chain, failing if it exists
    table: Create a table
      &use c_nft_family
      <table>
    chain: Create a chain
      &use c_nft_family
      <table> <chain> [spec]...
  insert: Prepend a rule to a chain
    rule: Prepend a rule to a chain
      &use c_nft_family
      <table> <chain> <statement>...
  replace: Replace a rule by handle
    rule: Replace a rule by handle
      &use c_nft_family
      <table> <chain> <statement>...
  delete: Delete a table, chain, rule, set or element
    table: Delete a table
      &use c_nft_family
      <table>
    chain: Delete a chain
      &use c_nft_family
      <table> <chain>
    rule: Delete a rule by handle
      &use c_nft_family
      <table> <chain> <handle>
    set: Delete a set
      &use c_nft_family
      <table> <set>
    element: Delete elements from a set
      &use c_nft_family
      <table> <set> <elements>
  rename: Rename a chain
    chain: Rename a chain
      &use c_nft_family
      <table> <chain> <newname>
  reset: Reset counters or quotas
    counters: Reset all counters
      &use c_nft_family
  monitor: Listen for ruleset change events
    [type:{new|destroy}] [object:{tables|chains|sets|rules|elements|ruleset|trace}]
  describe: Describe an expression and its data type
    <expression>

iptables @linux: Administer IPv4 packet filter rules
  -t,--table <table:{filter|nat|mangle|raw|security}>: Table to operate on
  -A,--append <chain>: Append rules to a chain
  -C,--check <chain>: Check whether a rule exists
  -D,--delete <chain>: Delete rules from a chain
  -I,--insert <chain>: Insert rules into a chain
  -R,--replace <chain>: Replace a rule in a chain
  -L,--list [chain]: List rules in a chain or all chains
  -S,--list-rules [chain]: Print rules as iptables commands
  -F,--flush [chain]: Delete all rules in a chain
  -Z,--zero [chain]: Zero packet and byte counters
  -N,--new-chain <chain>: Create a user-defined chain
  -X,--delete-chain [chain]: Delete a user-defined chain
  -P,--policy <chain>: Set the policy for a built-in chain
  -E,--rename-chain <chain>: Rename a user-defined chain
  -p,--protocol <proto:{tcp|udp|icmp|icmpv6|all}>: Match this protocol
  -s,--source <address>: Match this source address
  -d,--destination <address>: Match this destination address
  -i,--in-interface <iface:interface>: Match packets entering this interface
  -o,--out-interface <iface:interface>: Match packets leaving this interface
  -j,--jump <target>: Target of the rule, e.g. ACCEPT or DROP
  -g,--goto <chain>: Continue processing in this chain
  -m,--match <match>: Use an extended match module
  --dport,--destination-port <port:port>: Match destination port (tcp/udp)
  --sport,--source-port <port:port>: Match source port (tcp/udp)
  -f,--fragment: Match second and further fragments
  -n,--numeric: Print addresses and ports numerically
  -v,--verbose: Verbose output
  -x,--exact: Show exact packet and byte counts
  --line-numbers: Show rule numbers when listing
  -w,--wait [seconds:number]: Wait for the xtables lock
  -c,--set-counters <counters>: Initialize packet and byte counters
  -h,--help: Show help
  -V,--version: Show the version

ip6tables @linux: Administer IPv6 packet filter rules
  &copy iptables

iptables-save @linux: Dump iptables rules to standard output
  -t,--table <table:{filter|nat|mangle|raw|security}>: Dump only this table
  -c,--counters: Include packet and byte counters
  -f,--file <file:file>: Write output to a file

ip6tables-save @linux: Dump ip6tables rules to standard output
  &copy iptables-save

iptables-restore @linux: Restore iptables rules from standard input
  -c,--counters: Restore packet and byte counters
  -n,--noflush: Do not flush existing table contents
  -t,--test: Parse and build the rule set but do not commit
  -T,--table <table:{filter|nat|mangle|raw|security}>: Restore only this table
  -v,--verbose: Print additional debug info
  -w,--wait [seconds:number]: Wait for the xtables lock
  [file:file]

ip6tables-restore @linux: Restore ip6tables rules from standard input
  &copy iptables-restore

firewall-cmd @linux: Control firewalld
  --state: Check whether firewalld is running
  --reload: Reload rules, keeping state information
  --complete-reload: Reload rules, losing state information
  --runtime-to-permanent: Save the runtime config as permanent
  --permanent: Apply changes to the permanent configuration
  --zone <zone>: Zone to operate on
  --get-zones: List predefined zones
  --get-active-zones: List active zones and their interfaces
  --get-default-zone: Print the default zone
  --set-default-zone <zone>: Set the default zone
  --get-zone-of-interface <iface:interface>: Print the zone of an interface
  --get-services: List predefined services
  --list-all: List everything enabled in a zone
  --list-all-zones: List everything enabled in all zones
  --list-services: List services enabled in a zone
  --list-ports: List ports opened in a zone
  --list-rich-rules: List rich rules of a zone
  --list-interfaces: List interfaces bound to a zone
  --list-sources: List sources bound to a zone
  --add-service <service>: Enable a service in a zone
  --remove-service <service>: Disable a service in a zone
  --query-service <service>: Check whether a service is enabled
  --add-port <port/proto>: Open a port, e.g. 8080/tcp
  --remove-port <port/proto>: Close a port
  --query-port <port/proto>: Check whether a port is open
  --add-source <address>: Bind a source address to a zone
  --remove-source <address>: Unbind a source address from a zone
  --add-interface <iface:interface>: Bind an interface to a zone
  --remove-interface <iface:interface>: Unbind an interface from a zone
  --change-interface <iface:interface>: Move an interface to a zone
  --add-masquerade: Enable IPv4 masquerading in a zone
  --remove-masquerade: Disable IPv4 masquerading in a zone
  --add-forward-port <spec>: Add a port forwarding rule
  --remove-forward-port <spec>: Remove a port forwarding rule
  --add-rich-rule <rule>: Add a rich language rule
  --remove-rich-rule <rule>: Remove a rich language rule
  --add-protocol <protocol>: Allow a protocol in a zone
  --remove-protocol <protocol>: Remove an allowed protocol
  --new-zone <zone>: Add a new permanent zone
  --delete-zone <zone>: Delete a permanent zone
  --info-zone <zone>: Print information about a zone
  --info-service <service>: Print information about a service
  --timeout <time>: Enable the setting for a limited time
  --panic-on: Drop all incoming and outgoing packets
  --panic-off: Disable panic mode
  --query-panic: Check whether panic mode is enabled
  --list-all-policies: List all policies
  -q,--quiet: Do not print status messages
  -h,--help: Show help
  -V,--version: Show the version

# ---------------------------------------------------------------- disks and filesystems

lsblk @linux: List block devices
  -a,--all: List empty devices too
  -b,--bytes: Print sizes in bytes
  -d,--nodeps: Do not print slaves or holders
  -f,--fs: Show filesystem information
  -l,--list: Use list format output
  -T,--tree: Use tree format output
  -J,--json: Use JSON output format
  -P,--pairs: Use key="value" output format
  -r,--raw: Use raw output format
  -o,--output <list>: Columns to print, e.g. NAME,SIZE,MOUNTPOINT
  -O,--output-all: Print all columns
  -p,--paths: Print full device paths
  -S,--scsi: Show only SCSI devices
  -t,--topology: Show topology information
  -m,--perms: Show owner, group and mode
  -n,--noheadings: Do not print a header line
  -e,--exclude <list>: Exclude devices by major number
  -x,--sort <column>: Sort output by this column
  -i,--ascii: Use ASCII characters for tree formatting
  [device:path]...

mount @linux: Mount a filesystem
  -a,--all: Mount all filesystems in fstab
  -t,--types <type>: Filesystem type, e.g. ext4 or nfs
  -o,--options <options>: Comma-separated mount options
  -r,--read-only: Mount read-only
  -w,--rw,--read-write: Mount read-write
  -B,--bind: Bind-mount a directory elsewhere
  -R,--rbind: Recursively bind-mount a subtree
  -M,--move: Move a mounted subtree elsewhere
  -L,--label <label>: Mount the partition with this label
  -U,--uuid <uuid>: Mount the partition with this UUID
  -f,--fake: Do everything except the actual mount
  -n,--no-mtab: Mount without writing to /etc/mtab
  -l,--show-labels: Show labels when listing mounts
  -v,--verbose: Verbose mode
  -T,--fstab <path:file>: Use an alternative fstab file
  --make-shared: Mark a mount as shared
  --make-private: Mark a mount as private
  --make-slave: Mark a mount as slave
  --make-rprivate: Recursively mark mounts as private
  [device:path] [mountpoint:dir]

umount @linux: Unmount filesystems
  -a,--all: Unmount all filesystems in /proc/self/mountinfo
  -A,--all-targets: Unmount all mountpoints of the device
  -f,--force: Force an unmount (unreachable NFS)
  -l,--lazy: Detach now, clean up when no longer busy
  -R,--recursive: Recursively unmount the target and submounts
  -r,--read-only: Remount read-only if unmounting fails
  -t,--types <types>: Limit to these filesystem types
  -n,--no-mtab: Unmount without writing to /etc/mtab
  -v,--verbose: Verbose mode
  <target:path>...

findmnt @linux: Find a mounted filesystem
  -A,--all: Print all filesystems
  -l,--list: Use list format output
  -J,--json: Use JSON output format
  -r,--raw: Use raw output format
  -P,--pairs: Use key="value" output format
  -D,--df: Imitate df output
  -o,--output <list>: Columns to print
  -t,--types <types>: Limit to these filesystem types
  -O,--options <list>: Limit to filesystems with these options
  -s,--fstab: Search in /etc/fstab
  -m,--mtab: Search in /etc/mtab
  -k,--kernel: Search in /proc/self/mountinfo
  -S,--source <source:path>: Match this source device
  -T,--target <path:path>: Match this mountpoint or path
  -M,--mountpoint <dir:dir>: Match this mountpoint
  -n,--noheadings: Do not print a header line
  -u,--notruncate: Do not truncate text in columns
  -R,--submounts: Print all submounts of a filesystem
  -f,--first-only: Print the first matching filesystem only
  --real: Print only real filesystems
  --pseudo: Print only pseudo filesystems
  --verify: Verify the fstab file
  [source:path] [target:path]

fdisk @linux: Manipulate disk partition tables
  -l,--list: List partition tables and exit
  -x,--list-details: List partition tables with details
  -b,--sector-size <size:number>: Physical and logical sector size
  -u,--units <unit:{cylinders|sectors}>: Display units
  -t,--type <type:{dos|gpt|sgi|sun}>: Recognize only this partition table type
  -w,--wipe <when:{auto|never|always}>: Wipe signatures from the device
  -W,--wipe-partitions <when:{auto|never|always}>: Wipe signatures from new partitions
  -L,--color <when:{auto|never|always}>: Colorize output
  -n,--noauto-pt: Do not create a default partition table
  -o,--output <list>: Columns to print
  [device:path]...

sfdisk @linux: Script-oriented partition table manipulator
  -l,--list: List partitions of devices
  -d,--dump: Dump partitions in sfdisk input format
  -J,--json: Dump partitions in JSON format
  -s,--show-size: List sizes of partitions
  -V,--verify: Test whether partitions seem correct
  -A,--activate: Set the bootable flag on partitions
  -N,--partno <n:number>: Change only this partition
  -a,--append: Append partitions to an existing table
  -n,--no-act: Do everything except write to the device
  -f,--force: Disable all consistency checking
  -r,--reorder: Renumber partitions by start offset
  -X,--label <type:{dos|gpt}>: Partition table type for new tables
  -b,--backup: Back up sectors before modifying the table
  -q,--quiet: Suppress extra info messages
  --delete: Delete all or specified partitions
  --part-type: Print or change a partition type
  --part-label: Print or change a GPT partition name
  --part-uuid: Print or change a GPT partition UUID
  <device:path> [partno:number]...

parted @linux: Partition manipulation program
  -l,--list: List partition layout on all block devices
  -s,--script: Never prompt for user intervention
  -m,--machine: Display machine-parseable output
  -a,--align <type:{none|cylinder|minimal|optimal}>: Alignment for new partitions
  -f,--fix: Automatically answer fix to exceptions
  -h,--help: Show help
  -v,--version: Show the version
  [device:path] [command:{print|mklabel|mkpart|rm|resizepart|name|set|toggle|unit|align-check|rescue|select|quit}] [args]...

gdisk @linux: Interactive GPT partition table manipulator
  -l: List the partition table and exit
  <device:path>

sgdisk @linux: Command-line GPT partition table manipulator
  -p,--print: Print the partition table
  -n,--new <partnum=start=end>: Create a new partition (partnum:start:end)
  -d,--delete <partnum:number>: Delete a partition
  -t,--typecode <partnum=hexcode>: Change a type code (partnum:hexcode)
  -c,--change-name <partnum=name>: Change a partition name (partnum:name)
  -Z,--zap-all: Destroy GPT and MBR data structures
  -o,--clear: Clear out all partition data
  -e,--move-second-header: Move backup header to the end of disk
  -i,--info <partnum:number>: Show detailed partition info
  -L,--list-types: List known partition types
  -b,--backup <file:file>: Back up the partition table to a file
  -l,--load-backup <file:file>: Restore the partition table from a file
  -R,--replicate <device:path>: Copy the partition table to another disk
  -G,--randomize-guids: Randomize disk and partition GUIDs
  -v,--verify: Verify the disk for problems
  <device:path>

partprobe @linux: Inform the OS of partition table changes
  -d,--dry-run: Do not actually inform the OS
  -s,--summary: Show a summary of devices and partitions
  [device:path]...

wipefs @linux: Wipe filesystem signatures from a device
  -a,--all: Erase all available signatures
  -n,--no-act: Do everything except the actual write
  -f,--force: Force erasure even if the device is in use
  -o,--offset <offset>: Erase the signature at this offset
  -t,--types <list>: Limit to these signature types
  -b,--backup: Back up each signature before erasing
  -J,--json: Use JSON output format
  -q,--quiet: Suppress output messages
  <device:path>...

mkfs @linux: Build a Linux filesystem
  -t,--type <type:{ext2|ext3|ext4|xfs|btrfs|vfat|exfat|ntfs|f2fs}>: Filesystem type to build
  -V,--verbose: Produce verbose output
  <device:path> [blocks:number]

mkfs.ext4,mkfs.ext3,mkfs.ext2,mke2fs @linux: Create an ext2, ext3 or ext4 filesystem
  -L <label>: Set the volume label
  -t <type:{ext2|ext3|ext4}>: Filesystem type to create
  -b <size:number>: Block size in bytes
  -i <bytes:number>: Bytes-per-inode ratio
  -N <count:number>: Number of inodes to create
  -m <percent:number>: Percentage of blocks reserved for root
  -T <usage:{floppy|small|default|big|huge|largefile|largefile4}>: Usage type for tuning parameters
  -O <features>: Filesystem features to enable or disable
  -E <options>: Extended options, e.g. stride=
  -U <uuid>: Set the filesystem UUID
  -j: Create an ext3 journal
  -c: Check the device for bad blocks first
  -F: Force creation even if the device is in use
  -n: Show what would be done without creating
  -q: Quiet execution
  -v: Verbose execution
  <device:path> [blocks:number]

mkfs.xfs @linux: Create an XFS filesystem
  -L <label>: Set the filesystem label
  -f: Force overwrite of an existing filesystem
  -b <options>: Block size options, e.g. size=4096
  -d <options>: Data section options
  -i <options>: Inode options
  -l <options>: Log section options
  -m <options>: Metadata options, e.g. crc=1
  -n <options>: Naming (directory) options
  -K: Do not discard blocks at mkfs time
  -N: Print parameters without creating
  -q: Quiet; do not print parameters
  <device:path>

mkfs.vfat,mkfs.fat,mkdosfs @linux: Create a FAT filesystem
  -F <size:{12|16|32}>: FAT size in bits
  -n <name>: Volume name (label)
  -i <id>: Volume ID as a hex number
  -s <sectors:number>: Sectors per cluster
  -S <size:number>: Logical sector size
  -I: Allow using an entire disk without partitions
  -c: Check the device for bad blocks first
  -v: Verbose execution
  <device:path> [blocks:number]

mkfs.btrfs @linux: Create a btrfs filesystem
  -L,--label <label>: Set the filesystem label
  -d,--data <profile:{single|dup|raid0|raid1|raid1c3|raid1c4|raid5|raid6|raid10}>: Data block group profile
  -m,--metadata <profile:{single|dup|raid0|raid1|raid1c3|raid1c4|raid5|raid6|raid10}>: Metadata block group profile
  -f,--force: Force overwrite of existing filesystems
  -n,--nodesize <size>: Size of b-tree nodes
  -s,--sectorsize <size>: Data block size
  -U,--uuid <uuid>: Set the filesystem UUID
  -O,--features <list>: Filesystem features to enable
  -q,--quiet: Print only errors and warnings
  <device:path>...

mkfs.exfat @linux: Create an exFAT filesystem
  -L,--volume-label <label>: Set the volume label
  -c,--cluster-size <size>: Cluster size
  -f,--full-format: Write zeros to the whole device
  -q,--quiet: Print only error messages
  <device:path>

mkfs.ntfs,mkntfs @linux: Create an NTFS filesystem
  -L,--label <label>: Set the volume label
  -f,--fast,-Q,--quick: Perform a quick format
  -c,--cluster-size <size:number>: Cluster size in bytes
  -F,--force: Force operation on a whole disk or mounted volume
  -n,--no-action: Do not actually write to disk
  -q,--quiet: Quiet execution
  <device:path> [sectors:number]

blkid @linux: Locate and print block device attributes
  -o,--output <format:{full|value|list|device|udev|export}>: Output format
  -s,--match-tag <tag>: Show only this tag, e.g. UUID
  -t,--match-token <NAME=value>: Find devices with a matching token
  -L,--label <label>: Look up a device by label
  -U,--uuid <uuid>: Look up a device by UUID
  -p,--probe: Low-level superblock probing, bypassing cache
  -c,--cache-file <file:file>: Read from this cache file
  -g,--garbage-collect: Remove nonexistent devices from the cache
  -i,--info: Print I/O limits (topology)
  -l,--list-one: Look up only one device
  [device:path]...

fsck @linux: Check and repair a Linux filesystem
  -A: Check all filesystems in fstab
  -C [fd:number]: Display progress bars
  -M: Do not check mounted filesystems
  -N: Show what would be done without doing it
  -P: Check root in parallel with other filesystems
  -R: Skip the root filesystem with -A
  -T: Do not show the title on startup
  -V: Produce verbose output
  -t <fslist>: Filesystem types to check
  -a: Automatically repair without questions
  -n: Make no changes, answer no to all questions
  -y: Answer yes to all questions
  -f: Force checking even if the filesystem seems clean
  [device:path]...

e2fsck,fsck.ext4,fsck.ext3,fsck.ext2 @linux: Check an ext2, ext3 or ext4 filesystem
  -p: Automatically repair without questions
  -n: Open read-only and answer no to all questions
  -y: Answer yes to all questions
  -f: Force checking even if the filesystem seems clean
  -c: Check for bad blocks
  -v: Verbose mode
  -b <superblock:number>: Use an alternative superblock
  -B <blocksize:number>: Block size to search for superblocks
  -C <fd:number>: Write progress information to this fd
  -D: Optimize directories
  -E <options>: Extended options
  -j <journal:path>: Path to the external journal
  -l <file:file>: Add blocks listed in this file as bad
  -t: Print timing statistics
  <device:path>

resize2fs @linux: Resize an ext2, ext3 or ext4 filesystem
  -f: Force the resize, overriding safety checks
  -F: Flush device buffers before resizing
  -M: Shrink the filesystem to the minimum size
  -p: Print progress for each phase
  -P: Print the estimated minimum size and exit
  -z <file:file>: Save an undo file before modifying
  <device:path> [size]

tune2fs @linux: Adjust ext2, ext3 or ext4 filesystem parameters
  -l: List the superblock contents
  -L <label>: Set the volume label
  -U <uuid>: Set the filesystem UUID
  -c <count:number>: Max mounts before a check
  -C <count:number>: Set the current mount count
  -i <interval>: Max time between checks, e.g. 6m
  -m <percent:number>: Percentage of reserved blocks
  -r <count:number>: Number of reserved blocks
  -O <features>: Set or clear filesystem features
  -o <options>: Set or clear default mount options
  -e <behavior:{continue|remount-ro|panic}>: Behavior when errors are detected
  -E <options>: Extended options
  -j: Add an ext3 journal
  -I <size:number>: Change the inode size
  -T <time>: Set the time the filesystem was last checked
  -u <user:user>: User who can use reserved blocks
  -g <group:group>: Group that can use reserved blocks
  <device:path>

dumpe2fs @linux: Dump ext2, ext3 or ext4 filesystem information
  -h: Display only superblock information
  -b: Print blocks reserved as bad
  -x: Print block numbers in hexadecimal
  <device:path>

xfs_growfs @linux: Expand an XFS filesystem
  -d: Grow the data section to the maximum size
  -D <size:number>: Grow the data section to this size
  -l: Grow the log section to the maximum size
  -L <size:number>: Grow the log section to this size
  -m <maxpct:number>: Max percentage of space for inodes
  -n: Print geometry without changing anything
  <mountpoint:dir>

xfs_repair @linux: Repair an XFS filesystem
  -n: No-modify mode; only report problems
  -L: Zero the log (may lose data)
  -v: Verbose output
  -d: Repair a read-only mounted filesystem
  -f: The device is a regular file image
  -l <logdev:path>: External log device
  -m <maxmem:number>: Max memory to use in MB
  -P: Disable prefetching
  -o <subopt>: Advanced suboptions
  <device:path>

xfs_info @linux: Display XFS filesystem geometry
  <target:path>

xfs_admin @linux: Change parameters of an XFS filesystem
  -l: Print the filesystem label
  -u: Print the filesystem UUID
  -L <label>: Set the filesystem label
  -U <uuid>: Set the filesystem UUID
  <device:path>

btrfs @linux: Manage btrfs filesystems
  --version: Show the version
  subvolume: Manage subvolumes
    create: Create a subvolume
      -p,--parents: Create missing parent directories
      <dest:dir>...
    delete: Delete subvolumes
      -c,--commit-after: Wait for the transaction commit at the end
      -R,--recursive: Delete nested subvolumes too
      <subvolume:dir>...
    list: List subvolumes
      -a: Print all subvolumes
      -o: Print only subvolumes below the path
      -p: Print the parent ID
      -s: List only snapshots
      -t: Print the result as a table
      <path:dir>
    show: Show information about a subvolume
      <path:dir>
    snapshot: Create a snapshot of a subvolume
      -r: Make the snapshot read-only
      <source:dir> <dest:dir>
    get-default: Get the default subvolume
      <path:dir>
    set-default: Set the default subvolume
      <subvolid:number> <path:dir>
    sync: Wait until deleted subvolumes are cleaned
      <path:dir>
  filesystem: Manage a btrfs filesystem
    show: Show btrfs filesystems and their devices
      -d,--all-devices: Show all devices
      -m,--mounted: Show only mounted filesystems
      [path:path]
    df: Show allocated space by block group type
      -h,--human-readable: Human-readable sizes
      <path:dir>
    du: Summarize disk usage of files
      -s,--summarize: Display only a total
      <path:path>...
    usage: Show detailed space usage
      -h,--human-readable: Human-readable sizes
      -T: Show data in tabular format
      <path:dir>
    resize: Resize a mounted filesystem
      <size> <path:dir>
    defragment: Defragment files or directories
      -r: Defragment recursively
      -v: Be verbose
      -c,--compress <algo:{zlib|lzo|zstd}>: Compress while defragmenting
      <path:path>...
    label: Get or set the filesystem label
      <device:path> [label]
    sync: Force a sync of the filesystem
      <path:dir>
  balance: Balance block groups across devices
    start: Start a balance
      -d,--data <filters>: Act on data block groups
      -m,--metadata <filters>: Act on metadata block groups
      -s,--system <filters>: Act on system block groups
      -f,--force: Force a reduction of metadata integrity
      --bg,--background: Run in the background
      <path:dir>
    pause: Pause a running balance
      <path:dir>
    cancel: Cancel a running or paused balance
      <path:dir>
    resume: Resume an interrupted balance
      <path:dir>
    status: Show the status of a balance
      <path:dir>
  scrub: Verify checksums of data and metadata
    start: Start a scrub
      -B: Do not run in the background
      -d: Print separate statistics for each device
      -r: Read-only mode
      <path:path>
    cancel: Cancel a running scrub
      <path:path>
    resume: Resume an interrupted scrub
      <path:path>
    status: Show the status of a scrub
      -d: Print separate statistics for each device
      <path:path>
  device: Manage devices of a filesystem
    add: Add devices to a filesystem
      -f,--force: Force overwrite of existing filesystems
      <device:path>... <path:dir>
    remove,delete: Remove devices from a filesystem
      <device:path>... <path:dir>
    stats: Show device I/O error statistics
      -z,--reset: Reset stats after printing
      <path:path>
    scan: Scan devices for btrfs filesystems
      [device:path]...
    usage: Show detailed per-device usage
      <path:dir>
    ready: Check whether all devices are present
      <device:path>
  check: Check a btrfs filesystem (unmounted)
    --repair: Try to repair the filesystem (dangerous)
    --readonly: Run in read-only mode (default)
    -p,--progress: Show progress
    <device:path>
  rescue: Recover a damaged btrfs filesystem
    zero-log: Clear the tree log
      <device:path>
    super-recover: Recover bad superblocks from good copies
      <device:path>
    chunk-recover: Recover the chunk tree
      <device:path>
  restore: Recover files from a damaged filesystem
    -i: Ignore errors
    -v: Verbose
    -s: Restore snapshots too
    -D,--dry-run: Only list files that would be recovered
    <device:path> <path:dir>
  send: Send subvolume data to stdout or a file
    -p <parent:dir>: Send an incremental stream from a parent
    -f <file:file>: Write output to a file
    -v: Be verbose
    <subvolume:dir>...
  receive: Receive subvolumes from stdin or a file
    -f <file:file>: Read input from a file
    -v: Be verbose
    <mount:dir>
  quota: Manage filesystem quota settings
    enable: Enable subvolume quota support
      <path:dir>
    disable: Disable subvolume quota support
      <path:dir>
    rescan: Rescan quota information
      -s,--status: Show rescan status
      -w,--wait: Wait for the rescan to finish
      <path:dir>
  qgroup: Manage quota groups
    show: List quota groups
      -r: Print the max referenced size
      -e: Print the max exclusive size
      <path:dir>
    create: Create a quota group
      <qgroupid> <path:dir>
    destroy: Destroy a quota group
      <qgroupid> <path:dir>
    limit: Set limits on a subvolume quota group
      <size> [qgroupid] <path:dir>
  property: Get or set object properties
    get: Get a property value
      <object:path> [name]
    set: Set a property value
      <object:path> <name> <value>
    list: List available properties
      <object:path>
  replace: Replace a device in a filesystem
    start: Replace a device with a new one
      -f: Force using the target device
      -B: Do not run in the background
      <srcdev:path> <targetdev:path> <path:dir>
    status: Show replace status
      <path:dir>
    cancel: Cancel a running replace
      <path:dir>
  inspect-internal: Query internal filesystem information
  version: Show the btrfs-progs version

# ---------------------------------------------------------------- ZFS

zfs @linux: Configure ZFS datasets
  -?: Show help
  create: Create a dataset or volume
    -p: Create missing parent datasets
    -o <property=value>: Set a property
    -V <size>: Create a volume of this size
    -s: Create a sparse volume
    -u: Do not mount the new filesystem
    <dataset>
  destroy: Destroy a dataset, snapshot or volume
    -r: Recursively destroy all children
    -R: Recursively destroy all dependents, including clones
    -f: Force unmount of any filesystems
    -n: Dry run; do not destroy anything
    -v: Print verbose information
    -p: Print machine-parsable information
    <dataset>
  snapshot,snap: Create snapshots
    -r: Recursively snapshot all descendents
    -o <property=value>: Set a property on the snapshot
    <dataset@snapname>...
  rollback: Roll back a dataset to a snapshot
    -r: Destroy later snapshots
    -R: Destroy later snapshots and their clones
    -f: Force unmount of clone filesystems
    <snapshot>
  clone: Create a clone of a snapshot
    -p: Create missing parent datasets
    -o <property=value>: Set a property
    <snapshot> <dataset>
  promote: Promote a clone so it no longer depends on its origin
    <clone>
  rename: Rename a dataset or snapshot
    -p: Create missing parent datasets
    -r: Recursively rename snapshots
    -f: Force unmount if needed
    -u: Do not remount filesystems
    <dataset> <newname>
  list: List datasets and their properties
    -r: Recursively display children
    -d <depth:number>: Limit recursion depth
    -t <type:{filesystem|volume|snapshot|bookmark|all}>: Dataset types to list
    -o <properties>: Properties to display
    -s <property>: Sort ascending by this property
    -S <property>: Sort descending by this property
    -H: Scripted mode, no headers, tab-separated
    -p: Display numbers in parsable form
    [dataset]...
  get: Display dataset properties
    -r: Recursively display children
    -d <depth:number>: Limit recursion depth
    -H: Scripted mode, no headers
    -p: Display numbers in parsable form
    -o <fields>: Fields to display
    -s <sources>: Limit to these property sources
    -t <type:{filesystem|volume|snapshot|bookmark|all}>: Dataset types to show
    <property> [dataset]...
  set: Set dataset properties
    <property=value>... <dataset>...
  inherit: Clear a property so it inherits from the parent
    -r: Recursively inherit for all children
    -S: Revert to the received value
    <property> <dataset>...
  mount: Mount ZFS filesystems
    -a: Mount all available ZFS filesystems
    -o <options>: Temporary mount options
    -O: Allow mounting over a non-empty directory
    -l: Load keys for encrypted filesystems
    [filesystem]
  unmount,umount: Unmount ZFS filesystems
    -a: Unmount all ZFS filesystems
    -f: Force unmount
    -u: Unload keys for encrypted filesystems
    [filesystem]
  share: Share ZFS filesystems over NFS or SMB
    -a: Share all filesystems
    [filesystem]
  unshare: Unshare ZFS filesystems
    -a: Unshare all filesystems
    [filesystem]
  send: Generate a send stream of a snapshot
    -R: Replicate all descendents and properties
    -i <snapshot>: Send an incremental stream from this snapshot
    -I <snapshot>: Send all intermediary snapshots
    -n: Dry run
    -v: Print verbose information
    -P: Print machine-parsable information
    -w,--raw: Send encrypted data raw
    -c,--compressed: Send compressed blocks as they are
    -L,--large-block: Allow blocks larger than 128KB
    -e,--embed: Use embedded data blocks
    <snapshot>
  receive,recv: Create a snapshot from a send stream
    -F: Force a rollback to the most recent snapshot
    -u: Do not mount the received filesystem
    -v: Print verbose information
    -n: Dry run
    -d: Discard the first element of the sent snapshot name
    -e: Use only the last element of the sent snapshot name
    -s: Allow resuming an interrupted receive
    -o <property=value>: Set a property on the received dataset
    <dataset>
  diff: Show changes between a snapshot and a later one
    -F: Display file type indicators
    -H: Scripted mode
    -t: Display inode change times
    <snapshot> [target]
  hold: Add a user hold to snapshots
    -r: Recursively hold descendent snapshots
    <tag> <snapshot>...
  release: Remove a user hold from snapshots
    -r: Recursively release descendent snapshots
    <tag> <snapshot>...
  holds: List user holds on snapshots
    -r: Recursively list holds
    <snapshot>...
  bookmark: Create a bookmark of a snapshot
    <snapshot> <bookmark>
  allow: Delegate permissions to users
    -u <user:user>: Delegate to this user
    -g <group:group>: Delegate to this group
    -e: Delegate to everyone
    [perms] <dataset>
  unallow: Remove delegated permissions
    -r: Recursively remove permissions
    [perms] <dataset>
  userspace: Show space consumed by each user
    <dataset>
  groupspace: Show space consumed by each group
    <dataset>
  upgrade: Upgrade the on-disk filesystem version
    -a: Upgrade all filesystems
    -r: Upgrade descendent filesystems too
    -v: Display supported versions
    [filesystem]
  load-key: Load the encryption key for datasets
    -a: Load keys for all encryption roots
    -r: Load keys for descendent encryption roots
    -n: Dry run
    -L <keylocation>: Override the key location
    [filesystem]
  unload-key: Unload the encryption key for datasets
    -a: Unload keys for all encryption roots
    -r: Unload keys for descendent encryption roots
    [filesystem]
  change-key: Change the encryption key of a dataset
    -l: Load the key first if not loaded
    -i: Make the dataset inherit its parent's key
    -o <property=value>: Set keylocation, keyformat or pbkdf2iters
    <filesystem>
  version: Display the ZFS userland and kernel versions

zpool @linux: Configure ZFS storage pools
  -?: Show help
  create: Create a new storage pool
    -f: Force use of vdevs even if in use
    -n: Dry run; show the configuration only
    -m <mountpoint:dir>: Mountpoint for the root dataset
    -o <property=value>: Set a pool property, e.g. ashift=12
    -O <property=value>: Set a root filesystem property
    -R <root:dir>: Equivalent to cachefile=none and altroot
    -d: Do not enable any features
    <pool> <vdev>...
  destroy: Destroy a storage pool
    -f: Force unmount of active datasets
    <pool>
  add: Add vdevs to a pool
    -f: Force use of vdevs even if in use
    -n: Dry run
    <pool> <vdev>...
  remove: Remove a device from a pool
    -n: Dry run
    -s: Stop and cancel an in-progress removal
    <pool> <device>...
  attach: Attach a device to an existing vdev (mirror)
    -f: Force use of the device even if in use
    <pool> <device> <new-device>
  detach: Detach a device from a mirror
    <pool> <device>
  replace: Replace a device in a pool
    -f: Force use of the new device even if in use
    <pool> <device> [new-device]
  offline: Take a device offline
    -t: Temporary; revert on reboot
    -f: Force the device into a faulted state
    <pool> <device>...
  online: Bring a device online
    -e: Expand the device to use all available space
    <pool> <device>...
  clear: Clear device errors in a pool
    <pool> [device]...
  status: Show detailed pool health status
    -v: Display verbose data error information
    -x: Only show pools with errors or problems
    -P: Display full device paths
    -L: Display real paths for symlinked vdevs
    -g: Display vdev GUIDs
    -T <format:{u|d}>: Print a timestamp
    [pool]... [interval:number] [count:number]
  list: List pools with health and space usage
    -H: Scripted mode, no headers
    -o <properties>: Properties to display
    -p: Display numbers in parsable form
    -v: Show vdev statistics
    -P: Display full device paths
    -L: Display real paths for symlinked vdevs
    [pool]... [interval:number] [count:number]
  iostat: Show I/O statistics for pools
    -v: Show statistics for each vdev
    -l: Show latency statistics
    -q: Show queue statistics
    -y: Omit the since-boot statistics
    -H: Scripted mode, no headers
    -p: Display numbers in parsable form
    [pool]... [interval:number] [count:number]
  import: Import pools or list importable pools
    -a: Import all pools found
    -d <dir:dir>: Search for devices in this directory
    -f: Force import even if the pool appears active
    -N: Import without mounting filesystems
    -o <property=value>: Set a pool property
    -R <root:dir>: Set an alternate root
    -D: Import a destroyed pool
    -F: Recovery mode; discard the last transactions
    -m: Allow importing with a missing log device
    -l: Request encryption keys for encrypted datasets
    [pool] [newpool]
  export: Export pools from the system
    -a: Export all pools
    -f: Forcefully unmount all datasets
    <pool>...
  scrub: Begin a scrub or resume a paused one
    -s: Stop scrubbing
    -p: Pause scrubbing
    -w: Wait until the scrub has completed
    <pool>...
  resilver: Start a resilver of a device
    <pool>...
  trim: Trim free space in a pool
    -d,--secure: Initiate a secure TRIM
    -c,--cancel: Cancel trimming
    -s,--suspend: Suspend trimming
    -w,--wait: Wait until trimming completes
    <pool> [device]...
  history: Display the command history of pools
    -i: Display internally logged events
    -l: Display log records in long format
    [pool]...
  events: List recent events generated by the kernel
    -v: Print the entire payload of each event
    -f: Follow the log
    -c: Clear all previous events
    [pool]
  get: Get pool properties
    -H: Scripted mode, no headers
    -p: Display numbers in parsable form
    -o <fields>: Fields to display
    <property> [pool]...
  set: Set a pool property
    <property=value> <pool>
  upgrade: Upgrade pools to the latest on-disk version
    -a: Upgrade all pools
    -v: Display supported feature flags
    [pool]...
  labelclear: Remove ZFS label information from a device
    -f: Treat exported or foreign devices as inactive
    <device:path>
  split: Split devices off a mirrored pool into a new pool
    -n: Dry run
    <pool> <newpool> [device]...
  reguid: Generate a new unique identifier for a pool
    <pool>
  reopen: Reopen all vdevs of a pool
    <pool>
  checkpoint: Checkpoint the current state of a pool
    -d,--discard: Discard an existing checkpoint
    <pool>
  initialize: Write to unallocated regions of devices
    -c,--cancel: Cancel initializing
    -s,--suspend: Suspend initializing
    -w,--wait: Wait until initialization completes
    <pool> [device]...
  sync: Force pending data to be written to disk
    [pool]...
  wait: Wait for background activity to stop
    -t <activity>: Activities to wait for
    <pool>
  version: Display the ZFS userland and kernel versions

# ---------------------------------------------------------------- LVM

%c_lvm_common:
  -v,--verbose: Set verbose level
  -q,--quiet: Suppress output and log messages
  -t,--test: Run in test mode without updating metadata
  -d,--debug: Set debug level
  -y,--yes: Answer yes to all prompts
  -h,--help: Show help

%c_lvm_report:
  -o,--options <fields>: Columns to display
  -O,--sort <fields>: Columns to sort by
  -S,--select <selection>: Show only rows matching a selection
  -a,--all: Show all devices, including hidden ones
  --noheadings: Suppress the heading line
  --nosuffix: Suppress unit suffixes on sizes
  --units <unit:{h|H|b|B|s|S|k|K|m|M|g|G|t|T|p|P|e|E}>: Display sizes in these units
  --separator <string>: String to separate columns
  --reportformat <format:{basic|json}>: Report output format
  --readonly: Run without locks, reading metadata only
  -v,--verbose: Set verbose level

pvs @linux: Display information about physical volumes
  &use c_lvm_report
  [pv:path]...

vgs @linux: Display information about volume groups
  &use c_lvm_report
  [vg]...

lvs @linux: Display information about logical volumes
  &use c_lvm_report
  [lv]...

pvdisplay @linux: Display detailed physical volume attributes
  -m,--maps: Show the mapping of extents to logical volumes
  -c,--colon: Generate colon-separated output
  -s,--short: Only display the size
  -C,--columns: Display output in columns like pvs
  -v,--verbose: Set verbose level
  [pv:path]...

vgdisplay @linux: Display detailed volume group attributes
  -c,--colon: Generate colon-separated output
  -s,--short: Give a short listing of volume groups
  -C,--columns: Display output in columns like vgs
  -v,--verbose: Set verbose level
  [vg]...

lvdisplay @linux: Display detailed logical volume attributes
  -m,--maps: Show the mapping of extents to physical volumes
  -c,--colon: Generate colon-separated output
  -C,--columns: Display output in columns like lvs
  -v,--verbose: Set verbose level
  [lv]...

pvcreate @linux: Initialize a disk or partition for LVM
  &use c_lvm_common
  -f,--force: Force creation without confirmation
  -u,--uuid <uuid>: Specify the PV UUID
  -Z,--zero <bool:{y|n}>: Wipe the first sectors of the device
  --dataalignment <size>: Align the start of data to this size
  --metadatasize <size>: Approximate size of the metadata area
  <pv:path>...

pvremove @linux: Remove LVM labels from physical volumes
  &use c_lvm_common
  -f,--force: Force removal (repeat to override checks)
  <pv:path>...

pvresize @linux: Resize a physical volume
  &use c_lvm_common
  --setphysicalvolumesize <size>: Override the automatically detected size
  <pv:path>...

pvmove @linux: Move extents from one physical volume to another
  &use c_lvm_common
  -n,--name <lv>: Move only extents of this logical volume
  -b,--background: Run in the background
  --abort: Abort all in-progress pvmove operations
  -i,--interval <seconds:number>: Report progress at this interval
  <source:path> [dest:path]...

pvscan @linux: List all physical volumes
  -s,--short: Show only the device names
  -u,--uuid: Show UUIDs
  --cache: Update the lvmetad cache
  -v,--verbose: Set verbose level

vgcreate @linux: Create a volume group
  &use c_lvm_common
  -s,--physicalextentsize <size>: Physical extent size, e.g. 4M
  -l,--maxlogicalvolumes <n:number>: Maximum number of logical volumes
  -p,--maxphysicalvolumes <n:number>: Maximum number of physical volumes
  -f,--force: Force overwrite of existing signatures
  <vg> <pv:path>...

vgextend @linux: Add physical volumes to a volume group
  &use c_lvm_common
  -f,--force: Force overwrite of existing signatures
  <vg> <pv:path>...

vgreduce @linux: Remove physical volumes from a volume group
  &use c_lvm_common
  -a,--all: Remove all empty physical volumes
  --removemissing: Remove all missing physical volumes
  -f,--force: Force removal of missing PVs
  <vg> [pv:path]...

vgremove @linux: Remove volume groups
  &use c_lvm_common
  -f,--force: Remove logical volumes without confirmation
  <vg>...

vgrename @linux: Rename a volume group
  &use c_lvm_common
  <old> <new>

vgchange @linux: Change attributes of volume groups
  &use c_lvm_common
  -a,--activate <mode:{y|n|ay}>: Activate or deactivate logical volumes
  -u,--uuid: Generate a new random UUID
  -x,--resizeable <bool:{y|n}>: Allow or disallow adding PVs
  --refresh: Reload metadata for active LVs
  [vg]...

vgscan @linux: Search for all volume groups
  --mknodes: Create missing device nodes
  -v,--verbose: Set verbose level

lvcreate @linux: Create a logical volume
  &use c_lvm_common
  -L,--size <size>: Size of the new LV, e.g. 10G
  -l,--extents <extents>: Size in extents, e.g. 100%FREE
  -n,--name <name>: Name of the new LV
  -s,--snapshot: Create a snapshot of an existing LV
  -T,--thin: Create a thin LV or thin pool
  -V,--virtualsize <size>: Virtual size of a thin or sparse LV
  -i,--stripes <n:number>: Number of stripes
  -I,--stripesize <size>: Size of each stripe
  -m,--mirrors <n:number>: Number of mirror images
  --type <type:{linear|striped|snapshot|mirror|raid0|raid1|raid4|raid5|raid6|raid10|thin|thin-pool|cache|cache-pool|writecache|vdo}>: Logical volume type
  -Z,--zero <bool:{y|n}>: Zero the first 4KiB of the new LV
  -W,--wipesignatures <bool:{y|n}>: Wipe signatures on the new LV
  -a,--activate <mode:{y|n|ay}>: Activation of the new LV
  <vg-or-origin> [pv:path]...

lvextend @linux: Add space to a logical volume
  &use c_lvm_common
  -L,--size <size>: New size, or +size to add
  -l,--extents <extents>: New size in extents, e.g. +100%FREE
  -r,--resizefs: Resize the filesystem too
  -n,--nofsck: Do not run fsck before resizing the filesystem
  -i,--stripes <n:number>: Number of stripes for the extension
  -f,--force: Do not prompt for confirmation
  <lv:path> [pv:path]...

lvreduce @linux: Reduce the size of a logical volume
  &use c_lvm_common
  -L,--size <size>: New size, or -size to remove
  -l,--extents <extents>: New size in extents
  -r,--resizefs: Resize the filesystem too
  -n,--nofsck: Do not run fsck before resizing the filesystem
  -f,--force: Do not prompt for confirmation
  <lv:path>

lvresize @linux: Resize a logical volume
  &use c_lvm_common
  -L,--size <size>: New size, or +/-size to change by
  -l,--extents <extents>: New size in extents
  -r,--resizefs: Resize the filesystem too
  -n,--nofsck: Do not run fsck before resizing the filesystem
  -f,--force: Do not prompt for confirmation
  <lv:path> [pv:path]...

lvremove @linux: Remove logical volumes
  &use c_lvm_common
  -f,--force: Remove active LVs without confirmation
  -S,--select <selection>: Remove LVs matching a selection
  <lv:path>...

lvrename @linux: Rename a logical volume
  &use c_lvm_common
  <vg> <old> <new>

lvchange @linux: Change attributes of a logical volume
  &use c_lvm_common
  -a,--activate <mode:{y|n|ay}>: Activate or deactivate the LV
  -p,--permission <perm:{r|rw}>: Set read-only or read-write access
  --refresh: Reload metadata for the LV
  <lv:path>...

lvscan @linux: List all logical volumes
  -a,--all: Show all LVs, including internal ones
  -v,--verbose: Set verbose level

lvconvert @linux: Change logical volume type or layout
  &use c_lvm_common
  --type <type:{linear|striped|snapshot|mirror|raid0|raid1|raid4|raid5|raid6|raid10|thin|thin-pool|cache|cache-pool|writecache|vdo}>: Convert to this LV type
  -m,--mirrors <n:number>: Number of mirror images
  --merge: Merge a snapshot back into its origin
  --repair: Replace failed PVs in a RAID or mirror LV
  <lv:path> [pv:path]...

# ---------------------------------------------------------------- RAID, SMART, encryption, loop, swap

mdadm @linux: Manage Linux software RAID arrays
  -A,--assemble: Assemble a pre-existing array
  -B,--build: Build an array without per-device superblocks
  -C,--create: Create a new array
  -F,--monitor: Monitor arrays and act on state changes
  -G,--grow: Change the size or shape of an active array
  -I,--incremental: Add a single device to an appropriate array
  -D,--detail: Print details of active arrays
  -E,--examine: Print the superblock of component devices
  -Q,--query: Examine a device for md information
  -S,--stop: Deactivate an array
  -a,--add: Hot-add devices to an array
  -r,--remove: Remove failed or spare devices
  -f,--fail: Mark devices as faulty
  --re-add: Re-add a previously removed device
  --replace: Mark devices for replacement
  -l,--level <level:{linear|raid0|0|raid1|1|raid4|4|raid5|5|raid6|6|raid10|10}>: RAID level
  -n,--raid-devices <n:number>: Number of active devices
  -x,--spare-devices <n:number>: Number of spare devices
  -c,--chunk <size>: Chunk size in kibibytes
  -e,--metadata <version:{0.90|1.0|1.1|1.2|default|ddf|imsm}>: Superblock metadata format
  -N,--name <name>: Name for the array
  -z,--size <size>: Space to use from each device
  --bitmap <type>: Write-intent bitmap, e.g. internal or none
  -s,--scan: Scan config files or /proc/mdstat for info
  --brief: Print less detail
  -v,--verbose: Be more verbose
  -q,--quiet: Avoid printing purely informative messages
  -R,--run: Start the array even if not all devices are present
  -o,--readonly: Mark the array as read-only
  -w,--readwrite: Mark the array as read-write
  --assume-clean: Skip the initial resync
  --zero-superblock: Erase md superblocks on devices
  -W,--wait: Wait for resync or recovery to finish
  --force: Force the operation
  [md-device:path] [devices:path]...

smartctl @linux,macos: Control and monitor S.M.A.R.T. disk data
  -a,--all: Print all SMART information
  -x,--xall: Print all SMART and non-SMART information
  -i,--info: Print device identity information
  -H,--health: Print the overall health self-assessment
  -c,--capabilities: Print SMART capabilities
  -A,--attributes: Print vendor-specific SMART attributes
  -l,--log <type:{error|selftest|selective|directory|xerror|xselftest|scttemp|scterc|devstat|ssd}>: Print a SMART log
  -t,--test <test:{offline|short|long|conveyance|select|pending|vendor}>: Run a self-test
  -X,--abort: Abort a running self-test
  -C,--captive: Run the self-test in captive (foreground) mode
  -s,--smart <state:{on|off}>: Enable or disable SMART
  -o,--offlineauto <state:{on|off}>: Toggle automatic offline testing
  -S,--saveauto <state:{on|off}>: Toggle attribute autosave
  -d,--device <type:{auto|ata|scsi|sat|nvme|usbjmicron|usbsunplus|test}>: Device type
  -j,--json: Print output in JSON format
  -q,--quietmode <mode:{errorsonly|silent|noserial}>: Reduce output
  -n,--nocheck <mode:{never|sleep|standby|idle}>: Skip check if in low-power mode
  --scan: Scan for devices
  --scan-open: Scan for devices and try to open each
  -h,--help: Show help
  -V,--version: Show the version
  <device:path>

cryptsetup @linux: Manage dm-crypt and LUKS encrypted volumes
  -v,--verbose: Print more information
  --debug: Print debugging information
  -q,--batch-mode: Do not ask for confirmation
  -d,--key-file <file:file>: Read the passphrase from a file
  --type <type:{luks|luks1|luks2|plain|loopaes|tcrypt|bitlk}>: Device type
  --header <file:file>: Use a detached LUKS header
  --version: Show the version
  open: Open an encrypted device as a mapping
    -r,--readonly: Set up a read-only mapping
    --allow-discards: Allow discard (TRIM) requests
    -S,--key-slot <slot:number>: Use only this key slot
    <device:path> <name>
  close,luksClose,remove: Remove an existing mapping
    <name>
  status: Report the status of a mapping
    <name>
  resize: Resize an active mapping
    --size <sectors:number>: New size in sectors
    <name>
  luksFormat: Initialize a LUKS partition
    -c,--cipher <cipher>: Cipher, e.g. aes-xts-plain64
    -s,--key-size <bits:number>: Key size in bits
    -h,--hash <hash>: Hash for key derivation
    -i,--iter-time <ms:number>: PBKDF iteration time in ms
    --pbkdf <type:{pbkdf2|argon2i|argon2id}>: Key derivation function
    --label <label>: Set the LUKS2 label
    -y,--verify-passphrase: Ask for the passphrase twice
    --use-random: Use /dev/random for key generation
    <device:path> [key-file:file]
  luksOpen: Open a LUKS device as a mapping
    --allow-discards: Allow discard (TRIM) requests
    -r,--readonly: Set up a read-only mapping
    <device:path> <name>
  luksAddKey: Add a new passphrase or key
    -S,--key-slot <slot:number>: Key slot to use
    <device:path> [key-file:file]
  luksRemoveKey: Remove a passphrase or key
    <device:path> [key-file:file]
  luksChangeKey: Change an existing passphrase or key
    <device:path> [key-file:file]
  luksKillSlot: Wipe a key slot
    <device:path> <slot:number>
  luksDump: Dump the LUKS header information
    --dump-master-key,--dump-volume-key: Include the volume key (sensitive)
    <device:path>
  luksUUID: Print or set the UUID of a LUKS device
    --uuid <uuid>: Set this UUID
    <device:path>
  isLuks: Check whether a device is a LUKS device
    <device:path>
  luksHeaderBackup: Back up the LUKS header and key slots
    --header-backup-file <file:file>: File to write the backup to
    <device:path>
  luksHeaderRestore: Restore the LUKS header and key slots
    --header-backup-file <file:file>: File to restore from
    <device:path>
  luksSuspend: Suspend an active device and wipe the key
    <name>
  luksResume: Resume a suspended device
    <name>
  luksConvertKey: Convert a key slot to new PBKDF parameters
    <device:path>
  reencrypt: Re-encrypt a LUKS device in place
    <device:path>
  erase: Erase all key slots
    <device:path>
  convert: Convert between LUKS1 and LUKS2 formats
    <device:path>
  benchmark: Benchmark ciphers and key derivation
    -c,--cipher <cipher>: Benchmark only this cipher

losetup @linux: Set up and control loop devices
  -a,--all: Show the status of all loop devices
  -f,--find: Find the first unused loop device
  -d,--detach: Detach loop devices
  -D,--detach-all: Detach all associated loop devices
  -P,--partscan: Scan the partition table on the loop device
  -r,--read-only: Set up a read-only loop device
  -o,--offset <offset:number>: Start at this offset in the file
  --sizelimit <size:number>: Limit the device to this many bytes
  -b,--sector-size <size:number>: Logical sector size
  -c,--set-capacity: Resize the device to the backing file size
  -j,--associated <file:file>: List devices associated with a file
  -l,--list: List info about loop devices
  -J,--json: Use JSON output with --list
  -O,--output <list>: Columns to print with --list
  -n,--noheadings: Do not print headings with --list
  --show: Print the device name after setup
  --direct-io <state:{on|off}>: Open the backing file with O_DIRECT
  [loopdev:path] [file:file]

swapon @linux: Enable devices and files for swapping
  -a,--all: Enable all swap devices in fstab
  -s,--summary: Display a swap usage summary (deprecated)
  --show: Display a table of swap areas
  -p,--priority <n:number>: Set the swap priority
  -d,--discard: Enable swap discards
  -e,--ifexists: Silently skip devices that do not exist
  -f,--fixpgsz: Reinitialize if the page size mismatches
  -L <label>: Use the partition with this label
  -U <uuid>: Use the partition with this UUID
  --bytes: Display sizes in bytes with --show
  --noheadings: Do not print headings with --show
  -v,--verbose: Be verbose
  [device:path]...

swapoff @linux: Disable devices and files for swapping
  -a,--all: Disable all swap devices
  -L <label>: Use the partition with this label
  -U <uuid>: Use the partition with this UUID
  -v,--verbose: Be verbose
  [device:path]...

mkswap @linux: Set up a Linux swap area
  -L,--label <label>: Set a label for the swap area
  -U,--uuid <uuid>: Set the UUID of the swap area
  -c,--check: Check the device for bad blocks first
  -f,--force: Proceed even if the command is stupid
  -p,--pagesize <size:number>: Page size to use
  <device:path> [size:number]

# ---------------------------------------------------------------- users, groups, privileges

useradd @linux: Create a new user
  -b,--base-dir <dir:dir>: Base directory for the home directory
  -c,--comment <comment>: GECOS field, e.g. the full name
  -d,--home-dir <dir:dir>: Home directory of the new user
  -D,--defaults: Print or change default useradd settings
  -e,--expiredate <date>: Date the account will be disabled
  -f,--inactive <days:number>: Days after password expiry until disabled
  -g,--gid <group:group>: Primary group of the new user
  -G,--groups <groups>: Supplementary groups, comma-separated
  -k,--skel <dir:dir>: Skeleton directory to copy files from
  -K,--key <key=value>: Override /etc/login.defs defaults
  -l,--no-log-init: Do not add the user to lastlog and faillog
  -m,--create-home: Create the home directory
  -M,--no-create-home: Do not create the home directory
  -N,--no-user-group: Do not create a group with the same name
  -o,--non-unique: Allow a duplicate (non-unique) UID
  -p,--password <hash>: Encrypted password for the account
  -r,--system: Create a system account
  -R,--root <dir:dir>: Apply changes in this chroot directory
  -s,--shell <shell:file>: Login shell of the new user
  -u,--uid <uid:number>: User ID of the new account
  -U,--user-group: Create a group with the same name
  <login>

usermod @linux: Modify a user account
  -a,--append: Append to supplementary groups (use with -G)
  -c,--comment <comment>: New GECOS field value
  -d,--home <dir:dir>: New home directory
  -e,--expiredate <date>: Date the account will be disabled
  -f,--inactive <days:number>: Days after password expiry until disabled
  -g,--gid <group:group>: New primary group
  -G,--groups <groups>: Supplementary groups, comma-separated
  -l,--login <name>: New login name
  -L,--lock: Lock the user's password
  -U,--unlock: Unlock the user's password
  -m,--move-home: Move home directory contents (use with -d)
  -o,--non-unique: Allow a duplicate (non-unique) UID
  -p,--password <hash>: New encrypted password
  -R,--root <dir:dir>: Apply changes in this chroot directory
  -s,--shell <shell:file>: New login shell
  -u,--uid <uid:number>: New user ID
  <login:user>

userdel @linux: Delete a user account
  -f,--force: Remove even if the user is logged in
  -r,--remove: Remove the home directory and mail spool
  -R,--root <dir:dir>: Apply changes in this chroot directory
  <login:user>

groupadd @linux: Create a new group
  -f,--force: Exit successfully if the group already exists
  -g,--gid <gid:number>: Group ID of the new group
  -K,--key <key=value>: Override /etc/login.defs defaults
  -o,--non-unique: Allow a duplicate (non-unique) GID
  -p,--password <hash>: Encrypted password for the group
  -r,--system: Create a system group
  -R,--root <dir:dir>: Apply changes in this chroot directory
  <group>

groupdel @linux: Delete a group
  -f,--force: Delete even if it is a user's primary group
  -R,--root <dir:dir>: Apply changes in this chroot directory
  <group:group>

groupmod @linux: Modify a group definition
  -g,--gid <gid:number>: New group ID
  -n,--new-name <name>: New group name
  -o,--non-unique: Allow a duplicate (non-unique) GID
  -p,--password <hash>: New encrypted password
  -R,--root <dir:dir>: Apply changes in this chroot directory
  <group:group>

gpasswd @linux: Administer /etc/group and /etc/gshadow
  -a,--add <user:user>: Add a user to the group
  -d,--delete <user:user>: Remove a user from the group
  -r,--remove-password: Remove the group password
  -R,--restrict: Restrict access to group members
  -M,--members <users>: Set the list of group members
  -A,--administrators <users>: Set the list of administrators
  <group:group>

passwd @linux,macos: Change user password
  -a,--all: Report status for all users (with -S)
  -d,--delete: Delete the password (make it empty)
  -e,--expire: Expire the password immediately
  -i,--inactive <days:number>: Disable the account after password expiry
  -k,--keep-tokens: Change only expired passwords
  -l,--lock: Lock the password
  -u,--unlock: Unlock the password
  -n,--mindays <days:number>: Minimum days between password changes
  -x,--maxdays <days:number>: Maximum days a password is valid
  -w,--warndays <days:number>: Days of warning before expiry
  -q,--quiet: Quiet mode
  -S,--status: Display account status information
  -R,--root <dir:dir>: Apply changes in this chroot directory
  [login:user]

chage @linux: Change user password expiry information
  -d,--lastday <date>: Set the date of the last password change
  -E,--expiredate <date>: Date the account will expire
  -I,--inactive <days:number>: Days after expiry until locked
  -l,--list: Show account aging information
  -m,--mindays <days:number>: Minimum days between password changes
  -M,--maxdays <days:number>: Maximum days a password is valid
  -W,--warndays <days:number>: Days of warning before expiry
  -R,--root <dir:dir>: Apply changes in this chroot directory
  <login:user>

chpasswd @linux: Update passwords in batch mode from stdin
  -c,--crypt-method <method:{NONE|DES|MD5|SHA256|SHA512|YESCRYPT}>: Encryption method
  -e,--encrypted: Supplied passwords are already encrypted
  -m,--md5: Use MD5 encryption
  -s,--sha-rounds <rounds:number>: Number of SHA rounds
  -R,--root <dir:dir>: Apply changes in this chroot directory

id @linux,macos: Print user and group IDs
  -u,--user: Print only the effective user ID
  -g,--group: Print only the effective group ID
  -G,--groups: Print all group IDs
  -n,--name: Print names instead of numbers
  -r,--real: Print the real ID instead of the effective ID
  -z,--zero: Delimit entries with NUL characters
  -Z,--context: Print only the security context
  [user:user]...

groups @linux,macos: Print the groups a user is in
  [user:user]...

whoami @linux,macos: Print the effective user name

getent @linux: Get entries from administrative databases
  -s,--service <config>: Use this service configuration
  -i,--no-idn: Disable IDN encoding
  <database:{passwd|group|shadow|gshadow|hosts|ahosts|ahostsv4|ahostsv6|services|protocols|networks|netgroup|aliases|ethers|rpc|initgroups}> [key]...

sudo !wrap @linux,macos: Execute a command as another user
  -u,--user <user:user>: Run the command as this user
  -g,--group <group:group>: Run the command with this primary group
  -i,--login: Run a login shell as the target user
  -s,--shell: Run the shell from $SHELL
  -E,--preserve-env: Preserve the user's environment
  -H,--set-home: Set HOME to the target user's home
  -k,--reset-timestamp: Invalidate cached credentials
  -K,--remove-timestamp: Remove cached credentials entirely
  -l,--list: List the user's allowed commands
  -v,--validate: Refresh cached credentials without a command
  -b,--background: Run the command in the background
  -n,--non-interactive: Never prompt for a password
  -S,--stdin: Read the password from standard input
  -e,--edit: Edit files instead of running a command
  -A,--askpass: Use a helper program to read the password
  -p,--prompt <prompt>: Use a custom password prompt
  -D,--chdir <dir:dir>: Run the command in this directory
  -h,--host <host:host>: Run the command on this host (plugin-dependent)
  --help: Show help
  -V,--version: Show the version
  [command:command] [args]...

su @linux,macos: Run a command with a substitute user and group ID
  -l,--login: Start a login shell
  -c,--command <command:command>: Pass a single command to the shell
  -s,--shell <shell:file>: Run this shell
  -m,-p,--preserve-environment: Preserve the environment
  -g,--group <group:group>: Primary group (root only)
  -G,--supp-group <group:group>: Supplementary group (root only)
  -P,--pty: Create a new pseudo-terminal
  -w,--whitelist-environment <list>: Do not reset these variables
  [user:user]

visudo @linux,macos: Edit the sudoers file safely
  -c,--check: Check the sudoers file for syntax errors
  -f,--file <file:file>: Edit or check this sudoers file
  -q,--quiet: Less verbose syntax error messages
  -s,--strict: Enable strict checking
  -V,--version: Show the version

sudoedit @linux,macos: Edit files as another user
  -u,--user <user:user>: Edit as this user
  -g,--group <group:group>: Edit with this primary group
  <file:file>...

who @linux,macos: Show who is logged on
  -a,--all: Same as -b -d --login -p -r -t -T -u
  -b,--boot: Time of last system boot
  -d,--dead: Print dead processes
  -H,--heading: Print a line of column headings
  -l,--login: Print system login processes
  -p,--process: Print active processes spawned by init
  -q,--count: All login names and number of users
  -r,--runlevel: Print the current runlevel
  -t,--time: Print the last system clock change
  -T,-w,--mesg: Show the user's message status
  -u,--users: List users logged in with idle time
  [file:file]

w @linux,macos: Show who is logged on and what they are doing
  -h,--no-header: Do not print the header
  -s,--short: Use the short format
  -f,--from: Toggle printing the from (remote host) field
  -i,--ip-addr: Display IP addresses instead of hostnames
  -o,--old-style: Old-style output
  -u,--no-current: Ignore the current process username
  [user:user]

last @linux,macos: Show a listing of last logged in users
  -n,--limit <n:number>: Show this many lines
  -a,--hostlast: Display the hostname in the last column
  -d,--dns: Translate IP addresses into hostnames
  -i,--ip: Display IP addresses
  -F,--fulltimes: Print full login and logout times
  -w,--fullnames: Display full user and domain names
  -x,--system: Show shutdown and runlevel changes
  -s,--since <time>: Show records since this time
  -t,--until <time>: Show records until this time
  -p,--present <time>: Show users present at this time
  -R,--nohostname: Do not display the hostname field
  -f,--file <file:file>: Use this file instead of wtmp
  [user:user]...

lastb @linux: Show a listing of bad login attempts
  &copy last

lastlog @linux: Report the most recent login of all users
  -u,--user <user:user>: Show the record for this user
  -b,--before <days:number>: Only records older than this many days
  -t,--time <days:number>: Only records more recent than this many days

crontab @linux,macos: Maintain crontab files for individual users
  -e: Edit the current crontab
  -l: Display the current crontab
  -r: Remove the current crontab
  -i: Prompt before removing the crontab
  -u <user:user>: Operate on this user's crontab
  [file:file]

at @linux,macos: Queue a job for later execution
  -f <file:file>: Read the job from a file
  -m: Send mail when the job completes
  -M: Never send mail
  -q <queue>: Use this queue
  -t <time>: Run the job at this time ([[CC]YY]MMDDhhmm)
  -l: List pending jobs (same as atq)
  -d,-r: Delete jobs (same as atrm)
  -c: Print jobs to standard output
  -v: Show the time the job will run
  -V: Print the version
  [time]...

atq @linux,macos: List pending at jobs
  -q <queue>: Use this queue
  -V: Print the version

atrm @linux,macos: Delete queued at jobs
  <job:number>...

batch @linux,macos: Run commands when system load permits
  -f <file:file>: Read the job from a file
  -m: Send mail when the job completes
  -q <queue>: Use this queue

# ---------------------------------------------------------------- power and system info

shutdown @linux,macos: Halt, power off or reboot the machine
  -H,--halt: Halt the machine
  -P,--poweroff: Power off the machine (default)
  -r,--reboot: Reboot the machine
  -h: Same as --poweroff unless --halt is given
  -k: Only send the wall message
  -c: Cancel a pending shutdown
  --no-wall: Do not send a wall message
  --show: Show a pending shutdown
  [time] [message]...

%c_halt:
  -f,--force: Do not contact the init system
  -w,--wtmp-only: Only write a wtmp shutdown entry
  -d,--no-wtmp: Do not write a wtmp entry
  --no-wall: Do not send a wall message
  --halt: Halt the machine
  -p,--poweroff: Power off the machine
  --reboot: Reboot the machine

reboot @linux,macos: Reboot the machine
  &use c_halt

poweroff @linux: Power off the machine
  &use c_halt

halt @linux,macos: Halt the machine
  &use c_halt

uname @linux,macos: Print system information
  -a,--all: Print all information
  -s,--kernel-name: Print the kernel name
  -n,--nodename: Print the network node hostname
  -r,--kernel-release: Print the kernel release
  -v,--kernel-version: Print the kernel version
  -m,--machine: Print the machine hardware name
  -p,--processor: Print the processor type
  -i,--hardware-platform: Print the hardware platform
  -o,--operating-system: Print the operating system

uptime @linux,macos: Tell how long the system has been running
  -p,--pretty: Show uptime in a pretty format
  -s,--since: Show the time the system has been up since
  -h,--help: Show help
  -V,--version: Show the version

# ---------------------------------------------------------------- kernel, modules, devices

dmesg @linux,macos: Print or control the kernel ring buffer
  -C,--clear: Clear the ring buffer
  -c,--read-clear: Print and then clear the ring buffer
  -D,--console-off: Disable printing messages to the console
  -E,--console-on: Enable printing messages to the console
  -F,--file <file:file>: Read the log from a file
  -f,--facility <list>: Restrict output to these facilities
  -H,--human: Human-readable output
  -J,--json: Use JSON output format
  -k,--kernel: Print kernel messages
  -L,--color: Colorize output
  -l,--level <list>: Restrict output to these levels, e.g. err,warn
  -n,--console-level <level>: Set the console log level
  -P,--nopager: Do not pipe output into a pager
  -r,--raw: Print the raw message buffer
  -S,--syslog: Force using syslog(2) instead of /dev/kmsg
  -T,--ctime: Print human-readable timestamps
  -t,--notime: Do not print timestamps
  -e,--reltime: Show local time and time delta
  -u,--userspace: Print userspace messages
  -w,--follow: Wait for new messages
  -W,--follow-new: Wait and print only new messages
  -x,--decode: Decode facility and level to strings

sysctl @linux,macos: Configure kernel parameters at runtime
  -a,--all: Display all values currently available
  -n,--values: Print only values
  -N,--names: Print only names
  -e,--ignore: Ignore errors about unknown keys
  -q,--quiet: Do not echo values set
  -w,--write: Change sysctl settings
  -p,--load [file:file]: Load settings from a file (default /etc/sysctl.conf)
  --system: Load settings from all system configuration files
  -r,--pattern <regex>: Only apply to names matching this pattern
  -b,--binary: Print values without a new line
  [variable]...

modprobe @linux: Add or remove kernel modules
  -a,--all: Insert all modules named on the command line
  -r,--remove: Remove a module and unused dependencies
  -n,--dry-run: Do everything except load or unload
  -v,--verbose: Print messages about what is done
  -q,--quiet: Do not print error messages
  -f,--force: Ignore version and symbol checks
  -c,--showconfig: Dump the effective configuration
  -D,--show-depends: List dependencies of a module
  -i,--ignore-install: Ignore install and remove commands
  -b,--use-blacklist: Apply blacklist commands to the module
  -S,--set-version <version>: Use this kernel version
  --first-time: Fail if the module is already loaded or absent
  <module> [params]...

lsmod @linux: Show the status of loaded kernel modules

insmod @linux: Insert a module into the Linux kernel
  <file:file> [params]...

rmmod @linux: Remove a module from the Linux kernel
  -f,--force: Force removal (dangerous)
  -s,--syslog: Send errors to syslog
  -v,--verbose: Print messages about what is done
  <module>...

modinfo @linux: Show information about a kernel module
  -a,--author: Print the author
  -d,--description: Print the description
  -l,--license: Print the license
  -p,--parameters: Print the parameters
  -n,--filename: Print the module filename
  -F,--field <field>: Print only this field
  -k <kernel>: Use modules of this kernel version
  -0,--null: Use NUL instead of newline as separator
  <module>...

depmod @linux: Generate modules.dep and map files
  -a,--all: Probe all modules
  -A,--quick: Only rebuild if modules are newer
  -b,--basedir <dir:dir>: Use this base directory
  -e,--errsyms: Report unresolved symbols
  -n,--dry-run: Write results to stdout instead of files
  -v,--verbose: Print the symbols each module depends on
  [version]

udevadm @linux: Manage udev, the device manager
  -d,--debug: Print debug messages to stderr
  -V,--version: Show the version
  info: Query the udev database for device information
    -q,--query <type:{name|symlink|path|property|all}>: Type of device data to query
    -p,--path <devpath>: The sysfs path of the device
    -n,--name <file:path>: The device node or symlink
    -a,--attribute-walk: Print all sysfs attributes up the chain
    -e,--export-db: Export the content of the udev database
    [device:path]
  trigger: Request device events from the kernel
    -v,--verbose: Print the devices that are triggered
    -n,--dry-run: Do not actually trigger events
    -t,--type <type:{devices|subsystems}>: Type of events to trigger
    -c,--action <action:{add|remove|change|move|online|offline|bind|unbind}>: Action of the event
    -s,--subsystem-match <subsystem>: Trigger devices in this subsystem
    -a,--attr-match <attr=value>: Trigger devices with this attribute
    -w,--settle: Wait for the triggered events to complete
    [device:path]...
  settle: Wait for the event queue to finish
    -t,--timeout <seconds:number>: Maximum seconds to wait
  control: Modify the internal state of udevd
    -R,--reload: Reload rules and databases
    -s,--stop-exec-queue: Stop executing events
    -S,--start-exec-queue: Resume executing events
    -l,--log-level <level>: Set the internal log level
    -e,--exit: Signal udevd to stop
  monitor: Listen to kernel and udev events
    -k,--kernel: Print kernel uevents
    -u,--udev: Print udev events
    -p,--property: Also print event properties
    -s,--subsystem-match <subsystem>: Filter events by subsystem
  test: Simulate a udev event run for a device
    <devpath>

lsusb @linux: List USB devices
  -v,--verbose: Show detailed information
  -s <bus-devnum>: Show only devices at this bus and address
  -d <vendor-product>: Show only devices with this vendor:product ID
  -D <device:path>: Show only this device file
  -t,--tree: Show the device hierarchy as a tree
  -V,--version: Show the version

lspci @linux: List PCI devices
  -v: Be verbose
  -vv: Be very verbose
  -k: Show kernel drivers handling each device
  -n: Show numeric vendor and device codes
  -nn: Show both names and numeric codes
  -t: Show a tree-like diagram
  -s <slot>: Show only devices in this slot
  -d <vendor-device>: Show only devices with this vendor:device ID
  -x: Show a hex dump of config space
  -m: Machine-readable output
  -D: Always show PCI domain numbers

lscpu @linux: Display information about the CPU architecture
  -a,--all: Include online and offline CPUs
  -b,--online: Limit output to online CPUs
  -c,--offline: Limit output to offline CPUs
  -e,--extended: Print in extended readable format
  -p,--parse: Print in parsable format
  -J,--json: Use JSON output format
  -C,--caches: Print CPU cache information
  -x,--hex: Print hexadecimal masks
  -y,--physical: Print physical IDs instead of logical
  -s,--sysroot <dir:dir>: Use this directory as system root

lshw @linux: List hardware
  -short: Output the device tree with hardware paths
  -businfo: Output the device list with bus information
  -C,-class <class>: Only show this class of hardware
  -json: Output in JSON format
  -html: Output in HTML format
  -xml: Output in XML format
  -sanitize: Remove sensitive information like serial numbers
  -numeric: Output numeric IDs
  -quiet: Do not display status
  -disable <test>: Disable a test, e.g. dmi
  -enable <test>: Enable a test

lsmem @linux: List memory ranges and their online status
  -a,--all: List each individual memory block
  -b,--bytes: Print sizes in bytes
  -J,--json: Use JSON output format
  -n,--noheadings: Do not print a header line
  -o,--output <list>: Columns to print
  -P,--pairs: Use key="value" output format
  -r,--raw: Use raw output format
  -S,--split <list>: Split ranges by these columns
  --summary <when:{never|always|only}>: Control the summary output

dmidecode @linux: Dump DMI (SMBIOS) table contents
  -t,--type <type:{bios|system|baseboard|chassis|processor|memory|cache|connector|slot}>: Only show entries of this type
  -s,--string <keyword>: Only show the value of this DMI string
  -q,--quiet: Be less verbose
  -u,--dump: Do not decode entries
  -d,--dev-mem <file:file>: Read memory from this device file
  --dump-bin <file:file>: Dump the DMI data to a binary file
  --from-dump <file:file>: Read the DMI data from a binary file

hdparm @linux: Get or set SATA/IDE device parameters
  -I: Show detailed drive identification info
  -i: Show identification info from boot time
  -t: Perform timings of device reads
  -T: Perform timings of cache reads
  -C: Check the drive power mode status
  -y: Put the drive into standby mode
  -Y: Put the drive into sleep mode
  -S <timeout:number>: Set the standby (spindown) timeout
  -B <level:number>: Set Advanced Power Management level
  -W <state:{0|1}>: Disable or enable the write cache
  -r <state:{0|1}>: Clear or set the read-only flag
  -a <sectors:number>: Set the filesystem read-ahead
  -g: Display drive geometry
  -z: Force the kernel to reread the partition table
  <device:path>...

sensors @linux: Print sensor readings
  -c,--config-file <file:file>: Use this configuration file
  -s,--set: Execute set statements in the config file
  -f,--fahrenheit: Show temperatures in degrees Fahrenheit
  -A,--no-adapter: Do not show the adapter of each chip
  -u: Raw output
  -j: JSON output
  --bus-list: Generate bus statements for the config file
  [chip]...

sensors-detect @linux: Detect hardware monitoring chips
  --auto: Answer the default to all questions

# ---------------------------------------------------------------- performance and tracing

free @linux: Display the amount of free and used memory
  -b,--bytes: Show output in bytes
  -k,--kibi: Show output in kibibytes
  -m,--mebi: Show output in mebibytes
  -g,--gibi: Show output in gibibytes
  --tebi: Show output in tebibytes
  -h,--human: Show human-readable output
  --si: Use powers of 1000, not 1024
  -t,--total: Show a line with column totals
  -w,--wide: Wide output with buffers and cache separate
  -l,--lohi: Show low and high memory statistics
  -v,--committed: Show committed memory and limit
  -s,--seconds <delay:number>: Repeat every this many seconds
  -c,--count <count:number>: Repeat this many times

vmstat @linux: Report virtual memory statistics
  -a,--active: Show active and inactive memory
  -f,--forks: Show the number of forks since boot
  -m,--slabs: Show slab info
  -n,--one-header: Show the header only once
  -s,--stats: Show event counters and memory statistics
  -d,--disk: Show disk statistics
  -D,--disk-sum: Show a summary of disk statistics
  -p,--partition <device:path>: Show statistics for a partition
  -S,--unit <unit:{k|K|m|M}>: Output units
  -t,--timestamp: Append a timestamp to each line
  -w,--wide: Wide output
  -y,--no-first: Skip the first report (since boot)
  [delay:number] [count:number]

iostat @linux: Report CPU and device I/O statistics
  -c: Display only the CPU utilization report
  -d: Display only the device utilization report
  -x: Display extended statistics
  -h,--human: Human-readable output
  -k: Display statistics in kilobytes per second
  -m: Display statistics in megabytes per second
  -N: Display registered device-mapper names
  -p [device]: Display statistics for partitions
  -t: Print the time for each report
  -y: Omit the first report (since boot)
  -z: Omit devices with no activity
  -o <format:{JSON}>: Output format
  [device:path]... [interval:number] [count:number]

mpstat @linux: Report processor-related statistics
  -A: Show all statistics
  -I <type:{SUM|CPU|SCPU|ALL}>: Report interrupt statistics
  -P <cpu>: Processors to report, or ALL
  -u: Report CPU utilization
  -o <format:{JSON}>: Output format
  [interval:number] [count:number]

sar @linux: Collect and report system activity
  -A: Report all statistics
  -b: Report I/O and transfer rate statistics
  -B: Report paging statistics
  -d: Report block device activity
  -n <keyword:{DEV|EDEV|SOCK|IP|EIP|TCP|ETCP|UDP|NFS|ALL}>: Report network statistics
  -q: Report run queue length and load averages
  -r: Report memory utilization
  -S: Report swap space utilization
  -u: Report CPU utilization
  -W: Report swapping statistics
  -w: Report task creation and context switches
  -P <cpu>: Report statistics for this processor, or ALL
  -f <file:file>: Read records from this data file
  -o <file:file>: Save readings to this file
  -s <start>: Start time of the report (hh:mm:ss)
  -e <end>: End time of the report (hh:mm:ss)
  -i <interval:number>: Select records at this interval
  [interval:number] [count:number]

iotop @linux: Show I/O usage by processes
  -o,--only: Show only processes doing I/O
  -b,--batch: Non-interactive batch mode
  -n,--iter <n:number>: Number of iterations before exiting
  -d,--delay <seconds:number>: Delay between iterations
  -p,--pid <pid:process>: Monitor only this process
  -u,--user <user:user>: Monitor only this user's processes
  -P,--processes: Show processes instead of threads
  -a,--accumulated: Show accumulated I/O instead of bandwidth
  -k,--kilobytes: Use kilobytes
  -t,--time: Add a timestamp to each line
  -q,--quiet: Suppress headers

lsof @linux,macos: List open files
  -i [address]: List network files, e.g. -i :80 or -i tcp
  -p <pid:process>: List files opened by this process
  -u <user:user>: List files opened by this user
  -c <command>: List files of processes whose name starts so
  -g <pgid:number>: List files of this process group
  -t: Terse output, process IDs only
  -n: Do not resolve host names
  -P: Do not resolve port names
  -a: Combine selection options with AND
  -U: List UNIX domain socket files
  -l: Show user IDs instead of names
  -R: Show the parent process ID
  -r [seconds:number]: Repeat listing every interval
  -w: Suppress warnings
  -F <fields>: Output fields for other programs
  +D <dir:dir>: Recursively list open files under a directory
  +d <dir:dir>: List open files in a directory (not recursive)
  -s: Show file sizes
  [file:path]...

strace !wrap @linux: Trace system calls and signals
  -p,--attach <pid:process>: Attach to this process
  -f,--follow-forks: Trace child processes too
  -ff: Write each process to its own output file (with -o)
  -o,--output <file:file>: Write trace output to a file
  -e <expr>: Filter expression, e.g. trace=open,read
  -c,--summary-only: Count time, calls and errors per syscall
  -C,--summary: Like -c but also print regular output
  -t: Prefix lines with the time of day
  -tt: Include microseconds in timestamps
  -T,--syscall-times: Show time spent in each syscall
  -r,--relative-timestamps: Print relative timestamps
  -s,--string-limit <n:number>: Maximum string size to print
  -y,--decode-fds: Print paths associated with file descriptors
  -k,--stack-trace: Print a stack trace after each syscall
  -v,--no-abbrev: Print unabbreviated structures
  -x: Print non-ASCII strings in hex
  -q,--quiet: Suppress attach and detach messages
  -u,--user <user:user>: Run the command as this user
  [command:command] [args]...

ltrace !wrap @linux: Trace library calls
  -p <pid:process>: Attach to this process
  -f: Trace child processes too
  -o,--output <file:file>: Write trace output to a file
  -c: Count time and calls per library call
  -S: Also trace system calls
  -e <filter>: Which library calls to trace
  -l,--library <library>: Only trace calls into this library
  -t: Prefix lines with the time of day
  -tt: Include microseconds in timestamps
  -T: Show time spent in each call
  -s <n:number>: Maximum string size to print
  -n,--indent <n:number>: Indent nested calls by this many spaces
  -i: Print the instruction pointer
  -C,--demangle: Demangle C++ symbol names
  [command:command] [args]...

fuser @linux: Identify processes using files or sockets
  -a,--all: Display unused files too
  -k,--kill: Kill processes accessing the file
  -i,--interactive: Ask before killing processes
  -l,--list-signals: List all known signal names
  -m,--mount: Name a mounted filesystem or block device
  -M,--ismountpoint: Only act if the name is a mountpoint
  -n,--namespace <space:{file|udp|tcp}>: Select a name space
  -s,--silent: Silent operation
  -u,--user: Append the user name to each PID
  -v,--verbose: Verbose mode
  -w: Kill only processes with write access
  -4,--ipv4: Search only for IPv4 sockets
  -6,--ipv6: Search only for IPv6 sockets
  <name:path>...

logger @linux,macos: Enter messages into the system log
  -i: Log the process ID
  -p,--priority <priority>: Message priority, e.g. user.notice
  -t,--tag <tag>: Mark every line with this tag
  -f,--file <file:file>: Log the contents of a file
  -s,--stderr: Also print the message to stderr
  -n,--server <host:host>: Write to this remote syslog server
  -P,--port <port:port>: Use this remote port
  -T,--tcp: Use TCP only
  -d,--udp: Use UDP only
  -u,--socket <socket:file>: Write to this socket
  -e,--skip-empty: Ignore empty lines
  --journald: Write a structured message to the journal
  [message]...

logrotate @linux: Rotate, compress and mail system logs
  -d,--debug: Debug mode; make no changes
  -f,--force: Force rotation
  -v,--verbose: Verbose mode
  -s,--state <file:file>: Use this state file
  -m,--mail <command:command>: Command to use when mailing logs
  <config:file>...

# ---------------------------------------------------------------- boot, misc admin

chroot @linux,macos: Run a command with a different root directory
  --userspec <user-group>: User and group to use (USER:GROUP)
  --groups <list>: Supplementary groups
  --skip-chdir: Do not change the working directory to /
  <newroot:dir> [command:command] [args]...

update-alternatives @linux: Maintain symbolic links for default commands
  --install <link:path>: Add a group of alternatives (link name path priority)
  --config <name>: Choose the alternative interactively
  --display <name>: Display information about a link group
  --list <name>: List all targets of a link group
  --query <name>: Machine-parseable information about a group
  --set <name>: Set an alternative (name path)
  --remove <name>: Remove an alternative (name path)
  --remove-all <name>: Remove a whole link group
  --auto <name>: Switch a link group to automatic mode
  --get-selections: List master alternative names and status
  --set-selections: Read selections from standard input
  --all: Call --config on all alternatives
  --verbose: Generate more comments
  --quiet: Do not generate comments

update-grub @linux: Regenerate the GRUB configuration file

grub-install @linux: Install GRUB to a device
  --target <target:{i386-pc|x86_64-efi|i386-efi|arm64-efi|arm-efi|powerpc-ieee1275}>: Target platform
  --efi-directory <dir:dir>: Use this as the EFI system partition root
  --bootloader-id <id>: Bootloader ID (EFI menu entry name)
  --boot-directory <dir:dir>: Install GRUB images under this directory
  --removable: Install to the removable media path
  --recheck: Delete the existing device map
  --no-nvram: Do not update NVRAM variables
  --force: Install even if problems are detected
  -v,--verbose: Print verbose messages
  [device:path]

grub-mkconfig,grub2-mkconfig @linux: Generate a GRUB configuration file
  -o,--output <file:file>: Write the config to this file

chronyc @linux: Command-line interface for chrony
  -n: Do not resolve IP addresses to hostnames
  -c: Print reports in CSV format
  -h <host:host>: Connect to chronyd on this host
  -p <port:port>: Connect to this UDP port
  -4: Use only IPv4 addresses
  -6: Use only IPv6 addresses
  tracking: Show system clock performance
  sources: Show the current time sources
    -v: Show column descriptions
  sourcestats: Show drift and offset estimates of sources
    -v: Show column descriptions
  activity: Show how many sources are online and offline
  ntpdata: Show NTP data of sources
    [address:host]
  makestep: Correct the clock immediately by stepping
  burst: Send a burst of measurements to sources
    <good/max>
  clients: Show clients that have accessed the server
  online: Mark sources as online
  offline: Mark sources as offline
  waitsync: Wait until the clock is synchronized
    [max-tries:number] [max-correction] [max-skew] [interval]
  reselect: Force reselection of the synchronization source
  rtcdata: Show real-time clock information
  selectdata: Show source selection information

getenforce @linux: Print the current SELinux mode

setenforce @linux: Switch the SELinux mode
  <mode:{Enforcing|Permissive|1|0}>

sestatus @linux: Show SELinux status
  -v: Show contexts of files and processes in the config
  -b: Show the current state of booleans

restorecon @linux: Restore default SELinux file contexts
  -R,-r: Change files and directories recursively
  -v: Show changes in file labels
  -n: Do not change any file labels (dry run)
  -F: Force reset of the full context
  -i: Ignore files that do not exist
  -p: Show progress
  <path:path>...

getsebool @linux: Get SELinux boolean values
  -a: Show all booleans
  [boolean]...

setsebool @linux: Set SELinux boolean values
  -P: Make the change persistent across reboots
  <boolean> <value:{on|off|1|0}>

# ---------------------------------------------------------------- NetworkManager, WireGuard, Tailscale

nmcli @linux: Command-line client for NetworkManager
  -t,--terse: Terse output for scripts
  -p,--pretty: Pretty output for humans
  -m,--mode <mode:{tabular|multiline}>: Output mode
  -c,--colors <when:{yes|no|auto}>: Control colored output
  -f,--fields <fields>: Fields to output, or all
  -g,--get-values <fields>: Print only values of these fields
  -e,--escape <bool:{yes|no}>: Escape column separators in values
  -a,--ask: Ask for missing parameters
  -s,--show-secrets: Show passwords and secrets
  -w,--wait <seconds:number>: Timeout for operations to finish
  -v,--version: Show the version
  -h,--help: Show help
  general,g: General NetworkManager status and operations
    status: Show overall NetworkManager status
    hostname: Get or set the persistent hostname
      [hostname]
    permissions: Show caller permissions for operations
    logging: Get or set logging level and domains
      [level:{OFF|ERR|WARN|INFO|DEBUG|TRACE}] [domains]
    reload: Reload NetworkManager configuration
  networking,n: Query or set overall networking state
    on: Enable networking
    off: Disable networking
    connectivity: Get the network connectivity state
      [check:{check}]
  radio,r: Show or set radio switch states
    all: Get or set all radio switches
      [state:{on|off}]
    wifi: Get or set the Wi-Fi radio switch
      [state:{on|off}]
    wwan: Get or set the mobile broadband radio switch
      [state:{on|off}]
  connection,con,c: Manage NetworkManager connection profiles
    show: List or show details of connection profiles
      -a,--active: List only active profiles
      -o,--order <order>: Sort order, e.g. +type,-name
      [id]...
    up: Activate a connection
      [id]
    down: Deactivate a connection
      <id>...
    add: Create a new connection profile
      <setting-value>...
    modify: Change properties of a connection profile
      --temporary: Do not persist the change to disk
      <id> <setting-value>...
    edit: Edit a connection in the interactive editor
      [id]
    clone: Clone an existing connection profile
      --temporary: Do not persist the clone to disk
      <id> <new-name>
    delete: Delete connection profiles
      <id>...
    reload: Reload all connection files from disk
    load: Load or reload connection files from disk
      <file:file>...
    import: Import an external configuration (e.g. VPN)
      --temporary: Do not persist the profile to disk
      <keyword:{type}> <vpn-type> <keyword2:{file}> <path:file>
    export: Export a connection to a file
      <id> [file:file]
    monitor: Monitor connection profile changes
      [id]...
  device,dev,d: Show and manage network interfaces
    status: Print the status of devices
    show: Show detailed information about devices
      [ifname:interface]
    set: Set device properties
      <ifname:interface> <property-value>...
    connect: Connect a device
      <ifname:interface>
    disconnect: Disconnect devices
      <ifname:interface>...
    reapply: Reapply connection changes to a device
      <ifname:interface>
    modify: Modify the active connection on a device
      <ifname:interface> <setting-value>...
    delete: Delete software devices
      <ifname:interface>...
    monitor: Monitor device activity
      [ifname:interface]...
    wifi: Manage Wi-Fi devices
      list: List available Wi-Fi access points
        --rescan <when:{auto|no|yes}>: Whether to trigger a new scan
        [options]...
      connect: Connect to a Wi-Fi network
        <ssid> [options]...
      hotspot: Create a Wi-Fi hotspot
        [options]...
      rescan: Request a new Wi-Fi scan
        [options]...
      show-password: Show the Wi-Fi network name and password
        [options]...
    lldp: Show neighboring devices learned through LLDP
      [options]...
  agent,a: Run nmcli as a secret or polkit agent
    secret: Register as a secret agent
    polkit: Register as a polkit agent
    all: Run as both secret and polkit agent
  monitor,m: Monitor NetworkManager changes

nmtui @linux: Text user interface for NetworkManager
  edit: Edit connection profiles
    [connection]
  connect: Activate a connection
    [connection]
  hostname: Set the system hostname
    [hostname]

wg: Configure WireGuard interfaces
  show: Show interface configuration and runtime info
    [interface:interface] [field:{public-key|private-key|listen-port|fwmark|peers|preshared-keys|endpoints|allowed-ips|latest-handshakes|persistent-keepalive|transfer|dump}]
  showconf: Show the configuration of an interface
    <interface:interface>
  set: Change the configuration of an interface
    <interface:interface> <setting>...
  setconf: Set the configuration from a file
    <interface:interface> <file:file>
  addconf: Append configuration from a file
    <interface:interface> <file:file>
  syncconf: Sync the configuration with a file
    <interface:interface> <file:file>
  genkey: Generate a new private key
  genpsk: Generate a new preshared key
  pubkey: Derive a public key from a private key on stdin

wg-quick @linux,macos: Set up a WireGuard interface simply
  up: Bring up a WireGuard interface
    <interface:interface>
  down: Tear down a WireGuard interface
    <interface:interface>
  save: Save the interface configuration to its file
    <interface:interface>
  strip: Output the config file without wg-quick options
    <interface:interface>

%c_ts_up:
  --accept-dns: Accept DNS configuration from the admin panel
  --accept-routes: Accept routes advertised by other nodes
  --advertise-exit-node: Offer to be an exit node
  --advertise-routes <routes>: Advertise subnet routes, e.g. 10.0.0.0/24
  --advertise-tags <tags>: Request ACL tags for this node
  --exit-node <host:host>: Use this node as the exit node
  --exit-node-allow-lan-access: Allow LAN access while using an exit node
  --hostname <name>: Hostname to use instead of the OS one
  --login-server <url:url>: Base URL of the control server
  --operator <user:user>: Local user allowed to operate tailscaled
  --shields-up: Block incoming connections
  --ssh: Run a Tailscale SSH server
  --snat-subnet-routes: Source NAT traffic to advertised routes
  --netfilter-mode <mode:{on|nodivert|off}>: Netfilter mode (Linux only)

tailscale: Connect to and manage a Tailscale network
  --socket <path:file>: Path to the tailscaled socket
  up: Connect to Tailscale, logging in if needed
    &use c_ts_up
    --auth-key,--authkey <key>: Node authorization key
    --force-reauth: Force reauthentication
    --reset: Reset unspecified settings to defaults
    --qr: Show a QR code for the login URL
    --json: Output in JSON format
    --timeout <duration>: Maximum time to wait to come up
  down: Disconnect from Tailscale
  set: Change specified preferences
    &use c_ts_up
  login: Log in to a Tailscale account
    --auth-key,--authkey <key>: Node authorization key
    --hostname <name>: Hostname to use instead of the OS one
    --login-server <url:url>: Base URL of the control server
    --qr: Show a QR code for the login URL
  logout: Disconnect and expire the current login
  switch: Switch to a different Tailscale account
    --list: List available accounts
    [account]
  status: Show the state of tailscaled and its connections
    --json: Output in JSON format
    --active: Show only peers with active sessions
    --peers: Show peers
    --self: Show this node
    --web: Run a web server showing status
  ping: Ping a host at the Tailscale layer
    --c <n:number>: Maximum number of pings to send
    --tsmp: Do a TSMP-level ping through WireGuard
    --icmp: Do an ICMP-level ping through WireGuard
    --until-direct: Stop once a direct path is established
    --verbose: Verbose output
    --timeout <duration>: Timeout for each ping
    <host:host>
  ip: Show Tailscale IP addresses
    -4: Only print IPv4 addresses
    -6: Only print IPv6 addresses
    -1: Only print one address
    [peer:host]
  netcheck: Print an analysis of local network conditions
  ssh: SSH to a Tailscale machine
    <host:host> [args]...
  nc: Connect to a port on a host over Tailscale
    <host:host> <port:port>
  whois: Show the machine and user behind a Tailscale IP
    <ip:host>
  file: Send or receive files with Taildrop
    cp: Copy files to a Tailscale node
      <file:file>... <target>
    get: Move received files out of the Taildrop inbox
      --wait: Wait for a file to arrive
      --conflict <behavior:{skip|overwrite|rename}>: Behavior on name conflicts
      <dir:dir>
  serve: Serve content and local servers on your tailnet
    --bg: Run the command in the background
    --https <port:port>: Expose an HTTPS server on this port
    --http <port:port>: Expose an HTTP server on this port
    --tcp <port:port>: Expose a TCP forwarder on this port
    --set-path <path>: Append this path to the base URL
    status: Show current serve and funnel status
    reset: Reset the serve and funnel config
    [target]
  funnel: Serve content to the internet
    --bg: Run the command in the background
    --https <port:port>: Expose an HTTPS server on this port
    status: Show current serve and funnel status
    reset: Reset the serve and funnel config
    [target]
  exit-node: Show machines that can be exit nodes
    list: List available exit nodes
    suggest: Suggest the best exit node
  cert: Get TLS certificates for this node
    --cert-file <file:file>: Output path for the certificate
    --key-file <file:file>: Output path for the private key
    <domain>
  dns: Diagnose the internal DNS forwarder
    status: Show the current DNS configuration
    query: Query the DNS forwarder
      <name:host>
  lock: Manage tailnet lock
    status: Show tailnet lock status
  version: Print the Tailscale version
    --daemon: Also print the tailscaled version
    --upstream: Also print the latest upstream release
    --json: Output in JSON format
  update: Update Tailscale to the latest version
    --yes: Do not prompt before updating
    --dry-run: Print what would be done
  web: Run a web server for controlling Tailscale
  bugreport: Print a shareable identifier for debugging
  completion: Generate shell completion scripts
    <shell:{bash|zsh|fish|powershell}>
