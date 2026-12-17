SB-READER v5.5 (RUST + TAURI v2) BUILD KIT
==========================================

1-Click Auto-Installing Build Kit (Windows 10 / 11 + Linux).
Zero Python, zero PyInstaller, zero Node.js required.

WINDOWS 10 / 11 (1-CLICK):
1. Extract this zip anywhere.
2. Double-click Build_SB_Reader_v5_Windows.bat
   It automatically checks and installs:
   - Visual Studio 2022 C++ Build Tools (if missing)
   - Rust toolchain via rustup (if missing)
   - Tauri v2 CLI (if missing)
   - Android Platform-Tools adb.exe (if missing)
   Then compiles SB-Reader v5.5 and builds the MSI installer.
3. Output:
   - MSI Installer : src-tauri\target\release\bundle\msi\SB-Reader_5.5.0_x64_en-US.msi
   - Standalone EXE: src-tauri\target\release\sb-reader.exe

LINUX (UBUNTU / DEBIAN):
Run: ./build_linux.sh
It automatically installs apt deps, Rust, and Tauri CLI, then builds .deb and AppImage packages.
