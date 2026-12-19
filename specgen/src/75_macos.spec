# macOS-only commands
@platforms macos

open: Open files, folders, URLs and applications
  -a <application>: Open with this application
  -b <bundle-id>: Open with the application with this bundle ID
  -e: Open with TextEdit
  -t: Open with the default text editor
  -f: Read standard input and open it in the text editor
  -F,--fresh: Launch without restoring windows
  -R,--reveal: Reveal the file in Finder
  -W,--wait-apps: Wait until the applications exit
  -n,--new: Open a new instance even if one is running
  -g,--background: Do not bring the application to the front
  -j,--hide: Launch the application hidden
  -h,--header: Open a matching header file
  -u,--url <url:url>: Open this URL
  --env <var=value>: Set an environment variable for the app
  --stdin <path:file>: Connect the app's stdin to this file
  --stdout <path:file>: Connect the app's stdout to this file
  --stderr <path:file>: Connect the app's stderr to this file
  --args: Pass the remaining arguments to the application
  [file:path]...

pbcopy: Copy standard input to the clipboard
  -pboard <pasteboard:{general|ruler|find|font}>: Use this pasteboard

pbpaste: Print the clipboard contents
  -pboard <pasteboard:{general|ruler|find|font}>: Use this pasteboard
  -Prefer <type:{txt|rtf|ps}>: Preferred data type to paste

defaults: Read and write user preference settings
  -currentHost: Operate on the current host's preferences
  -host <hostname:host>: Operate on this host's preferences
  read: Print preferences for a domain or key
    -g,-globalDomain: Use the global domain
    -app <application>: Use the domain of this application
    [domain] [key]
  read-type: Print the type of a preference key
    -g,-globalDomain: Use the global domain
    <domain> <key>
  write: Write a preference value
    -g,-globalDomain: Use the global domain
    -app <application>: Use the domain of this application
    -string: Value is a string
    -int,-integer: Value is an integer
    -float: Value is a floating-point number
    -bool,-boolean: Value is a boolean
    -date: Value is a date
    -data: Value is hex-encoded data
    -array: Value is an array of the following values
    -array-add: Append the following values to an array
    -dict: Value is a dictionary of key/value pairs
    -dict-add: Add the following pairs to a dictionary
    <domain> <key> [value]...
  delete: Delete a domain or a key
    -g,-globalDomain: Use the global domain
    [domain] [key]
  rename: Rename a preference key
    <domain> <old-key> <new-key>
  domains: List all preference domains
  find: Search domains, keys and values for a word
    <word>
  export: Export a domain as a plist
    <domain> <path:file>
  import: Import a plist into a domain
    <domain> <path:file>
  help: Show usage

launchctl: Manage launchd agents and daemons
  bootstrap: Load a service into a domain
    <domain-target> <path:file>...
  bootout: Unload a service from a domain
    <target> [path:file]...
  enable: Enable a service in its domain
    <service-target>
  disable: Disable a service in its domain
    <service-target>
  kickstart: Start a service immediately
    -k: Kill the running instance before restarting
    -p: Print the PID of the started service
    -s: Force the service to start
    <service-target>
  kill: Send a signal to a service
    <signal:signal> <service-target>
  print: Print information about a domain or service
    <target>
  print-disabled: List disabled services in a domain
    <domain-target>
  blame: Print why a service was launched
    <service-target>
  list: List loaded jobs (legacy)
    [label]
  load: Load a job plist (legacy)
    -w: Override the Disabled key and enable the job
    -F: Force loading, ignoring the Disabled key
    -S <session-type>: Load into this session type
    -D <domain:{system|local|network|all}>: Load plists from this domain
    <path:file>...
  unload: Unload a job plist (legacy)
    -w: Also mark the job as disabled
    <path:file>...
  start: Start a loaded job by label (legacy)
    <label>
  stop: Stop a loaded job by label (legacy)
    <label>
  remove: Remove a job by label (legacy)
    <label>
  setenv: Set an environment variable for launchd jobs
    <key> <value>
  unsetenv: Unset a launchd environment variable
    <key>
  getenv: Print a launchd environment variable
    <key>
  asuser: Run a command in a user's bootstrap context
    <uid:number> <command:command> [args]...
  procinfo: Print launchd information about a process
    <pid:process>
  managerpid: Print the PID of the launchd managing this session
  hostinfo: Print host information
  reboot: Reboot or log out via launchd
    [mode:{system|userspace|halt|logout|apps}]
  error: Describe an error code
    <code>
  version: Print the launchd version
  help: Show usage

