# Performance

Performance is a design constraint, not a marketing claim. A preliminary Task Manager observation is recorded below; a protocol-compliant baseline has not yet been measured.

## Proposed budgets

| Scenario | Metric | Target (aspirational) |
| --- | --- | --- |
| Native engine alone, idle | Private working set | <= 20 MiB |
| Dock + simple widgets, idle | Aggregate private working set including associated WebView2 processes | <= 100 MiB |
| Idle desktop | CPU averaged across all logical processors | <= 0.5% |
| Cold start | Launch to usable primary surface | <= 2 s |

These targets may require revision after profiling. A process working set alone is insufficient for a multi-process architecture; record private bytes as well. Shared pages and shared WebView2 processes require careful attribution.

## Protocol

Use a release build on a real Windows machine. Record commit, hardware, OS build, display count/DPI, WebView2 version, power mode and enabled modules. Measure a baseline without Aether; start Aether, allow 60 seconds to settle, then collect at least 120 seconds of samples at a stated interval. Record CPU mean and p95, private working set and private bytes, process count, idle wakeups where available and relevant GPU usage. Capture the entire attributable process tree; report uncertainty if browser processes are shared. Repeat at least three times.

Measure engine only, settings open/closed, single widget, multiple widgets, dock, animation/media, fullscreen, sleep/resume and repeated module toggles. Separate cold starts from warm starts. Use Windows Performance Recorder/Analyzer or equivalent tooling when investigating regressions.

## Design rules

Prefer push events, coalescing and bounded caches. Suspend hidden surfaces; stop workers for disabled modules; avoid unnecessary WebViews and high-frequency timers. Measure before adopting native rendering. Report regressions relative to baseline and explain trade-offs in PRs. Store reproducible methodology and sanitized results in benchmarks/.

## Preliminary observation — 0.2.0, 2026-11-29

Maintainer reported approximately 10 MB for Aether Desktop and 150–180 MB for its WebView process group during the PR #12 widget tests. Number of active widgets, settings visibility, release/debug build, measurement column, sampling duration and shared-process attribution were not specified. The simple sum is 160–190 MB if both numbers are comparable and non-overlapping; it is not a validated aggregate private working set and must not be used as a direct pass/fail against the 100 MiB budget. The engine figure is encouraging; the renderer group merits measurement. Preserve this as a preliminary observation, then collect the protocol-compliant zero/one/three/six-widget matrix with settings visible and hidden. Compare grouped surfaces per monitor/display mode or releasing the hidden settings WebView before committing to a new rendering architecture. No performance optimization or renderer replacement in the corrective overview PR.

## 0.2.1 settings lifetime experiment

PR #13 passed all 13 targeted checks, including the multi-display overview and widget recovery. First isolate settings lifetime before changing the widget renderer: on 0.2.0 settings were hidden; on 0.2.1 they are destroyed and recreated on demand. Run the same release scenarios on both versions. The process-tree sampler in [benchmarks](../benchmarks/README.md) records private working set, private bytes, process counts, and normalized aggregate CPU mean/p95/max, with CSV and JSON output and valid sample counts. The initial 10 MB + 150–180 MB observation is not a controlled comparison. Browser/GPU resources may be shared or linger after a window is destroyed. A lower host working set is not sufficient evidence for an aggregate gain. The script does not measure startup latency, GPU, wakeups or a system-wide baseline; use separate tools for those. No benchmark measurements for 0.2.1 are claimed yet.
