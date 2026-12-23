@echo off
rem Builds the game for Windows: dist\BoomBoom.exe, which needs no other files.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\build-game.ps1" %*
exit /b %errorlevel%