diskutil: Manage local disks and volumes
  list: List disks and partitions
    -plist: Output as a property list
    [scope:{internal|external|physical|virtual}] [disk:path]
  info: Show information about a disk or volume
    -plist: Output as a property list
    -all: Show all disks and volumes
    [device:path]
  activity: Continuously show disk arbitration activity
  listFilesystems: List filesystems available for formatting
  mount: Mount a volume
    -mountPoint <path:dir>: Mount at this path
    [option:{readOnly}] <device:path>
  mountDisk: Mount all volumes on a disk
    <disk:path>
  unmount,umount: Unmount a volume
    [option:{force}] <device:path>
  unmountDisk,umountDisk: Unmount all volumes on a disk
    [option:{force}] <disk:path>
  eject: Eject a disk
    <disk:path>
  rename,renameVolume: Rename a volume
    <device:path> <name>
  verifyVolume: Verify a volume's file system
    <device:path>
  repairVolume: Repair a volume's file system
    <device:path>
  verifyDisk: Verify a disk's partition map
    <disk:path>
  repairDisk: Repair a disk's partition map
    <disk:path>
  eraseDisk: Erase a whole disk and create a new volume
    <format:{APFS|JHFS+|HFS+|ExFAT|MS-DOS|FAT32|free}> <name> [scheme:{APM|MBR|GPT}] <disk:path>
  eraseVolume: Erase a volume and reformat it
    <format:{APFS|JHFS+|HFS+|ExFAT|MS-DOS|FAT32|free}> <name> <device:path>
  reformat: Erase a volume keeping its name and format
    <device:path>
  zeroDisk: Overwrite a whole disk with zeros
    <disk:path>
  randomDisk: Overwrite a whole disk with random data
    [times:number] <disk:path>
  secureErase: Securely erase a disk or free space
    <level:number> <device:path>
  partitionDisk: Repartition a disk
    <disk:path> [args]...
  resizeVolume: Resize a volume
    <device:path> <size>
  splitPartition: Split a partition into several
    <device:path> [args]...
  mergePartitions: Merge adjacent partitions
    <format> <name> <first-device:path> <last-device:path>
  enableJournal: Enable journaling on an HFS+ volume
    <device:path>
  disableJournal: Disable journaling on an HFS+ volume
    <device:path>
  enableOwnership: Honor file ownership on a volume
    <device:path>
  disableOwnership: Ignore file ownership on a volume
    <device:path>
  apfs: Manage APFS containers and volumes
    list: List APFS containers and volumes
      -plist: Output as a property list
      [container:path]
    listCryptoUsers: List users who can unlock a volume
      <volume:path>
    createContainer: Create an APFS container
      <device:path>
    deleteContainer: Delete an APFS container
      <container:path>
    resizeContainer: Resize an APFS container
      <container:path> <size>
    addVolume: Add a volume to an APFS container
      -passprompt: Prompt for an encryption passphrase
      <container:path> <format:{APFS|APFSX}> <name>
    deleteVolume: Delete an APFS volume
      <volume:path>
    encryptVolume: Start encrypting an APFS volume
      -user <user>: Crypto user to unlock with
      <volume:path>
    decryptVolume: Start decrypting an APFS volume
      <volume:path>
    unlockVolume: Unlock and mount an encrypted volume
      -nomount: Unlock without mounting
      <volume:path>
    lockVolume: Unmount and lock an encrypted volume
      <volume:path>
    changePassphrase: Change an encrypted volume's passphrase
      -user <user>: Crypto user whose passphrase changes
      <volume:path>
    listSnapshots: List snapshots of an APFS volume
      <volume:path>
    deleteSnapshot: Delete an APFS snapshot
      -uuid <uuid>: Snapshot UUID to delete
      -name <name>: Snapshot name to delete
      <volume:path>
    convert: Convert an HFS+ volume to APFS
      <device:path>
  appleRAID: Manage AppleRAID sets
    list: List RAID sets
    create: Create a RAID set
      <type:{mirror|stripe|concat}> <name> <format> <disk:path>...
    delete: Delete a RAID set
      <set>

softwareupdate: Install macOS software updates
  -l,--list: List available updates
  -i,--install: Install updates
  -a,--all: Select all available updates
  -r,--recommended: Select only recommended updates
  -R,--restart: Restart automatically if required
  -d,--download: Download updates without installing
  --no-scan: Do not scan for new updates
  --agree-to-license: Agree to the license without prompting
  --background: Run in the background
  --history: Show installation history
  --install-rosetta: Install Rosetta 2 on Apple silicon
  --list-full-installers: List available macOS installers
  --fetch-full-installer: Download a full macOS installer
  --full-installer-version <version>: Installer version to download
  [label]...

mdfind: Search the Spotlight index
  -onlyin <dir:dir>: Search only within this directory
  -name <name>: Search for files whose names match
  -live: Keep the query running and show updates
  -count: Print only the number of matches
  -0: Separate results with NUL characters
  -literal: Do not interpret the query
  -interpret: Interpret the query as in the Spotlight menu
  -attr <attribute>: Also print this metadata attribute
  -s <smart-folder>: Run the query of a saved search
  [query]

mdutil: Manage Spotlight indexing
  -i <state:{on|off}>: Turn indexing on or off
  -E: Erase and rebuild the index
  -s: Print indexing status
  -a: Apply to all volumes
  -v: Print verbose information
  -X: Remove the Spotlight index directory
  [volume:path]...

mdls: List metadata attributes of a file
  -name <attribute>: Print only this attribute
  -raw: Print raw attribute values
  -nullMarker <marker>: Text to print for null values
  -plist <file:file>: Write attributes to a plist
  <file:path>...

