# StackTray Windows 1-line Installer
# Usage: irm https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.ps1 | iex
# NOTE: Keep this script pure 7-bit ASCII so Windows PowerShell 5.1 parses it cleanly over irm | iex.

$ErrorActionPreference = "Stop"

# Ensure TLS 1.2 is enabled on Windows PowerShell 5.1
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {
    # Ignore on newer PowerShell / .NET runtimes where OS handles TLS automatically
}

$repo = "OscarLP1/stack-tray"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\StackTray"
$exePath = Join-Path $installDir "stack-tray.exe"
$tmpPath = Join-Path $installDir "stack-tray.exe.download"
$fallbackUrl = "https://github.com/$repo/raw/main/releases/StackTray-windows-x64-portable.exe"

Write-Host ""
Write-Host "  Installing StackTray..." -ForegroundColor Cyan

# Try latest GitHub Release asset first, fallback to releases/ in main branch
$downloadUrl = $fallbackUrl
try {
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -Headers @{ "User-Agent" = "StackTray-Installer" } -TimeoutSec 6
    $asset = $release.assets | Where-Object { $_.name -like "*portable*.exe" } | Select-Object -First 1
    if ($asset -and $asset.browser_download_url) {
        $downloadUrl = $asset.browser_download_url
        Write-Host "  Found release $($release.tag_name)" -ForegroundColor DarkGray
    }
} catch {
    Write-Host "  Using direct repository release binary..." -ForegroundColor DarkGray
}

# Stop running StackTray instances if upgrading
foreach ($procName in @("stack-tray", "StackTray-windows-x64-portable")) {
    Get-Process -Name $procName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 350

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Write-Host "  Downloading $downloadUrl" -ForegroundColor DarkGray
Invoke-WebRequest -Uri $downloadUrl -OutFile $tmpPath -UseBasicParsing

# Validate downloaded binary (must exist, be > 500 KB, and start with Windows PE "MZ" header)
if (-not (Test-Path $tmpPath)) {
    throw "Download failed: output file was not created."
}
$downloadedBytes = (Get-Item $tmpPath).Length
if ($downloadedBytes -lt 512000) {
    Remove-Item $tmpPath -Force -ErrorAction SilentlyContinue
    throw "Downloaded file is unexpectedly small ($downloadedBytes bytes). Please retry or download manually from https://github.com/$repo"
}
$header = [System.IO.File]::ReadAllBytes($tmpPath)[0..1]
if ($header[0] -ne 0x4D -or $header[1] -ne 0x5A) {
    Remove-Item $tmpPath -Force -ErrorAction SilentlyContinue
    throw "Downloaded file is not a valid Windows executable (missing MZ header)."
}

Move-Item -Path $tmpPath -Destination $exePath -Force

# Add install directory to User PATH if not present
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$installDir*") {
    $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $installDir } else { "$userPath;$installDir" }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
}

# Create Start Menu shortcut
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$shortcutPath = Join-Path $startMenu "StackTray.lnk"
try {
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($shortcutPath)
    $shortcut.TargetPath = $exePath
    $shortcut.WorkingDirectory = $installDir
    $shortcut.Description = "StackTray - Local AI Agents, MCP Servers, Dev Ports and Docker Monitor"
    $shortcut.Save()
} catch {
    Write-Host "  (Skipped Start Menu shortcut creation)" -ForegroundColor Yellow
}

# Check for Microsoft Edge WebView2 Runtime (preinstalled on Windows 11)
$wv2Keys = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
)
$hasWebView2 = $false
foreach ($k in $wv2Keys) {
    if (Test-Path $k) {
        $pv = (Get-ItemProperty -Path $k -Name pv -ErrorAction SilentlyContinue).pv
        if (-not [string]::IsNullOrWhiteSpace($pv) -and $pv -ne "0.0.0.0") {
            $hasWebView2 = $true
            break
        }
    }
}
if (-not $hasWebView2) {
    Write-Host "  WARNING: Microsoft Edge WebView2 Runtime was not detected." -ForegroundColor Yellow
    Write-Host "  Install it from: https://developer.microsoft.com/microsoft-edge/webview2/" -ForegroundColor Yellow
}

$sizeMb = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
Write-Host ""
Write-Host "  StackTray installed ($sizeMb MB) -> $exePath" -ForegroundColor Green
Write-Host "  Launching StackTray... (Toggle anytime with Alt+Shift+S)" -ForegroundColor Cyan
Write-Host ""

Start-Process -FilePath $exePath
