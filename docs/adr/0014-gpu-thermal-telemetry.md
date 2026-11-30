# ADR 0014 — GPU and thermal telemetry

Status: Accepted for the maintainer's tested configuration; broader hardware support and matched overhead measurements pending.

## Sources and semantics

Use Windows' documented Performance Data Helper API with English counter paths, so the counter names are not tied to the settings or OS language. Read wildcard formatted arrays for GPU Engine / Utilization Percentage, GPU Adapter Memory / Dedicated Usage and Shared Usage, and Thermal Zone Information / Temperature. Treat failed, empty, invalid or stale values as unavailable, not zero. Rate counters need a warm-up sample. GPU Engine is per process; aggregate by boot-local adapter LUID, physical index and engine index, then select the busiest engine across adapters, clamped to 0–100%. Memory is the sum of reported adapter usage (not capacity or per-process budget), deduplicated by adapter/physical index. These aggregate measurements are not a per-adapter Task Manager match. Integrated/shared-memory GPUs may report zero dedicated usage; that is distinct from unavailable.

For temperature and memory clock, use D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo with KMTQAITYPE_ADAPTERPERFDATA, and D3DKMTCloseAdapter for detected adapter/physical-index pairs. Driver support varies. Use the documented C ABI with explicit 64-bit alignment and verify size/offset in unit tests; no kernel driver, undocumented query, vendor DLL or elevation. Report maximum valid GPU main-sensor temperature and maximum GPU memory clock across sampled adapters separately; those maxima need not come from the busiest GPU. Temperature is tenths of a degree Celsius, memory frequency in Hz converted to MHz. Zero/unpopulated GPU temperature and implausible values are unavailable. No GPU core clock, VRAM capacity, hotspot or per-adapter selector in this slice.

Windows thermal zones are a separate source, in Kelvin converted to Celsius, maximum valid reported zone. They are not CPU package/core measurements. Do not infer or fabricate a CPU temperature; a reliable explicit CPU sensor provider is a separate decision. Hardware without supported counters or sensors will show unavailable. No claims of universal NVIDIA/AMD/Intel support.

References:
- https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw
- https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcounterarrayw
- https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/
- https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata
- https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/examples--requirements-and-diagnostics

## Lifecycle and bounds

The native widget watcher computes demand from healthy running GPU/temperature members and their fastest configured refresh (1/2/5 s). A separate worker owns its PDH queries and short-lived adapter handles, publishes only the latest timestamped aggregate sample, and sleeps via a cancellable channel wait. No driver calls on the UI/overlay worker or while holding widget state. A process-wide atomic guard ensures only one collector can be in flight, including during rapid reconfiguration. Dropping the reader requests stop; an already blocked provider call cannot be forcibly interrupted, and prevents a second collector from starting until it returns. Missing sources are retried at a bounded 30-second interval. Limit each formatted buffer to 4 MiB, name reads to the returned buffer and 1024 UTF-16 units, and adapter queries to 16 per sample. Cache freshness is bounded by twice the cadence plus two seconds. No hardware collector for clock/CPU/RAM-only layouts. GPU probing can wake sleeping adapters, so measure power and overhead separately; no power settings are changed.

Reuse local widget renderer, grouped surfaces, the existing 20-widget cap, configuration schema 1, save/reload and edit permissions. Optional temperatureSource defaults to GPU; thermalZone is explicit. Prior layouts load; older executables reject new kinds/sources rather than silently truncate. Numeric-only payload, no process IDs, device identifiers, names, raw counter strings or new renderer IPC. The GPU widget displays busiest-engine percentage and dedicated/shared usage plus memory clock where available. Temperature uses actual degrees Celsius and a fixed 0–120°C visualization scale, not a health or safety threshold. All three existing visual styles and refresh intervals remain. Unsupported values display a dash or unavailable text; partial GPU fields may remain readable.

## Acceptance

Compare GPU usage and dedicated/shared memory with Task Manager, accounting for multi-adapter aggregation and counter cadence; compare temperature and memory clock with trusted existing hardware tooling on the same adapter/workload. Test on supported and unsupported hardware, idle and load, standard account, FR and EN, multiple GPUs if available, 1/2/5 s refresh, all styles, save/restart and disable/re-enable, rapid edit, focus/Win+D, and no hardware widgets. Check the worker stops and old samples clear on failure or reconfiguration. Benchmark identical six- and twenty-widget layouts with and without GPU/thermal demand. Check provider failures, memory/power overhead and sleep/resume. No measured overhead or complete sensor support claimed yet.

## Acceptance — 2026-11-29

Maintainer reported 11/12 functional checks passed after PR #20 compilation fix. GPU utilization matched Task Manager in the reported test, dedicated/shared memory, memory clock and GPU temperature worked; styles, refresh, presets, Win+D/editing, persistence and disable passed. Windows thermal zones displayed unavailable. Follow-up WMI ACPI query returned WBEM_E_NOT_SUPPORTED (0x8004100c); formatted and raw ThermalZoneInformation CIM classes existed but both returned zero instances. This supports marking thermal zones N/A on this machine (not proof that PDH works on a machine with actual thermal-zone readings). No CPU package sensor support claimed. Verified six-widget hardware benchmark documented in docs/performance.md.

## Second hardware configuration — 2026-11-30

Maintainer reports Windows thermal-zone widget displayed approximately 55°C on the work laptop (Intel Core i7-1355U, Windows 11 build 26200). This is a successful observation of thermal-zone rendering on a second machine, not a validated CPU package temperature or independently calibrated reading. The Ryzen desktop remains N/A for this source. No provider change is needed based on these observations.