networksetup: Configure network settings
  -listallnetworkservices: List all network services
  -listallhardwareports: List hardware ports and devices
  -listnetworkserviceorder: List services in priority order
  -ordernetworkservices <service>: Set network service order
  -getinfo <service>: Show IP, subnet and router of a service
  -setmanual <service>: Set a manual IP, subnet and router
  -setdhcp <service>: Use DHCP for a service
  -getdnsservers <service>: Show DNS servers of a service
  -setdnsservers <service>: Set DNS servers ('empty' clears)
  -getsearchdomains <service>: Show search domains of a service
  -setsearchdomains <service>: Set search domains of a service
  -getwebproxy <service>: Show the HTTP proxy of a service
  -setwebproxy <service>: Set the HTTP proxy of a service
  -setwebproxystate <service>: Turn the HTTP proxy on or off
  -getsecurewebproxy <service>: Show the HTTPS proxy of a service
  -setsecurewebproxy <service>: Set the HTTPS proxy of a service
  -setsecurewebproxystate <service>: Turn the HTTPS proxy on or off
  -getsocksfirewallproxy <service>: Show the SOCKS proxy of a service
  -setsocksfirewallproxy <service>: Set the SOCKS proxy of a service
  -getproxybypassdomains <service>: Show proxy bypass domains
  -setproxybypassdomains <service>: Set proxy bypass domains
  -getautoproxyurl <service>: Show the proxy autoconfig URL
  -setautoproxyurl <service>: Set the proxy autoconfig URL
  -getnetworkserviceenabled <service>: Show whether a service is enabled
  -setnetworkserviceenabled <service>: Enable or disable a service
  -createnetworkservice <name>: Create a network service
  -removenetworkservice <service>: Remove a network service
  -renamenetworkservice <service>: Rename a network service
  -getmacaddress <port>: Show the MAC address of a hardware port
  -detectnewhardware: Detect new network hardware
  -getairportnetwork <device:interface>: Show the current Wi-Fi network
  -setairportnetwork <device:interface>: Join a Wi-Fi network
  -getairportpower <device:interface>: Show whether Wi-Fi is on
  -setairportpower <device:interface>: Turn Wi-Fi on or off
  -listpreferredwirelessnetworks <device:interface>: List preferred Wi-Fi networks
  -removepreferredwirelessnetwork <device:interface>: Remove a preferred Wi-Fi network
  -setv6off <service>: Turn IPv6 off for a service
  -setv6automatic <service>: Configure IPv6 automatically
  -getcomputername: Show the computer name
  -setcomputername <name>: Set the computer name
  -listlocations: List network locations
  -getcurrentlocation: Show the current network location
  -switchtolocation <location>: Switch to a network location
  -createlocation <location>: Create a network location
  -deletelocation <location>: Delete a network location
  -version: Print the version
  -help: Show usage
  [args]...

scutil: Manage system configuration parameters
  --get <pref:{ComputerName|LocalHostName|HostName}>: Print a system name
  --set <pref:{ComputerName|LocalHostName|HostName}>: Set a system name
  --dns: Show the DNS configuration
  --proxy: Show the proxy configuration
  --nwi: Show network reachability information
  --nc <command:{list|status|show|statistics|select|start|stop}>: Manage VPN connections
  -r <host:host>: Check reachability of a host
  -w <key>: Wait for a dynamic store key

say: Convert text to audible speech
  -v,--voice <voice>: Voice to use ('?' lists voices)
  -r,--rate <wpm:number>: Speech rate in words per minute
  -o,--output-file <file:file>: Save speech to an audio file
  -f,--input-file <file:file>: Read text from a file
  -a,--audio-device <device>: Audio device to play through
  -i,--interactive: Highlight words as they are spoken
  --progress: Show a progress meter
  --file-format <format>: Format of the output file
  --data-format <format>: Audio data format of the output
  [text]...

caffeinate !wrap: Prevent the system from sleeping
  -d: Prevent the display from sleeping
  -i: Prevent the system from idle sleeping
  -m: Prevent the disk from idle sleeping
  -s: Prevent system sleep while on AC power
  -u: Declare that the user is active
  -t <seconds:number>: Stay awake for this many seconds
  -w <pid:process>: Stay awake until this process exits
  [command:command] [args]...

pmset: Manage power management settings
  -g [what:{batt|ps|assertions|log|sched|custom|cap|live|therm|everything}]: Show power settings or status
  -a: Apply settings to all power sources
  -b: Apply settings to battery power
  -c: Apply settings to charger (AC) power
  -u: Apply settings to UPS power
  sleepnow: Put the system to sleep now
  displaysleepnow: Put the display to sleep now
  schedule: Schedule a one-time power event
    [type:{sleep|wake|poweron|shutdown|wakeorpoweron|cancel}] [date]...
  repeat: Schedule a repeating power event
    [args]...
  restoredefaults: Restore default power settings
  touch: Re-read settings from disk
  [setting:{displaysleep|sleep|disksleep|womp|ring|autorestart|powernap|standby|hibernatemode|lowpowermode|tcpkeepalive|lidwake|acwake|halfdim|ttyskeepawake}] [value]

