use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::RwLock;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{apps, hook, startup};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub startup: bool,
    /// Wheel diameter with up to 8 apps, in logical pixels.
    pub size: u32,
    /// Milliseconds Alt must be held before the wheel shows.
    pub delay: u32,
    /// App names.
    pub hidden: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: true, startup: true, size: 440, delay: 150, hidden: BTreeSet::new() }
    }
}

impl Settings {
    fn clamped(mut self) -> Self {
        self.size = self.size.clamp(320, 640);
        self.delay = self.delay.min(600);
        self
    }
}

static SETTINGS: RwLock<Option<Settings>> = RwLock::new(None);

pub fn get() -> Settings {
    SETTINGS.read().unwrap().clone().unwrap_or_default()
}

fn set(settings: Settings) {
    hook::ENABLED.store(settings.enabled, Ordering::Relaxed);
    *SETTINGS.write().unwrap() = Some(settings);
}

fn file(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("settings.json"))
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let settings: Settings = std::fs::read(file(app)?)
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok())
        .unwrap_or_default();
    // Re-registering on every launch creates the task on first run and repairs a stale path.
    if settings.startup
        && let Err(error) = startup::set(true)
    {
        eprintln!("could not register startup: {error}");
    }
    set(settings.clamped());
    Ok(())
}

#[derive(Serialize)]
pub struct Loaded {
    settings: Settings,
    accent: String,
    apps: Vec<apps::App>,
}

#[tauri::command]
pub fn load_settings() -> Loaded {
    Loaded { settings: get(), accent: apps::accent(), apps: apps::list() }
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let settings = settings.clamped();
    if settings.startup != get().startup {
        startup::set(settings.startup)?;
    }
    let path = file(&app).map_err(|e| e.to_string())?;
    let json = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&path, json))
        .map_err(|e| format!("Could not save settings: {e}"))?;
    set(settings);
    Ok(())
}
