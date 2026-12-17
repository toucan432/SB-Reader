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

In-app updates check this repo by default (**Settings > App Updates**).

## Building locally

Windows (needs Rust and the MSVC C++ build tools; the script tells you how to install anything missing):

```powershell
.\build.ps1                # Setup EXE + MSI into .\dist
.\build.ps1 -Bundles msi   # MSI only
.\build.ps1 -RefreshAdb    # re-download the latest adb first
```

It checks that both version numbers match, stages `adb`, runs the tests, does a fully optimized
release build (fat LTO, one codegen unit, stripped), and prints each installer's size and SHA-256.

For a quick dev run with hot reload: `cd src-tauri; cargo tauri dev`.

Linux: run `./build_linux.sh`.
