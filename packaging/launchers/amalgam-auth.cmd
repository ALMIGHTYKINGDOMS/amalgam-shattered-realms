@echo off
setlocal
cd /d "%~dp0"
"%~dp0amalgam-auth.exe" %*
exit /b %ERRORLEVEL%
