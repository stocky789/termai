# PowerShell cmdlets
@platforms powershell

# --- Navigation and the file system ----------------------------------------

Get-ChildItem,ls,dir,gci: List items in a location (PowerShell)
  -Path <path:path>: Location to list
  -LiteralPath,-LP <path:path>: Location to list, without wildcards
  -Filter <filter>: Provider filter, e.g. *.txt
  -Include <pattern>: Only include matching items
  -Exclude <pattern>: Exclude matching items
  -Recurse,-s: Include items in subdirectories
  -Depth <depth:number>: Limit recursion depth
  -Force: Include hidden and system items
  -Name: Return only item names
  -File: Return only files
  -Directory,-ad: Return only directories
  -Hidden,-ah: Return only hidden items
  -ReadOnly: Return only read-only items
  -System: Return only system items
  -Attributes <attributes>: Filter by file attributes
  -FollowSymlink: Follow symbolic links when recursing
  [path:path]
  &use ps_common

Set-Location,cd,chdir,sl: Change the current location (PowerShell)
  -Path <path:dir>: New location
  -LiteralPath,-LP <path:dir>: New location, without wildcards
  -PassThru: Return the new location
  -StackName <name>: Make this stack the current stack
  [path:dir]
  &use ps_common

Get-Location,pwd,gl: Get the current location (PowerShell)
  -PSDrive <drive>: Current location in this drive
  -PSProvider <provider>: Current location in this provider
  -Stack: Show the location stack
  -StackName <name>: Show this location stack

Push-Location,pushd: Push the location onto a stack and change to it
  -Path <path:dir>: New location
  -LiteralPath,-LP <path:dir>: New location, without wildcards
  -PassThru: Return the new location
  -StackName <name>: Location stack to use
  [path:dir]

Pop-Location,popd: Change to the location at the top of the stack
  -PassThru: Return the new location
  -StackName <name>: Location stack to use

Get-Item,gi: Get an item at a location (PowerShell)
  -Path <path:path>: Path of the item
  -LiteralPath,-LP <path:path>: Path of the item, without wildcards
  -Force: Get hidden and system items
  -Filter <filter>: Provider filter
  -Include <pattern>: Only include matching items
  -Exclude <pattern>: Exclude matching items
  -Stream <stream>: Get an alternate data stream
  <path:path>...
  &use ps_common

New-Item,ni: Create a new file, directory or other item
  -Path <path:path>: Location of the new item
  -Name <name>: Name of the new item
  -ItemType,-Type <type:{File|Directory|SymbolicLink|Junction|HardLink}>: Type of item to create
  -Value,-Target <value>: Content of the item or link target
  -Force: Overwrite or create missing parent directories
  [path:path]
  &use ps_common
  &use ps_risk

Remove-Item,rm,rmdir,del,erase,rd,ri: Delete files, directories and other items
  -Path <path:path>: Items to remove
  -LiteralPath,-LP <path:path>: Items to remove, without wildcards
  -Recurse: Remove items in subdirectories too
  -Force: Remove hidden and read-only items
  -Include <pattern>: Only remove matching items
  -Exclude <pattern>: Do not remove matching items
  -Filter <filter>: Provider filter
  -Stream <stream>: Remove an alternate data stream
  <path:path>...
  &use ps_common
  &use ps_risk

Copy-Item,cp,copy,cpi: Copy an item to another location
  -Path <path:path>: Items to copy
  -LiteralPath,-LP <path:path>: Items to copy, without wildcards
  -Destination <path:path>: Where to copy the items
  -Recurse: Copy subdirectories too
  -Force: Overwrite read-only items
  -Container: Preserve container objects
  -Include <pattern>: Only copy matching items
  -Exclude <pattern>: Do not copy matching items
  -Filter <filter>: Provider filter
  -PassThru: Return the copied items
  -ToSession <session>: Copy to a remote PSSession
  -FromSession <session>: Copy from a remote PSSession
  <path:path> [destination:path]
  &use ps_common
  &use ps_risk

Move-Item,mv,move,mi: Move an item to another location
  -Path <path:path>: Items to move
  -LiteralPath,-LP <path:path>: Items to move, without wildcards
  -Destination <path:path>: Where to move the items
  -Force: Overwrite existing items
  -Include <pattern>: Only move matching items
  -Exclude <pattern>: Do not move matching items
  -Filter <filter>: Provider filter
  -PassThru: Return the moved items
  <path:path> [destination:path]
  &use ps_common
  &use ps_risk

Rename-Item,ren,rni: Rename an item
  -Path <path:path>: Item to rename
  -LiteralPath,-LP <path:path>: Item to rename, without wildcards
  -NewName <name>: New name of the item
  -Force: Rename hidden or read-only items
  -PassThru: Return the renamed item
  <path:path> [newname]
  &use ps_common
  &use ps_risk

Test-Path: Check whether a path exists
  -Path <path:path>: Path to test
  -LiteralPath,-LP <path:path>: Path to test, without wildcards
  -PathType,-Type <type:{Any|Container|Leaf}>: Require a container or a leaf
  -IsValid: Only check that the path syntax is valid
  -NewerThan <date>: Require the item to be newer than a date
  -OlderThan <date>: Require the item to be older than a date
  -Include <pattern>: Only test matching items
  -Exclude <pattern>: Do not test matching items
  -Filter <filter>: Provider filter
  <path:path>

Join-Path: Combine a path and a child path
  -Path <path:path>: Parent path
  -ChildPath <path>: Child path to append
  -AdditionalChildPath <paths>: More child paths to append (PS 7)
  -Resolve: Resolve the joined path
  <path:path> [childpath]

Split-Path: Return a part of a path
  -Path <path:path>: Path to split
  -Leaf: Return the last element
  -LeafBase: Return the last element without extension (PS 7)
  -Extension: Return the extension (PS 7)
  -Parent: Return the parent container
  -Qualifier: Return the drive or provider qualifier
  -NoQualifier: Return the path without the qualifier
  -IsAbsolute: Return whether the path is absolute
  -Resolve: Resolve wildcards first
  <path:path>

Resolve-Path,rvpa: Resolve wildcards in a path
  -Path <path:path>: Path to resolve
  -LiteralPath,-LP <path:path>: Path to resolve, without wildcards
  -Relative: Return a path relative to the current location
  <path:path>

Get-ItemProperty,gp: Get the properties of an item or registry key
  -Path <path:path>: Item or registry key
  -LiteralPath,-LP <path:path>: Item, without wildcards
  -Name <name>: Property to get
  <path:path> [name]

Set-ItemProperty,sp: Set a property of an item or registry key
  -Path <path:path>: Item or registry key
  -LiteralPath,-LP <path:path>: Item, without wildcards
  -Name <name>: Property to set
  -Value <value>: New value of the property
  -PassThru: Return the changed item
  -Force: Set properties of hidden items
  <path:path> [name] [value]
  &use ps_risk

Invoke-Item,ii: Open an item with its default action
  -Path <path:path>: Item to open
  -LiteralPath,-LP <path:path>: Item to open, without wildcards
  <path:path>...

Get-Acl: Get the security descriptor of a file or key
  -Path <path:path>: Item to inspect
  -LiteralPath,-LP <path:path>: Item to inspect, without wildcards
  -Audit: Also get audit data from the SACL
  -Filter <filter>: Provider filter
  -Include <pattern>: Only include matching items
  -Exclude <pattern>: Exclude matching items
  [path:path]...

Set-Acl: Change the security descriptor of a file or key
  -Path <path:path>: Item to change
  -LiteralPath,-LP <path:path>: Item to change, without wildcards
  -AclObject <acl>: Security descriptor to apply
  -Passthru: Return the changed security descriptor
  <path:path> [aclobject]
  &use ps_common
  &use ps_risk

Unblock-File: Unblock files downloaded from the internet
  -Path <file:file>: Files to unblock
  -LiteralPath,-LP <file:file>: Files to unblock, without wildcards
  <file:file>...
  &use ps_risk

Get-PSDrive,gdr: Get drives in the current session
  -Name <name>: Drives to get
  -PSProvider <provider>: Only drives of this provider
  -Scope <scope>: Scope of the drives
  [name]...

New-PSDrive,ndr: Create a temporary or mapped network drive
  -Name <name>: Name of the new drive
  -PSProvider <provider:{FileSystem|Registry|Certificate|Variable|Alias|Environment|Function}>: Provider for the drive
  -Root <root:path>: Location the drive maps to
  -Persist: Create a persistent mapped network drive
  -Description <text>: Description of the drive
  -Credential <credential>: Credentials for the drive
  -Scope <scope>: Scope of the drive
  <name> [psprovider] [root:path]
  &use ps_risk

Remove-PSDrive: Remove a PowerShell drive
  -Name <name>: Drives to remove
  -PSProvider <provider>: Provider of the drives
  -Force: Remove the current drive too
  <name>...
  &use ps_risk

# --- File content -----------------------------------------------------------

Get-Content,cat,type,gc: Get the content of a file (PowerShell)
  -Path <file:file>: File to read
  -LiteralPath,-LP <file:file>: File to read, without wildcards
  -TotalCount,-Head,-First <n:number>: Read only the first n lines
  -Tail,-Last <n:number>: Read only the last n lines
  -Wait: Keep reading new lines as they are written
  -Raw: Return the whole file as one string
  -ReadCount <n:number>: Lines sent through the pipeline at a time
  -Delimiter <delimiter>: Split content on this delimiter
  -Stream <stream>: Read an alternate data stream
  -Force: Read hidden or read-only files
  -Include <pattern>: Only read matching files
  -Exclude <pattern>: Do not read matching files
  -Filter <filter>: Provider filter
  <path:file>...
  &use ps_encoding
  &use ps_common

Set-Content: Write or replace the content of a file
  -Path <file:file>: File to write
  -LiteralPath,-LP <file:file>: File to write, without wildcards
  -Value <value>: Content to write
  -NoNewline: Do not add a newline after the content
  -Force: Write to read-only files
  -PassThru: Return the written content
  -Stream <stream>: Write an alternate data stream
  <path:file> [value]
  &use ps_encoding
  &use ps_common
  &use ps_risk

