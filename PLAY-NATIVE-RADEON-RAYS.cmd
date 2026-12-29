@echo off
rem Native on a Radeon, a test: ray tracing on. ASCII only.
rem It opens the launcher with Native chosen for that window alone. It changes no setting of yours:
rem Xiaohu-Launcher.cmd starts as ever. Native plays a copy of your saves; Classic's stay as they are.
rem   PLAY-NATIVE-RADEON-RAYS.cmd   then press PLAY in the window
setlocal
if not exist "%~dp0Xiaohu-Launcher.cmd" (
  echo Not found: "%~dp0Xiaohu-Launcher.cmd"
  echo.
  echo If you started this from inside the zip: close this window and extract the WHOLE zip first.
  echo Right-click the zip, choose Extract All, then start PLAY-NATIVE-RADEON-RAYS.cmd from the extracted folder.
  pause
  exit /b 1
)
set "XIAOHU_NATIVE_TRY=radeon-rays"
call "%~dp0Xiaohu-Launcher.cmd"
exit /b
