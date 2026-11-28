# ADR 0002 — Rust, Tauri and web UI

Status: Accepted for initial direction

Rust owns native integration and lifecycle; Tauri 2 bridges to React, TypeScript and Vite. Tailwind CSS and shadcn/ui are planned for settings; choose state and animation dependencies only when needed. Next.js is unnecessary for the local desktop application. Use windows-rs for native Windows APIs. The exact dependency versions and renderer strategy are deferred to scaffolding and measured prototypes.

Trade-off: WebView2 enables fast UI development but incurs memory and process overhead. Keep native logic independent of the webview, minimize surfaces, and benchmark before introducing a separate renderer.
