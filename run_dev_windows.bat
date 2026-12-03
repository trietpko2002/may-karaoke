@echo off
setlocal
cd /d "%~dp0"
echo ================================================
echo  MAY KARAOKE 0.3.0 - RUN DEV
echo ================================================

where cargo >nul 2>nul
if errorlevel 1 (
  echo Chua tim thay Rust/Cargo. Cai Rust bang rustup truoc:
  echo https://www.rust-lang.org/tools/install
  pause
  exit /b 1
)

REM Initialize the Visual Studio x64 C++ toolchain when launched by double-click.
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" (
  for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%i"
)
if defined VSINSTALL if exist "%VSINSTALL%\Common7\Tools\VsDevCmd.bat" (
  call "%VSINSTALL%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul
)

where cl >nul 2>nul
if errorlevel 1 (
  echo Khong tim thay MSVC C++ compiler.
  echo Mo Visual Studio Installer, Modify va cai workload Desktop development with C++.
  echo Hoac chay file nay tu Developer PowerShell for VS 2022.
  pause
  exit /b 1
)

where cargo-tauri >nul 2>nul
if errorlevel 1 (
  echo Dang cai Tauri CLI lan dau...
  cargo install tauri-cli --locked
  if errorlevel 1 (
    echo Cai Tauri CLI that bai.
    pause
    exit /b 1
  )
)

echo Dang tai yt-dlp chinh thuc va tai lieu giay phep...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0src-tauri\download-ytdlp.ps1"
if errorlevel 1 (
  echo Khong tai duoc yt-dlp. Kiem tra ket noi Internet.
  pause
  exit /b 1
)

echo Dang khoi dong May Karaoke o che do development...
cargo tauri dev
if errorlevel 1 (
  echo Ung dung dung do loi build/runtime. Kiem tra log phia tren.
  pause
  exit /b 1
)
endlocal
