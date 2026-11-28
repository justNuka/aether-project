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

## Current preview experiment

The preview is a standalone transparent Tauri window, always on bottom, non-focusable, absent from the taskbar and configured to ignore cursor input before showing. It is created on explicit request and destroyed when disabled. It has no IPC capability and no JavaScript. It uses the primary monitor work area and reported DPI for initial placement. DPI and transparency must be tested on physical Windows sessions; GetDpiForMonitor is awareness-dependent and not used as a guaranteed scale measurement.

It does not attach to Progman/WorkerW, change Explorer state, reserve screen space, or persist any shell mutation. Win+D, fullscreen and monitor changes may hide or displace it; remove/recreate after topology changes. No automatic display event subscription or fullscreen detection yet. This is a rendering/lifecycle proof of concept, not a desktop widget engine.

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
