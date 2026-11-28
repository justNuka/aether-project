# Aether Desktop

Tauri 2 + React + TypeScript + Vite with Tailwind CSS and local shadcn-compatible primitives. The settings window supports English/French, system/light/dark preferences, native diagnostics and optional preview controls.

The tray keeps the process alive when settings is closed. Left-click opens settings; the tray menu can quit the application. A second launch requests that the existing instance reopen settings. The experimental preview is an independent, bottommost, click-through window, not a replacement Windows desktop.

See the [development guide](../../docs/development.md). No shell mutations, startup registration, updater or installer yet.
