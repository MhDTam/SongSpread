@echo off
title SongSpread Installer Builder
echo.
echo   Building SongSpread Installer...
echo.
powershell -ExecutionPolicy Bypass -NoProfile -File "windows\installer\build_installer.ps1"
echo.
echo   Press any key to close...
pause >nul
