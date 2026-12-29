![Wheel: hold Alt+Tab, point, let go. A radial app switcher for Windows.](branding/banner.png)

Wheel replaces the Alt+Tab row with a ring of your open apps. Every app has a direction, so you can flick the
mouse towards it or keep tapping Tab.

<p align="center"><img src="branding/demo.gif" width="480" alt="Tab moving the selection around the wheel"></p>

## Install

1. Download `Wheel_x64-setup.exe` from the [latest release](https://github.com/lllons/wheel/releases/latest).
2. Run it and accept the administrator prompt. If Windows says it protected your PC, choose **More info**, then **Run anyway**.
3. Open **Wheel** from the Start menu once if it isn't in the tray yet. After that it starts with Windows.

Made for 64-bit Windows 11. [Install help](docs/install.md) covers the warning, updating and uninstalling.

## Use

| Do this | To |
|---|---|
| Tap Alt+Tab | Jump to the previous app without showing the wheel |
| Hold Alt, press Tab | Show the wheel |
| Tab / Shift+Tab, mouse, or 1-9 | Pick an app |
| Scroll, or rest the mouse on an app for a second | Choose between windows of the same app |
| Release Alt, or click | Switch |
| Esc | Cancel |

Click the tray icon for size, hold delay, hidden apps and startup. The [guide](docs/guide.md) explains each setting
and what to do when something looks wrong.

## Good to know

- Colours follow your Windows theme and accent colour.
- Past 8 apps the wheel grows instead of squeezing the slices, until it fills the screen.
- It runs as administrator so Alt+Tab still works over administrator windows. [Why, and what that means](docs/install.md#why-it-needs-administrator-rights).
- Wheel has no accounts or analytics, and its own code makes no network requests.

## Build it yourself

See [docs/development.md](docs/development.md).

## Licence

[Apache 2.0](LICENSE)
