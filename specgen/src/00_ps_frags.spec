# Shared PowerShell fragments (common parameters etc.)
# The cmdlets in 70_windows.spec are platform "powershell", so Unix-named aliases
# (ls, cat, cd, rm, ps, kill, curl...) only win when the engine asks for Shell::PowerShell.

%ps_common:
  -Verbose,-vb: Display detailed information about the operation
  -Debug,-db: Display programmer-level detail
  -ErrorAction,-ea <action:{Continue|Ignore|Inquire|SilentlyContinue|Stop}>: How to respond to a non-terminating error
  -WarningAction,-wa <action:{Continue|Inquire|SilentlyContinue|Stop}>: How to respond to a warning
  -ErrorVariable,-ev <name>: Store errors in this variable
  -OutVariable,-ov <name>: Store output objects in this variable

%ps_risk:
  -WhatIf,-wi: Show what would happen without running
  -Confirm,-cf: Prompt for confirmation before running

%ps_encoding:
  -Encoding <encoding:{ascii|bigendianunicode|oem|unicode|utf7|utf8|utf8BOM|utf8NoBOM|utf32}>: Character encoding to use

%ps_color:
  -ForegroundColor <color:{Black|DarkBlue|DarkGreen|DarkCyan|DarkRed|DarkMagenta|DarkYellow|Gray|DarkGray|Blue|Green|Cyan|Red|Magenta|Yellow|White}>: Text color
  -BackgroundColor <color:{Black|DarkBlue|DarkGreen|DarkCyan|DarkRed|DarkMagenta|DarkYellow|Gray|DarkGray|Blue|Green|Cyan|Red|Magenta|Yellow|White}>: Background color

%ps_web:
  -Uri <uri:url>: URI to send the request to
  -Method <method:{Default|Get|Head|Post|Put|Delete|Trace|Options|Merge|Patch}>: HTTP method to use
  -Headers <headers>: Request headers as a hashtable
  -Body <body>: Request body
  -ContentType <type>: Content type of the request
  -InFile <file:file>: Read the request body from a file
  -OutFile <file:file>: Save the response body to a file
  -PassThru: Return the result as well as writing -OutFile
  -Credential <credential>: Credentials for the request
  -UseDefaultCredentials: Use the current user's credentials
  -UserAgent <agent>: User agent string to send
  -TimeoutSec <seconds:number>: Request timeout in seconds
  -MaximumRedirection <n:number>: Maximum number of redirects to follow
  -Proxy <uri:url>: Use this proxy server
  -SessionVariable <name>: Store the web session in this variable
  -WebSession <session>: Use an existing web session
  -SkipCertificateCheck: Skip TLS certificate validation (PS 7)
  -Form <form>: Send a multipart form (PS 7)
  -Authentication <type:{None|Basic|Bearer|OAuth}>: Authentication type (PS 7)
  -Token <token>: OAuth or bearer token (PS 7)

%ps_remote:
  -ComputerName,-Cn <computer:host>: Remote computer to connect to
  -Credential <credential>: Credentials for the connection
  -Port <port:port>: Network port on the remote computer
  -UseSSL: Use SSL for the WinRM connection
  -HostName <host:host>: Connect over SSH to this host (PS 7)
  -UserName <user:user>: User name for the SSH connection (PS 7)
  -KeyFilePath <file:file>: SSH private key file (PS 7)
  -Session <session>: Use an existing PSSession

%ps_host:
  -Command,-c <command>: Run commands and exit
  -File,-f <file:file>: Run a script file
  -NoProfile: Do not load the PowerShell profile
  -NoLogo: Hide the startup banner
  -NoExit: Do not exit after running commands
  -NonInteractive: Do not present an interactive prompt
  -ExecutionPolicy <policy:{AllSigned|Bypass|Default|RemoteSigned|Restricted|Undefined|Unrestricted}>: Execution policy for this session
  -EncodedCommand <base64>: Run a Base64-encoded command
  -WindowStyle <style:{Normal|Minimized|Maximized|Hidden}>: Window style of the session
  -InputFormat <format:{Text|XML}>: Format of input data
  -OutputFormat <format:{Text|XML}>: Format of output data
  -ConfigurationName <name>: Configuration endpoint to use
  -Sta: Use a single-threaded apartment
  -Mta: Use a multi-threaded apartment
