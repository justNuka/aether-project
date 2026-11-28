# Aether Desktop

Tauri 2 + React + TypeScript + Vite with Tailwind CSS and local shadcn-compatible primitives. The settings window supports English/French, system/light/dark preferences, native diagnostics and optional preview controls.

The tray keeps the process alive when settings is closed. Left-click opens settings; the tray menu can quit the application. A second launch requests that the existing instance reopen settings. The click-through preview supports desktop hosting (experimental, with fallback), background, normal and always-on-top modes. Desktop hosting attaches only the Aether-owned preview HWND to an existing compatible Explorer desktop host.

See the [development guide](../../docs/development.md). No persistent shell mutations, startup registration, updater or installer yet.
