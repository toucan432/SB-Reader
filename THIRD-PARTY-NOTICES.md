# Third-party notices

## Android Platform-Tools (adb)

The Windows installers include `adb.exe`, `AdbWinApi.dll` and `AdbWinUsbApi.dll` from
Google's Android SDK Platform-Tools, used only to talk to connected Android devices.
They are licensed under the Apache License 2.0:
https://www.apache.org/licenses/LICENSE-2.0

## idevice

iPhones are read with the open source Rust library `idevice` by Jackson Coxson, under
the MIT licence: https://github.com/jkcoxson/idevice

No Apple software is included. Reading an iPhone needs Apple's own USB service, which
comes with Apple Devices or iTunes and is installed separately.

## Data and network use

SB-Reader runs locally. Reports, logs and CSV files stay in the folder you choose.
The only network request is the optional update check, which asks GitHub for the
latest SB-Reader release. No device data is sent.
