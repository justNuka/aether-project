# Windows integration and recovery

The 0.1.0 prototype uses EnumDisplayMonitors and GetMonitorInfoW for read-only display inventory, plus GetDpiForMonitor as a best-effort reported effective DPI. Other integrations below remain proposals.

## API investigation

| Feature | Candidate documented APIs | Notes |
| --- | --- | --- |
| Monitors and DPI | EnumDisplayMonitors, GetMonitorInfo, GetDpiForWindow | Support negative coordinates and mixed DPI |
| Window discovery | EnumWindows, GetWindowThreadProcessId, DwmGetWindowAttribute | Filter hidden/cloaked/tool windows; test virtual desktops |
| Window events | SetWinEventHook (out-of-context) | Unhook on stop, bounded event dispatch |
| Launch shortcuts | IShellLink, ShellExecuteEx, SHGetKnownFolderPath | Validate paths and URI schemes |
| Dock space | SHAppBarMessage | Register/unregister, work area and fullscreen behavior |
| Thumbnails | DwmRegisterThumbnail | Release handles; privacy-sensitive |
| Media | GlobalSystemMediaTransportControlsSessionManager | Capability detection, no account dependency |
| Audio | Core Audio interfaces | COM apartment ownership and event cleanup |
| System metrics | PDH / documented system APIs | Adaptive, low-rate polling only where necessary |

These are candidates. Prefer supported documented behavior; undocumented Progman/WorkerW parenting and taskbar window-class manipulation are experimental, not assumptions. Do not ship an integration that depends on unsupported behavior without an ADR, fallback and compatibility tests. No Explorer injection or system binary patches.

## Current preview experiment (0.1.1)

The preview remains non-focusable, transparent, click-through, absent from the taskbar and opt-in. It has no IPC capability or JavaScript. Its initial placement uses the primary monitor work area and reported DPI.

Four modes are available: Desktop (experimental), Background (fallback), Normal and Always on top. Desktop searches for an existing compatible Explorer desktop host (WorkerW or raised Progman). It checks shell process ownership and matching DPI awareness contexts before changing the Aether window's child style, parenting and placement. It does not reposition, hide, subclass or otherwise modify an Explorer-owned HWND. It sends no private Explorer messages. Failed attachment destroys the attempted child and recreates an independent background window; diagnostics show requested/effective modes and the reason. The fallback can still be hidden by Win+D until recovery; visibility after restoration is not guaranteed on every shell build.

A one-second worker runs only while a preview is enabled, checking its own HWND, native minimized/shown state and, in Desktop mode, host identity. It attempts a non-activating restore and reapplies the selected Z-order only when needed. Desktop attachment is verified again after native presentation, before reporting the effective mode. A lost attachment or hidden child falls back to an independent bottommost window; a changed shell host permits at most one automatic reattachment per explicit activation. An existing fallback is not automatically upgraded. This avoids a recurring focus-stealing recreation loop. Failed recovery stops until manual retry. The native diagnostic snapshot reports visibility, minimization, attachment and the transparent input style (not a guarantee of actual hit testing). Only the preview ignores clicks; settings remain interactive. On explicit tray Quit, new preview operations are rejected, the watcher is cancelled, the preview is destroyed and tray/settings cleanup is dispatched before exit. No automatic monitor topology event subscription or fullscreen detection yet. This is a proof of concept, not a widget engine. Structural attachment does not guarantee that WebView2 is composited correctly or remains visible with Win+D. Cross-process DPI mismatch is rejected rather than forcing a DPI reset. See [ADR 0005](adr/0005-desktop-preview.md).

## Mutation protocol

Default to read-only. A shell mutation is opt-in per feature and must preserve previous user state. Before changing anything:

1. Detect capability, current state and ownership; refuse when safe restoration is impossible.
2. Write a durable recovery record with schema version, original state, intended change and transaction identifier. Do not store secrets.
3. Apply the smallest mutation; verify observed state and mark the transaction applied.
4. On disable, exit or failure, restore only changes owned by Aether. Avoid overwriting legitimate user or third-party changes; report conflicts.
5. Verify restoration and clear the journal only after success. Retain actionable recovery details on failure.

Restoration is idempotent and must be tested across process termination, restart and Explorer recreation. A journal alone cannot restore state immediately after a hard crash: before shipping any persistent shell mutation, validate an independent recovery mechanism or use an inherently self-reverting approach. Provide a documented safe-mode/recovery path independent of the settings window. No force-restart of Explorer as routine behavior.

## Manual acceptance matrix

Test standard user permissions; one and multiple monitors with mixed DPI; monitor disconnect/reconnect; taskbar placement; Explorer restart; sleep/resume; fullscreen and games; user session lock/unlock; clean exit; forced termination; restart; feature disable; uninstall. Record Windows edition/build, architecture, exact steps, observed results and restoration status.

Until restoration is validated, retain native icons and taskbar and expose only non-invasive overlay experiments.
