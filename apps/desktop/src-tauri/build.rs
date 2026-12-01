fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "get_foundation_status",
            "get_desktop_diagnostics",
            "set_preview_surface",
            "get_widgets",
            "get_io_sources",
            "get_media_sources",
            "control_media",
            "save_widgets",
            "edit_widgets",
            "drag_widget",
            "get_dock",
            "save_dock",
            "launch_dock_item",
        ]));
    tauri_build::try_build(attributes).expect("failed to run Tauri build script");
}