Add-Content: Append content to a file
  -Path <file:file>: File to append to
  -LiteralPath,-LP <file:file>: File to append to, without wildcards
  -Value <value>: Content to append
  -NoNewline: Do not add a newline after the content
  -Force: Write to read-only files
  -PassThru: Return the appended content
  -Stream <stream>: Append to an alternate data stream
  <path:file> [value]
  &use ps_encoding
  &use ps_common
  &use ps_risk

Clear-Content,clc: Delete the content of a file but keep the file
  -Path <file:file>: Files to clear
  -LiteralPath,-LP <file:file>: Files to clear, without wildcards
  -Force: Clear read-only files
  -Stream <stream>: Clear an alternate data stream
  <path:file>...
  &use ps_risk

Out-File: Send output to a file
  -FilePath,-Path <file:file>: File to write
  -LiteralPath,-LP <file:file>: File to write, without wildcards
  -Append: Append to the end of the file
  -Force: Overwrite read-only files
  -NoClobber: Do not overwrite an existing file
  -NoNewline: Do not add newlines
  -Width <n:number>: Characters per line
  -InputObject <object>: Objects to write
  <filepath:file>
  &use ps_encoding
  &use ps_risk

Select-String,sls: Find text in strings and files (like grep)
  -Pattern <pattern>: Regular expression to search for
  -Path <file:file>: Files to search
  -LiteralPath,-LP <file:file>: Files to search, without wildcards
  -SimpleMatch: Use a literal match instead of a regex
  -CaseSensitive: Match case-sensitively
  -NotMatch: Find lines that do not match
  -AllMatches: Find more than one match per line
  -Context <n>: Lines of context before and after a match
  -List: Return only the first match in each file
  -Quiet: Return only true or false
  -Raw: Output only the matching strings (PS 7)
  -NoEmphasis: Do not highlight matches (PS 7)
  -Include <pattern>: Only search matching files
  -Exclude <pattern>: Do not search matching files
  -InputObject <text>: Text to search
  <pattern> [path:file]...
  &use ps_encoding

Get-FileHash: Compute the hash of a file
  -Path <file:file>: Files to hash
  -LiteralPath,-LP <file:file>: Files to hash, without wildcards
  -Algorithm <algorithm:{SHA1|SHA256|SHA384|SHA512|MD5}>: Hash algorithm (default SHA256)
  -InputStream <stream>: Hash a stream instead of a file
  <path:file>...

Expand-Archive: Extract files from a zip archive
  -Path <file:file>: Zip archive to extract
  -LiteralPath,-LP <file:file>: Zip archive, without wildcards
  -DestinationPath <dir:dir>: Directory to extract into
  -Force: Overwrite existing files
  -PassThru: Return the extracted files
  <path:file> [destination:dir]
  &use ps_common
  &use ps_risk

Compress-Archive: Create a zip archive from files and folders
  -Path <path:path>: Files and folders to compress
  -LiteralPath,-LP <path:path>: Files to compress, without wildcards
  -DestinationPath <file:file>: Path of the zip archive
  -CompressionLevel <level:{Optimal|NoCompression|Fastest}>: How much to compress
  -Update: Add or replace files in an existing archive
  -Force: Overwrite an existing archive
  -PassThru: Return the archive file
  <path:path>... [destination:file]
  &use ps_common
  &use ps_risk

Import-Csv,ipcsv: Create objects from a CSV file
  -Path <file:file>: CSV file to import
  -LiteralPath,-LP <file:file>: CSV file, without wildcards
  -Delimiter <char>: Field delimiter
  -Header <names>: Column headers to use
  -UseCulture: Use the culture's list separator
  <path:file>
  &use ps_encoding

Export-Csv,epcsv: Save objects to a CSV file
  -Path <file:file>: CSV file to write
  -LiteralPath,-LP <file:file>: CSV file, without wildcards
  -NoTypeInformation,-NTI: Omit the #TYPE header (default in PS 7)
  -IncludeTypeInformation,-ITI: Include the #TYPE header (PS 7)
  -Delimiter <char>: Field delimiter
  -UseCulture: Use the culture's list separator
  -UseQuotes <mode:{Never|Always|AsNeeded}>: When to quote fields (PS 7)
  -Append: Append to an existing file
  -Force: Overwrite read-only files
  -NoClobber: Do not overwrite an existing file
  -InputObject <object>: Objects to export
  <path:file>
  &use ps_encoding
  &use ps_risk

Get-Clipboard,gcb: Get the contents of the clipboard
  -Raw: Return the text as one string

Set-Clipboard,scb: Set the contents of the clipboard
  -Value <text>: Text to put on the clipboard
  -Append: Append instead of replacing
  -PassThru: Return the value
  [value]
  &use ps_risk

# --- Pipeline and formatting --------------------------------------------------

Select-Object,select: Select objects or object properties
  -Property <properties>: Properties to select
  -ExpandProperty <property>: Expand a single property's value
  -ExcludeProperty <properties>: Properties to leave out
  -First <n:number>: Select the first n objects
  -Last <n:number>: Select the last n objects
  -Skip <n:number>: Skip the first n objects
  -SkipLast <n:number>: Skip the last n objects
  -Unique: Select only unique objects
  -Index <indexes>: Select objects by index
  -Wait: Turn off the -First optimization
  -InputObject <object>: Objects to select from
  [property]...

Where-Object,where,?: Select objects that match a condition
  -FilterScript <scriptblock>: Script block used to filter
  -Property <property>: Property to compare
  -Value <value>: Value to compare against
  -EQ: Property equals the value
  -NE: Property does not equal the value
  -GT: Property is greater than the value
  -GE: Property is greater than or equal to the value
  -LT: Property is less than the value
  -LE: Property is less than or equal to the value
  -Like: Property matches a wildcard pattern
  -NotLike: Property does not match a wildcard pattern
  -Match: Property matches a regex
  -NotMatch: Property does not match a regex
  -Contains: Property collection contains the value
  -NotContains: Property collection lacks the value
  -In: Property is in the value collection
  -NotIn: Property is not in the value collection
  -InputObject <object>: Objects to filter
  [filter]

Sort-Object,sort: Sort objects by property values
  -Property <properties>: Properties to sort by
  -Descending: Sort in descending order
  -Unique: Remove duplicates
  -CaseSensitive: Sort case-sensitively
  -Top <n:number>: Return the first n sorted objects (PS 7)
  -Bottom <n:number>: Return the last n sorted objects (PS 7)
  -Stable: Keep the input order of equal objects (PS 7)
  -Culture <culture>: Culture to use for sorting
  -InputObject <object>: Objects to sort
  [property]...

Group-Object,group: Group objects that share a property value
  -Property <properties>: Properties to group by
  -NoElement: Omit the group members
  -AsHashTable: Return a hashtable
  -AsString: Convert hashtable keys to strings
  -CaseSensitive: Group case-sensitively
  -InputObject <object>: Objects to group
  [property]...

Measure-Object,measure: Count objects or measure property values
  -Property <properties>: Properties to measure
  -Sum: Sum the property values
  -Average: Average the property values
  -Maximum: Find the maximum value
  -Minimum: Find the minimum value
  -StandardDeviation: Compute the standard deviation (PS 7)
  -AllStats: Compute all statistics (PS 7)
  -Line: Count lines in text input
  -Word: Count words in text input
  -Character: Count characters in text input
  -IgnoreWhiteSpace: Ignore whitespace when counting characters
  -InputObject <object>: Objects to measure
  [property]...

Format-Table,ft: Format output as a table
  -Property <properties>: Properties to show
  -AutoSize: Size columns to fit the data
  -Wrap: Wrap long text instead of truncating
  -HideTableHeaders: Omit column headings
  -GroupBy <property>: Show a table per property value
  -RepeatHeader: Repeat the header after each screen
  -View <view>: Use an alternate table view
  -Force: Show all error and debug information
  [property]...

Format-List,fl: Format output as a list of properties
  -Property <properties>: Properties to show, or * for all
  -GroupBy <property>: Show a list per property value
  -View <view>: Use an alternate list view
  -Force: Show all error and debug information
  [property]...

Out-String: Convert objects to strings
  -Width <n:number>: Characters per line
  -Stream: Send a string per line
  -NoNewline: Remove all newlines (PS 7)
  -InputObject <object>: Objects to convert

Out-GridView,ogv: Show output in an interactive grid window
  -Title <title>: Window title
  -PassThru: Return the selected items
  -OutputMode <mode:{None|Single|Multiple}>: How many items can be selected
  -Wait: Wait until the window is closed

Out-Null: Discard output

Get-Member,gm: Get the properties and methods of objects
  -MemberType,-Type <type:{AliasProperty|CodeProperty|Property|NoteProperty|ScriptProperty|Properties|PropertySet|Method|CodeMethod|ScriptMethod|Methods|ParameterizedProperty|MemberSet|Event|Dynamic|All}>: Member types to get
  -Name <name>: Members to get
  -Static: Get only static members
  -Force: Include intrinsic and hidden members
  -View <view:{Extended|Adapted|Base|All}>: Member view to show
  -InputObject <object>: Object to inspect
  [name]...

# --- Processes, services and jobs ---------------------------------------------

Get-Process,ps,gps: Get the processes running on the computer
  -Name,-ProcessName <name:process>: Processes to get by name
  -Id,-PID <id:process>: Processes to get by ID
  -IncludeUserName: Include the user that owns each process
  -Module: Get the modules each process loaded
  -FileVersionInfo,-FV: Get file version information
  -InputObject <process>: Process objects to get
  [name:process]...
  &use ps_common

Stop-Process,kill,spps: Stop one or more running processes
  -Id <id:process>: Processes to stop by ID
  -Name,-ProcessName <name:process>: Processes to stop by name
  -InputObject <process>: Process objects to stop
  -Force: Stop without prompting
  -PassThru: Return the stopped processes
  [id:process]...
  &use ps_common
  &use ps_risk