sw_vers: Print macOS version information
  -productName: Print the product name
  -productVersion: Print the product version
  -buildVersion: Print the build version

system_profiler: Report system hardware and software configuration
  -listDataTypes: List available data types
  -detailLevel <level:{mini|basic|full}>: Amount of detail to report
  -xml: Output as XML
  -json: Output as JSON
  -timeout <seconds:number>: Maximum time to wait for results
  [datatype:{SPHardwareDataType|SPSoftwareDataType|SPStorageDataType|SPDisplaysDataType|SPNetworkDataType|SPUSBDataType|SPPowerDataType|SPBluetoothDataType|SPAirPortDataType|SPMemoryDataType|SPApplicationsDataType|SPThunderboltDataType}]...

xcode-select: Manage the active developer directory
  -p,--print-path: Print the active developer directory
  -s,--switch <path:dir>: Set the active developer directory
  -r,--reset: Reset to the default developer directory
  --install: Install the Command Line Tools
  -v,--version: Print the xcode-select version
  -h,--help: Show usage

xcrun: Find or run developer tools
  --sdk <sdk>: Use this SDK, e.g. macosx or iphoneos
  --toolchain <name>: Use this toolchain
  -f,--find: Print the path of the tool
  -r,--run: Run the tool (default)
  -l,--log: Print the command line being run
  -n,--no-cache: Do not use the lookup cache
  -k,--kill-cache: Invalidate the lookup cache
  -v,--verbose: Print verbose lookup information
  --show-sdk-path: Print the path of the selected SDK
  --show-sdk-version: Print the version of the selected SDK
  --show-sdk-build-version: Print the build of the selected SDK
  --show-sdk-platform-path: Print the platform path of the SDK
  --show-sdk-platform-version: Print the platform version of the SDK
  [tool] [args]...

codesign: Create and verify code signatures
  -s,--sign <identity>: Sign with this identity ('-' for ad hoc)
  -v,--verify: Verify signatures
  -d,--display: Display signature information
  -f,--force: Replace an existing signature
  --deep: Also sign or verify nested code
  --strict: Apply strict verification checks
  --options <flags>: Signing options, e.g. runtime
  --entitlements <file:file>: Embed entitlements from a plist
  --timestamp: Request a secure timestamp
  -i,--identifier <id>: Use this signing identifier
  -r,--requirements <requirements>: Use these designated requirements
  --keychain <keychain:file>: Search this keychain for the identity
  --remove-signature: Remove the existing signature
  --verbose: Print more detail
  <path:path>...

spctl: Manage Gatekeeper security assessments
  -a,--assess: Assess whether code would be allowed
  -t,--type <type:{execute|install|open}>: Assessment type
  -v,--verbose: Print more detail
  --status: Show whether assessments are enabled
  --global-enable: Enable Gatekeeper assessments
  --global-disable: Disable Gatekeeper assessments
  --add: Add a rule to the policy database
  --remove: Remove a rule from the policy database
  --enable: Enable matching rules
  --disable: Disable matching rules
  --label <label>: Label of the rule to act on
  --list: List policy rules
  [path:path]...

