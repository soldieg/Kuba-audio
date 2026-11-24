@echo off
setlocal EnableExtensions
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\COLETAR_ADB.ps1"
set "EXITCODE=%ERRORLEVEL%"
echo.
echo Finalizado. Codigo: %EXITCODE%
pause
exit /b %EXITCODE%