Start-Process,saps,start: Start one or more processes
  -FilePath <file:command>: Program or document to start
  -ArgumentList,-Args <arguments>: Arguments to pass
  -Verb <verb:{RunAs|Open|Edit|Print|RunAsUser}>: Verb to use, e.g. RunAs to elevate
  -WorkingDirectory <dir:dir>: Working directory of the process
  -Wait: Wait for the process to exit
  -NoNewWindow: Run in the current console window
  -PassThru: Return the started process
  -WindowStyle <style:{Normal|Hidden|Minimized|Maximized}>: Window state of the new process
  -Credential <credential>: Run as another user
  -LoadUserProfile: Load the user's profile
  -UseNewEnvironment: Use a new default environment
  -RedirectStandardInput <file:file>: Read standard input from a file
  -RedirectStandardOutput <file:file>: Write standard output to a file
  -RedirectStandardError <file:file>: Write standard error to a file
  <filepath:command> [arguments]...
  &use ps_common

Wait-Process: Wait for processes to stop
  -Id <id:process>: Processes to wait for by ID
  -Name <name:process>: Processes to wait for by name
  -Timeout <seconds:number>: Maximum time to wait
  [name:process]...

Get-Service,gsv: Get the services on the computer
  -Name,-ServiceName <name:service>: Services to get by name
  -DisplayName <name:service>: Services to get by display name
  -Include <pattern>: Only include matching services
  -Exclude <pattern>: Exclude matching services
  -DependentServices: Get services that depend on this one
  -RequiredServices,-SDO: Get services this one depends on
  -InputObject <service>: Service objects to get
  [name:service]...
  &use ps_common

Start-Service,sasv: Start one or more stopped services
  -Name,-ServiceName <name:service>: Services to start by name
  -DisplayName <name:service>: Services to start by display name
  -Include <pattern>: Only start matching services
  -Exclude <pattern>: Do not start matching services
  -PassThru: Return the services
  -InputObject <service>: Service objects to start
  <name:service>...
  &use ps_common
  &use ps_risk

Stop-Service,spsv: Stop one or more running services
  -Name,-ServiceName <name:service>: Services to stop by name
  -DisplayName <name:service>: Services to stop by display name
  -Include <pattern>: Only stop matching services
  -Exclude <pattern>: Do not stop matching services
  -Force: Stop even if other services depend on it
  -NoWait: Return without waiting for the service to stop
  -PassThru: Return the services
  -InputObject <service>: Service objects to stop
  <name:service>...
  &use ps_common
  &use ps_risk

Restart-Service: Stop and then start one or more services
  -Name,-ServiceName <name:service>: Services to restart by name
  -DisplayName <name:service>: Services to restart by display name
  -Include <pattern>: Only restart matching services
  -Exclude <pattern>: Do not restart matching services
  -Force: Restart even if other services depend on it
  -PassThru: Return the services
  -InputObject <service>: Service objects to restart
  <name:service>...
  &use ps_common
  &use ps_risk

Suspend-Service: Pause one or more running services
  -Name,-ServiceName <name:service>: Services to pause
  -PassThru: Return the services
  <name:service>...
  &use ps_risk

Resume-Service: Resume one or more paused services
  -Name,-ServiceName <name:service>: Services to resume
  -PassThru: Return the services
  <name:service>...
  &use ps_risk

Set-Service: Change the properties of a service
  -Name,-ServiceName <name:service>: Service to change
  -DisplayName <name>: New display name
  -Description <text>: New description
  -StartupType <type:{Automatic|AutomaticDelayedStart|Manual|Disabled}>: Start mode of the service
  -Status <status:{Running|Stopped|Paused}>: Start, stop or pause the service
  -Credential <credential>: Account the service runs as (PS 7)
  -PassThru: Return the service
  -InputObject <service>: Service object to change
  <name:service>
  &use ps_common
  &use ps_risk

New-Service: Create a new Windows service
  -Name <name>: Name of the service
  -BinaryPathName <path:file>: Path of the service executable
  -DisplayName <name>: Display name of the service
  -Description <text>: Description of the service
  -StartupType <type:{Automatic|AutomaticDelayedStart|Manual|Disabled}>: Start mode of the service
  -Credential <credential>: Account the service runs as
  -DependsOn <services:service>: Services this one depends on
  <name> <binarypathname:file>
  &use ps_risk

Start-Job,sajb: Start a PowerShell background job
  -ScriptBlock <scriptblock>: Commands to run in the job
  -FilePath <file:file>: Script to run in the job
  -Name <name>: Name of the job
  -ArgumentList <arguments>: Arguments for the script
  -Credential <credential>: Run as another user
  -WorkingDirectory <dir:dir>: Working directory of the job (PS 7)
  [scriptblock]

Get-Job,gjb: Get PowerShell background jobs
  -Id <id:number>: Jobs to get by ID
  -Name <name>: Jobs to get by name
  -State <state:{NotStarted|Running|Completed|Failed|Stopped|Blocked|Suspended|Disconnected}>: Jobs in this state
  -Newest <n:number>: Get the most recent n jobs
  [id:number]...

Receive-Job,rcjb: Get the results of background jobs
  -Id <id:number>: Jobs by ID
  -Name <name>: Jobs by name
  -Keep: Keep the results for later
  -Wait: Wait for the jobs to finish
  -AutoRemoveJob: Delete the job after returning results
  [id:number]...

Wait-Job,wjb: Wait for background jobs to finish
  -Id <id:number>: Jobs by ID
  -Name <name>: Jobs by name
  -Any: Return when any job finishes
  -Timeout <seconds:number>: Maximum time to wait
  [id:number]...

Stop-Job,spjb: Stop background jobs
  -Id <id:number>: Jobs by ID
  -Name <name>: Jobs by name
  -PassThru: Return the jobs
  [id:number]...
  &use ps_risk

Remove-Job,rjb: Delete background jobs
  -Id <id:number>: Jobs by ID
  -Name <name>: Jobs by name
  -State <state:{NotStarted|Running|Completed|Failed|Stopped|Blocked|Suspended|Disconnected}>: Remove jobs in this state
  -Force: Delete running jobs too
  [id:number]...
  &use ps_risk

Get-ScheduledTask: Get scheduled tasks
  -TaskName <name>: Tasks to get by name
  -TaskPath <path>: Tasks in this folder
  [taskname]...

Start-ScheduledTask: Start a scheduled task now
  -TaskName <name>: Task to start
  -TaskPath <path>: Folder of the task
  <taskname>

Stop-ScheduledTask: Stop a running scheduled task
  -TaskName <name>: Task to stop
  -TaskPath <path>: Folder of the task
  <taskname>

Enable-ScheduledTask: Enable a scheduled task
  -TaskName <name>: Task to enable
  -TaskPath <path>: Folder of the task
  <taskname>

Disable-ScheduledTask: Disable a scheduled task
  -TaskName <name>: Task to disable
  -TaskPath <path>: Folder of the task
  <taskname>

Register-ScheduledTask: Register a scheduled task
  -TaskName <name>: Name of the task
  -TaskPath <path>: Folder for the task
  -Action <action>: Action from New-ScheduledTaskAction
  -Trigger <trigger>: Trigger from New-ScheduledTaskTrigger
  -Settings <settings>: Settings from New-ScheduledTaskSettingsSet
  -User <user:user>: Account the task runs as
  -RunLevel <level:{Limited|Highest}>: Run with limited or highest privileges
  -Description <text>: Description of the task
  -Force: Overwrite an existing task
  <taskname>

Unregister-ScheduledTask: Delete a scheduled task
  -TaskName <name>: Task to delete
  -TaskPath <path>: Folder of the task
  <taskname>

# --- Networking ---------------------------------------------------------------

Invoke-WebRequest,iwr,curl,wget: Send an HTTP request and get the response
  -UseBasicParsing: Skip DOM parsing (always on in PS 7)
  -Resume: Resume a partial download (PS 7)
  -SkipHttpErrorCheck: Do not fail on HTTP error status (PS 7)
  <uri:url>
  &use ps_web
  &use ps_common

Invoke-RestMethod,irm: Send an HTTP request to a REST API
  -ResponseHeadersVariable,-RHV <name>: Store response headers here (PS 7)
  -StatusCodeVariable <name>: Store the status code here (PS 7)
  -SkipHttpErrorCheck: Do not fail on HTTP error status (PS 7)
  -FollowRelLink,-FL: Follow pagination rel links
  <uri:url>
  &use ps_web
  &use ps_common

Test-NetConnection,tnc: Show diagnostics for a network connection
  -ComputerName,-RemoteAddress,-cn <host:host>: Target host name or address
  -Port,-RemotePort <port:port>: TCP port to test
  -CommonTCPPort <port:{HTTP|RDP|SMB|WINRM}>: Test a well-known TCP port
  -TraceRoute: Run a traceroute to the target
  -Hops <n:number>: Maximum hops for the traceroute
  -InformationLevel <level:{Quiet|Detailed}>: Amount of detail to return
  -DiagnoseRouting: Show route diagnostics
  -ConstrainInterface <index:number>: Use this interface for routing
  -ConstrainSourceAddress <address>: Use this source address
  [host:host]

Test-Connection: Send ICMP echo requests (ping)
  -TargetName,-ComputerName <host:host>: Host to ping
  -Count <n:number>: Number of echo requests to send
  -Delay <seconds:number>: Seconds between pings
  -BufferSize <bytes:number>: Size of the ping buffer
  -MaxHops,-TimeToLive <n:number>: Maximum hops
  -Quiet: Return only true or false
  -IPv4: Use IPv4 (PS 7)
  -IPv6: Use IPv6 (PS 7)
  -Repeat: Ping continuously (PS 7)
  -TimeoutSeconds <seconds:number>: Ping timeout in seconds (PS 7)
  -Traceroute: Trace the route to the host (PS 7)
  -TcpPort <port:port>: Test a TCP port instead of pinging (PS 7)
  -ResolveDestination: Resolve destination names (PS 7)
  <target:host>...

Resolve-DnsName: Perform a DNS lookup
  -Name <name:host>: Name to resolve
  -Type <type:{A|AAAA|A_AAAA|ANY|CNAME|MX|NS|PTR|SOA|SRV|TXT|CAA}>: Record type to query
  -Server <server:host>: DNS server to query
  -DnsOnly: Use only DNS, not LLMNR or NetBIOS
  -NoHostsFile: Do not use the hosts file
  -CacheOnly: Only query the local cache
  -TcpOnly: Use TCP only
  -QuickTimeout: Do not wait for slow responses
  -NoRecursion: Ask the server not to recurse
  <name:host>

