@echo off
rem Xiaohu: downloads the AMD FidelityFX SDK files for FSR 3 / FSR 4 frame generation and the FSR 3.1 / FSR 4 upscaler
rem (about 85 MB) from AMD's own GitHub and puts them where the launcher looks for them (amd-sdk\ in this folder).
rem Run it once. They are AMD's files under AMD's licence, which is saved beside them; this repository
rem does not contain them. Used on AMD Radeon RDNA 2/3/3.5/4 cards and for FSR 3 frame generation on older RTX cards.
rem Started from PowerShell 7, Windows PowerShell would look for its own commands (Get-FileHash) in the wrong place.
set "PSModulePath="
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\get-amd-fsr.ps1" %*
set "RC=%errorlevel%"
rem Where a start of the game waits for the files this window closes by itself, unless something went wrong.
if defined XIAOHU_FETCH_NO_PAUSE if "%RC%"=="0" exit /b 0
echo.
pause
if defined XIAOHU_FETCH_NO_PAUSE exit /b %RC%
