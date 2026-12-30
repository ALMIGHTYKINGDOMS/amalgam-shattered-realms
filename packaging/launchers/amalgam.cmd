@echo off
setlocal
cd /d "%~dp0"
"%~dp0veloren-voxygen.exe" %*
exit /b %ERRORLEVEL%
