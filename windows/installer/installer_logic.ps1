# ============================================
#   SongSpread One-Click Installer
#   Installs to %LOCALAPPDATA%\SongSpread
#   No admin required - bypasses SmartScreen
# ============================================

param(
    [switch]$Uninstall
)

$AppName     = "SongSpread"
$InstallPath = "$env:LOCALAPPDATA\$AppName"
$ExePath     = "$InstallPath\song_spread.exe"
$IconPath    = "$InstallPath\data\flutter_assets\assets\icon.png"

# ---- UNINSTALL MODE ----
if ($Uninstall) {
    Write-Host ""
    Write-Host "  Uninstalling $AppName..." -ForegroundColor Yellow
    Write-Host ""

    # Kill running instances
    Get-Process -Name "song_spread" -ErrorAction SilentlyContinue | Stop-Process -Force

    # Remove Desktop shortcut
    $DesktopPath = [System.Environment]::GetFolderPath("Desktop")
    Remove-Item "$DesktopPath\$AppName.lnk" -ErrorAction SilentlyContinue

    # Remove Start Menu shortcut
    $StartMenuPath = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
    Remove-Item "$StartMenuPath\$AppName.lnk" -ErrorAction SilentlyContinue

    # Remove Add/Remove Programs registry
    Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName" -Recurse -ErrorAction SilentlyContinue

    # Remove install directory
    if (Test-Path $InstallPath) {
        Remove-Item $InstallPath -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-Host "  $AppName has been uninstalled." -ForegroundColor Green
    Write-Host ""
    Start-Sleep -Seconds 2
    exit
}

# ---- INSTALL MODE ----
Write-Host ""
Write-Host "  ========================================" -ForegroundColor Cyan
Write-Host "       $AppName Installer v1.0" -ForegroundColor Cyan
Write-Host "  ========================================" -ForegroundColor Cyan
Write-Host ""

# Find the zip - look in same directory as this script, or current dir
$ScriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { Get-Location }
$ZipFile = Get-ChildItem -Path $ScriptDir -Filter "SongSpread_Data.zip" -ErrorAction SilentlyContinue | Select-Object -First 1

if (-not $ZipFile) {
    # Also check current working directory
    $ZipFile = Get-ChildItem -Path (Get-Location) -Filter "SongSpread_Data.zip" -ErrorAction SilentlyContinue | Select-Object -First 1
}

if (-not $ZipFile) {
    Write-Host "  ERROR: SongSpread_Data.zip not found!" -ForegroundColor Red
    Write-Host "  Make sure the zip file is in the same folder as this installer." -ForegroundColor Red
    Start-Sleep -Seconds 5
    exit 1
}

# Step 1: Create install directory
Write-Host "  [1/4] Preparing installation folder..." -ForegroundColor White
if (Test-Path $InstallPath) {
    # Kill running instances first
    Get-Process -Name "song_spread" -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 1
    Remove-Item "$InstallPath\*" -Recurse -Force -ErrorAction SilentlyContinue
}
New-Item -Path $InstallPath -ItemType Directory -Force | Out-Null

# Step 2: Extract files
Write-Host "  [2/4] Extracting application files..." -ForegroundColor White
try {
    Expand-Archive -Path $ZipFile.FullName -DestinationPath $InstallPath -Force
    Write-Host "         Done!" -ForegroundColor Green
} catch {
    Write-Host "  ERROR: Failed to extract files: $_" -ForegroundColor Red
    Start-Sleep -Seconds 5
    exit 1
}

# Step 3: Create shortcuts
Write-Host "  [3/4] Creating shortcuts..." -ForegroundColor White
$WshShell = New-Object -ComObject WScript.Shell

# Desktop Shortcut
$DesktopPath = [System.Environment]::GetFolderPath("Desktop")
$Shortcut = $WshShell.CreateShortcut("$DesktopPath\$AppName.lnk")
$Shortcut.TargetPath = $ExePath
$Shortcut.WorkingDirectory = $InstallPath
$Shortcut.Description = "SongSpread - Modern Soundpad"
if (Test-Path "$InstallPath\song_spread.exe") {
    $Shortcut.IconLocation = "$InstallPath\song_spread.exe,0"
}
$Shortcut.Save()
Write-Host "         Desktop shortcut created" -ForegroundColor DarkGray

# Start Menu Shortcut
$StartMenuPath = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
if (!(Test-Path $StartMenuPath)) { New-Item -Path $StartMenuPath -ItemType Directory -Force | Out-Null }
$Shortcut = $WshShell.CreateShortcut("$StartMenuPath\$AppName.lnk")
$Shortcut.TargetPath = $ExePath
$Shortcut.WorkingDirectory = $InstallPath
$Shortcut.Description = "SongSpread - Modern Soundpad"
if (Test-Path "$InstallPath\song_spread.exe") {
    $Shortcut.IconLocation = "$InstallPath\song_spread.exe,0"
}
$Shortcut.Save()
Write-Host "         Start Menu shortcut created" -ForegroundColor DarkGray

# Step 4: Register in Add/Remove Programs (per-user, no admin)
Write-Host "  [4/4] Registering application..." -ForegroundColor White
$UninstallCmd = "powershell.exe -ExecutionPolicy Bypass -File `"$InstallPath\uninstall.ps1`""
$RegPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"
New-Item -Path $RegPath -Force | Out-Null
Set-ItemProperty -Path $RegPath -Name "DisplayName" -Value $AppName
Set-ItemProperty -Path $RegPath -Name "DisplayVersion" -Value "1.0.0"
Set-ItemProperty -Path $RegPath -Name "Publisher" -Value "Antigravity"
Set-ItemProperty -Path $RegPath -Name "InstallLocation" -Value $InstallPath
Set-ItemProperty -Path $RegPath -Name "UninstallString" -Value $UninstallCmd
Set-ItemProperty -Path $RegPath -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $RegPath -Name "NoRepair" -Value 1 -Type DWord
if (Test-Path $ExePath) {
    $Size = (Get-ChildItem $InstallPath -Recurse | Measure-Object -Property Length -Sum).Sum / 1024
    Set-ItemProperty -Path $RegPath -Name "EstimatedSize" -Value ([int]$Size) -Type DWord
    Set-ItemProperty -Path $RegPath -Name "DisplayIcon" -Value "$ExePath,0"
}

# Copy this script as the uninstaller
$UninstallScript = @"
# SongSpread Uninstaller
param([switch]`$Silent)
`$AppName     = "SongSpread"
`$InstallPath = "`$env:LOCALAPPDATA\`$AppName"

