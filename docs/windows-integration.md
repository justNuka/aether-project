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
| Local network and storage | GetIfTable2 / FreeMibTable; GetLogicalDrives / GetDriveTypeW / GetDiskFreeSpaceExW; PDH LogicalDisk | Read-only, no packet capture; explicit interface/volume selection, see ADR 0015 |

These are candidates. Prefer supported documented behavior; undocumented Progman/WorkerW parenting and taskbar window-class manipulation are experimental, not assumptions. Do not ship an integration that depends on unsupported behavior without an ADR, fallback and compatibility tests. No Explorer injection or system binary patches.

## Current preview (0.1.2)

The preview remains non-focusable, transparent, click-through, absent from the taskbar and opt-in. It has no IPC capability or JavaScript. Its initial placement uses the primary monitor work area and reported DPI.

Four modes are available: Desktop (overlay), Background, Normal and Always on top. All use independent Aether-owned windows. Desktop uses the independent Background renderer but temporarily raises it with HWND_TOPMOST only while a recognized Explorer desktop window has foreground focus, then lowers it with HWND_BOTTOM when focus returns to an application. Desktop watchers now use out-of-context foreground events with a one-second timeout fallback and 250 ms retries during recovery (250 ms polling if registration fails), with a fresh foreground check on the GUI thread before applying Z-order. See ADR 0011. Other modes retain the one-second recovery cadence. No focus activation or repeated Z-order operations while the state is correct. A brief overlap on application focus, including on a second display, is possible; the signal is global and does not guarantee monitor-specific visibility. If restoration fails in Desktop mode, attempt to destroy the preview rather than leave it topmost. No reparenting, private Explorer messages, persistent shell mutation or modification of third-party HWNDs. The foreground signal is advisory and may not represent every monitor or every Win+D transition. A short disappearance remains possible. Native visibility and click-through styles are diagnostics, not proof of composition or hit testing.

The 0.1.1 SetParent experiment was structurally successful on a Windows test machine but its preview was never visually present, both with and without Wallpaper Engine. The repeated-focus regression was fixed; the failed composition path is removed from active code rather than retried indefinitely. See [ADR 0005](adr/0005-desktop-preview.md) and [ADR 0006](adr/0006-independent-desktop-overlay.md).

On explicit tray Quit, new preview operations are rejected, the watcher is cancelled, the preview is destroyed and tray/settings cleanup is dispatched before exit. No automatic monitor topology event subscription or fullscreen detection yet. The independent overlay is not a true shell layer.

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