security: Manage keychains, keys and certificates
  list-keychains: Show or set the keychain search list
    -d <domain:{user|system|common|dynamic}>: Preference domain to use
    -s: Set the search list to the given keychains
    [keychain:file]...
  default-keychain: Show or set the default keychain
    -s: Set the default keychain
    [keychain:file]
  login-keychain: Show or set the login keychain
    -s: Set the login keychain
    [keychain:file]
  create-keychain: Create a keychain
    -p <password>: Use this password
    -P: Prompt for the password
    <keychain:file>
  delete-keychain: Delete keychains and remove them from the list
    <keychain:file>...
  lock-keychain: Lock a keychain
    -a: Lock all keychains
    [keychain:file]
  unlock-keychain: Unlock a keychain
    -p <password>: Use this password
    [keychain:file]
  show-keychain-info: Show keychain settings
    [keychain:file]
  dump-keychain: Dump the contents of keychains
    [keychain:file]...
  find-generic-password: Find a generic password item
    -a <account>: Match this account name
    -s <service>: Match this service name
    -l <label>: Match this label
    -g: Display the password
    -w: Print only the password
    [keychain:file]
  add-generic-password: Add a generic password item
    -a <account>: Account name
    -s <service>: Service name
    -l <label>: Item label
    -w <password>: Password to store
    -U: Update the item if it already exists
    -T <app:file>: Application allowed to access the item
    [keychain:file]
  delete-generic-password: Delete a generic password item
    -a <account>: Match this account name
    -s <service>: Match this service name
    -l <label>: Match this label
    [keychain:file]
  find-internet-password: Find an internet password item
    -a <account>: Match this account name
    -s <server:host>: Match this server
    -g: Display the password
    -w: Print only the password
    [keychain:file]
  add-internet-password: Add an internet password item
    -a <account>: Account name
    -s <server:host>: Server name
    -w <password>: Password to store
    -U: Update the item if it already exists
    [keychain:file]
  delete-internet-password: Delete an internet password item
    -a <account>: Match this account name
    -s <server:host>: Match this server
    [keychain:file]
  find-certificate: Find certificates
    -a: Find all matching certificates
    -c <name>: Match this common name
    -e <email>: Match this email address
    -p: Output in PEM format
    -Z: Print SHA-256 and SHA-1 hashes
    [keychain:file]
  find-identity: Find identities (certificate and private key)
    -v: Show only valid identities
    -p <policy:{basic|ssl-client|ssl-server|smime|eap|ipsec|ichat|codesigning|sys-default|sys-kerberos-kdc}>: Match this policy
    [keychain:file]
  import: Import items into a keychain
    -k <keychain:file>: Target keychain
    -P <passphrase>: Passphrase for the imported file
    -T <app:file>: Application allowed to access keys
    -A: Allow any application to access keys
    -t <type:{pub|priv|session|cert|agg}>: Item type
    -f <format:{openssl|openssh1|openssh2|bsafe|raw|pkcs7|pkcs8|pkcs12|netscape|pemseq}>: Input format
    <file:file>
  export: Export items from a keychain
    -k <keychain:file>: Keychain to export from
    -t <type:{identities|allKeys|publicKeys|privateKeys|certs}>: Items to export
    -f <format:{openssl|openssh1|openssh2|bsafe|pkcs7|pkcs8|pkcs12|pemseq|x509}>: Output format
    -o <file:file>: Write to this file
    -p: Use PEM armour
    -P <passphrase>: Passphrase for the exported file
  add-trusted-cert: Add a trusted certificate
    -d: Add to the admin trust settings
    -r <result:{trustRoot|trustAsRoot|deny|unspecified}>: Trust result
    -k <keychain:file>: Keychain to add the certificate to
    -p <policy>: Policy the trust applies to
    <cert:file>
  remove-trusted-cert: Remove trust settings for a certificate
    -d: Remove from the admin trust settings
    <cert:file>
  verify-cert: Verify a certificate
    -c <cert:file>: Certificate to verify
    -p <policy>: Policy to verify against
  cms: Encode or decode CMS messages
    -D: Decode a CMS message
    -S: Create a signed message
    -i <file:file>: Input file
    -o <file:file>: Output file
  authorizationdb: Read or modify the authorization database
    <action:{read|write|remove}> <right>
  error: Describe a security error code
    <code>

hdiutil: Manipulate disk images
  attach,mount: Attach a disk image as a device
    -mountpoint <path:dir>: Mount at this path
    -readonly: Attach read-only
    -nobrowse: Hide the volume in Finder
    -noverify: Skip checksum verification
    -noautoopen: Do not open the volume in Finder
    -stdinpass: Read the passphrase from standard input
    <image:file>
  detach,eject: Detach a disk image
    -force: Force the detach
    <device:path>
  create: Create a disk image
    -size <size>: Image size, e.g. 100m or 2g
    -fs <fs:{APFS|HFS+|HFS+J|ExFAT|MS-DOS|UDF}>: File system of the volume
    -volname <name>: Volume name
    -srcfolder <dir:dir>: Create from the contents of a folder
    -format <format:{UDRW|UDRO|UDZO|UDBZ|ULFO|ULMO|UDTO|UDSP|UDSB}>: Image format
    -type <type:{UDIF|SPARSE|SPARSEBUNDLE}>: Image type
    -encryption [method:{AES-128|AES-256}]: Encrypt the image
    -stdinpass: Read the passphrase from standard input
    -ov: Overwrite an existing file
    <image:file>
  convert: Convert a disk image to another format
    -format <format:{UDRW|UDRO|UDZO|UDBZ|ULFO|ULMO|UDTO|UDSP|UDSB}>: Output format
    -o <output:file>: Output file
    -ov: Overwrite an existing file
    <image:file>
  info: Show information about attached images
  imageinfo: Show information about a disk image
    <image:file>
  verify: Verify a disk image checksum
    <image:file>
  compact: Reclaim unused space in a sparse image
    <image:file>
  resize: Resize a disk image
    -size <size>: New size, e.g. 10g
    <image:file>
  makehybrid: Create a hybrid ISO/HFS image
    -o <output:file>: Output file
    -iso: Generate an ISO 9660 file system
    -joliet: Generate Joliet extensions
    -hfs: Generate an HFS+ file system
    <source:path>

plutil: Check and convert property list files
  -lint: Check files for syntax errors
  -p: Print in a human-readable form
  -convert <format:{xml1|binary1|json|swift|objc}>: Convert to this format
  -insert <keypath>: Insert a value at a key path
  -replace <keypath>: Replace the value at a key path
  -remove <keypath>: Remove the value at a key path
  -extract <keypath>: Print the value at a key path
  -o <path:file>: Write output to this file
  -e <extension>: Output file extension
  -r: Pretty-print JSON output
  -s: Silent; print nothing on success
  <file:file>...

