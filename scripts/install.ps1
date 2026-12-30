# StackTray Windows Installer Launcher (Pure ASCII for PowerShell 5.1+ compatibility)
# Interactive GUI Setup:  irm https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.ps1 | iex
# Silent CLI Install:     & ([scriptblock]::Create((irm https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.ps1))) -Silent

param(
    [switch]$Silent,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\StackTray"),
    [switch]$NoAutoStart
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repo = "OscarLP1/stack-tray"
$fallbackUrl = "https://github.com/$repo/raw/main/releases/StackTray-Setup.exe"

Write-Host ""
Write-Host "  Downloading StackTray Setup..." -ForegroundColor Cyan

$downloadUrl = $fallbackUrl
try {
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -Headers @{ "User-Agent" = "StackTray-Installer" } -TimeoutSec 6
    $asset = $release.assets | Where-Object { $_.name -like "*Setup*.exe" -or $_.name -like "*portable*.exe" } | Select-Object -First 1
    if ($asset -and $asset.browser_download_url) {
        $downloadUrl = $asset.browser_download_url
        Write-Host "  Found release $($release.tag_name)" -ForegroundColor DarkGray
    }
} catch {
    Write-Host "  Using repository release binary..." -ForegroundColor DarkGray
}

if (-not $Silent) {
    $setupExe = Join-Path $env:TEMP "StackTray-Setup.exe"
    Invoke-WebRequest -Uri $downloadUrl -OutFile $setupExe -UseBasicParsing
    $bytes = [System.IO.File]::ReadAllBytes($setupExe)
    if ($bytes.Length -lt 500000 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        Remove-Item $setupExe -Force -ErrorAction SilentlyContinue
        throw "Downloaded file is not a valid Windows executable."
    }
    Write-Host "  Launching StackTray Setup Wizard..." -ForegroundColor Green
    Start-Process -FilePath $setupExe -ArgumentList "--setup"
    return
}

# Silent headless install path
Get-Process -Name "stack-tray","StackTray-windows-x64-portable" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$exePath = Join-Path $InstallDir "stack-tray.exe"
Invoke-WebRequest -Uri $downloadUrl -OutFile $exePath -UseBasicParsing

$bytes = [System.IO.File]::ReadAllBytes($exePath)
if ($bytes.Length -lt 500000 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
    Remove-Item $exePath -Force -ErrorAction SilentlyContinue
    throw "Downloaded file is not a valid Windows executable."
}

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$InstallDir*") {
    $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $InstallDir } else { "$userPath;$InstallDir" }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
}

if (-not $NoAutoStart) {
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "StackTray" -Value "`"$exePath`" --background"
}

$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$shortcutPath = Join-Path $startMenu "StackTray.lnk"
try {
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($shortcutPath)
    $shortcut.TargetPath = $exePath
    $shortcut.WorkingDirectory = $InstallDir
    $shortcut.Description = "StackTray - Local AI Agents, MCP Servers, Dev Ports and Docker Monitor"
    $shortcut.Save()
} catch {
    Write-Host "  (Skipped Start Menu shortcut creation)" -ForegroundColor Yellow
}

$sizeMb = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
Write-Host ""
Write-Host "  StackTray installed ($sizeMb MB) -> $exePath" -ForegroundColor Green
Write-Host "  Launching StackTray... (Toggle anytime with Alt+Shift+S)" -ForegroundColor Cyan
Write-Host ""
Start-Process -FilePath $exePath
