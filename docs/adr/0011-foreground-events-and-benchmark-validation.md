# ADR 0011 — Foreground events and verified benchmark scenarios

Status: Proposed; Windows acceptance pending.

## Foreground events

Use the documented SetWinEventHook EVENT_SYSTEM_FOREGROUND out-of-context callback on each existing Desktop-mode watcher thread. Coalesce notifications to a thread-local bit, retain no HWND or foreground process identity and perform no work in the callback. The registering worker pumps its own message queue with a bounded wait and unregisters on drop. No new permanent focus thread or Explorer mutation. With a successful hook, check native state at most one second after a missed event; registration failure keeps the previous 250 ms Desktop polling interval. Preserve fast 250 ms retries during active recovery/lock contention and the existing fail-closed behavior. Native presentation still rechecks foreground on the GUI thread. Workers without Desktop surfaces have no hook; zero widgets/preview means no overlay watcher. Foreground events are advisory, not a compositor or fullscreen guarantee.

## Benchmark scenario validation

The first individual run claimed six widgets but observed one process and zero attributable WebView2 processes. Do not treat command arguments as measurements. The repeated individual run and grouped run have promising results, but layout/surface count/actual presentation were not recorded. Keep the six-widget cap.

An explicit AETHER_BENCHMARK=1 process environment opt-in enables a local diagnostic worker publishing an atomic, aggregate JSON snapshot every two seconds in the app data directory (benchmark-state.json). No network, new Tauri capabilities, widget IPC, raw monitor names, paths, window handles or foreground identities. Include PID and start/observation timestamps for stale file rejection; normal Quit removes the file, crashes may leave a stale file. Include loaded/editing state, configured enabled count, live owned native surface count, active/shown/click-through member counts, errors, settings existence/visibility, preview count, selected renderer, and a stable non-cryptographic layout fingerprint. Native visibility is not proof of actual pixels, occlusion or JS rendering; manually verify widgets and live metrics. The opt-in worker itself adds small overhead; use it in both A/B runs and do not compare directly to uninstrumented zero-idle measurements.

The PowerShell sampler requires a fresh matching report by default, rejects mismatched declared counts/settings/renderer, editing, preview, errors, lost windows and changed scenario signature; rejects nonzero-widget runs without attributable WebView2 processes. For earlier builds only, explicit -AllowUnverified allows a missing report, labels output unverified and retains the no-WebView2 sanity check. Native observation is periodic and cannot detect all transient changes. Export schema 2 preserves the prior metrics and adds observed counts, renderer, fingerprint and restore timing.

Startup metric is time from Rust main entry through the initial native layout restore attempt, not process creation, first paint, interactive settings or end-to-end cold start. It is meaningful only for a successful loaded layout. Optional -IncludeGpu queries Windows GPU performance counters per attributable descendant PID. Engine percentage sum may exceed 100%; shared allocations may be counted more than once, DWM is excluded, and unavailable counters are null. GPU sampling adds overhead and is not total system GPU measurement; use WPR/WPA separately for compositor cost.

No dependency version changes, layout schema changes or increased widget limit. Test Windows lifecycle and compare matched A/B runs before extending the catalog.
