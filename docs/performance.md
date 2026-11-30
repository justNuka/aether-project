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

## 0.2.1 release reference — 2026-11-29

Commit `19cdca939ede04fbec88dfe53978bb84c5d41218`, Windows 11 build 26300, Ryzen 9 9950X3D reported by Windows with eight enabled logical processors, 31,860 MiB system RAM. Release build; 60 s settle and 120 s measurement. One run per scenario, no missing memory samples; 1 s cadence for six closed, 2 s for the other scenarios. All three Windows queries confirmed eight logical processors available; CPU is normalized to that environment. Exact widget arrangement/refresh options, DPI, WebView2 version and power plan were not recorded. These are reported attributable process-tree measurements, not total system GPU/commit cost.

| Scenario | Host private WS MiB | WebView private WS MiB | Total private WS MiB | Total private bytes MiB | CPU mean % | CPU p95 % | Processes | WebView processes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 widgets, closed | 4.806 | 0 | 4.806 | 6.157 | 0 | 0 | 1 | 0 |
| 6 widgets, closed | 10.006 | 137.180 | 147.186 | 255.439 | 0.122 | 0.588 | 10 | 9 |
| 6 widgets, open | 16.185 | 217.535 | 233.721 | 380.706 | 0.176 | 0.586 | 13 | 12 |

Closing settings coincided with 86.535 MiB lower private working set and three fewer WebView processes. Zero widgets/closed settings had no attributable WebView processes. The open/closed comparison is within 0.2.1, not an isolated comparison against 0.2.0. Repeat grouped versus individual using the same binary and identical widget layout, display modes, refresh cadence and settings state; record surface count and GPU usage separately. The zero-CPU observation is within measurement resolution, not a guarantee of zero work.

## PR #15 exploratory A/B — 2026-11-29

Release commit `b2fadf8ce4d39c596ed79116cf8786b23f7e0a43`, same Windows build and eight logical processors, 60 s settle / 120 s sampling / 1 s cadence. Six widgets and closed settings were declared, not independently verified. The first individual run had zero attributable WebViews (3.503 MiB total), so exclude it from the comparison. The repeated individual run had one missing memory sample and two fewer valid CPU intervals than expected; the grouped run had no missing memory samples.

| Scenario | Host private WS MiB | WebView private WS MiB | Total private WS MiB | Total private bytes MiB | CPU mean % | CPU p95 % | Mean processes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Individual repeat | 15.915 | 173.608 | 189.523 | 320.796 | 0.160 | 0.973 | 12.008 |
| Grouped | 3.490 | 85.479 | 88.970 | 168.435 | 0.007 | 0 | 7 |

The observed difference is 100.553 MiB private working set (53.1%) and 152.361 MiB private bytes (47.5%). These are exploratory, not a confirmed causal gain; actual visible widgets, surface count and identical layout/refresh behavior remain to be verified. Repeat using schema-2 benchmark diagnostics with identical layout fingerprints, explicit renderer, and actual counts; record GPU and restore-attempt timing separately. Keep the six-widget cap until functional and performance acceptance. CPU rounded to zero at P95 is not proof of zero work.

## PR #16 verified six-widget reference — 2026-11-29

Commit `960286a7f3ad64eb6f1246bb767ec77ea775595e`; Windows 11 build 26300, 8 available logical processors, 31,860 MiB RAM, release, diagnostics and GPU counters enabled, 60 s settle / 120 s sampling / 1 s interval. Each run: 121 memory samples, 120 CPU intervals, zero missing memory samples, RuntimeVerified true. Six-widget runs share layout fingerprint `40b5008f5bfdcd08`; zero-widget run fingerprint `e51670c7e07c975e`. One run per scenario, native observations rather than pixel validation; exact placement, WebView version and power plan not recorded.

| Scenario | Native widgets / surfaces | Host private WS MiB | WebView private WS MiB | Total private WS MiB (mean / P95 / max) | Total private bytes MiB | CPU mean / P95 % | GPU dedicated / shared MiB | Processes | Restore attempt ms |
| --- | --- | ---: | ---: | --- | ---: | --- | --- | ---: | ---: |
| Grouped closed | 6 / 1 | 6.009 | 89.588 | 95.597 / 96.762 / 96.918 | 183.016 | 0.068 / 0.388 | 50.926 / 3.723 | 7 | 357 |
| Individual closed | 6 / 6 | 16.001 | 172.868 | 188.870 / 191.121 / 191.703 | 330.567 | 0.146 / 0.783 | 60.757 / 5.723 | 12 | 809 |
| Grouped open | 6 / 1 | 5.927 | 120.223 | 126.150 / 127.070 / 127.180 | 231.475 | 0.107 / 0.585 | 68.362 / 3.723 | 8 | 369 |
| Zero closed | 0 / 0 | 4.131 | 0 | 4.131 / 4.152 / 4.152 | 5.600 | 0.008 / 0 | 0 / 0 | 1 | 380 |

