@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0SpiredmSecure-Cleanup.ps1" -UninstallTask
endlocal
