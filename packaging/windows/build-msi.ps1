<#
.SYNOPSIS
  Builds the TermAI MSI from an already built termai.exe.

.DESCRIPTION
  packaging/windows/build-msi.ps1 [-Arch x64|arm64] [-Version 1.2.3] [-Exe path\termai.exe] [-OutDir dir]

  Writes <OutDir>\termai-<version>-windows-<x86_64|aarch64>.msi and a .sha256 next to it.

  Needs: the .NET SDK (WiX is restored from packaging/windows/.config/dotnet-tools.json), cargo
  (renders the installer bitmaps with packaging/windows/msi-assets) and, for x64, 7-Zip to unpack
  the pinned Mesa release used by the software rendering option.

.PARAMETER Arch
  x64 (default) or arm64.
.PARAMETER Version
  Defaults to the version in Cargo.toml.
.PARAMETER Exe
  Defaults to target\release\termai.exe for x64 and target\aarch64-pc-windows-msvc\release\termai.exe
  for arm64.
.PARAMETER OutDir
  Defaults to target\dist.
.PARAMETER NoValidate
  Skips the ICE validation (it needs the Windows Installer service).
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64')] [string] $Arch = 'x64',
    [string] $Version,
    [string] $Exe,
    [string] $OutDir,
    [switch] $NoValidate
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version Latest

# Mesa llvmpipe for the software rendering option. mesa-dist-win ships no arm64 build, so the arm64
# MSI goes without that option.
$MesaVersion = '26.3.2'
$MesaUrl = "https://github.com/pal1000/mesa-dist-win/releases/download/$MesaVersion/mesa3d-$MesaVersion-release-msvc.7z"
$MesaSha256 = 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08'
$MesaFiles = @('opengl32.dll', 'libgallium_wgl.dll')

$Here = $PSScriptRoot
$Root = (Resolve-Path (Join-Path $Here '..\..')).Path

function Invoke-Native([string] $What, [scriptblock] $Command) {
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit code $LASTEXITCODE)" }
}

