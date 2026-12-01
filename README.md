# Aether Project

**Aether Desktop — Redefine your desktop.**

Aether Desktop is a planned lightweight, modular desktop customization application for Windows, built with Rust, Tauri and modern web technologies. Aether Project is the monorepo for the application and its shared ecosystem.

**Status:** 0.3.0 dock foundation in development / pre-alpha. Native widget feature scope is closed for 0.2.2. Compatibility and release gates remain; no public release is available.

## Vision

Build a desktop that adapts to the user: configurable widgets, a dock, desktop shortcuts, themes and a dynamic information surface. Windows Explorer remains the system shell; Aether augments it without patching system files.

- Open-source intent: transparent, auditable code and community contributions once a license is selected.
- Modular-first: pay for the features you actually enable.
- Local-first: core features work offline without accounts.
- Performance-first: measure, optimize and avoid idle work.
- Privacy-first: no telemetry by default, explicit permissions.
- Non-intrusive: reversible changes and crash-safe restoration.
- Customization-first: the user controls the experience.

## Repository

| Directory | Purpose |
| --- | --- |
| [apps/desktop](apps/desktop/) | Aether Desktop (Tauri + React) |
| [crates](crates/) | Shared native Rust components |
| [packages](packages/) | Shared TypeScript packages when needed |
| [docs](docs/) | Architecture, decisions and engineering documentation |
| [benchmarks](benchmarks/) | Reproducible performance measurements |

## Run locally

On Windows with the [prerequisites](docs/development.md) installed:

```powershell
pnpm install
pnpm dev
```

The application provides settings, local preferences, a notification-area tray, single-instance behavior, read-only monitor diagnostics and an opt-in transparent preview with independent and desktop overlay display modes. Explorer windows and persistent shell configuration are not modified.

## Start here

- [Project philosophy](docs/vision.md)
- [Architecture](docs/architecture.md)
- [Windows integration and recovery](docs/windows-integration.md)
- [Roadmap](docs/roadmap.md)
- [Changelog](CHANGELOG.md)
- [Development setup](docs/development.md)
- [Performance](docs/performance.md)
- [Security and privacy design](docs/security-privacy.md)
- [Contribution guide](CONTRIBUTING.md)
- [Agent instructions](AGENTS.md)

## License

The intended direction is open source. The maintainer has not selected a license yet; public visibility does not grant permission to redistribute or modify the code beyond applicable GitHub terms and law. A license must be selected before the first software release.

### Widget engine preview

Add widgets from Settings > Widgets, select their screen, edit position/size in the layout diagram, and Save and apply. Up to 20 local clock, CPU, RAM, GPU, temperature, network, storage or media instances with four display modes, color, opacity and date/time options. Enabled widgets restore on startup. All eight widget kinds have reported targeted acceptance on tested configurations, with provider-specific limits and remaining compatibility checks documented in the changelog; grouped rendering has verified release benchmarks. Twenty-widget targeted Windows acceptance passed; verified grouped benchmarks at 6, 10 and 20 widgets are documented in docs/performance.md. Optional custom names and edge layout presets are available in settings; broader load and compatibility tests remain open. Compatible widgets share bounded surfaces; editing and Normal mode use individual windows.

CPU/RAM use one shared native sampler with graph/ring/bar rendering and 1/2/5-second display refresh. Direct desktop editing temporarily enables interactive move/resize handles; save or cancel to restore normal click-through.

### Settings lifetime and performance

Closing settings releases its WebView and cancels unsaved editing; saved widgets and the tray continue running. Reopen from the tray. Use [the PowerShell benchmark](benchmarks/README.md) with a release build to compare settings open/closed and widget counts. Measured references and aggregate-budget exceptions are documented in [Performance](docs/performance.md). Further optimization is deferred.

GPU utilization, dedicated/shared memory use, GPU memory clock and GPU/Windows thermal-zone temperature are experimental, driver-dependent readings. CPU package temperature is not inferred from ACPI zones. See [ADR 0014](docs/adr/0014-gpu-thermal-telemetry.md).

Network and fixed-volume monitoring add local interface/drive selection, receive/transmit and read/write rates, capacity and logical-volume activity. Routing-aware automatic selection and combined compact/expanded storage views are described in [ADR 0016](docs/adr/0016-network-auto-and-combined-storage.md). See [ADR 0015](docs/adr/0015-network-storage-telemetry.md). No packet capture or physical disk health monitoring.

Local media widgets use Windows GSMTC to show selected playback metadata, artwork and timeline. Playback controls are opt-in and use an independent interactive tile; passive media shares the normal click-through renderer. See [ADR 0017](docs/adr/0017-local-media-sessions.md).

Advanced hardware sensors remain a research topic. The optional [developer-only probe](tools/hardware-probe/README.md) is not part of Aether's runtime. Standard-user CPU measurements were unusable on the tested machine; production integration is deferred ([ADR 0019](docs/adr/0019-advanced-hardware-provider.md)). No driver or .NET runtime is required for Aether itself.

### Custom dock foundation

Enable the independent dock in Settings > Custom dock, select a display and save. The first slice supports fixed Explorer and Windows Settings shortcuts, ordering and opacity; the native taskbar stays intact. Configuration is stored separately in `dock.json`. Windows runtime and performance acceptance remain pending; see ADR 0020 and the dock test plan.
