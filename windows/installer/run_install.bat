@echo off
title SongSpread Installer
echo.
echo   Starting SongSpread Installer...
echo.
powershell -ExecutionPolicy Bypass -NoProfile -File "%~dp0installer_logic.ps1"
echo.
echo   Press any key to close...
pause >nul
