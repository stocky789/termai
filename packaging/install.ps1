# Installs (or updates) TermAI on Windows from the newest GitHub release:
#
#   irm https://raw.githubusercontent.com/stocky789/termai/main/packaging/install.ps1 | iex
#
# TermAI goes into %LOCALAPPDATA%\Programs\TermAI (no administrator rights needed), with a
# Start menu shortcut, `termai` on your PATH and an entry in Settings > Apps for uninstalling.
# TermAI keeps itself up to date afterwards.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = 'stocky789/termai'
$Dir = Join-Path $env:LOCALAPPDATA 'Programs\TermAI'
$Exe = Join-Path $Dir 'termai.exe'
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'TermAI.lnk'
$UninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TermAI'

if (-not [Environment]::Is64BitOperatingSystem) { throw 'TermAI needs 64-bit Windows.' }

Write-Host 'Looking for the newest TermAI...'
# Release files come as octet-stream, so read the manifest from a file rather than with Invoke-RestMethod.
$mf = Join-Path $env:TEMP "termai-latest-$PID.json"
Invoke-WebRequest -UseBasicParsing "https://github.com/$Repo/releases/latest/download/latest.json" -OutFile $mf
$m = Get-Content -Raw -Encoding UTF8 $mf | ConvertFrom-Json
Remove-Item $mf -Force
$arch = $null
try {
    $arch = [string][System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
} catch {}
$isArm64 = ($arch -eq 'Arm64') -or ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') -or ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64')
$assetKey = if ($isArm64) { 'windows-aarch64-exe' } else { 'windows-x86_64-exe' }
$a = $m.assets.$assetKey
if (-not $a) { throw "The newest release ($($m.version)) has no Windows program for $assetKey." }

New-Item -ItemType Directory -Force $Dir | Out-Null
$tmp = Join-Path $Dir 'termai.exe.download'
Write-Host "Downloading TermAI $($m.version)..."
Invoke-WebRequest -UseBasicParsing $a.url -OutFile $tmp
$hash = (Get-FileHash $tmp -Algorithm SHA256).Hash.ToLower()
if ($hash -ne $a.sha256.ToLower()) {
    Remove-Item $tmp -Force
    throw 'The download is damaged (SHA-256 mismatch). Try again.'
}

# A running TermAI can be renamed but not overwritten; it removes the .old* files on its next start.
$movedOld = $null
if (Test-Path $Exe) {
    $candidates = @("$Exe.old") + (1..99 | ForEach-Object { "$Exe.old.$_" })
    $old = $null
    foreach ($cand in $candidates) {
        if (Test-Path $cand) {
            Remove-Item $cand -Force -ErrorAction SilentlyContinue
        }
        if (-not (Test-Path $cand)) {
            $old = $cand
            break
        }
    }
    if (-not $old) { $old = "$Exe.old.$PID" }
    Rename-Item -Path $Exe -NewName (Split-Path -Leaf $old)
    $movedOld = $old
}
try {
    Move-Item $tmp $Exe -Force
} catch {
    if ($movedOld -and -not (Test-Path $Exe)) {
        Rename-Item -Path $movedOld -NewName (Split-Path -Leaf $Exe) -ErrorAction SilentlyContinue
    }
    throw
}

# Start menu shortcut.
$sh = (New-Object -ComObject WScript.Shell).CreateShortcut($Shortcut)
$sh.TargetPath = $Exe
$sh.WorkingDirectory = $env:USERPROFILE
$sh.Description = 'SSH client and terminal with built-in AI help'
$sh.Save()

# `termai` from any shell.
$path = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($path -split ';') -contains $Dir)) {
    [Environment]::SetEnvironmentVariable('Path', (($path.TrimEnd(';'), $Dir) -join ';').TrimStart(';'), 'User')
}

# Uninstaller, and the entry in Settings > Apps (TermAI keeps DisplayVersion current when it updates).
$qDir = $Dir -replace "'", "''"
$qShortcut = $Shortcut -replace "'", "''"
$un = @"
`$ErrorActionPreference = 'SilentlyContinue'
Get-Process termai | Where-Object { `$_.Path -like '$qDir\*' } | Stop-Process -Force
Start-Sleep -Milliseconds 500
Remove-Item '$qShortcut' -Force
`$p = [Environment]::GetEnvironmentVariable('Path', 'User')
[Environment]::SetEnvironmentVariable('Path', ((`$p -split ';') | Where-Object { `$_ -and `$_ -ne '$qDir' }) -join ';', 'User')
Remove-Item '$UninstallKey' -Recurse -Force
Set-Location `$env:TEMP
Remove-Item '$qDir' -Recurse -Force
"@
Set-Content -Path (Join-Path $Dir 'uninstall.ps1') -Value $un -Encoding UTF8

New-Item -Path $UninstallKey -Force | Out-Null
$props = @{
    DisplayName     = 'TermAI'
    DisplayVersion  = [string]$m.version
    Publisher       = 'The TermAI contributors'
    DisplayIcon     = $Exe
    InstallLocation = $Dir
    URLInfoAbout    = "https://github.com/$Repo"
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$Dir\uninstall.ps1`""
}
foreach ($k in $props.Keys) { Set-ItemProperty -Path $UninstallKey -Name $k -Value $props[$k] }
Set-ItemProperty -Path $UninstallKey -Name NoModify -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name NoRepair -Value 1 -Type DWord

Write-Host ''
Write-Host "TermAI $($m.version) is installed. Start it from the Start menu, or run 'termai' in a new terminal."