ditto: Copy files and directories, or create archives
  -c: Create an archive
  -x: Extract an archive
  -k: Use PKZip format
  -z: Use gzip-compressed CPIO format
  -j: Use bzip2-compressed CPIO format
  -v: Print a line for each source
  -V: Print a line for every file copied
  --keepParent: Include the parent directory in the archive
  --rsrc: Preserve resource forks and metadata
  --norsrc: Do not preserve resource forks and metadata
  --extattr: Preserve extended attributes
  --noextattr: Do not preserve extended attributes
  --acl: Preserve ACLs
  --noacl: Do not preserve ACLs
  --qtn: Preserve quarantine information
  --noqtn: Do not preserve quarantine information
  --sequesterRsrc: Store resources in __MACOSX in PKZip archives
  --arch <arch>: Thin universal binaries to this architecture
  --hfsCompression: Compress files with HFS+ compression
  --nohfsCompression: Do not use HFS+ compression
  <source:path>... <destination:path>

osascript: Run AppleScript or JavaScript for Automation
  -e <statement>: Run this line of script
  -l <language:{AppleScript|JavaScript}>: Script language
  -i: Run interactively
  -s <flags>: Output style flags, e.g. h, s, e or o
  [script:file] [args]...

sips: Query or modify image files
  -g,--getProperty <key>: Print an image property
  -s,--setProperty <key>: Set an image property, e.g. format
  -r,--rotate <degrees:number>: Rotate clockwise by degrees
  -f,--flip <direction:{horizontal|vertical}>: Flip the image
  -c,--cropToHeightWidth <height:number>: Crop to height and width
  -z,--resampleHeightWidth <height:number>: Resample to height and width
  -Z,--resampleHeightWidthMax <pixels:number>: Resample to fit a maximum size
  --resampleWidth <pixels:number>: Resample to this width
  --resampleHeight <pixels:number>: Resample to this height
  -p,--padToHeightWidth <height:number>: Pad to height and width
  -o,--out <path:path>: Write output to this file or folder
  -m,--matchTo <profile:file>: Match the image to a color profile
  -e,--extractProfile <profile:file>: Extract the embedded color profile
  -E,--embedProfile <profile:file>: Embed a color profile
  -i,--addIcon: Add a Finder icon to the file
  -1,--oneLine: Print properties on one line
  <image:file>...

tmutil: Manage Time Machine backups
  status: Show Time Machine status
  startbackup: Start a backup
    -a,--auto: Run as if scheduled automatically
    -b,--block: Wait until the backup finishes
    -r,--rotation: Rotate among destinations
    -d,--destination <id>: Back up to this destination
  stopbackup: Stop the current backup
  enable: Turn on automatic backups
  disable: Turn off automatic backups
  setdestination: Set a backup destination
    -a: Add to the existing destinations
    -p: Prompt for the password
    <destination>
  removedestination: Remove a backup destination
    <id>
  destinationinfo: Show backup destinations
    -X: Output as XML
  listbackups: List completed backups
  latestbackup: Print the path of the latest backup
  machinedirectory: Print the machine directory on the backup disk
  addexclusion: Exclude a path from backups
    -p: Use a fixed-path exclusion
    -v: Exclude the volume
    <path:path>...
  removeexclusion: Remove a backup exclusion
    -p: Remove a fixed-path exclusion
    -v: Remove a volume exclusion
    <path:path>...
  isexcluded: Check whether paths are excluded
    <path:path>...
  localsnapshot: Create a local APFS snapshot
  listlocalsnapshots: List local snapshots on a volume
    <mount-point:dir>
  listlocalsnapshotdates: List dates of local snapshots
    [mount-point:dir]
  deletelocalsnapshots: Delete local snapshots
    <date-or-mount-point>
  thinlocalsnapshots: Thin local snapshots to free space
    <mount-point:dir> [bytes:number] [urgency:number]
  restore: Restore an item from a backup
    -v: Print verbose output
    <source:path>... <destination:path>
  compare: Compare a backup with the current files
    [path:path]...
  delete: Delete backups
    -d <dir:dir>: Backup destination mount point
    -t <timestamp>: Backup timestamp to delete
    -p <path:path>: Backup path to delete
  verifychecksums: Verify backup checksums
    <path:path>...
  uniquesize: Show the unique size of a backup
    <path:path>...
  inheritbackup: Claim a machine directory or sparse bundle
    <path:path>
  associatedisk: Associate a volume with a backed-up volume
    -a: Associate all volumes found in the backup
    <mount-point:dir> <snapshot-volume:dir>
  version: Print the tmutil version

csrutil: Configure System Integrity Protection (Recovery only)
  status: Show System Integrity Protection status
  enable: Enable System Integrity Protection
    --without <part:{kext|fs|debug|dtrace|nvram}>: Leave this protection disabled
  disable: Disable System Integrity Protection
  clear: Clear the SIP configuration
  authenticated-root: Manage the sealed system volume check
    status: Show the authenticated root status
    enable: Enable the authenticated root requirement
    disable: Disable the authenticated root requirement

