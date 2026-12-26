$ErrorActionPreference = 'Stop'

# GraceRead end-user installer for Windows.
# Set $env:GRACEREAD_REPO = 'OWNER/REPOSITORY' to override this value.
$Repo = if ($env:GRACEREAD_REPO) { $env:GRACEREAD_REPO } else { 'https://github.com/plicanop/graceread' }

if ($Repo -eq 'https://github.com/plicanop/graceread') {
    throw 'Set the GitHub repository in install.ps1 (https://github.com/plicanop/graceread) first.'
}

$Headers = @{
    Accept = 'application/vnd.github+json'
    'X-GitHub-Api-Version' = '2022-11-28'
    'User-Agent' = 'GraceRead-Installer'
}
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"
Write-Host "Finding the latest GraceRead release from $Repo..."
$Release = Invoke-RestMethod -Uri $ApiUrl -Headers $Headers

$Candidates = @($Release.assets | Where-Object {
    $_.name -match '(?i)(-setup\.exe$|\.msi$)'
})
if ($Candidates.Count -eq 0) {
    throw 'No Windows installer (.exe setup or .msi) found in the latest release. Check that the release workflow has completed.'
}

$IsArm64 = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -eq 'Arm64'
$ArchPattern = if ($IsArm64) { '(?i)(arm64|aarch64)' } else { '(?i)(x64|x86_64|amd64)' }
$ArchMatches = @($Candidates | Where-Object { $_.name -match $ArchPattern })
if ($ArchMatches.Count -gt 0) {
    $Candidates = $ArchMatches
} elseif (@($Candidates | Where-Object { $_.name -match '(?i)(x64|x86_64|amd64|arm64|aarch64)' }).Count -gt 0) {
    throw 'The latest release does not contain a Windows installer for this CPU architecture.'
}

# Prefer the Tauri NSIS setup executable; fall back to MSI.
$Installer = $Candidates | Sort-Object @{ Expression = { if ($_.name -match '(?i)-setup\.exe$') { 0 } else { 1 } } } | Select-Object -First 1
$TempPath = Join-Path $env:TEMP $Installer.name

Write-Host "Downloading $($Installer.name)..."
Invoke-WebRequest -Uri $Installer.browser_download_url -OutFile $TempPath

Write-Host 'Starting the GraceRead installer...'
if ($Installer.name -match '(?i)\.msi$') {
    $Process = Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', "`"$TempPath`"") -Wait -PassThru
} else {
    $Process = Start-Process -FilePath $TempPath -Wait -PassThru
}

if ($Process.ExitCode -ne 0) {
    throw "GraceRead installer exited with code $($Process.ExitCode)."
}

Remove-Item $TempPath -Force -ErrorAction SilentlyContinue
Write-Host 'GraceRead installation finished.' -ForegroundColor Green
