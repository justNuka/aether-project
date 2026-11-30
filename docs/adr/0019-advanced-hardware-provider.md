# ADR 0019 — Advanced hardware sensors: isolated feasibility probe

Status: Proposed; defer production integration until capability, licensing, privilege and lifecycle gates are satisfied.

## Context and sources

ADR 0014's documented Win32 counters cover GPU temperature/memory clock and Windows thermal zones, but neither establishes CPU package temperature. The maintainer's Ryzen desktop has no Windows thermal-zone instances; an Intel laptop reported approximately 55°C in a thermal zone, not a validated CPU package measurement. Desired future sensors include CPU package/CCD temperatures, core clocks, CPU/GPU power, fan RPM, GPU core clocks and physical storage temperature. Exact sensor coverage depends on hardware, driver and permissions.

Reviewed upstream stable LibreHardwareMonitor 0.9.6 (tag commit 3d331e3370efb858411f19511373eff65a218701) and pinned NuGet 0.9.6. The library exposes typed nullable ISensor.Value, SensorType, HardwareType and a device/subdevice hierarchy through a .NET library. Some sensors require elevated privileges, and PawnIO modules/device access are part of the upstream implementation. The library's MPL-2.0 license and third-party notices must be reviewed before redistribution, including the driver, modules, dependencies and binaries; public source availability alone is not redistribution clearance. Aether's own license/distribution ADR 0004 remains pending.

Upstream's legacy WMI interface is not dependable across recent releases (v0.9.5+ issue reports; no WMI provider files found in the v0.9.6 tree). Do not pin an obsolete hardware-access stack merely for its WMI namespace. The exact v0.9.6 HTTP server source validates a configured address against DNS host addresses and falls back to a wildcard listener if it does not match. It also exposes control/mutation endpoints, optional Basic Authentication, and permissive CORS on data responses. Connecting to 127.0.0.1 does not prove the server is listening exclusively on loopback. Further, the v0.9.6 JSON fields named RawValue use formatted strings, not necessarily invariant numeric values. Aether must not enable this HTTP server or rely on it as a read-only, local-only interface.

## Options and decision

| Approach | Benefits | Tradeoffs / decision |
| --- | --- | --- |
| Existing documented Windows APIs | No extra provider or driver; current Rust architecture | Keep as default; CPU package/CCD coverage insufficient |
| Legacy WMI | Separate user-installed application | Version-dependent provider, not selected |
| Built-in LHM HTTP | No .NET library inside Aether | Listener scope, control endpoints, CORS, authentication, formatting; do not enable or integrate by default |
| Embed LHM directly into Aether | Typed sensor data | .NET runtime interop, driver and fault/elevation coupling; reject for core |
| Optional independent .NET companion | Typed sensor data, separate lifecycle and fault/privilege boundary | Candidate after validation; extra process/runtime/memory, reviewed local transport and authorization needed |

Start with a standalone manually invoked CPU/GPU diagnostic using the exact upstream NuGet version, not a shipped companion. It only uses Open/Update/Close and read-only sensor properties at the API boundary, no control setters or provider installation. The underlying library can access hardware/driver/registers, wake devices or conflict with other monitors, so it is not guaranteed harmless. Additional motherboard/storage groups require explicit flags. Do not request or grant admin, install a driver or bypass endpoint protection through Aether. Managed device testing requires policy approval.

The probe returns bounded typed observations including nullable values and units, no raw device identifiers, hardware report, serial fields, network service or history. Warm up once, then take one snapshot. Do not map all temperature sensors to CPU package or conflate physical storage with logical volumes. No runtime configuration, permissions, workers, UI widgets or dependencies added to the main product. The probe is a source-only .NET project outside existing workspaces, with a pinned direct package and requested restore lockfile; the actual transitive lockfile must be generated and reviewed (not available in this environment). Do not distribute it as a released artifact or integrate it into the core CI until this is done.

## Production integration gates

- Validate exact CPU/GPU/CCD labels and units on the personal Ryzen and at least one approved second configuration. Preserve unknown/unavailable and separate sensor kinds; stable provider-specific selection IDs must be designed, not inferred from maxima or transient ordinal indexes.
- Review upstream package/dependency/driver licenses, signatures, vulnerabilities, hardware access and Windows security compatibility. Never require disabling Secure Boot, memory integrity, antivirus or anticheat; no bundled driver or elevated Aether.
- If approved, design an optional standard-user companion with explicit setup, a bounded local-only IPC protocol (e.g. inherited anonymous pipe for a child or ACL-protected named pipe for an independently started process), read-only snapshots and no generic control or arbitrary path/command API. A separately elevated helper would need a further explicit threat model and consent decision; it is not approved by this ADR.
- One shared collector, only on explicit demand; start with 2–5 s samples, bounded message size, freshness, cancellation, failure isolation and no logging of raw hardware IDs. Measure process-tree and separately attributable companion CPU/memory, warm-up, power and cleanup. Existing Aether-only benchmarks cannot claim the full cost of an independent provider.
- Test missing provider/driver, denied access, malformed/truncated data, stale data, sleep/resume, hardware changes, concurrent monitors, disable and clean/forced exit. Keep native sources available even if companion fails.

Decision: do not make advanced hardware provider support a blocker for the Dock. After feasibility review, defer the optional integration if the gates are not met; keep 0.2.2 native widget scope and existing budgets. No automatic installation or privileged service.

## Validation state

Source/API inspection completed. .NET SDK, Windows runtime and actual sensor access are unavailable in the research environment. Probe compilation, self-test, dependency restore/lock, hardware results and overhead are unverified. No new compatibility or performance claims.

References (pinned version where applicable):
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/README.md
- https://www.nuget.org/packages/LibreHardwareMonitorLib/0.9.6
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitor/Utilities/HttpServer.cs
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/ISensor.cs
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/PawnIo/PawnIo.cs
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/2143
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/THIRD-PARTY-NOTICES.txt
- https://github.com/namazso/PawnIO