dscl: Directory Service command line utility
  -list <path>: List subdirectories or records
  -read <path>: Print a record's attributes
  -readall <path>: Print all records in a directory
  -readpl <path>: Print a plist value from a record
  -search <path>: Search records for an attribute value
  -create <path>: Create a record or set an attribute
  -append <path>: Append a value to an attribute
  -merge <path>: Add values not already present
  -delete <path>: Delete a record or attribute
  -change <path>: Replace an attribute value
  -passwd <path>: Change a user's password
  -authonly <user:user>: Check a user's password
  -plist: Print output as XML plist
  -raw: Do not strip DirectoryService prefixes
  -u <user:user>: Authenticate as this user
  -P <password>: Password for -u
  -p: Prompt for the password
  -q: Quiet; no interactive prompt
  -url: Print values in URL encoding
  [datasource:{.|localhost|/Local/Default|/Search}] [path]...

dscacheutil: Query or flush the directory service cache
  -q <category:{user|group|host|service|protocol|rpc|network}>: Query a category
  -a <key>: Match an attribute key and value
  -flushcache: Flush the directory service cache
  -statistics: Show cache statistics
  -cachedump: Dump a summary of the cache

screencapture: Capture the screen to a file or clipboard
  -c: Copy to the clipboard instead of a file
  -C: Include the mouse cursor
  -i: Capture interactively (selection or window)
  -s: Only allow mouse selection
  -w: Only allow window selection
  -W: Start in window selection mode
  -m: Capture only the main monitor
  -D <display:number>: Capture this display
  -l <window-id:number>: Capture this window ID
  -R <x,y,w,h>: Capture this rectangle
  -o: Omit the window shadow
  -x: Do not play sounds
  -t <format:{png|jpg|pdf|tiff|gif|heic}>: Image format
  -T <seconds:number>: Delay before capturing
  -P: Open the capture in Preview
  -v: Record a video
  -V <seconds:number>: Record a video for this many seconds
  -k: Show clicks in a video recording
  -g: Capture audio during video recording
  -r: Do not add DPI metadata
  [file:file]...

qlmanage: Quick Look server debug and management tool
  -p: Show Quick Look previews
  -t: Generate thumbnails
  -s <size:number>: Thumbnail size
  -o <dir:dir>: Write thumbnails to this directory
  -r: Reset the Quick Look server and generators
  -m: Show server status and generators
  [file:file]...

log: Access the unified logging system
  show: Show stored log messages
    --predicate <filter>: Filter messages with a predicate
    --start <date>: Show messages from this date
    --end <date>: Show messages up to this date
    --last <time>: Show recent messages, e.g. 1h or 10m
    --info: Include info-level messages
    --debug: Include debug-level messages
    --style <style:{default|compact|json|ndjson|syslog}>: Output style
    --process <process:process>: Filter by process name or PID
    --source: Include symbol names and line numbers
    [archive:path]
  stream: Stream log messages live
    --predicate <filter>: Filter messages with a predicate
    --level <level:{default|info|debug}>: Minimum level to show
    --style <style:{default|compact|json|ndjson|syslog}>: Output style
    --process <process:process>: Filter by process name or PID
    --source: Include symbol names and line numbers
  collect: Collect logs into a .logarchive
    --output <path:path>: Archive output path
    --last <time>: Collect recent messages, e.g. 1h
    --start <date>: Collect messages from this date
  config: Show or change logging configuration
    --status: Show the current configuration
    --mode <mode>: Set the logging mode
    --subsystem <name>: Apply to this subsystem
    --reset: Reset the configuration
  erase: Delete stored log data
    --all: Delete all log data
    --ttl: Delete only data past its time to live
  stats: Show statistics about the log store
  help: Show usage

pkgutil: Query and manage installer package receipts
  --pkgs: List installed package IDs
  --pkg-info <pkg-id>: Show information about a package
  --files <pkg-id>: List files installed by a package
  --file-info <path:path>: Show which package installed a file
  --forget <pkg-id>: Remove a package receipt
  --expand <pkg:file>: Expand a flat package into a directory
  --flatten <dir:dir>: Flatten an expanded package
  --check-signature <pkg:file>: Check the package signature
  --volume <path:dir>: Operate on this volume
  --only-files: Only list files
  --only-dirs: Only list directories
  [args]...

installer: Install macOS packages
  -pkg <pkg:file>: Package to install
  -target <target:path>: Target volume, e.g. /
  -verbose: Print more detail
  -dumplog: Print the install log
  -allowUntrusted: Allow untrusted signatures
  -pkginfo: Show package information
  -volinfo: Show volumes the package can install to
  -query <flag>: Query package metadata

nvram: Manipulate firmware NVRAM variables
  -p: Print all variables
  -x: Use XML format for printing and reading
  -d <name>: Delete a variable
  -c: Delete all variables
  -f <file:file>: Set variables from a file
  [name=value]...

