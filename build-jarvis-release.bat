@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"

set "NO_PAUSE=0"
if /i "%~1"=="--no-pause" set "NO_PAUSE=1"

if not exist "%~dp0.local\build-release.ps1" (
    echo [LOI] Khong tim thay .local\build-release.ps1
    if "%NO_PAUSE%"=="0" pause
    exit /b 1
)

echo [1/2] Dang build file exe (release)...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0.local\build-release.ps1" compile
if errorlevel 1 (
    set "EXIT_CODE=%errorlevel%"
    echo.
    echo [LOI] Build exe that bai voi ma loi %EXIT_CODE%.
    if "%NO_PAUSE%"=="0" pause
    exit /b %EXIT_CODE%
)

echo.
echo [2/2] Dang dong goi bo cai NSIS...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0.local\build-release.ps1" bundle
if errorlevel 1 (
    set "EXIT_CODE=%errorlevel%"
    echo.
    echo [LOI] Dong goi bo cai that bai voi ma loi %EXIT_CODE%.
    if "%NO_PAUSE%"=="0" pause
    exit /b %EXIT_CODE%
)

echo.
echo ==================================================
echo Build hoan tat!
echo - File exe: "%~dp0desktop\src-tauri\target\release\jarvis-desktop.exe"
echo - Bo cai NSIS trong "%~dp0desktop\src-tauri\target\release\bundle\nsis":
for %%F in ("%~dp0desktop\src-tauri\target\release\bundle\nsis\*.exe") do echo   * "%%~fF"
echo ==================================================

if "%NO_PAUSE%"=="0" pause
exit /b 0