Get-NetIPAddress: Get IP address configuration
  -InterfaceAlias <alias:interface>: Addresses on this interface
  -InterfaceIndex <index:number>: Addresses on this interface index
  -AddressFamily <family:{IPv4|IPv6}>: Address family to get
  -IPAddress <address>: Get a specific address
  -Type <type:{Unicast|Anycast}>: Address type
  -PrefixOrigin <origin:{Other|Manual|WellKnown|Dhcp|RouterAdvertisement}>: How the prefix was assigned

New-NetIPAddress: Create and configure an IP address
  -InterfaceAlias <alias:interface>: Interface to configure
  -InterfaceIndex <index:number>: Interface index to configure
  -IPAddress <address>: Address to add
  -PrefixLength <n:number>: Subnet prefix length
  -DefaultGateway <address>: Default gateway
  -AddressFamily <family:{IPv4|IPv6}>: Address family

Remove-NetIPAddress: Remove an IP address
  -InterfaceAlias <alias:interface>: Interface of the address
  -IPAddress <address>: Address to remove
  -AddressFamily <family:{IPv4|IPv6}>: Address family
  &use ps_risk

Get-NetIPConfiguration,gip: Get IP configuration of network interfaces
  -InterfaceAlias <alias:interface>: Interface to show
  -InterfaceIndex <index:number>: Interface index to show
  -All: Include disconnected interfaces
  -Detailed: Show more properties
  [interface:interface]

Get-NetAdapter: Get network adapter properties
  -Name <name:interface>: Adapters to get by name
  -InterfaceDescription <description>: Adapters by description
  -InterfaceIndex <index:number>: Adapters by interface index
  -Physical: Only physical adapters
  -IncludeHidden: Include hidden adapters
  [name:interface]...

Enable-NetAdapter: Enable a network adapter
  -Name <name:interface>: Adapter to enable
  <name:interface>...

Disable-NetAdapter: Disable a network adapter
  -Name <name:interface>: Adapter to disable
  <name:interface>...

Restart-NetAdapter: Restart a network adapter
  -Name <name:interface>: Adapter to restart
  <name:interface>...

Get-NetTCPConnection: Get current TCP connections
  -LocalAddress <address>: Filter by local address
  -LocalPort <port:port>: Filter by local port
  -RemoteAddress <address>: Filter by remote address
  -RemotePort <port:port>: Filter by remote port
  -State <state:{Closed|Listen|SynSent|SynReceived|Established|FinWait1|FinWait2|CloseWait|Closing|LastAck|TimeWait|DeleteTCB|Bound}>: Filter by connection state
  -OwningProcess <pid:process>: Filter by owning process ID

Get-NetUDPEndpoint: Get current UDP endpoints
  -LocalAddress <address>: Filter by local address
  -LocalPort <port:port>: Filter by local port
  -OwningProcess <pid:process>: Filter by owning process ID

Get-NetRoute: Get the IP routing table
  -DestinationPrefix <prefix>: Filter by destination prefix
  -InterfaceAlias <alias:interface>: Filter by interface
  -AddressFamily <family:{IPv4|IPv6}>: Filter by address family
  -NextHop <address>: Filter by next hop

Get-DnsClientServerAddress: Get DNS servers of network interfaces
  -InterfaceAlias <alias:interface>: Interface to show
  -AddressFamily <family:{IPv4|IPv6}>: Address family

Set-DnsClientServerAddress: Set DNS servers for an interface
  -InterfaceAlias <alias:interface>: Interface to configure
  -InterfaceIndex <index:number>: Interface index to configure
  -ServerAddresses <addresses>: DNS server addresses
  -ResetServerAddresses: Reset to the default (DHCP) servers

Clear-DnsClientCache: Clear the DNS client cache

Get-NetFirewallRule: Get Windows Firewall rules
  -Name <name>: Rules by name
  -DisplayName <name>: Rules by display name
  -DisplayGroup <group>: Rules by group
  -Enabled <enabled:{True|False}>: Only enabled or disabled rules
  -Direction <direction:{Inbound|Outbound}>: Rules for this direction
  -Action <action:{Allow|Block|NotConfigured}>: Rules with this action
  -All: Get all rules

New-NetFirewallRule: Create a Windows Firewall rule
  -DisplayName <name>: Display name of the rule
  -Name <name>: Unique name of the rule
  -Direction <direction:{Inbound|Outbound}>: Traffic direction
  -Action <action:{Allow|Block|NotConfigured}>: Allow or block matching traffic
  -Protocol <protocol:{TCP|UDP|ICMPv4|ICMPv6|Any}>: IP protocol
  -LocalPort <port:port>: Local port or range
  -RemotePort <port:port>: Remote port or range
  -RemoteAddress <address>: Remote addresses
  -Program <program:file>: Path of the program
  -Profile <profile:{Any|Domain|Private|Public}>: Network profiles the rule applies to
  -Enabled <enabled:{True|False}>: Whether the rule is enabled
  -Description <text>: Description of the rule

Remove-NetFirewallRule: Delete Windows Firewall rules
  -Name <name>: Rules by name
  -DisplayName <name>: Rules by display name
  &use ps_risk

Enable-NetFirewallRule: Enable Windows Firewall rules
  -Name <name>: Rules by name
  -DisplayName <name>: Rules by display name
  -DisplayGroup <group>: Rules by group

Disable-NetFirewallRule: Disable Windows Firewall rules
  -Name <name>: Rules by name
  -DisplayName <name>: Rules by display name
  -DisplayGroup <group>: Rules by group

Get-SmbShare: Get SMB shares on the computer
  -Name <name>: Shares to get
  [name]...

New-SmbShare: Create an SMB share
  -Name <name>: Name of the share
  -Path <path:dir>: Folder to share
  -FullAccess <accounts>: Accounts with full access
  -ChangeAccess <accounts>: Accounts with change access
  -ReadAccess <accounts>: Accounts with read access
  -Description <text>: Description of the share

Remove-SmbShare: Delete an SMB share
  -Name <name>: Share to delete
  -Force: Delete without prompting
  <name>

# --- Remoting -----------------------------------------------------------------

Invoke-Command,icm: Run commands on local or remote computers
  -ScriptBlock <scriptblock>: Commands to run
  -FilePath <file:file>: Local script to run remotely
  -ArgumentList,-Args <arguments>: Arguments for the commands
  -AsJob: Run as a background job
  -ThrottleLimit <n:number>: Maximum concurrent connections
  -InDisconnectedSession: Run in a disconnected session
  [computer:host]...
  &use ps_remote
  &use ps_common

Enter-PSSession,etsn: Start an interactive remote session
  -Name <name>: Enter the session with this name
  -Id <id:number>: Enter the session with this ID
  [computer:host]
  &use ps_remote

Exit-PSSession,exsn: End an interactive remote session

New-PSSession,nsn: Create a persistent remote session
  -Name <name>: Friendly name for the session
  [computer:host]...
  &use ps_remote

Get-PSSession,gsn: Get PowerShell sessions
  -ComputerName,-Cn <computer:host>: Sessions on this computer
  -Name <name>: Sessions by name
  -Id <id:number>: Sessions by ID

Remove-PSSession,rsn: Close PowerShell sessions
  -ComputerName,-Cn <computer:host>: Sessions on this computer
  -Name <name>: Sessions by name
  -Id <id:number>: Sessions by ID
  &use ps_risk

Enable-PSRemoting: Configure the computer for remote commands
  -Force: Skip all confirmation prompts
  -SkipNetworkProfileCheck: Allow on public networks
  &use ps_risk

# --- Modules, commands and help -----------------------------------------------

Get-Command,gcm: Get all commands, or find a command
  -Name <name:command>: Commands by name
  -CommandType,-Type <type:{Alias|Function|Filter|Cmdlet|ExternalScript|Application|Script|Configuration|All}>: Command types to get
  -Module <module>: Commands from this module
  -Verb <verb>: Commands with this verb
  -Noun <noun>: Commands with this noun
  -Syntax: Show the command's syntax
  -All: Get all commands with the same name
  -ListImported: Only commands in the current session
  -ShowCommandInfo: Show command information
  [name:command]...

Get-Help,man,help: Display help about commands and concepts
  -Name <name:command>: Command or topic to show
  -Full: Show the entire help article
  -Detailed: Show parameter descriptions and examples
  -Examples: Show only examples
  -Online: Open the online help
  -Parameter <name>: Show help for one parameter
  -Category <category>: Only help of this category
  [name:command]

Update-Help: Download and install the newest help files
  -Module <module>: Update help for these modules
  -UICulture <culture>: Culture of the help files
  -Force: Update even if checked recently
  -Scope <scope:{CurrentUser|AllUsers}>: Where to install help (PS 7)

Get-Alias,gal: Get the aliases in the current session
  -Name <name>: Aliases by name
  -Definition <command:command>: Aliases for this command
  -Exclude <pattern>: Exclude matching aliases
  [name]...

Set-Alias,sal: Create or change an alias
  -Name <name>: Name of the alias
  -Value <command:command>: Command the alias runs
  -Option <option:{None|ReadOnly|Constant|Private|AllScope}>: Alias options
  -Scope <scope:{Global|Local|Script|Private}>: Scope of the alias
  -Force: Change a read-only alias
  <name> <value:command>
  &use ps_risk

New-Alias,nal: Create a new alias
  -Name <name>: Name of the alias
  -Value <command:command>: Command the alias runs
  -Option <option:{None|ReadOnly|Constant|Private|AllScope}>: Alias options
  -Scope <scope:{Global|Local|Script|Private}>: Scope of the alias
  -Force: Overwrite an existing alias
  <name> <value:command>
  &use ps_risk

Get-Module,gmo: Get modules loaded or available
  -Name <name>: Modules by name
  -ListAvailable: List all installed modules
  -All: Get all modules, including nested ones
  -Refresh: Refresh the module cache
  -FullyQualifiedName <spec>: Modules by full specification
  [name]...

Import-Module,ipmo: Add modules to the current session
  -Name <name>: Modules to import
  -Force: Re-import a module that is already loaded
  -Global: Import into the global scope
  -Prefix <prefix>: Prefix added to imported nouns
  -Function <names>: Import only these functions
  -Cmdlet <names>: Import only these cmdlets
  -RequiredVersion <version>: Import exactly this version
  -MinimumVersion <version>: Import at least this version
  -PassThru: Return the imported module
  -Scope <scope:{Local|Global}>: Scope to import into
  -DisableNameChecking: Suppress unapproved-verb warnings
  -UseWindowsPowerShell,-UseWinPS: Load via Windows PowerShell (PS 7)
  <name>...
  &use ps_common

