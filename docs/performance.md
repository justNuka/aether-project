# Performance

Performance is a design constraint, not a marketing claim. No baseline has been measured yet.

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
