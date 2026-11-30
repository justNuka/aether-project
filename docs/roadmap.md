# Roadmap

Proposed milestone sequence; not release promises or delivery dates. Each milestone must be testable and leave Windows in a safe state.

| Milestone | Scope | Exit criteria |
| --- | --- | --- |
| 0.0.1 Foundation | Documentation, license decision, minimal Cargo/pnpm/Tauri workspace, React settings shell, CI | Windows dev run and build; lint/tests; documented setup |
| 0.1.0 Desktop engine | Tray lifecycle, monitor enumeration, transparent experimental surface, configuration | Mixed DPI, hotplug, exit and crash tests; native shell unchanged |
| 0.2.0 Widgets | Clock catalog, persistent per-monitor layout and visual editor first; direct editing and CPU/RAM/media follow | Enable/disable cleanup; benchmark first widget and multiple widgets |
| 0.2.1 Performance | Release/recreate settings WebView, process-tree benchmarks, grouped rendering, foreground events, verified diagnostics and bounded 20-widget capacity | Tray lifecycle, settings persistence, verified six-widget baseline and scaling/functional acceptance |
| 0.2.2 Widget expansion | GPU/thermal telemetry, network, storage, media; optional advanced sensor feasibility review (ADR 0019) | Capability detection, permission/privacy checks, measured native overhead; advanced provider not a release blocker |
| 0.3.0 Dock | Launchers, open windows, activation, optional reserved area | No native taskbar replacement until recovery verified |
| 0.4.0 Desktop icons | Import shortcuts, custom layout and virtual folders | No file moves/deletions by default; explicit and reversible native visibility changes |
| 0.5.0 Dynamic surface | Music, volume, then permissioned notifications | Keyboard accessibility, fullscreen behavior, privacy tests |
| 0.6.0 Themes/profiles | Local theme schema, per-monitor layouts, import/export | Validation, migration and untrusted content handling |
| 0.7.0 Extensions | Data-only widget/theme format, SDK design | Reviewed threat model and explicit capabilities before any executable extension |
| 1.0.0 Stable | Installation, upgrade, recovery, accessibility, benchmarks | Defined support matrix, signed release strategy, uninstall/recovery verified |

## Next concrete steps

1. Select an open-source license and verify the product name before distribution.
2. Validate the initial workspace and commit resolved lockfiles; complete Windows CI.
3. Validate the clock widget lifecycle, layout persistence, multi-monitor placement and the independent overlay on Windows; automate display change events after the initial manual tests.
4. Measure the complete process tree with settings shown/hidden and preview enabled/disabled before adding widgets.

Revisit milestones after technical spikes; create issues for independently testable work.