Remove-Module,rmo: Remove modules from the current session
  -Name <name>: Modules to remove
  -Force: Remove read-only modules too
  <name>...
  &use ps_risk

Find-Module: Find modules in a repository
  -Name <name>: Modules to find
  -Repository <repository>: Search this repository
  -RequiredVersion <version>: Find exactly this version
  -MinimumVersion <version>: Minimum version to find
  -AllVersions: Return every version
  -AllowPrerelease: Include prerelease versions
  -Tag <tags>: Modules with these tags
  -Command <names>: Modules containing these commands
  -Filter <filter>: Repository-specific search filter
  [name]...

Install-Module: Install a module from a repository
  -Name <name>: Modules to install
  -RequiredVersion <version>: Install exactly this version
  -MinimumVersion <version>: Minimum version to install
  -MaximumVersion <version>: Maximum version to install
  -Repository <repository>: Install from this repository
  -Scope <scope:{CurrentUser|AllUsers}>: Install for the user or all users
  -Force: Install even if already installed
  -AllowClobber: Overwrite commands from other modules
  -AllowPrerelease: Allow prerelease versions
  -SkipPublisherCheck: Skip the publisher check
  -AcceptLicense: Accept the license without prompting
  <name>...
  &use ps_common
  &use ps_risk

Update-Module: Update installed modules
  -Name <name>: Modules to update
  -RequiredVersion <version>: Update to exactly this version
  -MaximumVersion <version>: Maximum version to update to
  -Force: Update even if current
  -AllowPrerelease: Allow prerelease versions
  -AcceptLicense: Accept the license without prompting
  [name]...
  &use ps_common
  &use ps_risk

Uninstall-Module: Uninstall a module
  -Name <name>: Modules to uninstall
  -RequiredVersion <version>: Uninstall exactly this version
  -AllVersions: Uninstall every version
  -Force: Uninstall even if other modules depend on it
  <name>...
  &use ps_risk

Get-InstalledModule: Get modules installed by PowerShellGet
  -Name <name>: Modules by name
  -AllVersions: List every installed version
  [name]...

Get-ExecutionPolicy: Get the script execution policies
  -Scope <scope:{Process|CurrentUser|LocalMachine|UserPolicy|MachinePolicy}>: Policy of this scope
  -List: List the policy of every scope

Set-ExecutionPolicy: Set the script execution policy
  -ExecutionPolicy <policy:{AllSigned|Bypass|Default|RemoteSigned|Restricted|Undefined|Unrestricted}>: Policy to set
  -Scope <scope:{Process|CurrentUser|LocalMachine}>: Scope of the policy
  -Force: Do not prompt for confirmation
  <policy:{AllSigned|Bypass|Default|RemoteSigned|Restricted|Undefined|Unrestricted}>
  &use ps_risk

Set-StrictMode: Enforce coding rules in the current scope
  -Version <version:{1.0|2.0|3.0|Latest}>: Strict mode version
  -Off: Turn strict mode off

Get-History,history,h,ghy: Get commands entered in this session
  -Id <id:number>: Entries by ID
  -Count <n:number>: Number of recent entries to get
  [id:number]...

Clear-History,clhy: Delete entries from the session history
  -Id <id:number>: Entries by ID
  -Count <n:number>: Number of entries to delete
  -Newest: Delete the newest entries

Invoke-Expression,iex: Run a string as a command
  -Command <string>: String to run
  <command>

Start-Transcript: Record the session to a text file
  -Path <file:file>: Transcript file
  -OutputDirectory <dir:dir>: Directory for the transcript
  -Append: Append to an existing file
  -NoClobber: Do not overwrite an existing file
  -IncludeInvocationHeader: Log the time of each command
  -UseMinimalHeader: Use a short header (PS 7)
  -Force: Overwrite read-only files
  [path:file]

Stop-Transcript: Stop the session transcript

Get-PSReadLineOption: Get PSReadLine module options

Set-PSReadLineOption: Customize PSReadLine command-line editing
  -EditMode <mode:{Windows|Emacs|Vi}>: Key binding style
  -PredictionSource <source:{None|History|Plugin|HistoryAndPlugin}>: Source of predictive suggestions
  -PredictionViewStyle <style:{InlineView|ListView}>: How suggestions are shown
  -HistoryNoDuplicates: Do not save duplicate history entries
  -HistorySaveStyle <style:{SaveIncrementally|SaveAtExit|SaveNothing}>: When to save history
  -HistorySavePath <file:file>: History file location
  -MaximumHistoryCount <n:number>: Maximum history entries to keep
  -BellStyle <style:{None|Visual|Audible}>: Bell feedback style
  -Colors <hashtable>: Token colors

Get-PSReadLineKeyHandler: List PSReadLine key bindings
  -Bound: Show bound keys
  -Unbound: Show unbound functions

Set-PSReadLineKeyHandler: Bind a key to a PSReadLine function
  -Chord,-Key <chord>: Key or key sequence
  -Function <function>: PSReadLine function to run
  -ScriptBlock <scriptblock>: Script block to run
  -BriefDescription <text>: Short description of the binding

# --- Variables, output and misc -----------------------------------------------

Get-Variable,gv: Get variables in the current session
  -Name <name>: Variables by name
  -ValueOnly: Return only the values
  -Scope <scope>: Scope to look in
  -Exclude <pattern>: Exclude matching variables
  [name]...

Set-Variable,set,sv: Set the value of a variable
  -Name <name>: Variable to set
  -Value <value>: Value to assign
  -Scope <scope>: Scope of the variable
  -Option <option:{None|ReadOnly|Constant|Private|AllScope}>: Variable options
  -Force: Change a read-only variable
  -PassThru: Return the variable
  <name> [value]
  &use ps_risk

Write-Output,echo,write: Send objects to the pipeline
  -InputObject <object>: Objects to send
  -NoEnumerate: Do not enumerate collections
  [object]...

Write-Host: Write text directly to the console
  -Object <object>: Objects to display
  -NoNewline: Do not add a trailing newline
  -Separator <string>: Separator between objects
  [object]...
  &use ps_color

Write-Error: Write an error to the error stream
  -Message <text>: Error message
  -Category <category>: Error category
  -ErrorId <id>: Error identifier
  [message]

Write-Warning: Write a warning message
  -Message <text>: Warning message
  <message>

Write-Verbose: Write text to the verbose stream
  -Message <text>: Verbose message
  <message>

Read-Host: Read a line of input from the console
  -Prompt <text>: Prompt to display
  -AsSecureString: Mask input and return a SecureString
  -MaskInput: Mask input but return a string (PS 7)
  [prompt]

Clear-Host,cls,clear: Clear the console screen

Get-Date: Get the current date and time
  -Date <date>: Date to use instead of now
  -Format <format>: .NET format string, e.g. yyyy-MM-dd
  -UFormat <format>: Unix format string, e.g. %Y-%m-%d
  -DisplayHint <hint:{Date|Time|DateTime}>: Show only the date or time
  -AsUTC: Convert the result to UTC (PS 7)
  -UnixTimeSeconds <seconds:number>: Date from a Unix timestamp (PS 7)
  -Year <n:number>: Year to set
  -Month <n:number>: Month to set
  -Day <n:number>: Day to set
  -Hour <n:number>: Hour to set
  -Minute <n:number>: Minute to set
  -Second <n:number>: Second to set
  [date]

Set-Date: Change the system date and time
  -Date <date>: New date and time
  -Adjust <timespan>: Add or subtract a time span
  [date]
  &use ps_risk

Start-Sleep,sleep: Pause for a period of time
  -Seconds <seconds:number>: Seconds to sleep
  -Milliseconds,-ms <ms:number>: Milliseconds to sleep
  -Duration <timespan>: Time span to sleep (PS 7)
  [seconds:number]

Measure-Command: Measure the time a script block takes
  -Expression <scriptblock>: Script block to time
  <expression>

Get-Random: Get a random number or pick random items
  -Minimum <n:number>: Minimum value (inclusive)
  -Maximum <n:number>: Maximum value (exclusive)
  -Count <n:number>: Number of items to pick
  -SetSeed <n:number>: Seed for the random generator
  -Shuffle: Return all input items in random order (PS 7)
  -InputObject <objects>: Collection to pick from

New-Guid: Create a new GUID

Get-Credential: Prompt for a user name and password
  -UserName <user:user>: Prefill the user name
  -Message <text>: Message to show in the prompt
  -Title <text>: Title of the prompt (PS 7)
  -Credential <credential>: Credential to prompt for
  [credential]

Compare-Object,diff,compare: Compare two sets of objects
  -ReferenceObject <objects>: Reference collection
  -DifferenceObject <objects>: Collection to compare
  -Property <properties>: Properties to compare
  -IncludeEqual: Also show equal items
  -ExcludeDifferent: Show only equal items
  -PassThru: Return the objects instead of wrappers
  -CaseSensitive: Compare case-sensitively
  -SyncWindow <n:number>: Search window for matches
  <reference> <difference>

Tee-Object,tee: Save output to a file or variable and pass it on
  -FilePath <file:file>: File to save output to
  -Append: Append to the file
  -Variable <name>: Variable to save output in
  -InputObject <object>: Objects to save

# --- System -------------------------------------------------------------------

Get-ComputerInfo,gin: Get system and operating system properties
  -Property <properties>: Properties to get
  [property]...

Get-CimInstance,gcim: Get CIM (WMI) class instances
  -ClassName <class>: CIM class, e.g. Win32_OperatingSystem
  -Filter <filter>: WQL where clause
  -Query <query>: WQL query to run
  -Namespace <namespace>: CIM namespace, e.g. root/cimv2
  -ComputerName,-Cn <computer:host>: Remote computer to query
  -CimSession <session>: Use an existing CIM session
  -Property <properties>: Properties to retrieve
  -KeyOnly: Return only key properties
  -QueryDialect <dialect>: Query language to use
  [classname]

