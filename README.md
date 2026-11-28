# Aether Project

**Aether Desktop** — a lightweight, customizable desktop experience for Windows.

Aether is an early-stage project built around Rust, Tauri and web technologies. Its goal is to provide a modular, local-first, privacy-conscious and reversible alternative to selected parts of the Windows desktop experience.

The repository will host the desktop application and shared components. No functional release is available yet.

## Principles

- Open development and auditable code; an open-source license will be selected before the first software release.
- Modular by design: disabled features should not consume resources unnecessarily.
- Local-first: core features work without an account or cloud connection.
- Performance-first: measure the complete process tree and avoid unnecessary polling.
- Privacy-first: no telemetry by default; explicit access to sensitive data.
- Non-intrusive: no system file patches; changes must be reversible.
- Customizable: users choose the components they want.

## Initial repository layout

`apps/desktop` hosts the Tauri application, `crates` hosts shared Rust code, `packages` hosts shared web code when needed, and `docs` records design decisions and development guidance.

## License

License selection is pending. Public visibility alone does not grant open-source redistribution rights.
