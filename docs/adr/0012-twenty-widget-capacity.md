# ADR 0012 — Twenty configured widgets

Status: Accepted for the tested Windows configuration; broader multi-display and repeated measurements remain pending.

The PR #16 verified release A/B at commit 960286a7f3ad64eb6f1246bb767ec77ea775595e hosted six widgets in one grouped native surface rather than six individual surfaces. Attributable private working set was 95.597 MiB versus 188.870 MiB, with matching layout fingerprint. This justifies a bounded capacity experiment, not a guarantee that larger layouts meet the same budget.

Raise the total configured widget limit (including disabled widgets) to 20, enforced by native layout validation and reflected in the settings snapshot and benchmark argument range. Keep schema version 1, 64 KiB file cap, widget IDs, individual renderer override, and all display modes. An older binary capped at six will reject a larger layout rather than silently truncate it; back up widgets.json before downgrading. No dependency changes, new privileges or shell mutation.

Retain deterministic per-monitor/mode grouping and its physical bounds: 4096 px per edge and 4,194,304 pixels per grouped rectangle. Do not enlarge these limits to force one surface. Normal mode, individual override, and native editing may require one window per widget, hence up to 20 windows; test memory, transitions, cleanup and edit duration separately. Overlap remains allowed. New and duplicated widgets seek a free compact grid slot on their chosen monitor, without changing existing geometry; if none fits, use the preferred valid location (possibly overlapping). No automatic reflow of saved widgets.

Settings provides bounded scrollable list, text search, kind/status filters, all-enable/all-disable draft actions and separate configured/draft-enabled/native-active/tracked-surface counters. Counters are snapshots, refreshed on reload/apply, not a new poller. The overview continues to show all widgets even when the list is filtered.

Use one aligned clock timer per cadence per surface (at most two), and avoid rewriting unchanged clock/metric text. Only update the selected metric visualization; only graph mode appends to its 60-point history. Preserve individual refresh intervals, unavailable handling, and no-IPC bundled renderer. These are implementation changes, not measured savings.

Benchmark matched 6/10/15/20 grouped layouts; record actual surfaces, configuration fingerprint, CPU, both memory metrics and optional GPU indicators. Start with a compact single-mode layout, then spread across displays or modes. A surface count greater than one is expected when incompatible or spatially distant. Do not extrapolate the six-widget budget to twenty widgets without measurements. The native editing peak is not represented by the steady-state benchmark.

## Acceptance — 2026-11-29

Maintainer reported 13/13 targeted checks passed: capacity and rejection of the 21st widget, auto-placement, search/filter, bulk activation, native counters, clocks/metrics, Win+D/focus, click-through, 20-widget direct editing, save/cancel, persistence and complete disable. Verified release benchmarks at 6, 10 and 20 enabled widgets each used one native surface. See docs/performance.md for measured results. No claim of universal compatibility or twenty-widget compliance with the 100 MiB aggregate target. Follow-up requests: custom names and edge presets (ADR 0013).
