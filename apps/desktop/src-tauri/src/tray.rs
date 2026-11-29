use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

pub const SETTINGS_LABEL: &str = "settings";

pub fn show_settings(app: &AppHandle) {
    if crate::desktop::is_shutting_down() {
        return;
    }
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL)
        && let Err(error) = window
            .show()
            .and_then(|()| window.unminimize())
            .and_then(|()| window.set_focus())
    {
        eprintln!("could not show settings: {error}");
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Settings / Paramètres", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit / Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &quit])?;
    // generate_context embeds the application icon; a fallback ensures the
    // background process always has a visible tray entry.
    let icon = app.default_window_icon().cloned().unwrap_or_else(|| {
        tauri::image::Image::new_owned([183, 164, 255, 255].repeat(16 * 16), 16, 16)
    });
    TrayIconBuilder::with_id("aether-tray")
        .icon(icon)
        .tooltip("Aether Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => show_settings(app),
            "quit" => crate::desktop::request_shutdown(app.clone()),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
