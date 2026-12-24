# Code signing policy

**Status:** signing is being set up. Releases up to and including v6.0.0 are not code-signed.
Each release that is signed says so in its release notes.

Signed releases use: Free code signing provided by [SignPath.io](https://signpath.io),
certificate by [SignPath Foundation](https://signpath.org). Windows shows
**SignPath Foundation** as the publisher.

## What gets signed

- `SB-Reader_<version>_x64_en-US.msi`, and the `sb-reader.exe` inside it
- `SB-Reader_<version>_x64-setup.exe`. Only the installer itself is signed: the program it
  installs is the same build, without its own signature.

Both are built from this repository by
[GitHub Actions](.github/workflows/build-windows.yml) on GitHub-hosted runners. Nothing built on
a personal PC is signed.

The installers also contain `adb.exe`, `AdbWinApi.dll` and `AdbWinUsbApi.dll` from Google's Android
Platform-Tools. They are included unchanged and are not signed by this project. See
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Team roles

| Role | Who |
|---|---|
| Committers and reviewers | [Shayne Bulmer (@toucan432)](https://github.com/toucan432) |
| Approvers | [Shayne Bulmer (@toucan432)](https://github.com/toucan432) |

- Changes from anyone else are reviewed by a committer before they are merged.
- An approver approves every signing request by hand, one release at a time.
- Team members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it, except for the update check below.

- **Update check:** at launch, SB-Reader asks the GitHub API for the latest release. GitHub sees your
  IP address, as it does for any web request. No phone or scan data is sent. Turn it off under
  **Settings > App Updates > Auto-check**. An update is only downloaded when you choose to install it.
  See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- **Installer:** if Microsoft Edge WebView2 is missing, the installer downloads it from Microsoft.
  Windows 11 already includes it. See [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).
- **Flashing:** only when you use the Flash tab. For an iPhone, SB-Reader looks up and downloads iOS from Apple and
  sends Apple the chip details and chip number (ECID) of the iPhone, because Apple has to allow every install.
  For a Galaxy, it asks Samsung's servers for the newest version for the phone's model and region, and downloads it.
- **Phone data:** SB-Reader talks to the phone over USB, or over your local network if you use Wireless ADB.
  Reports, logs and CSV files stay on the PC, in the folder you choose.

## Uninstalling

Open **Windows Settings > Apps > Installed apps**, find **SB-Reader** and choose **Uninstall**.

## Reporting a problem

If a signed SB-Reader file looks wrong, [open an issue](https://github.com/toucan432/SB-Reader/issues)
or write to SignPath at support@signpath.io.
