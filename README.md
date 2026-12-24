<p align="center">
  <img src="docs/logo.png" width="96" alt="SB-Reader logo">
</p>

<h1 align="center">SB-Reader</h1>

<p align="center">
  Battery and power diagnostics, and flashing, for the repair bench. Samsung Galaxy and Google Pixel over USB or Wireless ADB, and iPhones with a Lightning port over USB.
</p>

<p align="center">
  <a href="https://toucan432.github.io/SB-Reader/"><b>Website</b></a> &middot; <a href="../../releases/latest"><b>Download</b></a>
</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/toucan432/SB-Reader?label=download&color=4f46e5" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4" alt="Windows 10 and 11">
  <img src="https://img.shields.io/github/actions/workflow/status/toucan432/SB-Reader/build-windows.yml?branch=main&label=build" alt="Build status">
</p>

<p align="center">
  <img src="docs/screenshots/overview.png" width="860" alt="Overview tab with battery health, charge level, storage and phone details">
</p>

A Windows 10 and 11 tool for phone repair technicians. Plug in an iPhone, or an Android phone with USB debugging on, and
SB-Reader reads the OEM state of health, cycle count, capacity and first-use date, then starts live
charging telemetry for checking ports, cables and adapters. Reading a phone changes nothing on it, and the
results stay on the PC. The **Flash** tab can also install the newest iOS or Samsung software.

## What it reads

| | |
|---|---|
| **Battery** | State of health (SOH), charge cycles, current and design capacity, first-use date, charging status |
| **Live** | Power (W), current (mA), voltage and temperature every 1, 2 or 5 seconds, with peaks and averages |
| **Performance** | Phone CPU load and memory use, plus an estimate of time to full or time left |
| **Phone** | Model and model code, firmware, Android version, security patch, RAM and storage |
| **Settings** | Font size (90 to 130%), font style, dark or light mode, 12 accent colors, 10 backgrounds, auto-scan on connect |

Every scan is saved as a text report per device, and one CSV per project collects a whole batch in a single sheet.

**Save PDF** (Overview and Log tabs) makes a one-page battery report to print or hand to a customer. Add your
shop name in **Settings > General** to show it at the top. The PDF leaves out the serial number.

## Flashing

Plug the phone in, open the **Flash** tab and click **Start Flash**. SB-Reader downloads the newest version from
Apple or Samsung, checks it and installs it.

- **iPhone (Lightning port):** keep the data, or erase everything. Up to four iPhones can be erased and flashed at once.
- **Samsung Galaxy:** keeps the data, one phone at a time.

Flashing is new in version 6 and has been tested on two phones so far, an iPhone 8 and a Galaxy S21 FE. Make a
backup first: if a flash goes wrong halfway, erasing the phone can be the only repair. It does not remove
Activation Lock, a Google account lock or a passcode.

The **iPhone Backup** tab is still experimental and has not completed a backup on a test phone yet, so do not rely on it.

## Screenshots

<table>
  <tr>
    <td colspan="2"><img src="docs/screenshots/flash.png" alt="Flash tab with a Galaxy S21 FE and an iPhone 8 ready to flash"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>Flash: the newest software for an iPhone or a Galaxy</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/live.png" alt="Live tab with power, current, temperature and voltage graphs"></td>
    <td><img src="docs/screenshots/performance.png" alt="Performance tab with CPU load and memory graphs"></td>
  </tr>
  <tr>
    <td align="center"><sub>Live: power, current, temperature and voltage</sub></td>
    <td align="center"><sub>Performance: CPU, memory and charge estimate</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/report.png" alt="Diagnostic report saved after a scan"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>The report saved after each scan</sub></td>
  </tr>
</table>

## Install

1. Download **`SB-Reader_<version>_x64-setup.exe`** from the [latest release](../../releases/latest).
   It installs for your Windows account only, so installing and updating need no administrator approval.
   To install for every user of a PC, use the `.msi` instead (silent: `msiexec /i SB-Reader_<version>_x64_en-US.msi /qn`).
2. Run it. ADB comes bundled. The installer isn't code-signed yet, so SmartScreen may warn about an
   unknown publisher: click **More info > Run anyway**. Each release lists SHA-256 checksums to check
   the file with `Get-FileHash`.
3. On an Android phone, tap **Build number** 7 times (Samsung: **About phone > Software information**), turn on
   **Developer options > USB debugging**, plug it in and tap **Allow**.
   For an iPhone, see [iPhone](#iphone).

SB-Reader checks this repository for new versions and can update itself (**Settings > App Updates**).

### Wireless

On Android 11 and later you can skip the cable. Open the **Wireless ADB** tab and scan the QR code from
**Developer options > Wireless debugging > Pair device with QR code**, or type the pairing code and port.

### iPhone

1. Once per PC, install Apple's free **Apple Devices** app from the Microsoft Store, or iTunes, and open it once.
   SB-Reader needs the USB service that comes with it.
2. Plug in the iPhone, unlock it, tap **Trust** and enter its passcode on the phone.

## Supported phones

iPhones with a Lightning port (iPhone 5s to iPhone 14) show battery health, charge cycles, capacity, storage and
live readings. Checked on an iPhone 8 (iOS 16) and an iPhone 11 (iOS 27), where the health figure matches
**Settings > Battery**. iPhones do not share a first-use date, RAM or security patch, and some do not share
temperature. iPhones with USB-C (iPhone 15 and later) are not supported yet.

Samsung Galaxy phones and Google Pixel phones get full battery health and cycle data. Newer Galaxy phones
store two health figures that can differ by a few percent. Samsung does not say which one is right, so
SB-Reader shows the lower one.
Other Android phones connect and show live readings, but the battery health fields depend on what the
manufacturer exposes.

## Building from source

You need Rust and the Visual Studio C++ build tools. The script tells you how to install anything missing.

```powershell
.\build.ps1                # Setup EXE + MSI into .\dist
.\build.ps1 -Bundles msi   # MSI only
.\build.ps1 -RefreshAdb    # download the latest adb first
```

It checks that the version numbers match, bundles `adb`, runs the tests, makes an optimized release
build and prints each installer's size and SHA-256. For a dev run with hot reload:
`cd src-tauri; cargo tauri dev`.

### Releases

Every push to `main` is built on GitHub Actions. When the version in `src-tauri/tauri.conf.json` and
`src-tauri/Cargo.toml` hasn't been released yet, the build is published as release `v<version>` with
both installers attached.

## Code signing policy

Releases up to v6.0.0 are not code-signed. Signing through the SignPath Foundation is being set up.
The [code signing policy](CODE_SIGNING_POLICY.md) covers what gets signed, who approves it, and privacy.

## License

[MIT](LICENSE). iPhones are read with the open source `idevice` library (MIT), and Samsung phones are flashed with `samloader-rs` (Apache 2.0). Windows installers include Google's Android Platform-Tools (`adb`),
which is under the Apache License 2.0. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
