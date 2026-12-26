[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $RepoRoot

function Write-Step([string]$Message) {
    Write-Host "`n==> $Message" -ForegroundColor Cyan
}

function Invoke-WinGet([string[]]$Arguments) {
    & winget @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "winget failed (exit code $LASTEXITCODE): winget $($Arguments -join ' ')"
    }
}

function Refresh-Path {
    $machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$machinePath;$userPath;$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\nodejs"
}

function Get-VisualStudioInstallPath {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $null }
    $installPath = & $vswhere -latest -products '*' -property installationPath
    if ($LASTEXITCODE -eq 0 -and $installPath) { return ($installPath | Select-Object -First 1) }
    return $null
}

function Test-CppBuildTools {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $null }
    $installPath = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($LASTEXITCODE -eq 0 -and $installPath) { return ($installPath | Select-Object -First 1) }
    return $null
}

if (-not (Test-Path (Join-Path $RepoRoot 'package.json'))) {
    throw 'Run .\sync.ps1 from the GraceRead repository. package.json was not found.'
}
if (-not (Test-Path (Join-Path $RepoRoot 'src-tauri\Cargo.toml'))) {
    throw 'Expected src-tauri\Cargo.toml. This script assumes the standard GraceRead Tauri project layout.'
}
if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    throw 'Windows Package Manager (winget) is missing. Install/update Microsoft App Installer from the Microsoft Store, then rerun .\sync.ps1.'
}

Write-Step 'Checking Node.js'
if (-not (Get-Command node -ErrorAction SilentlyContinue) -or -not (Get-Command npm -ErrorAction SilentlyContinue)) {
    Invoke-WinGet @('install', '--id', 'OpenJS.NodeJS.LTS', '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements')
    Refresh-Path
}
if (-not (Get-Command node -ErrorAction SilentlyContinue) -or -not (Get-Command npm -ErrorAction SilentlyContinue)) {
    throw 'Node.js/npm was installed but is not available in this terminal. Close and reopen PowerShell, then rerun .\sync.ps1.'
}
Write-Host "Node: $(node --version)"
Write-Host "npm:  $(npm --version)"

Write-Step 'Checking Rust'
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    Invoke-WinGet @('install', '--id', 'Rustlang.Rustup', '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements')
    Refresh-Path
}
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    throw 'Rustup was installed but is not available in this terminal. Close and reopen PowerShell, then rerun .\sync.ps1.'
}
& rustup default stable-msvc
if ($LASTEXITCODE -ne 0) { throw 'Could not select the stable MSVC Rust toolchain.' }

Write-Step 'Checking Microsoft C++ Build Tools'
$CppInstall = Test-CppBuildTools
if (-not $CppInstall) {
    $ExistingVsInstall = Get-VisualStudioInstallPath
    if ($ExistingVsInstall) {
        Write-Host 'Adding the C++ workload to the existing Visual Studio installation. Windows may show a UAC prompt.'
        $VsSetup = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\setup.exe'
        if (-not (Test-Path $VsSetup)) { throw 'Visual Studio Installer setup.exe was not found.' }
        & $VsSetup modify --installPath $ExistingVsInstall --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --quiet --wait --norestart
        if ($LASTEXITCODE -ne 0) { throw 'Could not add the Visual Studio C++ workload.' }
    } else {
        Write-Host 'Installing Visual Studio 2022 Build Tools with the C++ workload. Windows may show a UAC prompt.'
        Invoke-WinGet @(
            'install', '--id', 'Microsoft.VisualStudio.2022.BuildTools', '--exact',
            '--override', '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended',
            '--accept-package-agreements', '--accept-source-agreements'
        )
    }
    $CppInstall = Test-CppBuildTools
}
if (-not $CppInstall) {
    throw 'The C++ compiler workload was not detected after installation. Open Visual Studio Installer and add "Desktop development with C++", then rerun .\sync.ps1.'
}
Write-Host "C++ Build Tools found: $CppInstall"

Write-Step 'Checking WebView2'
# Windows 10 version 1803+ and Windows 11 normally include the Evergreen WebView2 Runtime.
$WindowsBuild = [System.Environment]::OSVersion.Version.Build
if ($WindowsBuild -lt 17134) {
    Invoke-WinGet @('install', '--id', 'Microsoft.EdgeWebView2Runtime', '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements')
}

Write-Step 'Installing JavaScript dependencies'
Push-Location $RepoRoot
try {
    if (Test-Path 'package-lock.json') {
        npm ci
    } else {
        Write-Warning 'package-lock.json was not found; using npm install instead of the reproducible npm ci.'
        npm install
    }
    if ($LASTEXITCODE -ne 0) { throw 'npm dependency installation failed.' }

    Write-Step 'Fetching Rust dependencies'
    cargo fetch --manifest-path '.\src-tauri\Cargo.toml'
    if ($LASTEXITCODE -ne 0) { throw 'Cargo dependency fetching failed.' }
}
finally {
    Pop-Location
}

Write-Host "`nGraceRead development environment is ready." -ForegroundColor Green
Write-Host 'Start the app with: npm run tauri dev'
Write-Host 'If this is the first run after installing Build Tools, restart PowerShell (or Windows) before building.'
