<# 
  ============================================
   SongSpread Installer Builder (Inno Setup)
   
   This script:
   1. Builds the Flutter app in Release mode
   2. Compiles the Inno Setup installer (.iss)
  ============================================
#>

$ErrorActionPreference = "Stop"
$ProjectRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$InnoEditor  = if (Test-Path "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") {
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
} elseif (Test-Path "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") {
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
} elseif (Test-Path "$env:ProgramFiles\Inno Setup 6\ISCC.exe") {
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
} else {
    "ISCC.exe"
}
$IssPath     = "$ProjectRoot\windows\installer\songspread.iss"

Write-Host ""
Write-Host "  ========================================" -ForegroundColor Cyan
Write-Host "     SongSpread Installer Builder" -ForegroundColor Cyan  
Write-Host "  ========================================" -ForegroundColor Cyan
Write-Host ""

# Step 1: Build Flutter Release
Write-Host "  [1/2] Building Flutter Release..." -ForegroundColor Yellow
Set-Location $ProjectRoot
flutter build windows --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "  ERROR: Flutter build failed!" -ForegroundColor Red
    exit 1
}
Write-Host "         Build complete!" -ForegroundColor Green

# Step 2: Compile Inno Setup
Write-Host "  [2/2] Compiling Inno Setup Installer..." -ForegroundColor Yellow
if (!(Test-Path $InnoEditor) -and !(Get-Command ISCC.exe -ErrorAction SilentlyContinue)) {
    Write-Host "  ERROR: Inno Setup Compiler not found at $InnoEditor" -ForegroundColor Red
    exit 1
}

Start-Process -FilePath $InnoEditor -ArgumentList "`"$IssPath`"" -Wait -NoNewWindow
if ($LASTEXITCODE -ne 0) {
    Write-Host "  ERROR: Inno Setup compilation failed!" -ForegroundColor Red
    exit 1
}

Write-Host ""
Write-Host "  ========================================" -ForegroundColor Green
Write-Host "     Build Complete!" -ForegroundColor Green
Write-Host "  ========================================" -ForegroundColor Green
Write-Host ""
Write-Host "  Installer created at root:" -ForegroundColor White
Write-Host "  SongSpread_Setup.exe" -ForegroundColor Cyan
Write-Host ""
