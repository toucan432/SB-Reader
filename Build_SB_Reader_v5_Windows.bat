@echo off
setlocal EnableDelayedExpansion
cd /d "%~dp0"

echo ============================================================
echo   SB-Reader v5.5 - Rust + Tauri v2 Auto Builder
echo   Builds Branded Setup EXE (NSIS) + Enterprise MSI + Bundled ADB
echo ============================================================
echo.

if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

rem [1/5] Visual Studio C++ Build Tools
echo [1/5] Checking Visual Studio C++ Build Tools...
set "HAS_MSVC=0"
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" goto check_vswhere
goto check_cl

:check_vswhere
for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2^>nul`) do (
    if not "%%i"=="" set "HAS_MSVC=1"
)

:check_cl
if "!HAS_MSVC!"=="1" goto msvc_ok
where cl.exe >nul 2>&1
if not errorlevel 1 set "HAS_MSVC=1"
if "!HAS_MSVC!"=="1" goto msvc_ok

echo       Not found - installing Visual Studio 2022 C++ Build Tools...
echo       This is a one-time install and may take several minutes.
where winget >nul 2>&1
if not errorlevel 1 goto install_msvc_winget
echo       Downloading official Microsoft Build Tools installer...
powershell -NoLogo -NonInteractive -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -Uri 'https://aka.ms/vs/17/release/vs_BuildTools.exe' -OutFile 'vs_BuildTools.exe' -UseBasicParsing"
if exist "vs_BuildTools.exe" (
    vs_BuildTools.exe --quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended
    del /f /q "vs_BuildTools.exe" >nul 2>&1
)
goto step_rust

:install_msvc_winget
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
goto step_rust

:msvc_ok
echo       Found Visual Studio C++ Build Tools.

:step_rust
echo [2/5] Checking Rust toolchain...
where cargo >nul 2>&1
if not errorlevel 1 goto rust_ok

echo       Rust not found - downloading and installing rustup...
powershell -NoLogo -NonInteractive -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -Uri 'https://win.rustup.rs/x86_64' -OutFile 'rustup-init.exe' -UseBasicParsing"
if not exist "rustup-init.exe" goto err_rust_dl
rustup-init.exe -y --default-toolchain stable
del /f /q "rustup-init.exe" >nul 2>&1
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 goto err_rust_inst
echo       Rust installed successfully.
goto step_tauri

:err_rust_dl
echo [ERROR] Could not download rustup-init.exe. Check your internet connection.
pause
exit /b 1

:err_rust_inst
echo [ERROR] Rust installation did not complete. Please reboot or run again.
pause
exit /b 1

:rust_ok
echo       Found Rust cargo toolchain.

:step_tauri
echo [3/5] Checking Tauri v2 CLI...
cargo tauri --version >nul 2>&1
if not errorlevel 1 goto tauri_ok

echo       Installing tauri-cli v2 - one-time setup, takes 2 to 4 minutes...
cargo install tauri-cli --version "^2" --locked
if errorlevel 1 goto err_tauri
goto step_adb

:err_tauri
echo [ERROR] Failed to install tauri-cli.
pause
exit /b 1

:tauri_ok
echo       Found Tauri CLI.

:step_adb
echo [4/5] Staging bundled Android Platform-Tools adb.exe for installer...
if exist "src-tauri\resources\platform-tools\adb.exe" goto adb_staged
if exist "platform-tools\adb.exe" goto copy_local_adb

echo       Downloading official Google Android Platform-Tools...
powershell -NoLogo -NonInteractive -NoProfile -ExecutionPolicy Bypass -Command "$url='https://dl.google.com/android/repository/platform-tools-latest-windows.zip'; Invoke-WebRequest -Uri $url -OutFile 'pt_temp.zip' -UseBasicParsing; Expand-Archive -Path 'pt_temp.zip' -DestinationPath '.' -Force; Remove-Item 'pt_temp.zip' -Force"
if not exist "platform-tools\adb.exe" goto err_adb

:copy_local_adb
if not exist "src-tauri\resources\platform-tools" mkdir "src-tauri\resources\platform-tools"
copy /Y "platform-tools\adb.exe" "src-tauri\resources\platform-tools\" >nul
copy /Y "platform-tools\AdbWinApi.dll" "src-tauri\resources\platform-tools\" >nul
copy /Y "platform-tools\AdbWinUsbApi.dll" "src-tauri\resources\platform-tools\" >nul
if not exist "src-tauri\resources\platform-tools\adb.exe" goto err_adb

:adb_staged
echo       Bundled ADB Engine staged OK.
goto step_build

:err_adb
echo [ERROR] Could not download or stage Android Platform-Tools adb.exe.
pause
exit /b 1

:step_build
echo [5/5] Compiling optimized Rust binary + NSIS Setup EXE + WiX MSI...
cargo tauri build --bundles nsis,msi
if errorlevel 1 goto err_build

if not exist "SB_Reader_v5.5_Installers" mkdir "SB_Reader_v5.5_Installers"
if exist "src-tauri\target\release\bundle\nsis\*.exe" copy /Y "src-tauri\target\release\bundle\nsis\*.exe" "SB_Reader_v5.5_Installers\" >nul
if exist "src-tauri\target\release\bundle\msi\*.msi" copy /Y "src-tauri\target\release\bundle\msi\*.msi" "SB_Reader_v5.5_Installers\" >nul

echo.
echo ============================================================
echo   SUCCESS! SB-Reader v5.5 Installers Ready:
echo     Folder       : SB_Reader_v5.5_Installers\
echo     Setup EXE    : SB-Reader_5.5.0_x64-setup.exe  (Recommended)
echo     Enterprise   : SB-Reader_5.5.0_x64_en-US.msi
echo     Standalone   : src-tauri\target\release\sb-reader.exe
echo ============================================================
echo.
start "" "%~dp0SB_Reader_v5.5_Installers"
pause
exit /b 0

:err_build
echo.
echo [ERROR] Tauri build failed. Copy or screenshot the error above.
pause
exit /b 1
