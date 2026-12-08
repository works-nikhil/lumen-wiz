# Lumen WiZ

Fast, lightweight desktop app for Philips WiZ bulbs. It finds bulbs on your local network and controls them directly. There is no account, no cloud, and no hub.

[![Visits](https://hits.dwyl.com/works-nikhil/lumen-wiz.svg)](https://github.com/works-nikhil/lumen-wiz)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org)
[![Slint](https://img.shields.io/badge/UI-Slint-5B4B8A.svg)](https://slint.dev)

Lumen WiZ is not affiliated with WiZ or Signify.

![Lumen WiZ demo](assets/demo.gif)

## Features

- Search the local network for bulbs, or add one by IP address
- Turn a bulb on or off and set its brightness
- Apply the built-in WiZ scenes
- Save favorite scenes and custom colors, and reorder favorites
- Read the module name, address, MAC, firmware, home, and room
- Dark and light themes
- Stay in the menu bar after the window is closed
- Native Rust app with a small Slint interface

## Screenshots

![Lumen WiZ main window](assets/screenshot-main.png)

![Creating a custom color](assets/screenshot-custom-color.png)

## Download

Builds are available for Apple Silicon Macs (M1 or later) and Windows 10/11 (x64).

**[Download the latest release](https://github.com/works-nikhil/lumen-wiz/releases/latest)**

**Mac:** Open the disk image, drag **Lumen WiZ** to Applications, then open it. The first time, macOS may say the app is from an unidentified developer. Control-click the app, choose **Open**, then **Open** again. Allow local network access when macOS asks, so the app can find bulbs.

**Windows:** Download `LumenWiZ-0.1.0-windows.zip`, unzip it, and run **LumenWiZ.exe**. The app is not code-signed, so Windows SmartScreen may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Allow access on your private network if Windows Firewall asks, so the app can find bulbs.

An Intel Mac build is not published yet. Intel Macs can build from source.

## Building

Install [Rust](https://rustup.rs) (stable). The computer and the bulbs need to be on the same local network.

```bash
cargo run --release
```

The first release build takes a few minutes. The binary is then at:

- macOS and Linux: `target/release/lumen`
- Windows: `target\release\lumen.exe`

On Linux, install the system packages the window toolkit needs:

```bash
sudo apt-get install pkg-config libssl-dev libxcb1-dev libxkbcommon-dev libfontconfig1-dev
```

## Troubleshooting

- **No bulbs found.** Confirm the computer and the bulbs are on the same network, allow local network permission, then choose **Search network**. You can also add a bulb by its IP address.
- **The bulb did not respond.** It may be powered off, out of range, or on another network.
- **The window is gone but the app is still running.** Closing the window leaves Lumen WiZ in the menu bar. Use that icon to show the window again, or choose **Quit** to exit.
- **Check for updates finds nothing.** Updates come from GitHub Releases. If no release has been published yet, the app reports that.

## Data

Names, favorites, custom colors, and theme are stored on this computer:

- macOS: `~/Library/Application Support/lumen/config.json`
- Linux: `~/.local/share/lumen/config.json`
- Windows: `%APPDATA%\lumen\config.json`

**Delete profile** in Settings removes that file and searches again.

## Roadmap

- Intel Mac build

## Stack

Rust, [Slint](https://slint.dev), and the local WiZ UDP protocol on port 38899. Bulb commands never leave the network.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

## Author

[Nikhil Bhojwani](https://github.com/works-nikhil)
