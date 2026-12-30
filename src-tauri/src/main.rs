#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod hook;
mod settings;
mod startup;
mod wheel;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

fn open_settings(app: &AppHandle) {
    let app = app.clone();
    // Building a webview inside an event handler deadlocks on Windows.
    std::thread::spawn(move || {
        if let Some(window) = app.get_webview_window("settings") {
            let _ = window.unminimize();
            let _ = window.set_focus();
            return;
        }
        let url = WebviewUrl::App("settings.html".into());
        let window = WebviewWindowBuilder::new(&app, "settings", url)
            .title("Wheel settings")
            .inner_size(480.0, 640.0)
            .min_inner_size(400.0, 400.0)
            .center()
            .build();
        if let Err(error) = window {
            eprintln!("could not open settings: {error}");
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_settings(app)))
        .invoke_handler(tauri::generate_handler![
            settings::load_settings,
            settings::save_settings,
            wheel::hide_wheel
        ])
        .setup(|app| {
            settings::init(app.handle())?;
            // The installer runs this so Wheel starts at sign-in even if it is never opened by hand.
            if std::env::args().any(|arg| arg == "--register-startup") {
                std::process::exit(0);
            }

            let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("bundled icon").clone())
                .tooltip("Wheel")
                .menu(&Menu::with_items(app, &[&settings, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "settings" => open_settings(app),
                    _ => app.exit(0),
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        open_settings(tray.app_handle());
                    }
                })
                .build(app)?;

            hook::start(wheel::start(app.handle())?);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("could not start Wheel");
}
