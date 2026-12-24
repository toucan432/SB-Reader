# Third-party notices

## Android Platform-Tools (adb)

The Windows installers include `adb.exe`, `AdbWinApi.dll` and `AdbWinUsbApi.dll` from
Google's Android SDK Platform-Tools, used only to talk to connected Android devices.
They are licensed under the Apache License 2.0:
https://www.apache.org/licenses/LICENSE-2.0

## idevice

iPhones are read and restored with the open source Rust library `idevice` by Jackson Coxson, under
the MIT licence: https://github.com/jkcoxson/idevice

iPhones in recovery mode are reached with the open source Rust library `nusb` by Kevin
Mehall, under the Apache License 2.0 or the MIT licence: https://github.com/kevinmehall/nusb

No Apple software is included. Reading an iPhone needs Apple's own USB service, which
comes with Apple Devices or iTunes and is installed separately.

## Data and network use

SB-Reader runs locally. Reports, logs and CSV files stay in the folder you choose.
The optional update check asks GitHub for the latest SB-Reader release and sends no device
data.

Only when you flash an iPhone, SB-Reader contacts Apple: it looks up and downloads the
newest iOS from Apple's servers, and sends Apple the chip details and chip number (ECID)
of the iPhone, because Apple has to allow every restore. When you flash a Galaxy, it asks Samsung's
servers for the newest version for the phone's model and region, and downloads it.

## samloader-rs

Samsung firmware is downloaded and installed with the open source Rust libraries `samloader-fus`,
`samloader-odin` and `samloader-pit` by John Wu, under the Apache License 2.0:
https://github.com/topjohnwu/samloader-rs

The flashing part is based on Heimdall, under the MIT licence: https://git.sr.ht/~grimler/Heimdall
