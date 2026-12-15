@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "ARKE_CHECK_ONLY="
if /i "%~1"=="--check" set "ARKE_CHECK_ONLY=-CheckOnly"
if not "%~1"=="" if not defined ARKE_CHECK_ONLY exit /b 2
if not "%~2"=="" exit /b 2
set "PSDIR=%SystemRoot%\System32"
if exist "%SystemRoot%\Sysnative\WindowsPowerShell\v1.0\powershell.exe" set "PSDIR=%SystemRoot%\Sysnative"
"%PSDIR%\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File "%~dp0tools\switch-arke.ps1" -Mode Installed %ARKE_CHECK_ONLY%
if errorlevel 1 (
    if not defined ARKE_CHECK_ONLY pause
    exit /b 1
)
exit /b 0
