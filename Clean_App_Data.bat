@echo off
title SongSpread - Reset App Data
echo.
echo   ========================================
echo      SongSpread Data Cleaner
echo   ========================================
echo.
echo   This will delete ALL saved settings, 
echo   soundboards, and hotkeys.
echo.
set /p confirm="Are you sure? (y/n): "
if /i "%confirm%" neq "y" exit

echo.
echo   [1/2] Closing SongSpread...
taskkill /f /im song_spread.exe 2>nul

echo   [2/2] Deleting storage folders...
rmdir /s /q "%APPDATA%\com.antigravity\song_spread" 2>nul
rmdir /s /q "%LOCALAPPDATA%\com.antigravity\song_spread" 2>nul

echo   [3/3] Cleaning registry preferences...
powershell -Command "Remove-Item -Path 'HKCU:\Software\com.antigravity\song_spread' -Recurse -ErrorAction SilentlyContinue"

echo.
echo   Done! SongSpread is now like a fresh install.
echo.
pause
