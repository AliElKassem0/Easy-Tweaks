fn main() {
    // On Windows, embed app.manifest into the exe: it makes the app always start as
    // administrator (UAC prompt). On macOS/Linux this setting is simply ignored.
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to run tauri build script");
}