Get-WmiObject,gwmi: Get WMI class instances (Windows PowerShell)
  -Class <class>: WMI class, e.g. Win32_Process
  -Filter <filter>: WQL where clause
  -Query <query>: WQL query to run
  -Namespace <namespace>: WMI namespace
  -ComputerName,-Cn <computer:host>: Remote computer to query
  -Credential <credential>: Credentials for the query
  -List: List WMI classes
  -Property <properties>: Properties to retrieve
  [class]

Get-WinEvent: Get events from event logs and trace files
  -LogName <log>: Event logs to read, e.g. System
  -ListLog <log>: List event logs
  -ProviderName <provider>: Events from these providers
  -ListProvider <provider>: List event log providers
  -MaxEvents <n:number>: Maximum number of events
  -FilterHashtable <hashtable>: Filter with a hashtable query
  -FilterXPath <xpath>: Filter with an XPath query
  -FilterXml <xml>: Filter with a structured XML query
  -Path <file:file>: Read events from a log file
  -Oldest: Read events oldest first
  -ComputerName <computer:host>: Remote computer to query
  -Credential <credential>: Credentials for the query
  -Force: Include debug and analytic logs
  [logname]...

Get-EventLog: Get classic event log entries (Windows PowerShell)
  -LogName <log:{Application|System|Security}>: Event log to read
  -Newest <n:number>: Get the newest n entries
  -EntryType <type:{Error|Information|FailureAudit|SuccessAudit|Warning}>: Entries of this type
  -Source <source>: Entries from this source
  -After <date>: Entries after this date
  -Before <date>: Entries before this date
  -InstanceId <id>: Entries with this instance ID
  -Message <pattern>: Entries whose message matches
  -List: List the event logs
  -ComputerName <computer:host>: Remote computer to query
  [logname]

Get-HotFix: Get installed Windows updates
  -Id <kb>: Updates by ID, e.g. KB5005565
  -Description <description>: Updates by description
  -ComputerName <computer:host>: Remote computer to query
  [id]...

Restart-Computer: Restart the computer
  -ComputerName,-Cn <computer:host>: Computers to restart
  -Credential <credential>: Credentials for the restart
  -Force: Force an immediate restart
  -Wait: Wait until the computer is back
  -Timeout <seconds:number>: Seconds to wait with -Wait
  -For <service:{Wmi|WinRM|PowerShell}>: Service to wait for
  -Delay <seconds:number>: Polling interval with -Wait
  [computer:host]...
  &use ps_risk

Stop-Computer: Shut down the computer
  -ComputerName,-Cn <computer:host>: Computers to shut down
  -Credential <credential>: Credentials for the shutdown
  -Force: Force an immediate shutdown
  [computer:host]...
  &use ps_risk

Rename-Computer: Rename the computer
  -NewName <name>: New computer name
  -Restart: Restart after renaming
  -Force: Do not prompt for confirmation
  -DomainCredential <credential>: Domain credentials
  <newname>
  &use ps_risk

Get-Uptime: Get the time since the last boot (PS 7)
  -Since: Return the boot time instead

Get-TimeZone,gtz: Get the current or available time zones
  -Id <id>: Time zones by ID
  -Name <name>: Time zones by name
  -ListAvailable: List all time zones
  [name]

Set-TimeZone,stz: Set the system time zone
  -Id <id>: Time zone ID, e.g. UTC
  -Name <name>: Time zone name
  -PassThru: Return the time zone
  &use ps_risk

Get-LocalUser: Get local user accounts
  -Name <name:user>: Users by name
  -SID <sid>: Users by security ID
  [name:user]...

New-LocalUser: Create a local user account
  -Name <name>: User name
  -Password <securestring>: Password as a SecureString
  -NoPassword: Create without a password
  -FullName <name>: Full name of the user
  -Description <text>: Description of the account
  -AccountNeverExpires: The account never expires
  -AccountExpires <date>: When the account expires
  -PasswordNeverExpires: The password never expires
  -UserMayNotChangePassword: The user cannot change the password
  -Disabled: Create the account disabled
  <name>
  &use ps_risk

Remove-LocalUser: Delete local user accounts
  -Name <name:user>: Users to delete
  -SID <sid>: Users by security ID
  <name:user>...
  &use ps_risk

Set-LocalUser: Change a local user account
  -Name <name:user>: User to change
  -Password <securestring>: New password
  -FullName <name>: Full name of the user
  -Description <text>: Description of the account
  -PasswordNeverExpires <bool:{$true|$false}>: Whether the password expires
  -AccountNeverExpires: The account never expires
  <name:user>
  &use ps_risk

Enable-LocalUser: Enable a local user account
  -Name <name:user>: Users to enable
  <name:user>...

Disable-LocalUser: Disable a local user account
  -Name <name:user>: Users to disable
  <name:user>...

Get-LocalGroup: Get local security groups
  -Name <name:group>: Groups by name
  [name:group]...

Get-LocalGroupMember: Get members of a local group
  -Group <group:group>: Group to inspect
  -Name <name:group>: Group by name
  -Member <member:user>: Only this member
  <group:group>

Add-LocalGroupMember: Add members to a local group
  -Group <group:group>: Group to add to
  -Name <name:group>: Group by name
  -Member <members:user>: Users or groups to add
  <group:group> [member:user]...
  &use ps_risk

Remove-LocalGroupMember: Remove members from a local group
  -Group <group:group>: Group to remove from
  -Name <name:group>: Group by name
  -Member <members:user>: Users or groups to remove
  <group:group> [member:user]...
  &use ps_risk

Get-Disk: Get disks visible to the operating system
  -Number <n:number>: Disk by number
  -FriendlyName <name>: Disks by friendly name
  -SerialNumber <serial>: Disks by serial number
  -UniqueId <id>: Disk by unique ID
  -Path <path>: Disk by device path
  [number:number]...

Get-Partition: Get partitions on disks
  -DiskNumber <n:number>: Partitions on this disk
  -PartitionNumber <n:number>: Partition by number
  -DriveLetter <letter>: Partition by drive letter

Get-Volume: Get volumes and their free space
  -DriveLetter <letter>: Volumes by drive letter
  -FileSystemLabel <label>: Volumes by label
  -Path <path>: Volume by path
  [driveletter]...

Format-Volume: Format a volume
  -DriveLetter <letter>: Volume to format
  -FileSystem <fs:{FAT|FAT32|exFAT|NTFS|ReFS}>: File system to create
  -NewFileSystemLabel <label>: Label for the volume
  -Full: Perform a full format
  -Force: Format without prompting
  [driveletter]
  &use ps_risk

Get-WindowsOptionalFeature: Get optional Windows features
  -Online: Target the running operating system
  -FeatureName <name>: Feature to get
  -Path <dir:dir>: Target an offline image

Enable-WindowsOptionalFeature: Enable an optional Windows feature
  -Online: Target the running operating system
  -FeatureName <name>: Feature to enable
  -All: Also enable parent features
  -NoRestart: Do not restart automatically
  -Source <path:path>: Location of feature files
  -Path <dir:dir>: Target an offline image

Disable-WindowsOptionalFeature: Disable an optional Windows feature
  -Online: Target the running operating system
  -FeatureName <name>: Feature to disable
  -Remove: Also remove the feature payload
  -NoRestart: Do not restart automatically
  -Path <dir:dir>: Target an offline image

Get-AppxPackage: Get installed app packages
  -Name <name>: Packages by name, wildcards allowed
  -Publisher <publisher>: Packages by publisher
  -AllUsers: List packages for all users
  -User <user:user>: List packages for this user
  [name]

Remove-AppxPackage: Remove an app package
  -Package <package>: Full name of the package
  -AllUsers: Remove for all users
  -User <user:user>: Remove for this user
  <package>
  &use ps_risk

Get-PSProvider: Get PowerShell providers
  [name]...

Get-Host: Get the PowerShell host program

ConvertTo-Json: Convert objects to a JSON string
  -Depth <n:number>: Levels of nested objects to include
  -Compress: Omit whitespace and indentation
  -AsArray: Always output a JSON array (PS 7)
  -EnumsAsStrings: Convert enums to their names (PS 7)
  -InputObject <object>: Objects to convert

ConvertFrom-Json: Convert a JSON string to objects
  -InputObject <json>: JSON string to convert
  -AsHashtable: Return a hashtable instead of objects (PS 7)
  -Depth <n:number>: Maximum depth of the JSON input (PS 7)
  -NoEnumerate: Do not enumerate arrays (PS 7)

ForEach-Object,%,foreach: Run an operation on each pipeline object
  -Process <scriptblock>: Script block run for each object
  -Begin <scriptblock>: Script block run before the first object
  -End <scriptblock>: Script block run after the last object
  -MemberName <name>: Property to get or method to call
  -Parallel <scriptblock>: Run script blocks in parallel (PS 7)
  -ThrottleLimit <n:number>: Maximum parallel script blocks (PS 7)
  -AsJob: Run -Parallel as a background job (PS 7)
  -InputObject <object>: Objects to process
  [process]

# --- Windows package managers ---------------------------------------------------


# --- More items and properties ------------------------------------------------

mkdir,md: Create a directory (PowerShell function over New-Item)
  -Path <path:path>: Location of the new directory
  -Name <name>: Name of the new directory
  -Force: Do not fail if the directory already exists
  <path:path>...

Set-Item,si: Change the value of an item, e.g. a variable
  -Path <path:path>: Item to change
  -LiteralPath,-LP <path:path>: Item to change, without wildcards
  -Value <value>: New value of the item
  -Force: Change items that are otherwise read-only
  -PassThru: Return the changed item
  -Include <pattern>: Only change matching items
  -Exclude <pattern>: Do not change matching items
  -Filter <filter>: Provider filter
  <path:path> [value]
  &use ps_risk

Clear-Item,cli: Clear the content of an item but keep the item
  -Path <path:path>: Items to clear
  -LiteralPath,-LP <path:path>: Items to clear, without wildcards
  -Force: Clear items that are otherwise read-only
  -Include <pattern>: Only clear matching items
  -Exclude <pattern>: Do not clear matching items
  -Filter <filter>: Provider filter
  <path:path>...
  &use ps_risk

