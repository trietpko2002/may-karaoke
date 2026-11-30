@echo off
setlocal
set EXE="%~dp0src-tauri\target\release\may-karaoke.exe"
if not exist %EXE% (
  echo Chua co file EXE. Hay chay build_windows.bat truoc.
  pause
  exit /b 1
)
start "" %EXE%
endlocal
