@echo off
setlocal
cd /d "%~dp0"
"%~dp0amalgam-server.exe" %*
exit /b %ERRORLEVEL%
