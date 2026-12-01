# Dock foundation acceptance

Status: implementation review only; Windows runtime, local build and performance measurements pending.

## Manual checks (Windows, standard user)

- [ ] Fresh configuration: no dock window or worker while disabled.
- [ ] Enable and save: one independent dock at bottom center of the selected work area; native taskbar remains accessible.
- [ ] Launch Explorer and Windows Settings; no elevation, arguments, or duplicate launches from one click.
- [ ] Add/remove/reorder both fixed items; change opacity and language; changes apply only on save.
- [ ] Close/reopen settings: dock remains alive; unsaved edits discarded.
- [ ] Restart: saved enabled dock and ordering restored; disabled dock remains absent.
- [ ] Disable: dock stops accepting commands and its WebView is released.
- [ ] Tray quit and forced termination: no Aether dock or shell changes remain.
- [ ] Verify negative coordinates, mixed DPI, missing display fallback and work-area clamping; automatic topology updates are deferred.
- [ ] Verify keyboard focus, Win+D, Explorer restart, fullscreen and coexistence with widgets. No native taskbar semantics or fullscreen suppression guaranteed by this slice.
- [ ] Invalid schema, duplicate targets, unknown item ID, stale or non-dock caller rejected; malformed config remains untouched.

## Performance

Use matched release scenarios with settings closed, fixed widget layout, same machine and workload. Record native host and aggregate private working set, CPU, process/WebView count, dock presence/visibility/interaction and cleanup. Existing benchmark verification is widget-specific; do not describe the dock scenarios as verified until dock-specific instrumentation exists. Targets remain 20 MiB native, 100 MiB total and 0.5% mean CPU.

No new dependency package or shell state mutation. The Windows Shell and COM features are enabled on the existing windows-sys dependency. No automatic app discovery, taskbar hiding, appbar, or running-window management in this slice.