New-ItemProperty: Create a property of an item or registry key
  -Path <path:path>: Item or registry key
  -LiteralPath,-LP <path:path>: Item, without wildcards
  -Name <name>: Name of the new property
  -PropertyType <type:{String|ExpandString|Binary|DWord|MultiString|QWord|Unknown}>: Registry value type
  -Value <value>: Value of the property
  -Force: Overwrite an existing property
  <path:path> [name]
  &use ps_risk

Remove-ItemProperty,rp: Delete a property of an item or registry key
  -Path <path:path>: Item or registry key
  -LiteralPath,-LP <path:path>: Item, without wildcards
  -Name <name>: Properties to remove
  -Force: Remove properties of hidden items
  <path:path> [name]...
  &use ps_risk

Clear-RecycleBin: Empty the Recycle Bin
  -DriveLetter <letter>: Only empty the bin on this drive
  -Force: Do not prompt for confirmation
  &use ps_risk

# --- More networking ----------------------------------------------------------

Set-NetIPAddress: Change the configuration of an IP address
  -InterfaceAlias <alias:interface>: Interface of the address
  -InterfaceIndex <index:number>: Interface index of the address
  -IPAddress <address>: Address to change
  -PrefixLength <n:number>: New subnet prefix length
  -AddressFamily <family:{IPv4|IPv6}>: Address family
  -SkipAsSource <bool:{$true|$false}>: Exclude the address as a source address
  &use ps_risk

Rename-NetAdapter: Rename a network adapter
  -Name <name:interface>: Adapter to rename
  -NewName <name>: New name for the adapter
  -PassThru: Return the renamed adapter
  <name:interface> [newname]
  &use ps_risk

Set-NetFirewallRule: Change Windows Firewall rules
  -Name <name>: Rules by name
  -DisplayName <name>: Rules by display name
  -DisplayGroup <group>: Rules by group
  -NewDisplayName <name>: New display name
  -Enabled <enabled:{True|False}>: Enable or disable the rule
  -Direction <direction:{Inbound|Outbound}>: Rule direction
  -Action <action:{Allow|Block|NotConfigured}>: Rule action
  -Protocol <protocol>: Protocol, e.g. TCP or UDP
  -LocalPort <port:port>: Local ports
  -RemotePort <port:port>: Remote ports
  -RemoteAddress <address>: Remote addresses
  -Profile <profile:{Any|Domain|Private|Public}>: Profiles the rule applies to
  -Program <file:file>: Program the rule applies to
  [name]...
  &use ps_risk

New-NetRoute: Create a route in the IP routing table
  -DestinationPrefix <prefix>: Destination prefix, e.g. 10.0.0.0/8
  -InterfaceAlias <alias:interface>: Interface for the route
  -InterfaceIndex <index:number>: Interface index for the route
  -NextHop <address>: Next hop address
  -RouteMetric <n:number>: Route metric
  -AddressFamily <family:{IPv4|IPv6}>: Address family
  -PolicyStore <store:{ActiveStore|PersistentStore}>: Where to store the route
  &use ps_risk

Remove-NetRoute: Delete routes from the IP routing table
  -DestinationPrefix <prefix>: Routes to this prefix
  -InterfaceAlias <alias:interface>: Routes on this interface
  -NextHop <address>: Routes via this next hop
  -AddressFamily <family:{IPv4|IPv6}>: Address family
  &use ps_risk

Get-NetNeighbor: Get the neighbor cache (ARP and NDP entries)
  -InterfaceAlias <alias:interface>: Entries on this interface
  -IPAddress <address>: Entry for this address
  -AddressFamily <family:{IPv4|IPv6}>: Address family
  -State <state:{Unreachable|Incomplete|Probe|Delay|Stale|Reachable|Permanent}>: Entries in this state

Get-NetConnectionProfile: Get connection profiles of network adapters
  -InterfaceAlias <alias:interface>: Profile of this interface
  -NetworkCategory <category:{Public|Private|DomainAuthenticated}>: Profiles in this category

Set-NetConnectionProfile: Change the network category of a connection
  -InterfaceAlias <alias:interface>: Interface to change
  -InterfaceIndex <index:number>: Interface index to change
  -Name <name>: Profile name to change
  -NetworkCategory <category:{Public|Private}>: New network category
  &use ps_risk

# --- More scheduled tasks -----------------------------------------------------

Set-ScheduledTask: Change a scheduled task
  -TaskName <name>: Task to change
  -TaskPath <path>: Folder of the task
  -Action <action>: New actions
  -Trigger <trigger>: New triggers
  -Settings <settings>: New settings
  -User <user:user>: Account the task runs as
  -Password <password>: Password of the account
  <taskname>

Get-ScheduledTaskInfo: Get run-time information about a scheduled task
  -TaskName <name>: Task to inspect
  -TaskPath <path>: Folder of the task
  <taskname>

New-ScheduledTaskAction: Create an action for a scheduled task
  -Execute <program:file>: Program or script to run
  -Argument <arguments>: Arguments for the program
  -WorkingDirectory <dir:dir>: Working directory for the program
  -Id <id>: Identifier for the action

New-ScheduledTaskTrigger: Create a trigger for a scheduled task
  -Once: Run once
  -Daily: Run every day
  -Weekly: Run every week
  -AtLogOn: Run when a user logs on
  -AtStartup: Run when the system starts
  -At <datetime>: Date and time to run
  -DaysOfWeek <day:{Sunday|Monday|Tuesday|Wednesday|Thursday|Friday|Saturday}>: Days of the week to run
  -DaysInterval <n:number>: Days between runs
  -WeeksInterval <n:number>: Weeks between runs
  -RandomDelay <timespan>: Random delay before the task starts
  -RepetitionInterval <timespan>: Repeat the task this often
  -RepetitionDuration <timespan>: Keep repeating for this long
  -User <user:user>: User for an at-logon trigger

# --- More local users and groups ----------------------------------------------

Rename-LocalUser: Rename a local user account
  -Name <name:user>: User to rename
  -NewName <name>: New name for the user
  <name:user> [newname]
  &use ps_risk

New-LocalGroup: Create a local security group
  -Name <name:group>: Name of the group
  -Description <text>: Description of the group
  <name:group>
  &use ps_risk

Remove-LocalGroup: Delete local security groups
  -Name <name:group>: Groups to delete
  -SID <sid>: Groups to delete by SID
  <name:group>...
  &use ps_risk

# --- Packages, repositories and server features -------------------------------

Get-Package: Get packages installed with PackageManagement
  -Name <name>: Packages by name
  -RequiredVersion <version>: Exact version
  -MinimumVersion <version>: Minimum version
  -MaximumVersion <version>: Maximum version
  -AllVersions: Get all installed versions
  -ProviderName <provider>: Packages from this provider
  [name]...

Find-Package: Find packages in available package sources
  -Name <name>: Packages to find
  -RequiredVersion <version>: Exact version
  -MinimumVersion <version>: Minimum version
  -MaximumVersion <version>: Maximum version
  -AllVersions: Find all available versions
  -Source <source>: Package source to search
  -ProviderName <provider>: Use this package provider
  [name]...

Install-Package: Install packages with PackageManagement
  -Name <name>: Packages to install
  -RequiredVersion <version>: Exact version
  -MinimumVersion <version>: Minimum version
  -MaximumVersion <version>: Maximum version
  -Source <source>: Package source to install from
  -ProviderName <provider>: Use this package provider
  -Scope <scope:{CurrentUser|AllUsers}>: Install for the current user or everyone
  -Credential <credential>: Credentials for the source
  -Force: Install without prompting
  <name>...
  &use ps_risk

Uninstall-Package: Uninstall packages installed with PackageManagement
  -Name <name>: Packages to uninstall
  -RequiredVersion <version>: Exact version
  -AllVersions: Uninstall all versions
  -ProviderName <provider>: Packages from this provider
  -Force: Uninstall without prompting
  <name>...
  &use ps_risk

Get-PackageProvider: Get loaded package providers
  -Name <name>: Providers by name
  -ListAvailable: List all installed providers
  [name]...

Install-PackageProvider: Install a PackageManagement provider
  -Name <name>: Provider to install, e.g. NuGet
  -MinimumVersion <version>: Minimum version
  -Scope <scope:{CurrentUser|AllUsers}>: Install for the current user or everyone
  -Force: Install without prompting
  <name>...
  &use ps_risk

Get-PSRepository: Get registered module repositories
  -Name <name>: Repositories by name
  [name]...

Register-PSRepository: Register a module repository
  -Name <name>: Name of the repository
  -SourceLocation <uri:url>: URI to discover and install modules from
  -InstallationPolicy <policy:{Trusted|Untrusted}>: Trust modules from this repository
  -Default: Register the PowerShell Gallery

Set-PSRepository: Change a registered module repository
  -Name <name>: Repository to change
  -SourceLocation <uri:url>: New source location
  -InstallationPolicy <policy:{Trusted|Untrusted}>: Trust modules from this repository
  <name>

Unregister-PSRepository: Remove a registered module repository
  -Name <name>: Repositories to remove
  <name>...

Get-WindowsFeature: Get Windows Server roles and features
  -Name <name>: Features by name
  -ComputerName <computer:host>: Target a remote server
  -Credential <credential>: Credentials for the remote server
  [name]...

Install-WindowsFeature,Add-WindowsFeature: Install Windows Server roles and features
  -Name <name>: Features to install
  -IncludeAllSubFeature: Also install all subordinate features
  -IncludeManagementTools: Also install management tools
  -Restart: Restart automatically if required
  -Source <path:path>: Location of feature source files
  -ComputerName <computer:host>: Target a remote server
  -Credential <credential>: Credentials for the remote server
  <name>...
  &use ps_risk

Uninstall-WindowsFeature,Remove-WindowsFeature: Remove Windows Server roles and features
  -Name <name>: Features to remove
  -IncludeManagementTools: Also remove management tools
  -Remove: Also delete the feature files from disk
  -Restart: Restart automatically if required
  -ComputerName <computer:host>: Target a remote server
  -Credential <credential>: Credentials for the remote server
  <name>...
  &use ps_risk

Remove-Service: Delete a Windows service (PS 7)
  -Name <name:service>: Service to delete
  <name:service>
  &use ps_risk

# --- More storage -------------------------------------------------------------