Observed matched closed-state reductions: 93.273 MiB private WS (49.4%), 147.551 MiB private bytes (44.6%), 53.4% relative mean CPU, 55.9% restore attempt duration and 16.2% attributed GPU dedicated memory. Engine utilization sum returned zero in all four runs; this is not proof of zero GPU work, DWM is excluded. Restore timing is not time to first usable render. Six-widget grouped closed met the 20 MiB native / 100 MiB aggregate / 0.5% mean CPU targets on this machine, without a dock. Functional foreground/edit acceptance remains outstanding. Do not treat diagnostics overhead or cross-version differences as a measured optimization. Retain this reference for the 20-widget experiment, not as a general compatibility/performance guarantee.

## PR #17 verified scaling reference — 2026-11-29

Commit `4c443900e263d9c11b858d9a85e57126416d431d`; Windows 11 build 26300, Ryzen 9 9950X3D reported with 8 available logical processors, 31,860 MiB RAM. Release, grouped, settings closed, diagnostics and GPU counters enabled. Each run settled 60 s and sampled 120 s at 1 s intervals; 121 memory samples, 120 CPU intervals, no missing memory samples, RuntimeVerified true. All three used one native surface and seven attributable processes (six WebView2).

| Enabled widgets | Layout fingerprint | Host private WS MiB | WebView private WS MiB | Total private WS mean / P95 / max MiB | Total private bytes MiB | CPU mean / P95 / max % | GPU dedicated / shared MiB | Restore attempt ms |
| ---: | --- | ---: | ---: | --- | ---: | --- | --- | ---: |
| 6 | d5b0de8488d4062d | 5.935 | 83.957 | 89.892 / 90.840 / 90.910 | 182.442 | 0.106 / 0.582 / 0.973 | 59.344 / 3.723 | 365 |
| 10 | 81970e2f8c8a4576 | 6.418 | 94.652 | 101.071 / 103.281 / 103.422 | 220.268 | 0.099 / 0.579 / 0.970 | 86.340 / 5.723 | 380 |
| 20 | f7b207780d6a1783 | 6.517 | 103.713 | 110.231 / 111.875 / 112.332 | 247.403 | 0.101 / 0.391 / 0.807 | 107.869 / 5.723 | 313 |

The 6-to-20-widget difference is 20.339 MiB (+22.6%) of attributable private working set; CPU mean remains near 0.1%. The 100 MiB aggregate target is met at six, exceeded at ten and twenty. The host and mean CPU targets are met for each of these layouts. GPU allocation rises with the tested configurations; engine counter sum was zero in all three, DWM excluded. Restore attempt is not full startup latency. Different fingerprints and unknown exact widget mix/geometry/refresh cadence limit causal interpretation; PR #16's six-widget fingerprint differs, so do not attribute the cross-version RAM difference solely to timer/DOM changes. Single run per count on one machine, no multi-surface load or edit peak measured. Fifteen-widget test was not requested for this acceptance. Maintainer reported all 13 targeted functional checks passed, including twenty-widget direct editing and focus recovery. Preserve these as measured references; retain original budgets and treat the 20-widget aggregate result as a measured exception, not a revised target.

## PR #19/20 hardware-widget reference — 2026-11-29

Commit `467a25a6264f1dabd78847fc4a2a21d2720c3857`; Windows 11 build 26300, Ryzen 9 9950X3D, 8 reported available logical processors, 31,860 MiB RAM. Release, six enabled widgets, grouped closed, 1 native surface, layout fingerprint `31cc51c65d8fb821`, diagnostics and GPU enabled. 60 s settle, 120.469 s measurement, 1 s interval, 121 memory samples (0 missing), 118 valid CPU intervals, RuntimeVerified true. Process count mean 7.008 (P95 7, max 8), WebView count 6.008. Exact widget mix and geometry not captured in Notes.

| Metric | Mean | P95 | Max |
| --- | ---: | ---: | ---: |
| Host private WS MiB | 13.372 | 13.379 | 13.379 |
| WebView private WS MiB | 89.541 | 91.758 | 96.758 |
| Total private WS MiB | 102.913 | 105.137 | 110.137 |
| Total private bytes MiB | 189.917 | 196.668 | 207.965 |
| CPU % | 0.076 | 0.391 | 0.788 |
| Attributed GPU dedicated MiB | 50.620 | 55.387 | 55.887 |
| Attributed GPU shared MiB | 5.723 | 5.723 | 5.723 |

