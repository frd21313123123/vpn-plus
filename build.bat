@echo off
setlocal enabledelayedexpansion

echo ===================================================
echo   VPN Plus Standalone EXE Auto-Build Script
echo ===================================================

:: 1. Ensure resources directory exists
if not exist "src-tauri\resources" (
    echo Creating src-tauri\resources directory...
    mkdir "src-tauri\resources"
)

:: 2. Download and prepare sing-box core
if not exist "src-tauri\resources\sing-box.exe" (
    echo Downloading sing-box core...
    powershell -Command "Invoke-WebRequest -Uri 'https://github.com/SagerNet/sing-box/releases/download/v1.9.3/sing-box-1.9.3-windows-amd64.zip' -OutFile 'sing-box-temp.zip'"
    if !errorlevel! neq 0 (
        echo Error: Failed to download sing-box zip archive.
        exit /b 1
    )

    echo Extracting sing-box core...
    if exist "sing-box-extracted" rmdir /s /q "sing-box-extracted"
    powershell -Command "Expand-Archive -Path 'sing-box-temp.zip' -DestinationPath 'sing-box-extracted' -Force"
    
    :: Locate and move the exe
    move /y "sing-box-extracted\sing-box-1.9.3-windows-amd64\sing-box.exe" "src-tauri\resources\sing-box.exe"
    
    :: Cleanup
    del /q "sing-box-temp.zip"
    rmdir /s /q "sing-box-extracted"
    echo sing-box core placed in resources.
) else (
    echo sing-box core is already present in resources.
)

:: 3. Download and prepare WinTun driver
if not exist "src-tauri\resources\wintun.dll" (
    echo Downloading WinTun driver...
    powershell -Command "Invoke-WebRequest -Uri 'https://www.wintun.net/builds/wintun-0.14.1.zip' -OutFile 'wintun-temp.zip'"
    if !errorlevel! neq 0 (
        echo Error: Failed to download WinTun zip archive.
        exit /b 1
    )

    echo Extracting WinTun driver...
    if exist "wintun-extracted" rmdir /s /q "wintun-extracted"
    powershell -Command "Expand-Archive -Path 'wintun-temp.zip' -DestinationPath 'wintun-extracted' -Force"
    
    :: Locate and move the amd64 dll
    move /y "wintun-extracted\wintun\bin\amd64\wintun.dll" "src-tauri\resources\wintun.dll"
    
    :: Cleanup
    del /q "wintun-temp.zip"
    rmdir /s /q "wintun-extracted"
    echo WinTun driver placed in resources.
) else (
    echo WinTun driver is already present in resources.
)

:: 4. Install Node.js frontend dependencies
echo Installing frontend dependencies (npm)...
call npm install
if !errorlevel! neq 0 (
    echo Error: npm install failed.
    exit /b 1
)

:: 5. Compile the standalone executable
echo Compiling standalone release executable...
call npm run tauri build -- --no-bundle
if !errorlevel! neq 0 (
    echo Error: Tauri build failed.
    exit /b 1
)

:: 6. Copy standalone EXE to root directory as vpn-plus.exe
echo Placing executable in project root...
if exist "vpn-plus.exe" del /f /q "vpn-plus.exe"
copy /y "src-tauri\target\release\tauri-app.exe" "vpn-plus.exe"
if !errorlevel! neq 0 (
    echo Error: Failed to copy compiled executable to root directory.
    exit /b 1
)

echo ===================================================
echo   Build Successful!
echo   Standalone EXE generated directly in:
echo   D:\python-w1\vpn-plus\vpn-plus.exe
echo ===================================================
pause
