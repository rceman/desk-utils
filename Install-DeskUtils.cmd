@echo off
setlocal
cd /d "%~dp0"

echo Installing DeskUtils...
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Setup-WindowsHelper.ps1" -NoBuild
if errorlevel 1 (
    echo.
    echo Installation failed. Copy the error above and send it to Devin.
    pause
    exit /b 1
)

echo.
echo DeskUtils installed and started. Look near the clock/taskbar for the widget.
ping 127.0.0.1 -n 6 >nul
