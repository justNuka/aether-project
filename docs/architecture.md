# Architecture

Status: widget engine prototype. The host exposes read-only diagnostics, opt-in preview commands and validated local widget layout commands to settings.

## Boundaries

```mermaid
flowchart TD
  UI[React settings and surfaces] -->|Typed Tauri commands| Host[Tauri application host]
  Host --> Core[Rust core and module lifecycle]
  Core --> Platform[Windows adapter]
  Core --> Config[Versioned local configuration]
  Platform --> OS[Win32 / COM / WinRT]
  Core -->|Events and snapshots| Host
  Host -->|Scoped events| UI
```

- Desktop host: process lifecycle, tray, settings, window creation and IPC. Keep commands thin.
- Core: domain state, module lifecycle, configuration and interfaces independent of Windows/Tauri where practical.
- Windows adapter: native resources, monitor/window enumeration, events and later shell integration; isolate unsafe code.
- Frontend: React views, accessible interactions, theme tokens and localized strings. No direct system mutation.
- Rendering: WebView2 for settings, experimental preview and a bounded initial catalog of clock, CPU, RAM, GPU, temperature, network, storage and media widgets. Normal runtime groups compatible widgets by effective monitor and display mode within a bounded rectangle; Normal mode and temporary edit windows stay independent. The configured limit is 20 (ADR 0012); measure scaling before expanding further or selecting native rendering. See ADR 0010.

## Initial physical layout

```text
apps/desktop/       Tauri host + React frontend
crates/             Rust shared code as it becomes necessary
packages/           Shared TypeScript packages when a second consumer exists
docs/               Architecture and ADRs
benchmarks/         Benchmark protocol and results
.github/            Contribution and later CI configuration
```

The root Cargo and pnpm workspaces are scaffolded. aether-core exposes a read-only foundation status; aether-windows provides Win32 monitor enumeration and the independent preview HWND adapter. Keep desktop-specific orchestration in apps/desktop/src-tauri. Do not add a separate renderer, dock, widget, theme or plugin crate until a real feature warrants it. Future products belong in apps/ only when work starts.

## Lifecycle

Start in a safe state with native shell unchanged. Acquire a per-user single-instance guard before shell changes. Load and validate versioned configuration. Restore unfinished transactions before enabling modules. Enable modules explicitly, in dependency order; stop in reverse order and cancel workers. Closing settings cancels desktop editing and destroys the settings WebView while retaining the tray process and native module state. The tray and single-instance plugin recreate settings from the same configuration and label when needed. Implicit last-window exits are prevented; the tray Quit action explicitly exits after cleanup. See ADR 0009. The optional preview is created only on request and destroyed on disable, without an IPC capability or JavaScript. All preview modes use independent windows. Desktop mode shares the bottommost renderer with Background and adds best-effort desktop-return recovery. Requested/effective modes and native diagnostics are exposed to settings. The widget engine reuses the adaptive Z-order controller; a dedicated bounded worker checks its running instances, awakened by native foreground events with timeout fallback when Desktop surfaces are active. See ADR 0011. The settings-only get_widgets/save_widgets commands load, validate and persist the versioned layout, then reconcile widget windows. Passive widget renderers have no Tauri capability. Opt-in interactive media uses an isolated single-member surface and a self-targeted, revision-checked playback command; see ADR 0017. Temporary edit-only windows have a narrowly scoped, self-targeted native move/resize command. An explicitly enabled benchmark-only worker publishes aggregate native state to a local file for scenario validation; ordinary operation has no diagnostic writer. The widget watcher owns one shared demand-driven system metrics sampler and batches due member IDs and numeric samples per surface. GPU and thermal telemetry runs in a separate single bounded process-wide collector when requested; the watcher reads fresh cached numeric data without waiting for provider calls (ADR 0014). Network/storage demand starts a separate shared bounded I/O worker; explicit settings-only device enumeration and native source resolution keep interface identifiers out of renderer samples (ADR 0015). A demand-driven MTA media worker owns GSMTC sessions and transient artwork, with local-only snapshots and bounded commands (ADR 0017). See ADR 0008.

Feature modules should define initialization, start, stop, health, and cleanup semantics. Errors are typed and scoped; one module failing should not take down unrelated features. Disabling a module releases native handles, windows, hooks and timers.

## Data and event flow

Use versioned DTOs and validated IPC requests. Emit snapshots on subscription then bounded incremental updates; coalesce noisy native events. No frontend polling of system state unless an API has no event mechanism and the interval is justified. Keep sensitive data out of generic event broadcasts.

The initial presentation-only theme/language settings are stored in WebView localStorage. Widget layout is stored in widgets.json in the Tauri app data directory. Optional settings-only names do not enter render plans; edge presets transform the settings draft before explicit save (ADR 0013). Other native module preferences and recovery state must also use an app-specific per-user data/config directory resolved through the platform. Use atomic writes, schema migration and backups; keep recovery metadata separate from ordinary preferences. JSON initially; SQLite only for a demonstrated need. Do not store secrets in plaintext configuration.

## Platform and compatibility

Windows 11 is the initial development target. Windows 10 support, specific minimum builds, ARM64 and additional operating systems require separate decisions and tests. Prefer documented Windows APIs with capability detection. Handle Explorer recreation, monitor hotplug, per-monitor DPI, sleep/resume and fullscreen. In the current prototype, monitor snapshots are explicitly refreshed; automatic topology events and preview repositioning are deferred. No elevated privileges by default.

## Open decisions

Exact dependency versions, minimum Windows build, renderer choice, extension sandbox, license, update channel and final product identity assets are pending. See ADRs.
