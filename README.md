# Wheel

Alt+Tab, but a wheel. A Windows tray app built with Rust and Tauri.

- **Quick Alt+Tab**: jumps to the previous app without showing the wheel.
- **Hold Alt, press Tab**: shows the wheel. Tab / Shift+Tab, the mouse or 1-9 pick a slice.
- **Release Alt or click**: switches. **Esc** cancels.
- **Scroll**: chooses between several windows of the same app.

Settings open from the tray icon.

## Build

Needs Rust, Node and the Visual Studio C++ build tools.

```powershell
npx @tauri-apps/cli@2 build
```

The installer lands in `src-tauri/target/release/bundle/nsis`. Run the tests with `cargo test` in `src-tauri`.

## Notes

- Release builds run as administrator, because Windows hides key presses from normal apps while an
  administrator window is focused. A scheduled task named `Wheel` starts it at sign-in without a prompt.
- Install to Program Files (the installer's default). The app starts elevated, so its exe must not sit
  somewhere a normal program can overwrite it.
- Debug builds run without administrator rights and never register for startup.
