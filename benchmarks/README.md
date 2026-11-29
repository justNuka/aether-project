# Benchmarks

Follow the [performance protocol](../docs/performance.md). The initial Task Manager observation is documented there; it is not a controlled baseline.

## Windows process-tree sampler

Build the release executable from the repository root with `pnpm build`, launch `target\release\aether-desktop.exe` (quit any existing dev instance first), and choose the desired settings/widget scenario. Run the script in a separate PowerShell terminal. It does not launch/stop Aether, change settings, require admin or use network services.

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '3-widgets-open' -SettingsState Open -WidgetCount 3 -BuildKind Release -Commit (git rev-parse HEAD)
```

Close settings, leave the widgets active, then repeat:

```powershell
.\benchmarks\Measure-Aether.ps1 -Scenario '3-widgets-closed' -SettingsState Closed -WidgetCount 3 -BuildKind Release -Commit (git rev-parse HEAD)
```

The defaults settle for 60 seconds and collect at least 120 seconds at a requested two-second cadence. Keep the state unchanged during settling/sampling; actual elapsed time is recorded. Use `-RootProcessId` if automatic root selection is ambiguous. For a quick functional smoke test use `-SettleSeconds 5 -DurationSeconds 15`. Run calculation self-tests with `-SelfTest` (also in CI).

CSV samples and JSON summary are written to the AetherBenchmarks subdirectory of the system temporary directory unless `-OutputDirectory` is supplied. The console prints mean, nearest-rank p95, max and valid sample count. Compare private working set and private bytes in MiB separately; CPU is normalized across all logical processors. Missing counters produce null rather than zero; CPU intervals with process churn are excluded. Current process descendants are determined by parent PID and creation times; performance counters are cross-checked against process identities. Shared/reparented WebView2 processes may be missed, so the aggregate is attributable, not guaranteed complete. The script includes no process command lines, user paths or PID values in result files; optional scenario/notes are user-supplied.

Repeat open/closed measurements at 0, 1, 3 and 6 widgets, three times per scenario, on 0.2.0 and 0.2.1 with identical layout, refresh cadence, Windows/WebView version, DPI/display setup and power mode. Record those details in `-Notes` without personal data. Measure cold start, GPU, wakeups and system baseline separately (WPR/WPA or equivalent); this script does not capture those metrics. Store sanitized summaries only; do not commit raw system traces or personal data.

## Grouped versus individual surfaces (same release build)

Quit Aether from the tray first. Launch the release executable from PowerShell with grouping disabled:

```powershell
$env:AETHER_WIDGET_RENDERER = 'individual'
Start-Process .\target\release\aether-desktop.exe
```

Confirm the settings indicator says Individual windows, keep the same six enabled widgets, disable the diagnostic preview and close settings. Run the standard benchmark with `-Scenario '6-widgets-individual-closed' -WidgetCount 6 -SettingsState Closed -BuildKind Release -IntervalSeconds 1 -Commit (git rev-parse HEAD)`. Note the actual surface count and monitor/mode mix. Quit from tray, remove the override, relaunch:

```powershell
Remove-Item Env:AETHER_WIDGET_RENDERER -ErrorAction SilentlyContinue
Start-Process .\target\release\aether-desktop.exe
```

Check the grouped indicator and actual surface count, close settings, run the same command with `-Scenario '6-widgets-grouped-closed'`. Repeat at least three times, ideally alternate order. Same six widget configurations, screen layout, modes, refresh frequencies, power mode and sampling cadence. A second launch while the old process is alive will not change the renderer. No override is written into widgets.json. The individual path uses the same tile renderer as grouped, isolating the window grouping variable rather than comparing two different builds. Compare both private memory metrics, CPU, process counts and compositor/GPU usage (separate tool). If all widgets are Normal or spatially sparse, grouping may not reduce surface count.
