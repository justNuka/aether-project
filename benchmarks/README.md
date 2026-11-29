# Benchmarks

Follow the [performance protocol](../docs/performance.md). The initial Task Manager observation is documented there; it is not a controlled baseline.

## Windows process-tree sampler

Build the release executable from the repository root with `pnpm build`, quit any existing dev instance, launch the executable with `$env:AETHER_BENCHMARK = '1'` as shown below, and choose the desired settings/widget scenario. Earlier binaries require `-AllowUnverified`. Run the script in a separate PowerShell terminal. It does not launch/stop Aether, change settings, require admin or use network services.

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '3-widgets-open' -SettingsState Open -WidgetCount 3 -BuildKind Release -Commit (git rev-parse HEAD)
```

Close settings, leave the widgets active, then repeat:

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '3-widgets-closed' -SettingsState Closed -WidgetCount 3 -BuildKind Release -Commit (git rev-parse HEAD)
```

The defaults settle for 60 seconds and collect at least 120 seconds at a requested two-second cadence. Keep the state unchanged during settling/sampling; actual elapsed time is recorded. Use `-RootProcessId` if automatic root selection is ambiguous. For a quick functional smoke test use `-SettleSeconds 5 -DurationSeconds 15`. Run calculation self-tests with `-SelfTest` (also in CI).

CSV samples and JSON summary are written to the AetherBenchmarks subdirectory of the system temporary directory unless `-OutputDirectory` is supplied. The console prints mean, nearest-rank p95, max and valid sample count. Compare private working set and private bytes in MiB separately; CPU is normalized across all logical processors. Missing counters produce null rather than zero; CPU intervals with process churn are excluded. Current process descendants are determined by parent PID and creation times; performance counters are cross-checked against process identities. Shared/reparented WebView2 processes may be missed, so the aggregate is attributable, not guaranteed complete. The script includes no process command lines, user paths or PID values in result files; optional scenario/notes are user-supplied.

Repeat open/closed measurements at 0, 1, 3 and 6 widgets, three times per scenario, on 0.2.0 and 0.2.1 with identical layout, refresh cadence, Windows/WebView version, DPI/display setup and power mode. Record those details in `-Notes` without personal data. Measure full cold start, compositor GPU, wakeups and system baseline separately (WPR/WPA or equivalent); the current script supports only the limited GPU and startup indicators described below. Store sanitized summaries only; do not commit raw system traces or personal data.

## Grouped versus individual surfaces (same release build)

Quit Aether from the tray first. Launch the release executable from PowerShell with grouping disabled:

```powershell
$env:AETHER_BENCHMARK = '1'
$env:AETHER_WIDGET_RENDERER = 'individual'
Start-Process .\target\release\aether-desktop.exe
```

Confirm the settings indicator says Individual windows, keep the same six enabled widgets, disable the diagnostic preview and close settings. Run the standard benchmark with `-Scenario '6-widgets-individual-closed' -WidgetCount 6 -SettingsState Closed -Renderer Individual -BuildKind Release -IntervalSeconds 1 -Commit (git rev-parse HEAD)`. Note the actual surface count and monitor/mode mix. Quit from tray, remove the override, relaunch:

```powershell
Remove-Item Env:AETHER_WIDGET_RENDERER -ErrorAction SilentlyContinue
Start-Process .\target\release\aether-desktop.exe
```

Check the grouped indicator and actual surface count, close settings, run the same command with `-Scenario '6-widgets-grouped-closed' -Renderer Grouped` (replace the individual renderer argument). Repeat at least three times, ideally alternate order. Same six widget configurations, screen layout, modes, refresh frequencies, power mode and sampling cadence. A second launch while the old process is alive will not change the renderer. No override is written into widgets.json. The individual path uses the same tile renderer as grouped, isolating the window grouping variable rather than comparing two different builds. Compare both private memory metrics, CPU, process counts and compositor/GPU usage (separate tool). If all widgets are Normal or spatially sparse, grouping may not reduce surface count.

## Verified runtime diagnostics (schema 2)

For the current build, quit Aether from the tray and launch with diagnostics explicitly enabled:

```powershell
$env:AETHER_BENCHMARK = '1'
Remove-Item Env:AETHER_WIDGET_RENDERER -ErrorAction SilentlyContinue
Start-Process .\target\release\aether-desktop.exe
```

Enable and save the intended widgets, manually verify that all widgets are visible and CPU/RAM values update, disable the diagnostic preview and close settings. Then run:

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '6-grouped-closed' -WidgetCount 6 -SettingsState Closed -Renderer Grouped -BuildKind Release -IntervalSeconds 1 -Commit (git rev-parse HEAD)
```

For the individual run quit, set `$env:AETHER_WIDGET_RENDERER = 'individual'`, relaunch with diagnostics still enabled, retain the exact layout, use `-Renderer Individual` and a distinct scenario. Compare ObservedWidgets, ObservedSurfaces, LayoutFingerprint and RuntimeVerified in both JSON files. The script rejects stale/mismatched native state; `-AllowUnverified` is an explicit compatibility option for older binaries, not a way to validate a failed scenario. In that case counts are only declarations. If diagnostics are unavailable, verify that the process was launched with AETHER_BENCHMARK=1, then retry. Native visibility does not prove correct visual composition or live renderer data.

Optional `-IncludeGpu` adds GPU engine percentage sum and dedicated/shared allocation estimates for descendants where the Windows provider is available. Use the same flag for both runs; values may be null, sums can exceed 100%, shared allocations can be counted more than once, and DWM/compositor cost is excluded. For detailed GPU analysis use WPR/WPA separately. RestoreAttemptMs is Rust main-to-initial-native-restore-attempt timing, not full cold-start-to-usable-UI. Repeat launches under matched conditions for startup comparison.

The host writes a local aggregate status snapshot every two seconds only when opted in. Normal Quit deletes it. A stale file after a crash is rejected by timestamps and PID. The diagnostic worker and GPU queries add measurement overhead. Remove both environment variables before ordinary use:

```powershell
Remove-Item Env:AETHER_BENCHMARK -ErrorAction SilentlyContinue
Remove-Item Env:AETHER_WIDGET_RENDERER -ErrorAction SilentlyContinue
```

## Scaling to 20 widgets

The current configured limit is 20. Use the verified launch instructions above with grouped rendering and diagnostics. First repeat six enabled widgets, then enable/add to 10, 15 and 20, save each layout and close settings. Keep the layout compact, use the same display mode and a consistent mix of clock/CPU/RAM and refresh intervals. Confirm all widgets visibly render and metrics update before each run. For example, at 20:

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '20-widgets-grouped-closed' -WidgetCount 20 -SettingsState Closed -Renderer Grouped -BuildKind Release -IntervalSeconds 1 -IncludeGpu -Commit (git rev-parse HEAD)
```

Change both scenario and expected count at each step. Verify RuntimeVerified and ObservedWidgets; record ObservedSurfaces instead of assuming one. Different counts naturally have different layout fingerprints; compare fingerprints only for matched repeats or matched A/B. Repeat at least three times for stable conclusions. Test a second layout spanning monitors/modes separately. For comparable restore-attempt timing, quit/relaunch after saving the target count (do not reuse timing from a previous layout). Normal mode, editing and individual override can create up to 20 independent WebViews; measure editing peaks separately, and do not assume they meet steady-state budgets.