Restore attempt 333 ms, not first visible paint. GPU engine sum 0 in sampled descendant counters; DWM excluded. Host and mean CPU targets met, aggregate target exceeded by 2.913 MiB on average. PR #17's six-widget reference is 89.892 MiB, but different build and fingerprint; the 13.021 MiB difference is descriptive, not isolated collector overhead. Thermal zones unavailable on the tested configuration; 11 functional checks passed, one N/A supported by Windows CIM diagnostics (see ADR 0014). Preserve original budgets. Subsequent I/O benchmarks should include JSON alone (console needed for failures/warnings), note exact kinds, selections and refresh without raw private interface identifiers, and compare matched scenarios on the same commit.

## PR #21 mixed-widget laptop reference — 2026-11-30

Commit `67bc2f1759e02ad14a3919b87069359c0427414d`; Windows 11 Home build 26200, Intel Core i7-1355U, 12 available logical processors, 16,028 MiB RAM. Release, grouped closed, verified 7 widgets / 1 native surface, layout fingerprint `10560140623dcb79`. Widget mix: clock, CPU, RAM, GPU, GPU temperature, network, storage. Diagnostics and GPU enabled; settle 60 s, requested 120 s at 1 s intervals, actual 120.790 s. 78 memory samples, zero missing-memory samples, 77 CPU intervals. Sampling delivered fewer observations than the requested cadence (mean spacing about 1.57 s); likely collection/scheduling overhead, cause not established. Percentiles are based on these observations, not a uniform 1 s time series.

| Metric | Mean | P95 | Max |
| --- | ---: | ---: | ---: |
| Host private WS MiB | 8.582 | 15.812 | 15.812 |
| WebView private WS MiB | 74.354 | 120.684 | 120.883 |
| Total private WS MiB | 82.937 | 136.496 | 136.695 |
| Total private bytes MiB | 203.322 | 205.098 | 205.527 |
| CPU % | 0.234 | 0.547 | 0.636 |
| GPU dedicated MiB | 0 | 0 | 0 |
| GPU shared MiB | 41.095 | 41.762 | 41.883 |

Seven attributable processes (six WebView2) throughout. Restore attempt 1401 ms, not full startup latency. GPU engine sum 0 in sampled descendant counters; DWM excluded. Host and mean CPU budgets met, mean aggregate below 100 MiB but P95/max exceed it. Private working set varies substantially while private bytes are comparatively stable; memory residency may vary, do not infer a leak or optimization from this run. Different machine, build, widget mix and cadence from desktop references: no direct A/B comparison. One run only; repeat on the same laptop with identical layout and power state before conclusions. Maintainer reported 13/14 targeted checks passed, automatic selection failed, and thermal-zone reading around 55°C in a separate test. No CPU package claim.

## PR #23 ten-widget mixed laptop reference — 2026-11-30

Commit `a3d34dc1f03f1ebe6998382899acd488ecb825c6`; Windows 11 Home build 26200, Intel Core i7-1355U, 12 available logical processors, 16,028 MiB RAM. Release, grouped closed, verified 10 widgets / 1 native surface, fingerprint `ef065d0036937302`. All eight kinds, passive media, playback active; exact duplicate types, layout geometry and refresh intervals not recorded. Diagnostics/GPU enabled; 60 s settle, requested 120 s at 1 s intervals, actual 120.706 s. 78 memory samples, zero missing-memory samples, 77 CPU intervals. Again fewer samples than requested, consistent with the earlier laptop observation; cause unconfirmed.

| Metric | Mean | P95 | Max |
| --- | ---: | ---: | ---: |
| Host private WS MiB | 9.367 | 9.371 | 9.410 |
| WebView private WS MiB | 116.564 | 118.484 | 118.746 |
| Total private WS MiB | 125.932 | 127.855 | 128.117 |
| Total private bytes MiB | 211.393 | 213.543 | 213.758 |
| CPU % | 0.266 | 0.534 | 0.643 |
| GPU engine sum % | 0.103 | 1 | 1 |
| GPU dedicated MiB | 0 | 0 | 0 |
| GPU shared MiB | 46.162 | 46.590 | 46.742 |

Seven attributable processes (six WebView2) throughout. Restore attempt 1239 ms (not first paint). Native host and mean CPU targets met; total private WS exceeds 100 MiB by 25.932 MiB. Relative to PR #21 seven-widget laptop reference, total private WS mean +42.995 MiB, total private bytes mean +8.071 MiB, CPU mean +0.032 percentage points; the prior private WS was highly variable (P95 136.496 MiB), and widget counts/layout/build differ. These descriptive differences do not isolate media or artwork overhead. DWM excluded; GPU attribution limitations unchanged. No interactive surfaces measured. Repeat identical ten-widget layout on the same commit/machine/power state after responsiveness changes; preserve original budgets. For isolated media overhead use matched geometry, widget count and cadence and vary only media demand/artwork, recording no sensitive track metadata.
