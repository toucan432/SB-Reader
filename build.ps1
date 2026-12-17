<#
.SYNOPSIS
  Build the SB-Reader Windows installers (Setup EXE + MSI) locally.

.DESCRIPTION
  Official releases are built by GitHub Actions on every push to main
  (.github/workflows/build-windows.yml). Use this script for local test builds.

  Steps: check tools -> check versions match -> stage adb -> run tests ->
  optimized release build -> copy installers to .\dist with SHA-256 hashes.

  It never installs Visual Studio or Rust behind your back; if something is
  missing it tells you the one command to run.

.EXAMPLE
  .\build.ps1                 # Setup EXE + MSI
  .\build.ps1 -Bundles msi    # MSI only
  .\build.ps1 -RefreshAdb     # re-download the latest Google platform-tools
#>
[CmdletBinding()]
param(
    [ValidateSet('nsis,msi', 'nsis', 'msi')]
    [string]$Bundles = 'nsis,msi',
    [switch]$RefreshAdb,
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$tauriDir = Join-Path $root 'src-tauri'
$started = Get-Date

function Write-Step($msg) { Write-Host "`n==> $msg" -ForegroundColor Cyan }
function Stop-Build($msg) { Write-Host "`nBUILD FAILED: $msg" -ForegroundColor Red; exit 1 }

# 1. Tools ------------------------------------------------------------------
Write-Step 'Checking tools'
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if ((Test-Path $cargoBin) -and ($env:PATH -notlike "*$cargoBin*")) { $env:PATH = "$cargoBin;$env:PATH" }

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Stop-Build 'Rust is not installed. Install it with:  winget install Rustlang.Rustup'
}
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasMsvc = (Test-Path $vswhere) -and (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
if (-not $hasMsvc) {
    Stop-Build 'The MSVC C++ build tools are missing. Install them with:  winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
}
cargo tauri --version *> $null
if ($LASTEXITCODE -ne 0) {
    Write-Host 'Tauri CLI not found, installing it (one time, a few minutes)...'
    cargo install tauri-cli --version '^2' --locked
    if ($LASTEXITCODE -ne 0) { Stop-Build 'Could not install tauri-cli.' }
}
Write-Host "  $(cargo --version)"
Write-Host "  $(cargo tauri --version)"

# 2. Version check (CI fails on a mismatch, so catch it here first) ---------
Write-Step 'Checking version numbers'
$confVer = (Get-Content (Join-Path $tauriDir 'tauri.conf.json') -Raw | ConvertFrom-Json).version
$cargoVer = (Select-String -Path (Join-Path $tauriDir 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
if ($confVer -ne $cargoVer) {
    Stop-Build "Version mismatch: tauri.conf.json has $confVer but Cargo.toml has $cargoVer."
}
Write-Host "  SB-Reader $confVer"

# 3. Bundled adb --------------------------------------------------------------
Write-Step 'Staging Android platform-tools (adb)'
$ptDir = Join-Path $tauriDir 'resources\platform-tools'
$ptFiles = 'adb.exe', 'AdbWinApi.dll', 'AdbWinUsbApi.dll'
$staged = -not ($ptFiles | Where-Object { -not (Test-Path (Join-Path $ptDir $_)) })
if ($RefreshAdb -or -not $staged) {
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "sb-reader-pt-$PID"
    New-Item -ItemType Directory -Force $tmp | Out-Null
    try {
        $zip = Join-Path $tmp 'platform-tools.zip'
        Write-Host '  Downloading the latest platform-tools from dl.google.com...'
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $zip -UseBasicParsing
        Expand-Archive $zip -DestinationPath $tmp -Force
        New-Item -ItemType Directory -Force $ptDir | Out-Null
        foreach ($f in $ptFiles) { Copy-Item (Join-Path $tmp "platform-tools\$f") $ptDir -Force }
    }
    finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}
$adbVer = (& (Join-Path $ptDir 'adb.exe') version | Select-Object -Skip 1 -First 1)
Write-Host "  $adbVer"

# 4. Tests --------------------------------------------------------------------
if (-not $SkipTests) {
    Write-Step 'Running tests'
    Push-Location $tauriDir
    try {
        $ErrorActionPreference = 'Continue'
        cargo test --lib --quiet
        $testExit = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
        if ($testExit -ne 0) { Stop-Build 'Tests failed.' }
    }
    finally { Pop-Location }
}

# 5. Build --------------------------------------------------------------------
Write-Step "Building optimized release ($Bundles)"
Push-Location $tauriDir
try {
    # cargo writes progress to stderr. When this script's output is redirected
    # (.\build.ps1 *> build.log), Windows PowerShell turns those lines into
    # errors and 'Stop' would end the build, so rely on the exit code instead.
    $ErrorActionPreference = 'Continue'
    cargo tauri build --bundles $Bundles
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($buildExit -ne 0) { Stop-Build 'cargo tauri build failed (see the error above).' }
}
finally { Pop-Location }

# 6. Collect ------------------------------------------------------------------
Write-Step 'Collecting installers'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Get-ChildItem $dist -File | Remove-Item -Force
$bundleDir = Join-Path $tauriDir 'target\release\bundle'
$outputs = @()
if ($Bundles -like '*nsis*') { $outputs += Get-ChildItem (Join-Path $bundleDir 'nsis') -Filter "*_${confVer}_*-setup.exe" }
if ($Bundles -like '*msi*') { $outputs += Get-ChildItem (Join-Path $bundleDir 'msi') -Filter "*_${confVer}_*.msi" }
if (-not $outputs) { Stop-Build "No installers for version $confVer were produced." }

$outputs | ForEach-Object {
    Copy-Item $_.FullName $dist -Force
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    [pscustomobject]@{ File = $_.Name; 'Size MB' = [math]::Round($_.Length / 1MB, 2); SHA256 = $hash }
} | Format-Table -AutoSize

$exe = Join-Path $tauriDir 'target\release\sb-reader.exe'
Write-Host ("App binary: {0:N2} MB" -f ((Get-Item $exe).Length / 1MB))
Write-Host ("Done in {0:mm\:ss}. Installers are in {1}" -f ((Get-Date) - $started), $dist) -ForegroundColor Green