function Get-CargoValue([string] $Section, [string] $Key) {
    $inSection = $false
    foreach ($line in Get-Content (Join-Path $Root 'Cargo.toml')) {
        $l = $line.Trim()
        if ($l.StartsWith('[')) { $inSection = ($l -eq "[$Section]"); continue }
        if ($inSection -and $l -match "^$Key\s*=\s*`"(.*)`"$") { return $Matches[1] }
    }
    throw "Cargo.toml has no $Key in [$Section]"
}

# The machine type in the PE header: 0x8664 is x64, 0xAA64 is arm64.
function Get-PeMachine([string] $Path) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        $buf = New-Object byte[] 4096
        [void] $stream.Read($buf, 0, $buf.Length)
    } finally { $stream.Dispose() }
    $pe = [BitConverter]::ToInt32($buf, 0x3c)
    return [BitConverter]::ToUInt16($buf, $pe + 4)
}

function Find-7Zip {
    $default = Join-Path $env:ProgramFiles '7-Zip\7z.exe'
    if (Test-Path $default) { return $default }
    $cmd = Get-Command 7z -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    throw '7-Zip is needed to unpack Mesa: install it from https://www.7-zip.org (or winget install 7zip.7zip).'
}

function Get-Mesa([string] $Dest) {
    $cache = Join-Path $Root 'target\msi-cache'
    New-Item -ItemType Directory -Force $cache | Out-Null
    $archive = Join-Path $cache "mesa3d-$MesaVersion-release-msvc.7z"
    $ok = (Test-Path $archive) -and ((Get-FileHash $archive -Algorithm SHA256).Hash -eq $MesaSha256)
    if (-not $ok) {
        Write-Host "Downloading $MesaUrl"
        Invoke-WebRequest -Uri $MesaUrl -OutFile "$archive.part" -UseBasicParsing
        $hash = (Get-FileHash "$archive.part" -Algorithm SHA256).Hash
        if ($hash -ne $MesaSha256) {
            Remove-Item "$archive.part"
            throw "Mesa archive checksum mismatch: expected $MesaSha256, got $($hash.ToLower())"
        }
        Move-Item -Force "$archive.part" $archive
    }
    if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
    New-Item -ItemType Directory -Force $Dest | Out-Null
    $sevenZip = Find-7Zip
    $members = $MesaFiles | ForEach-Object { "x64\$_" }
    Invoke-Native 'Unpacking Mesa' { & $sevenZip e $archive "-o$Dest" -y @members | Out-Null }
    foreach ($f in $MesaFiles) {
        if (-not (Test-Path (Join-Path $Dest $f))) { throw "The Mesa archive has no x64\$f" }
    }
}

Push-Location $Root
try {
    if (-not $Version) { $Version = Get-CargoValue 'package' 'version' }
    # Windows Installer versions are numeric: major.minor.build.
    if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "The MSI version must look like 1.2.3, not '$Version'" }
    $Publisher = Get-CargoValue 'package.metadata.termai' 'publisher'

    $archName = @{ x64 = 'x86_64'; arm64 = 'aarch64' }[$Arch]
    if (-not $Exe) {
        $Exe = @{ x64 = 'target\release\termai.exe'; arm64 = 'target\aarch64-pc-windows-msvc\release\termai.exe' }[$Arch]
    }
    if (-not (Test-Path $Exe)) { throw "$Exe not found; build it first (cargo build --release$(if ($Arch -eq 'arm64') { ' --target aarch64-pc-windows-msvc' }))" }
    $Exe = (Resolve-Path $Exe).Path
    $machine = Get-PeMachine $Exe
    $wantMachine = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
    if ($machine -ne $wantMachine) { throw ("{0} is not an {1} executable (PE machine 0x{2:X4})" -f $Exe, $Arch, $machine) }

    if (-not $OutDir) { $OutDir = 'target\dist' }
    New-Item -ItemType Directory -Force $OutDir | Out-Null
    $OutDir = (Resolve-Path $OutDir).Path
    $work = Join-Path $Root "target\msi-work\$Arch"
    New-Item -ItemType Directory -Force $work | Out-Null

    Write-Host 'Rendering the installer bitmaps, icon and license'
    $assets = Join-Path $work 'assets'
    $env:CARGO_TARGET_DIR = Join-Path $Root 'target\msi-tools'
    try {
        Invoke-Native 'msi-assets' { cargo run --quiet --release --locked --manifest-path packaging\windows\msi-assets\Cargo.toml -- $Root $assets }
    } finally { Remove-Item Env:\CARGO_TARGET_DIR }

    $defines = @(
        '-d', "Version=$Version",
        '-d', "Publisher=$Publisher",
        '-d', "ExeSource=$Exe",
        '-d', "RepoDir=$Root",
        '-d', "AssetsDir=$assets"
    )
    if ($Arch -eq 'x64') {
        $mesa = Join-Path $work 'mesa'
        Get-Mesa $mesa
        $defines += '-d', 'SoftwareRendering=1', '-d', "MesaDir=$mesa"
    } else {
        $defines += '-d', 'SoftwareRendering=0'
    }

    $msi = Join-Path $OutDir "termai-$Version-windows-$archName.msi"
    Push-Location $Here
    try {
        $wixVersion = (Get-Content '.config\dotnet-tools.json' -Raw | ConvertFrom-Json).tools.wix.version
        Invoke-Native 'dotnet tool restore' { dotnet tool restore }
        Invoke-Native 'Adding the WiX extensions' {
            dotnet tool run wix extension add --global "WixToolset.UI.wixext/$wixVersion" "WixToolset.Util.wixext/$wixVersion"
        }
        Write-Host "Building $msi"
        Invoke-Native 'wix build' {
            dotnet tool run wix build termai.wxs ui.wxs -arch $Arch -culture en-US `
                -ext "WixToolset.UI.wixext/$wixVersion" -ext "WixToolset.Util.wixext/$wixVersion" `
                @defines -pdbtype none -o $msi
        }
        if (-not $NoValidate) {
            Write-Host 'Running ICE validation'
            # ICE57 doesn't understand dual-purpose packages: HKMU key paths with per-user shortcut
            # folders are how a package that installs per user or per machine is meant to look.
            Invoke-Native 'wix msi validate' { dotnet tool run wix msi validate -sice ICE57 $msi }
        }
    } finally { Pop-Location }

    $hash = (Get-FileHash $msi -Algorithm SHA256).Hash.ToLower()
    $name = Split-Path $msi -Leaf
    [IO.File]::WriteAllText("$msi.sha256", "$hash  $name")
    Write-Host "Built $msi"
    Write-Host "SHA256 $hash"
} finally {
    Pop-Location
}
