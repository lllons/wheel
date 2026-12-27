fn main() {
    let mut windows = tauri_build::WindowsAttributes::new();
    // Only an elevated process sees the keyboard while an administrator window is focused.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        windows = windows.app_manifest(include_str!("admin.manifest"));
    }
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri build failed");
}
