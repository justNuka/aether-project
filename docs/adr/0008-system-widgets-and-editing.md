# ADR 0008 — Shared metrics and temporary desktop editing

Status: Proposed; Windows acceptance and performance measurements pending.

The clock engine passed all nineteen targeted manual checks. Keep the six-instance cap and independent WebView2 rendering until measured. Extend the existing version-1 layout with CPU and RAM kinds and backward-compatible defaults (refreshSeconds=1, metricStyle=graph). Retain the existing clock options for compatibility.

## System metrics

Read aggregate processor time using GetSystemTimes and physical memory with GlobalMemoryStatusEx behind the Windows crate. CPU utilization is the delta of kernel plus user time minus idle, divided by total delta. The first sample, counter resets and failed queries yield an unavailable value; never fake zero. On systems with more than 64 logical processors, GetSystemTimes is limited to the calling thread's processor group. RAM used means total physical minus available physical memory, not process commit. Windows Task Manager may use a different CPU calculation.

One sampler lives inside the existing widget watcher. Sample at most once per second only when an active CPU/RAM widget exists. Each widget renders at a configurable 1/2/5-second cadence, with a bounded 60-point history in memory. Deliver typed numeric JSON to a fixed callback on local bundled content; normal widgets still have no IPC capability. Stale readings are cleared after 12 seconds. No network, disk history, process inventory, WMI or new dependency versions.

## Direct editing

Enter only through visible settings, with saved layout and at least one enabled widget. Replace running normal widgets with temporary topmost, focusable, resizable edit windows. A label-scoped capability grants exactly one command, which checks the active session and the invoking window's registration; the caller cannot specify another window. Use Windows native move/resize. Normal windows never receive this capability. No OS shell changes, global input hooks or Explorer parenting.

Save reads physical geometry from native windows and maps it to the monitor with greatest overlap (nearest work-area center if outside every monitor), clamps the position/size, optionally snaps to a 16 px grid on commit, validates and persists. Cancel discards moves; settings close cancels asynchronously. Even a failed save exits edit mode and rebuilds normal click-through windows; cleanup first attempts to disable cursor input and hide. Exit/shutdown removes all active surfaces. Temporary topmost windows may cover applications while editing; this is opt-in, not a change to their saved display modes. Live magnetic snapping, automatic topology events and performance budgets remain unvalidated.

## Manual acceptance and overlay recovery correction

All 21 targeted manual checks passed on the maintainer's machine. An additional report identified intermittent disappearance of a RAM widget after click-through, with repeated Top requests not retaining topmost. Preserve healthy non-topmost Desktop widget windows when promotion is refused; after three attempts, defer and retry no more often than every five seconds while desktop focus persists. Reset budget on recovery or foreground change. Failed demotion, invalid windows and unrecoverable hidden/minimized states retain fail-closed cleanup. Include window labels in presentation diagnostics and a nonfatal runtime warning in settings. Root cause of the OS refusal and actual visual recovery remain to be validated. The settings editor now diagrams all monitors and configured widgets together; no schema or rendering architecture changes.
