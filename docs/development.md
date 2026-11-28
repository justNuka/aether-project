# Development

## Current status

The 0.0.1 foundation includes a minimal Tauri application, Cargo/pnpm workspaces, a React settings window and Windows CI. Native desktop integration and installers are not implemented yet. The Windows build must be validated by CI and an interactive smoke test.

## Windows prerequisites

- Git, Node.js 24 LTS, pnpm 10.11.0.
- Rust stable MSVC toolchain with rustfmt and Clippy.
- Visual Studio Build Tools with Desktop development with C++ and Windows SDK.
- Microsoft Edge WebView2 Runtime.

See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and [Rust installation](https://www.rust-lang.org/tools/install).

```powershell
git clone https://github.com/justNuka/aether-project.git
cd aether-project
git switch dev
npm install --global pnpm@10.11.0
rustup toolchain install stable --profile minimal --component rustfmt --component clippy
pnpm install
pnpm dev
```

Run commands on the branch containing the scaffold. The first installation generates pnpm-lock.yaml; the first Cargo resolution generates Cargo.lock. Both must be reviewed and committed as soon as the initial resolution is available. Until then CI permits bootstrap resolution and uploads the lockfiles as an artifact; afterwards it uses frozen/locked installs. Remove the bootstrap fallback after the lockfiles are committed.

## Commands from the root

| Command | Purpose |
| --- | --- |
| `pnpm dev` | Run Tauri with Vite HMR |
| `pnpm dev:web` | Browser-only preview; native status unavailable |
| `pnpm build` | Release executable (no installer) |
| `pnpm build:web` | Typecheck and build static frontend |
| `pnpm typecheck` | TypeScript strict checks |
| `pnpm lint` | ESLint |
| `pnpm test` | Vitest unit tests |
| `pnpm format` | Format web source with Prettier |
| `pnpm format:check` | Check web formatting |
| `cargo fmt --all -- --check` | Rust formatting |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Rust lint |
| `cargo test --locked --workspace` | Rust tests |

Build the frontend before running standalone Rust tests/lint if required by the Tauri context generator. The release executable is under target/release/aether-desktop.exe. No installer or signed distribution yet.

## Smoke test on Windows

Start with `pnpm dev`. Verify that the settings window opens, the native engine reports connected and version 0.0.1, the platform is windows, shell changes and telemetry are disabled. Change language and theme, close/reopen and verify local preferences persist. Test system theme changes, keyboard navigation and window resizing. Close the app and confirm no desktop or taskbar change. In browser-only preview, confirm native engine is unavailable rather than a simulated connected state.

## Conventions

English code/docs, TypeScript strict mode, Rust 2024, stable supported dependencies and small PRs. Localized interface English/French, accessible keyboard navigation and reduced-motion support. Windows CI validates compilation and automated checks; real Windows sessions are required for desktop behavior. No secrets in public PR workflows.
