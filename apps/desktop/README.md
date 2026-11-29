# Aether Desktop

Tauri 2 + React + TypeScript + Vite with Tailwind CSS and local shadcn-compatible primitives. The settings window supports English/French, system/light/dark preferences, native diagnostics and optional preview controls.

The tray keeps the process alive when settings is closed. Left-click opens settings; the tray menu can quit the application. A second launch requests that the existing instance reopen settings. The click-through preview supports desktop overlay, background, normal and always-on-top modes. Desktop uses an independent bottommost overlay with desktop-return recovery; no Explorer attachment.

See the [development guide](../../docs/development.md). No persistent shell mutations, startup registration, updater or installer yet.

The widget engine uses a separate local widget.html entry point, a settings-only configuration capability and a Rust-managed widgets.json file. Clock instances are non-interactive overlays; placement editing occurs in settings. No external scripts or widget IPC permissions are granted.

Settings are recreated from the same window config on demand. Closing settings destroys its WebView after cancelling desktop editing; tray Quit explicitly exits. The previous hidden-WebView lifetime is retained only in the earlier version for benchmark comparison.
