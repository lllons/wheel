# Installing Wheel

You need 64-bit Windows 11. Windows 10 may work but has not been tested.

## Install

1. Download `Wheel_x64-setup.exe` from the [latest release](https://github.com/lllons/wheel/releases/latest).
2. Run it and accept the administrator prompt.
3. Follow the installer. It installs to `C:\Program Files\Wheel`.
4. Open **Wheel** from the Start menu if its icon isn't in the tray. From your next sign-in it starts by itself.

Hold Alt and press Tab to try it. The tray icon may be behind the **^** arrow; drag it out to keep it visible.

## "Windows protected your PC"

The installer isn't code signed, so Windows doesn't recognise the publisher. To check your download first, compare
its hash with the one in the release notes:

```powershell
Get-FileHash "$HOME\Downloads\Wheel_x64-setup.exe"
```

If they match, choose **More info**, then **Run anyway**.

## Why it needs administrator rights

Windows hides key presses from normal apps while an administrator window, such as Task Manager, is focused. Without
these rights the wheel would stop working there. A scheduled task named `Wheel` starts it when you sign in, so you
aren't asked each time.

Keep it in Program Files. Programs that start as administrator shouldn't sit where other apps can overwrite them.

## Update

Quit Wheel from the tray icon's right-click menu, then run the newer installer. Your settings are kept.

## Uninstall

Quit Wheel, then remove it in **Settings > Apps > Installed apps**. This also removes the startup task. Your
settings stay in `%APPDATA%\com.lllons.wheel`; delete that folder if you don't want them.
