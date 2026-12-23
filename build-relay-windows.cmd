@echo off
rem Builds the relay server for Windows: dist\BoomBoom-Relay.exe, which needs no other files.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\build-relay-windows.ps1" %*
exit /b %errorlevel%
