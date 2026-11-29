# Development

## Current status

The 0.1.1 desktop integration experiment adds selectable modes and opt-in Explorer-hosted preview to the 0.1.0 tray and monitor diagnostics. Installers and persistent shell changes are not implemented. The Windows build must be validated by CI and an interactive smoke test.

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

Run commands on the branch containing the changes. CI uses the committed pnpm and Cargo lockfiles with frozen/locked resolution. After deliberate dependency changes, update and commit the corresponding lockfile. CI disables automatic setup-node package-manager caching because pnpm is installed in the next step.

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

Start with `pnpm dev`. Verify that the settings window opens, the native engine reports connected and version 0.1.1, the platform is windows, shell changes and telemetry are disabled. Change language and theme, close/reopen and verify local preferences persist. Test system theme changes, keyboard navigation and window resizing. Close settings and verify the process and tray remain available; left-click the tray and verify settings reopens. Launch a second instance and verify it opens existing settings instead of starting another host. Compare reported monitor resolution, work area and DPI against Windows Display Settings (DPI is diagnostic and may depend on awareness). Select Desktop (experimental), enable the preview and note the effective mode and fallback reason. With successful attachment, test Win+D twice, verify the preview remains visible on the desktop, click through to underlying icons, and confirm normal windows cover it. Test background, normal and always-on-top modes, switching and removing the preview. If desktop attachment fails, verify the independent fallback and report the reason. Restart Explorer manually only as an explicit recovery test, then refresh diagnostics and check that the preview is rebuilt or falls back. For regression reports, record requested and effective modes plus the native diagnostic snapshot after Win+D and Explorer restart. Test click-through with the small preview overlapping an application, not the interactive settings window itself. Check that tray Quit returns the dev process to the shell on the first attempt and note any remaining tray/WebView2 warnings. The expected result is not yet validated on real Windows. Disconnect/reconnect a monitor and refresh; recreate the preview after topology changes. Test mixed DPI, negative positions, Win+D, fullscreen, sleep and Explorer restart. Quit through the tray and confirm all Aether windows and processes disappear and native desktop/taskbar state is unchanged. Forced termination should also leave the native desktop unchanged. In browser-only preview, confirm native engine is unavailable rather than a simulated connected state.

## Conventions

English code/docs, TypeScript strict mode, Rust 2024, stable supported dependencies and small PRs. Localized interface English/French, accessible keyboard navigation and reduced-motion support. Windows CI validates compilation and automated checks; real Windows sessions are required for desktop behavior. No secrets in public PR workflows.

### Desktop hosting regression (Wallpaper Engine)

Test the Desktop mode first with the existing wallpaper software running, then after fully exiting that software (not just pausing its animation). Disable and re-enable the preview between tests. Record the effective mode, fallback reason, native attached/visible flags and terminal activation logs in both cases. A native visibility flag does not prove that the preview is actually composited above the wallpaper. The settings window must retain focus while waiting for at least ten seconds. Reopen the wallpaper software after testing. Never force a shell host or modify a third-party window to obtain compatibility.
