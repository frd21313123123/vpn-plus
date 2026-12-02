@echo off
setlocal
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\build-windows.ps1" %*
if errorlevel 1 exit /b 1
echo Built "%~dp0vpn-plus.exe"