Get-PhysicalDisk: Get physical disk devices
  -FriendlyName <name>: Disks by friendly name
  -SerialNumber <serial>: Disks by serial number
  -UniqueId <id>: Disk by unique ID
  [friendlyname]...

Initialize-Disk: Initialize a raw disk for first use
  -Number <n:number>: Disk to initialize
  -PartitionStyle <style:{MBR|GPT}>: Partition table type
  -PassThru: Return the disk
  <number:number>...
  &use ps_risk

Clear-Disk: Remove all partition information from a disk
  -Number <n:number>: Disk to clear
  -RemoveData: Also remove data partitions
  -RemoveOEM: Also remove OEM partitions
  -PassThru: Return the disk
  <number:number>...
  &use ps_risk

New-Partition: Create a partition on a disk
  -DiskNumber <n:number>: Disk to create the partition on
  -Size <bytes>: Size of the partition, e.g. 100GB
  -UseMaximumSize: Use all available space
  -DriveLetter <letter>: Drive letter to assign
  -AssignDriveLetter: Assign the next free drive letter
  -Offset <bytes>: Starting offset of the partition
  -GptType <guid>: GPT partition type
  -MbrType <type:{FAT12|FAT16|Extended|Huge|IFS|FAT32}>: MBR partition type
  -IsActive: Mark the partition active (MBR)
  -IsHidden: Hide the partition

Resize-Partition: Resize a partition and its file system
  -DiskNumber <n:number>: Disk of the partition
  -PartitionNumber <n:number>: Partition to resize
  -DriveLetter <letter>: Partition by drive letter
  -Size <bytes>: New size of the partition
  -PassThru: Return the partition
  &use ps_risk

Remove-Partition: Delete a partition and its volume
  -DiskNumber <n:number>: Disk of the partition
  -PartitionNumber <n:number>: Partition to delete
  -DriveLetter <letter>: Partition by drive letter
  -PassThru: Return the partition
  &use ps_risk

Get-PartitionSupportedSize: Get the minimum and maximum partition size
  -DiskNumber <n:number>: Disk of the partition
  -PartitionNumber <n:number>: Partition to inspect
  -DriveLetter <letter>: Partition by drive letter

Repair-Volume: Scan or repair a volume (like chkdsk)
  -DriveLetter <letter>: Volume to repair
  -Scan: Scan online and report problems
  -OfflineScanAndFix: Take the volume offline to scan and fix
  -SpotFix: Briefly take the volume offline to fix logged issues
  [driveletter]...

Optimize-Volume: Defragment or trim a volume
  -DriveLetter <letter>: Volume to optimize
  -Analyze: Only analyze fragmentation
  -Defrag: Defragment the volume
  -ReTrim: Send TRIM for the whole volume
  -SlabConsolidate: Consolidate thin-provisioned slabs
  [driveletter]...
  &use ps_common

Mount-DiskImage: Mount an ISO, VHD or VHDX file
  -ImagePath <file:file>: Image file to mount
  -Access <access:{ReadWrite|ReadOnly}>: Access mode
  -StorageType <type:{ISO|VHD|VHDX|VHDSet}>: Image type
  -NoDriveLetter: Do not assign a drive letter
  -PassThru: Return the disk image
  <imagepath:file>...

Dismount-DiskImage: Unmount an ISO, VHD or VHDX file
  -ImagePath <file:file>: Image file to unmount
  -DevicePath <path>: Device path of the image
  <imagepath:file>...

# --- Computer -----------------------------------------------------------------

Add-Computer: Join the computer to a domain or workgroup
  -DomainName <domain>: Domain to join
  -WorkgroupName <name>: Workgroup to join
  -Credential <credential>: Account with permission to join
  -OUPath <ou>: Organizational unit for the account
  -NewName <name>: Rename the computer while joining
  -Server <server:host>: Domain controller to use
  -Restart: Restart after joining
  -Force: Do not prompt for confirmation
  -PassThru: Return the result
  [domainname]
  &use ps_risk

# --- More variables and history -----------------------------------------------

New-Variable,nv: Create a new variable
  -Name <name>: Name of the variable
  -Value <value>: Initial value
  -Scope <scope>: Scope of the variable
  -Option <option:{None|ReadOnly|Constant|Private|AllScope}>: Variable options
  -Description <text>: Description of the variable
  -Visibility <visibility:{Public|Private}>: Visibility outside the session
  -Force: Overwrite an existing variable
  -PassThru: Return the new variable
  <name> [value]
  &use ps_risk

Remove-Variable,rv: Delete a variable and its value
  -Name <name>: Variables to delete
  -Scope <scope>: Scope of the variables
  -Include <pattern>: Only delete matching variables
  -Exclude <pattern>: Do not delete matching variables
  -Force: Delete read-only variables too
  <name>...
  &use ps_risk

Clear-Variable,clv: Delete the value of a variable
  -Name <name>: Variables to clear
  -Scope <scope>: Scope of the variables
  -Include <pattern>: Only clear matching variables
  -Exclude <pattern>: Do not clear matching variables
  -Force: Clear read-only variables too
  -PassThru: Return the cleared variables
  <name>...
  &use ps_risk

Invoke-History,ihy,r: Run commands from the session history
  -Id <id>: History ID or command prefix to run
  [id]
  &use ps_risk

# --- Data conversion: XML, CSV, HTML ------------------------------------------

ConvertTo-Csv: Convert objects to CSV strings
  -InputObject <object>: Objects to convert
  -Delimiter <char>: Field delimiter
  -UseCulture: Use the culture's list separator
  -NoTypeInformation,-NTI: Omit the #TYPE header (default in PS 7)
  -IncludeTypeInformation,-ITI: Include the #TYPE header (PS 7)
  -UseQuotes <mode:{Never|Always|AsNeeded}>: When to quote fields (PS 7)
  -QuoteFields <names>: Columns to quote (PS 7)
  [inputobject]

ConvertFrom-Csv: Convert CSV strings to objects
  -InputObject <string>: CSV text to convert
  -Delimiter <char>: Field delimiter
  -Header <names>: Column names to use instead of the first row
  -UseCulture: Use the culture's list separator
  [inputobject]

ConvertTo-Html: Convert objects to an HTML page or fragment
  -InputObject <object>: Objects to convert
  -Property <property>: Properties to include
  -As <format:{Table|List}>: Table or list layout
  -Head <html>: Content of the head element
  -Title <title>: Title of the page
  -Body <html>: Text to add after the body tag
  -PreContent <html>: Text before the table
  -PostContent <html>: Text after the table
  -CssUri <uri:url>: Stylesheet to link
  -Fragment: Generate only a table, not a whole page
  [property]...

ConvertTo-Xml: Create an XML representation of objects
  -InputObject <object>: Objects to convert
  -Depth <n:number>: Levels of contained objects to include
  -NoTypeInformation: Omit type attributes
  -As <format:{Stream|String|Document}>: Output format
  [inputobject]

Select-Xml: Find text in XML strings or files with XPath
  -XPath <xpath>: XPath query to run
  -Path <file:file>: XML files to search
  -LiteralPath,-LP <file:file>: XML files, without wildcards
  -Xml <xml>: XML objects to search
  -Content <string>: XML strings to search
  -Namespace <hashtable>: Namespaces used in the query
  <xpath> [path:file]...

Export-Clixml: Serialize objects to a CLIXML file
  -Path <file:file>: File to write
  -LiteralPath,-LP <file:file>: File to write, without wildcards
  -InputObject <object>: Objects to export
  -Depth <n:number>: Levels of contained objects to include
  -Force: Overwrite read-only files
  -NoClobber: Do not overwrite an existing file
  <path:file>
  &use ps_encoding
  &use ps_risk

Import-Clixml: Import objects from a CLIXML file
  -Path <file:file>: File to import
  -LiteralPath,-LP <file:file>: File to import, without wildcards
  -First <n:number>: Import only the first n objects
  -Skip <n:number>: Skip the first n objects
  -IncludeTotalCount: Report the total number of objects
  <path:file>...

# --- Pipeline and session utilities -------------------------------------------

Get-Unique,gu: Return unique items from a sorted list
  -InputObject <object>: Objects to filter
  -AsString: Compare the objects as strings
  -OnType: Return one object of each type
  -CaseInsensitive: Ignore case when comparing (PS 7.4)

Format-Wide,fw: Format objects as a wide table of one property
  -Property <property>: Property to display
  -Column <n:number>: Number of columns
  -AutoSize: Fit as many columns as possible
  -GroupBy <property>: Group the output by a property
  -Force: Show all error and exception details
  [property]

Out-Host,oh: Send output to the console
  -Paging: Display one page at a time
  -InputObject <object>: Objects to write

New-Object: Create an instance of a .NET or COM object
  -TypeName <type>: Fully qualified .NET type name
  -ComObject <progid>: ProgID of a COM object
  -ArgumentList,-Args <arguments>: Constructor arguments
  -Property <hashtable>: Property values to set
  -Strict: Error if the COM object uses an interop assembly
  <typename> [arguments]...

New-TimeSpan: Create a TimeSpan object
  -Start <datetime>: Start of the interval
  -End <datetime>: End of the interval
  -Days <n:number>: Days in the interval
  -Hours <n:number>: Hours in the interval
  -Minutes <n:number>: Minutes in the interval
  -Seconds <n:number>: Seconds in the interval
  -Milliseconds <n:number>: Milliseconds in the interval
  [start] [end]

Get-Culture: Get the current culture settings
  -Name <name>: Get a specific culture, e.g. en-US (PS 7)
  -ListAvailable: List all cultures (PS 7)
  [name]...

Get-Counter: Get performance counter data
  -Counter <path>: Counter paths, e.g. \Processor(_Total)\% Processor Time
  -ListSet <set>: List counter sets matching a name
  -SampleInterval <seconds:number>: Seconds between samples
  -MaxSamples <n:number>: Number of samples to get
  -Continuous: Sample until stopped with Ctrl+C
  -ComputerName,-Cn <computer:host>: Get data from remote computers
  [counter]...

Get-Error,gerr: Show details of recent errors (PS 7)
  -Newest <n:number>: Number of recent errors to show
  -InputObject <object>: Error records to show

Get-Verb: Get approved PowerShell verbs
  -Group <group:{Common|Communications|Data|Diagnostic|Lifecycle|Other|Security}>: Verbs in this group
  [verb]...
