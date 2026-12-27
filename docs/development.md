# Building Wheel

You need Rust, Node and the Visual Studio C++ build tools.

```powershell
npx @tauri-apps/cli@2 build
```

The installer lands in `src-tauri/target/release/bundle/nsis`. Run the tests with `cargo test` in `src-tauri`.
Debug builds run without administrator rights and never register for startup.

| Path | What it does |
|---|---|
| `src-tauri/src/hook.rs` | Global keyboard and mouse hooks |
| `src-tauri/src/wheel.rs` | The Alt+Tab session, layout, live preview and switching |
| `src-tauri/src/apps.rs` | Finds open windows and groups them by app |
| `src-tauri/src/startup.rs` | The sign-in task |
| `ui/` | The wheel and settings pages |

## Branding

`branding/render.ps1` redraws every image from `branding/art.html`. It runs the real UI with made-up apps, so run it
again after changing `ui/`. The logo is `icon.svg`; after editing it, regenerate the icons in `src-tauri/icons` with
`npx @tauri-apps/cli@2 icon icon.svg`.

| File | Use |
|---|---|
| `logo.png` | Profile pictures and listings |
| `banner.png` (1500 x 500) | README and X header |
| `social-preview.png` (1280 x 640) | GitHub and link previews |
| `gallery-*.png` (1270 x 760) | Product Hunt and other galleries |
| `demo.gif` | README and posts |

Colours: ink `#0f1115`, disc `#1c1f26`, blue `#5b8def`, steel `#8b93a7`, white. Tagline: "Hold Alt+Tab. Point. Let go."