if (-not `$Silent) {
    `$confirm = [System.Windows.MessageBox]::Show("Are you sure you want to uninstall SongSpread?", "Uninstall SongSpread", "YesNo", "Question")
    if (`$confirm -ne "Yes") { exit }
}

Get-Process -Name "song_spread" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1

`$DesktopPath = [System.Environment]::GetFolderPath("Desktop")
Remove-Item "`$DesktopPath\`$AppName.lnk" -ErrorAction SilentlyContinue

`$StartMenuPath = "`$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
Remove-Item "`$StartMenuPath\`$AppName.lnk" -ErrorAction SilentlyContinue

Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\`$AppName" -Recurse -ErrorAction SilentlyContinue

# Self-destruct: schedule deletion after exit
`$batch = "`$env:TEMP\songspread_cleanup.bat"
Set-Content `$batch "@echo off`r`ntimeout /t 2 /nobreak >nul`r`nrd /s /q `"`$InstallPath`"`r`ndel `"%~f0`""
Start-Process cmd.exe -ArgumentList "/c `"`$batch`"" -WindowStyle Hidden
exit
"@
Set-Content "$InstallPath\uninstall.ps1" $UninstallScript

Write-Host ""
Write-Host "  ========================================" -ForegroundColor Green
Write-Host "       Installation Complete!" -ForegroundColor Green
Write-Host "  ========================================" -ForegroundColor Green
Write-Host ""
Write-Host "  Installed to: $InstallPath" -ForegroundColor DarkGray
Write-Host "  Desktop shortcut: Created" -ForegroundColor DarkGray
Write-Host "  Start Menu: Created" -ForegroundColor DarkGray
Write-Host ""
Write-Host "  Launching SongSpread..." -ForegroundColor Cyan
Start-Sleep -Seconds 1

# Launch the app
Start-Process $ExePath
Start-Sleep -Seconds 2
