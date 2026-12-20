@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0merge.ps1" %*
pause
