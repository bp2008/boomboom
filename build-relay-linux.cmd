@echo off
rem Builds the relay server for Linux, on Windows: dist\boomboom-relay-linux-x86_64.tar.gz.
rem With -Arm, for ARM servers instead.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\build-relay-linux.ps1" %*
exit /b %errorlevel%
