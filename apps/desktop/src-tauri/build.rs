fn main() {
    // Aegis always runs with administrator rights on Windows: the deep clean needs them.
    #[cfg(windows)]
    {
        let windows =
            tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
            .expect("failed to run the Tauri build script");
    }
    #[cfg(not(windows))]
    tauri_build::build();
}
