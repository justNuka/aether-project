# Advanced sensor feasibility probe

Experimental developer-only console program. It is not part of the Cargo/pnpm workspaces, Aether installer, runtime, or normal Windows CI. No background integration is implemented. The exact upstream NuGet version is pinned to 0.9.6. A .NET 8 SDK is required. The initial restore needs NuGet access; subsequent runs can use the local cache. Generate and review the transitive packages.lock.json before any future distribution or production integration; the current research environment has no .NET SDK, so the lockfile, build and execution are not yet verified.

## Safety and scope

Run manually as a standard user on a machine where hardware-monitoring tools are permitted. Do not install a driver, request elevation, disable security protections or change firmware/anticheat settings for this experiment. In particular, do not test privileged hardware access on a managed work device without IT authorization. Close other low-level hardware monitoring utilities first if they contend for hardware resources. The probe calls the upstream library's Open/Update/Close methods and does not issue sensor control operations; the library itself can access low-level registers, buses or an already-installed driver, and devices can wake or contend. This is not a guarantee of harmless low-level operation. No automatic launch, network listener, fan control, voltage changes, service/driver installation or bundled upstream binaries.

## Run

From the repository root in PowerShell:

```powershell
dotnet --list-sdks
dotnet restore .\tools\hardware-probe\HardwareProbe.csproj
dotnet run --project .\tools\hardware-probe\HardwareProbe.csproj --no-restore -- --self-test
dotnet run --project .\tools\hardware-probe\HardwareProbe.csproj --no-restore -- --cpu --gpu
```

Only CPU is enabled when no category flags are provided. Explicitly include `--storage` or `--motherboard` on a suitable personal test machine if needed. No automatic retries or elevated relaunch. The self-test is normalization only and does not instantiate the hardware provider. Provider calls can block; stop the manual test if it hangs. The probe takes two passes separated by one second, outputs one JSON snapshot, and closes the library. It is not a throughput or freshness benchmark.

If saving a result, build first to avoid build output mixing with the JSON:

```powershell
dotnet build .\tools\hardware-probe\HardwareProbe.csproj -c Release --no-restore
dotnet .\tools\hardware-probe\bin\Release\net8.0-windows\HardwareProbe.dll --cpu --gpu |
    Set-Content -Encoding UTF8 .\hardware-probe-result.json
```

Review the output before sharing. It contains selected sensor labels, categories, local ordinal device numbers, units, finite numeric values or null, elevated status and elapsed time. It omits hostnames, raw device identifiers, hardware model/serial fields, reports, paths and sensor history. Labels are upstream-supplied and may still contain unexpected identifying text; redact as needed. Zero is distinct from null. No readings means unavailable, not zero temperature. Device ordinals are local to the run, not stable selection IDs. An unavailable value is not proof of missing hardware, and a non-null value is not proof of calibration. No automatic designation of CPU package/CCD sensors; compare exact labels against the trusted upstream application.

## Exit and status

Exit 0: valid report (complete, partial or unavailable); exit 1: provider or cleanup failure; exit 2: invalid arguments/non-Windows. Partial includes failed device operations or bounded traversal. Review status and missing values rather than using exit code alone. No fixture, build or actual sensor results are claimed until validated.

See [ADR 0019](../../docs/adr/0019-advanced-hardware-provider.md).
