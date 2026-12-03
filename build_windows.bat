@echo off
setlocal EnableExtensions
cd /d "%~dp0"

echo ================================================
echo  MAY KARAOKE 0.3.0 - BUILD WINDOWS x64
echo ================================================

REM Find and initialize Visual Studio's MSVC environment when started
REM by double-clicking from Explorer (not from Developer PowerShell).
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" (
  for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%i"
)
if defined VSINSTALL if exist "%VSINSTALL%\Common7\Tools\VsDevCmd.bat" (
  call "%VSINSTALL%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 >nul
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo [LOI] Khong tim thay Rust/Cargo.
  echo Cai Rust stable tu https://www.rust-lang.org/tools/install
  pause
  exit /b 1
)

where cl >nul 2>nul
if errorlevel 1 (
  echo [LOI] Khong tim thay MSVC C++ compiler (cl.exe).
  echo Mo Visual Studio Installer ^> Modify ^> chon Desktop development with C++.
  echo Sau do chay lai file nay hoac dung Developer PowerShell for VS 2022.
  pause
  exit /b 1
)

where link >nul 2>nul
if errorlevel 1 (
  echo [LOI] Khong tim thay MSVC linker (link.exe).
  echo Hay sua cai dat Visual Studio 2022 va chon MSVC x64/x86 build tools.
  pause
  exit /b 1
)

where cargo-tauri >nul 2>nul
if errorlevel 1 (
  echo Dang cai Tauri CLI lan dau...
  cargo install tauri-cli --locked
  if errorlevel 1 (
    echo [LOI] Cai Tauri CLI that bai.
    pause
    exit /b 1
  )
)

echo Dang tai yt-dlp chinh thuc va tai lieu giay phep...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0src-tauri\download-ytdlp.ps1"
if errorlevel 1 (
  echo [LOI] Khong tai duoc yt-dlp. Kiem tra ket noi Internet.
  pause
  exit /b 1
)

echo Dang build NSIS va MSI. Lan dau can Internet de tai crate Rust...
cargo tauri build --bundles nsis,msi
if errorlevel 1 (
  echo.
  echo [LOI] BUILD THAT BAI. Hay chup lai toan bo log loi phia tren.
  pause
  exit /b 1
)

echo.
echo [OK] Build hoan tat. Thu muc bo cai:
echo   src-tauri\target\release\bundle\nsis
echo   src-tauri\target\release\bundle\msi
echo EXE:
echo   src-tauri\target\release\may-karaoke.exe
explorer "%~dp0src-tauri\target\release\bundle"
endlocal
