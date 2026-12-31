@echo off
setlocal
cd /d "%~dp0"
"%~dp0amalgam.exe" %*
exit /b %ERRORLEVEL%