ioreg: Show the I/O Kit registry
  -l: Show properties of all objects
  -r: Show subtrees rooted at matching objects
  -c <class>: Match objects of this class
  -n <name>: Match objects with this name
  -k <key>: Match objects with this property key
  -p <plane>: Traverse this registry plane
  -w <width:number>: Clip output to this width (0 = no limit)
  -a: Archive output as XML
  -t: Show the tree structure
  -d <depth:number>: Limit tree depth

vm_stat: Show virtual memory statistics
  -c <count:number>: Number of samples to print
  [interval:number]

fs_usage: Report file system activity in real time
  -w: Use wide output
  -f <mode:{network|filesys|pathname|exec|diskio|cachehit}>: Filter by event type
  -e: Exclude the current process
  -t <seconds:number>: Run for this many seconds
  [process:process]...

purge: Flush the disk cache

afplay: Play an audio file
  -v,--volume <volume:number>: Playback volume
  -t,--time <seconds:number>: Play for this many seconds
  -r,--rate <rate:number>: Playback rate
  -q,--rQuality <quality:{0|1}>: Rate scaling quality
  <file:file>

textutil: Convert text between document formats
  -convert <format:{txt|html|rtf|rtfd|doc|docx|wordml|odt|webarchive}>: Convert to this format
  -cat <format:{txt|html|rtf|rtfd|doc|docx|wordml|odt|webarchive}>: Concatenate into this format
  -info: Show information about the files
  -output <file:file>: Write to this file
  -stdin: Read from standard input
  -stdout: Write to standard output
  -encoding <encoding>: Output text encoding
  <file:file>...

sysadminctl: Manage user accounts and system settings
  -addUser <user>: Create a user account
  -deleteUser <user:user>: Delete a user account
  -resetPasswordFor <user:user>: Reset a user's password
  -fullName <name>: Full name for -addUser
  -password <password>: Password for the account
  -home <path:dir>: Home directory for -addUser
  -admin: Make the new user an administrator
  -secureTokenStatus <user:user>: Show a user's Secure Token status
  -secureTokenOn <user:user>: Enable Secure Token for a user
  -guestAccount <state:{on|off|status}>: Manage the guest account
  -screenLock <state>: Set the screen lock delay or off

systemsetup: Configure machine settings
  -getcomputername: Show the computer name
  -setcomputername <name>: Set the computer name
  -gettimezone: Show the time zone
  -settimezone <timezone>: Set the time zone
  -listtimezones: List available time zones
  -getusingnetworktime: Show whether network time is used
  -setusingnetworktime <state:{on|off}>: Use network time
  -getnetworktimeserver: Show the network time server
  -setnetworktimeserver <server:host>: Set the network time server
  -getremotelogin: Show whether SSH is enabled
  -setremotelogin <state:{on|off}>: Enable or disable SSH
  -getsleep: Show sleep settings
  -setcomputersleep <minutes>: Set computer sleep time
  -setdisplaysleep <minutes>: Set display sleep time
  -getrestartfreeze: Show restart-on-freeze setting
  -setrestartfreeze <state:{on|off}>: Restart after a freeze

xattr: Display and manipulate extended attributes
  -l: Print values along with names
  -p <name>: Print the value of an attribute
  -w <name>: Write the value of an attribute
  -d <name>: Delete an attribute
  -c: Clear all attributes
  -r: Act recursively
  -s: Act on symlinks themselves
  -v: Print the file name with each result
  -x: Use hexadecimal for values
  <file:path>...

chflags: Change file flags
  -R: Change flags recursively
  -h: Change flags of symlinks themselves
  -v: Print changed files
  -f: Do not report errors
  <flags:{hidden|nohidden|uchg|nouchg|schg|noschg|uappnd|nouappnd|nodump|dump|opaque|noopaque}> <file:path>...

otool: Display parts of object files
  -L: Print shared libraries used
  -l: Print load commands
  -h: Print the Mach header
  -t: Print the text section
  -v: Print symbolically
  -V: Also symbolize operands
  -D: Print the shared library ID
  -f: Print the fat headers
  -arch <arch>: Select this architecture
  <file:file>...

lipo: Create or inspect universal binaries
  -info: Briefly list architectures
  -detailed_info: List architectures in detail
  -archs: Print architecture names only
  -create: Create a universal file from inputs
  -thin <arch>: Extract a single architecture
  -extract <arch>: Extract an architecture as a fat file
  -remove <arch>: Remove an architecture
  -output <file:file>: Write to this file
  <file:file>...

install_name_tool: Change dynamic shared library install names
  -id <name>: Change the library's install name
  -change <old>: Change a dependent library path
  -add_rpath <path>: Add an rpath
  -delete_rpath <path>: Delete an rpath
  -rpath <old>: Change an rpath
  <file:file>

profiles: Manage configuration profiles
  list: List installed profiles
  show: Show profile details
    -type <type:{configuration|enrollment|startup}>: Profile type to show
  remove: Remove a profile
    -identifier <id>: Profile identifier
    -all: Remove all profiles
  status: Show enrollment status
    -type <type:{enrollment|bootstraptoken}>: Status type
  renew: Renew enrollment or profiles
    -type <type:{enrollment}>: What to renew
