# SB-Reader

Fast ADB battery and device diagnostics for Samsung and Google Pixel phones (Rust + Tauri v2, Windows).

## Download

Get the latest installer from [Releases](../../releases/latest):

- `SB-Reader_<version>_x64-setup.exe` (recommended)
- `SB-Reader_<version>_x64_en-US.msi` (enterprise / silent installs)

## How builds work

Every push to `main` builds the app on GitHub Actions (`.github/workflows/build-windows.yml`):

1. Installs Rust and the Tauri v2 CLI.
2. Downloads the official Android Platform-Tools and bundles `adb.exe`.
3. Builds the NSIS Setup EXE and the WiX MSI.
4. Publishes a Release tagged `v<version>` if that version has not been released yet.

To release a new version, raise `version` in both `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then push to `main`.
Builds of a version that was already released can still be downloaded from the run's **Artifacts** on the Actions tab.

In-app updates: in SB-Reader, open **Settings > App Updates** and enter `toucan432/SB-Reader`.

## Building by hand

Windows: run `Build_SB_Reader_v5_Windows.bat`. Linux: run `./build_linux.sh`.
