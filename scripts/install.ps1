# StackTray Windows 1-line Installer
# Usage: irm https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.ps1 | iex

$ErrorActionPreference = "Stop"

$repo = "OscarLP1/stack-tray"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\StackTray"
$exePath = Join-Path $installDir "stack-tray.exe"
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

# Stop running StackTray instance if upgrading
Get-Process -Name "stack-tray" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Write-Host "  Downloading $downloadUrl" -ForegroundColor DarkGray
Invoke-WebRequest -Uri $downloadUrl -OutFile $exePath -UseBasicParsing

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
    $shortcut.Description = "StackTray — Local AI Agents, MCP Servers, Dev Ports & Docker Monitor"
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
