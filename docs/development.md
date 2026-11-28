# Development

## Current status

This is the documentation and repository-layout milestone. There is no runnable application, Cargo manifest, pnpm workspace or lockfile yet. Do not run build commands until the corresponding scaffold is merged.

## Intended setup (Windows)

- Git and a code editor.
- Rust stable with the MSVC toolchain, rustfmt and Clippy.
- Visual Studio Build Tools with Desktop development with C++ and a Windows SDK.
- Microsoft Edge WebView2 Runtime (Tauri prerequisite on Windows).
- Supported Node.js LTS and pnpm, with exact versions selected and recorded during scaffolding.

Use the official [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and [Rust installation](https://www.rust-lang.org/tools/install) instructions.

Verify installed tooling in PowerShell:
```powershell
git --version
rustc --version
cargo --version
rustup show
node --version
pnpm --version
```

## Planned commands

After workspace initialization, the root scripts should expose development, type checking, lint, format, test and build commands. Rust checks should include `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` where supported. Frontend checks should run via pnpm scripts. Document exact commands when implemented.

Use Windows CI for compilation and automated checks of native code; use real Windows sessions for Explorer, DPI, tray, overlay and shell behavior. Headless CI does not validate desktop experience. Track Cargo.lock and pnpm-lock.yaml for the application. Prefer reproducible installs, least-privilege CI and no secrets for public PR workflows.

## Conventions

English code/docs, TypeScript strict mode, Rust edition selected at scaffold, typed errors, stable dependencies and small PRs. Design localization for English/French from the start; do not hardcode UI strings. Prefer accessible keyboard navigation, reduced-motion support and system theme awareness.
