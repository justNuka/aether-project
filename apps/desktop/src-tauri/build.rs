fn main() {
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["get_foundation_status"]));
    tauri_build::try_build(attributes).expect("failed to run Tauri build script");
}
