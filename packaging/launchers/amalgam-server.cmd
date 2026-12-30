@echo off
setlocal
cd /d "%~dp0"
"%~dp0veloren-server-cli.exe" %*
exit /b %ERRORLEVEL%
