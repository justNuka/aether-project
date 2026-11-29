#requires -Version 5.1
<#
.SYNOPSIS
Measure the attributable Aether process tree without elevation or changing it.
.DESCRIPTION
Run against an already started instance. Samples are aggregate private working
set, private bytes, and normalized CPU. Unattributable/shared processes and
process churn are limitations; no command lines, paths or process IDs exported.
#>
[CmdletBinding()]
param(
    [ValidateRange(0, 2147483647)][int]$RootProcessId = 0,
    [ValidateRange(0, 600)][int]$SettleSeconds = 60,
    [ValidateRange(1, 3600)][int]$DurationSeconds = 120,
    [ValidateRange(1, 60)][int]$IntervalSeconds = 2,
    [ValidateSet('Open', 'Closed', 'Unknown')][string]$SettingsState = 'Unknown',
    [ValidateRange(-1, 20)][int]$WidgetCount = -1,
    [ValidateSet('Release', 'Debug', 'Unknown')][string]$BuildKind = 'Unknown',
    [string]$Scenario = 'manual',
    [string]$Commit = 'unknown',
    [string]$Notes = '',
    [string]$OutputDirectory = (Join-Path ([IO.Path]::GetTempPath()) 'AetherBenchmarks'),
    [ValidateSet('Individual', 'Grouped', 'Unknown')][string]$Renderer = 'Unknown',
    [switch]$IncludeGpu,
    [switch]$AllowUnverified,
    [switch]$SelfTest
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-Identity($Process) {
    return ('{0}:{1}' -f $Process.ProcessId, ([datetime]$Process.CreationDate).Ticks)
}

function Get-Tree($Processes, $Root) {
    $members = @{}
    $members[[int]$Root.ProcessId] = $Root
    do {
        $changed = $false
        foreach ($process in $Processes) {
            $processId = [int]$process.ProcessId
            $parentId = [int]$process.ParentProcessId
            if (-not $members.ContainsKey($processId) -and $members.ContainsKey($parentId)) {
                # Reject stale parent PID references after PID reuse.
                if ([datetime]$process.CreationDate -ge [datetime]$members[$parentId].CreationDate) {
                    $members[$processId] = $process
                    $changed = $true
                }
            }
        }
    } while ($changed)
    return @($members.Values)
}

function Get-Statistics($Values) {
    $sorted = @($Values | Where-Object { $null -ne $_ } | Sort-Object)
    if ($sorted.Count -eq 0) {
        return [ordered]@{ Count = 0; Mean = $null; P95 = $null; Max = $null }
    }
    $index = [int][Math]::Ceiling(0.95 * $sorted.Count) - 1
    return [ordered]@{
        Count = $sorted.Count
        Mean = [Math]::Round(($sorted | Measure-Object -Average).Average, 3)
        P95 = [Math]::Round([double]$sorted[$index], 3)
        Max = [Math]::Round([double]$sorted[-1], 3)
    }
}

function Get-NormalizedCpu($Previous, $Current, [int]$LogicalProcessors) {
    if ($Previous.Count -eq 0 -or $Previous.Count -ne $Current.Count) { return $null }
    $sum = 0.0
    foreach ($key in $Current.Keys) {
        if (-not $Previous.ContainsKey($key)) { return $null }
        $before = $Previous[$key]
        $after = $Current[$key]
        $timeDelta = [double]($after.Time - $before.Time)
        $cpuDelta = [double]($after.Cpu - $before.Cpu)
        if ($timeDelta -le 0 -or $cpuDelta -lt 0) { return $null }
        $sum += 100.0 * $cpuDelta / $timeDelta / $LogicalProcessors
    }
    return [Math]::Round($sum, 3)
}

function Get-MemoryMiB($Rows, [string]$Property) {
    if (@($Rows | Where-Object { $null -eq $_.$Property }).Count -gt 0) { return $null }
    if ($Rows.Count -eq 0) { return 0.0 }
    return [Math]::Round([double](($Rows | Measure-Object -Property $Property -Sum).Sum) / 1MB, 3)
}

function Read-Runtime($Path, $Root) {
    # The writer replaces the file atomically. Retry a brief sharing conflict.
    $state = $null
    for ($attempt = 0; $attempt -lt 3; $attempt++) {
        try {
            $state = Get-Content -LiteralPath $Path -Raw -ErrorAction Stop | ConvertFrom-Json -ErrorAction Stop
            break
        } catch {
            if ($attempt -lt 2) { Start-Sleep -Milliseconds 25 }
        }
    }
    if ($null -eq $state) { return $null }
    $created = ([DateTimeOffset]([datetime]$Root.CreationDate)).ToUnixTimeMilliseconds()
    $now = ([DateTimeOffset]::UtcNow).ToUnixTimeMilliseconds()
    if ($state.schemaVersion -ne 1 -or $state.processId -ne $Root.ProcessId -or
        $state.startedUnixMs -lt ($created - 2000) -or $state.startedUnixMs -gt ($created + 30000) -or
        $state.observedUnixMs -lt $state.startedUnixMs -or
        $state.observedUnixMs -lt ($now - 8000) -or $state.observedUnixMs -gt ($now + 2000)) {
        return $null
    }
    return $state
}

function Assert-Runtime($Runtime, [int]$ExpectedWidgets, [string]$ExpectedSettings, [string]$ExpectedRenderer) {
    $w = $Runtime.widgets
    if (-not $w.loaded -or $null -eq $Runtime.restoreAttemptMs -or $w.editing -or
        $w.errorCount -ne 0 -or $Runtime.previewWindows -ne 0) {
        throw 'Runtime not ready, editing, preview enabled or widget errors present. Correct the scenario before measuring.'
    }
    if ($w.activeWidgets -ne $w.enabledWidgets -or $w.shownWidgets -ne $w.enabledWidgets -or
        $w.clickThroughWidgets -ne $w.enabledWidgets -or
        ($w.enabledWidgets -gt 0 -and $w.liveSurfaces -lt 1) -or
        $w.liveSurfaces -gt $w.enabledWidgets -or
        ($w.individualRenderer -and $w.liveSurfaces -ne $w.enabledWidgets)) {
        throw "Widget mismatch: enabled=$($w.enabledWidgets), active=$($w.activeWidgets), shown=$($w.shownWidgets), click-through=$($w.clickThroughWidgets), surfaces=$($w.liveSurfaces)."
    }
    if ($ExpectedWidgets -ge 0 -and $w.enabledWidgets -ne $ExpectedWidgets) {
        throw "Expected $ExpectedWidgets enabled widgets; runtime reports $($w.enabledWidgets)."
    }
    if (($ExpectedSettings -eq 'Closed' -and $Runtime.settingsWindow) -or
        ($ExpectedSettings -eq 'Open' -and (-not $Runtime.settingsWindow -or -not $Runtime.settingsVisible))) {
        throw "Settings state does not match $ExpectedSettings."
    }
    if (($ExpectedRenderer -eq 'Individual' -and -not $w.individualRenderer) -or
        ($ExpectedRenderer -eq 'Grouped' -and $w.individualRenderer)) {
        throw "Renderer does not match $ExpectedRenderer. Quit and relaunch with the appropriate environment."
    }
}

function Get-RuntimeSignature($Runtime) {
    return ('{0}:{1}:{2}:{3}:{4}:{5}:{6}' -f $Runtime.widgets.layoutFingerprint,
        $Runtime.widgets.enabledWidgets, $Runtime.widgets.liveSurfaces,
        $Runtime.widgets.individualRenderer, $Runtime.settingsWindow,
        $Runtime.settingsVisible, $Runtime.restoreAttemptMs)
}

function Get-GpuSample($Tree) {
    $ids = @{}
    foreach ($process in $Tree) { $ids[[int]$process.ProcessId] = $true }
    $engineSum = $null
    $dedicated = $null
    $shared = $null
    try {
        $counters = @(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Property Name, UtilizationPercentage)
        $sum = 0.0
        foreach ($counter in $counters) {
            if ($counter.Name -match '^pid_(\d+)_' -and $ids.ContainsKey([int]$Matches[1])) {
                $sum += [double]$counter.UtilizationPercentage
            }
        }
        $engineSum = [Math]::Round($sum, 3)
    } catch { <# provider unavailable: retain null #> }
    try {
        $counters = @(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Property Name, DedicatedUsage, SharedUsage)
        $d = 0.0
        $s = 0.0
        foreach ($counter in $counters) {
            if ($counter.Name -match '^pid_(\d+)_' -and $ids.ContainsKey([int]$Matches[1])) {
                $d += [double]$counter.DedicatedUsage
                $s += [double]$counter.SharedUsage
            }
        }
        $dedicated = [Math]::Round($d / 1MB, 3)
        $shared = [Math]::Round($s / 1MB, 3)
    } catch { <# provider unavailable: retain null #> }
    return @{ EngineSum = $engineSum; DedicatedMiB = $dedicated; SharedMiB = $shared }
}

if ($SelfTest) {
    $now = [datetime]'2026-01-01T00:00:00'
    $root = [pscustomobject]@{ ProcessId = 1; ParentProcessId = 0; CreationDate = $now }
    $child = [pscustomobject]@{ ProcessId = 2; ParentProcessId = 1; CreationDate = $now.AddSeconds(1) }
    $grandchild = [pscustomobject]@{ ProcessId = 3; ParentProcessId = 2; CreationDate = $now.AddSeconds(2) }
    $unrelated = [pscustomobject]@{ ProcessId = 4; ParentProcessId = 1; CreationDate = $now.AddSeconds(-1) }
    $tree = @(Get-Tree @($grandchild, $unrelated, $root, $child) $root)
    if ($tree.Count -ne 3 -or 4 -in $tree.ProcessId) { throw 'Tree self-test failed' }
    $stats = Get-Statistics @(1, 2, 3, 4, 5)
    if ($stats.Mean -ne 3 -or $stats.P95 -ne 5) { throw 'Statistics self-test failed' }
    $previous = @{ a = @{ Cpu = 0L; Time = 100L } }
    $current = @{ a = @{ Cpu = 50L; Time = 200L } }
    if ((Get-NormalizedCpu $previous $current 4) -ne 12.5) { throw 'CPU self-test failed' }
    if ($null -ne (Get-NormalizedCpu $previous @{ b = $current.a } 4)) { throw 'Churn self-test failed' }
    $memory = @([pscustomobject]@{ Bytes = 2MB }, [pscustomobject]@{ Bytes = 3MB })
    if ((Get-MemoryMiB $memory 'Bytes') -ne 5) { throw 'Memory self-test failed' }
    if ($null -ne (Get-MemoryMiB @([pscustomobject]@{ Bytes = $null }) 'Bytes')) { throw 'Missing memory self-test failed' }
    $runtime = [pscustomobject]@{
        restoreAttemptMs = 100; settingsWindow = $false; settingsVisible = $false; previewWindows = 0
        widgets = [pscustomobject]@{
            loaded = $true; editing = $false; errorCount = 0; enabledWidgets = 6
            activeWidgets = 6; shownWidgets = 6; clickThroughWidgets = 6; liveSurfaces = 2
            individualRenderer = $false; layoutFingerprint = 'sample'
        }
    }
    Assert-Runtime $runtime 6 'Closed' 'Grouped'
    $rejected = $false
    try { Assert-Runtime $runtime 0 'Closed' 'Grouped' } catch { $rejected = $true }
    if (-not $rejected) { throw 'Runtime count validation self-test failed' }
    $runtime.widgets.shownWidgets = 0
    $rejected = $false
    try { Assert-Runtime $runtime 6 'Closed' 'Grouped' } catch { $rejected = $true }
    if (-not $rejected) { throw 'Runtime shown validation self-test failed' }
    $runtime.widgets.shownWidgets = 6
    $rejected = $false
    try { Assert-Runtime $runtime 6 'Closed' 'Individual' } catch { $rejected = $true }
    if (-not $rejected) { throw 'Runtime renderer validation self-test failed' }
    $rejected = $false
    try { Assert-Runtime $runtime 6 'Open' 'Grouped' } catch { $rejected = $true }
    if (-not $rejected) { throw 'Runtime settings validation self-test failed' }
    Write-Host 'Benchmark calculation and scenario validation self-tests passed.'
    return
}

if ($env:OS -ne 'Windows_NT') { throw 'This benchmark requires Windows.' }
if ($DurationSeconds -lt $IntervalSeconds) { throw 'Duration must be at least one interval.' }
$os = Get-CimInstance -ClassName Win32_OperatingSystem -Property Caption, Version, BuildNumber
$computer = Get-CimInstance -ClassName Win32_ComputerSystem -Property NumberOfLogicalProcessors, TotalPhysicalMemory
$logical = [int]$computer.NumberOfLogicalProcessors
if ($logical -lt 1) { throw 'Could not determine the logical processor count.' }
$processors = @(Get-CimInstance -ClassName Win32_Processor -Property Name | ForEach-Object { $_.Name.Trim() } | Select-Object -Unique)
function Get-Processes {
    Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId, CreationDate, Name
}
$initial = @(Get-Processes)
$roots = @($initial | Where-Object { $_.Name -eq 'aether-desktop.exe' -and ($RootProcessId -eq 0 -or $_.ProcessId -eq $RootProcessId) })
if ($roots.Count -ne 1) { throw 'Start exactly one Aether instance or specify its -RootProcessId.' }
$root = $roots[0]
$rootKey = Get-Identity $root
Write-Host "Aether PID $($root.ProcessId). Settling for $SettleSeconds seconds; keep the scenario unchanged."
if ($SettleSeconds -gt 0) { Start-Sleep -Seconds $SettleSeconds }

$runtimePath = Join-Path $env:APPDATA 'com.aetherproject.desktop\benchmark-state.json'
$runtime = Read-Runtime $runtimePath $root
$runtimeVerified = $null -ne $runtime
if (-not $runtimeVerified -and -not $AllowUnverified) {
    throw 'No fresh runtime diagnostics. Quit Aether and relaunch with $env:AETHER_BENCHMARK = "1". For older builds only, use -AllowUnverified.'
}
$signature = $null
if ($runtimeVerified) {
    Assert-Runtime $runtime $WidgetCount $SettingsState $Renderer
    $signature = Get-RuntimeSignature $runtime
    Write-Host "Verified: $($runtime.widgets.enabledWidgets) widgets, $($runtime.widgets.liveSurfaces) native surfaces."
} else {
    Write-Warning 'Unverified runtime: widget count, settings and renderer are declarations only.'
}

$rows = [System.Collections.Generic.List[object]]::new()
$previous = @{}
$clock = [Diagnostics.Stopwatch]::StartNew()
$startedUtc = [datetime]::UtcNow.ToString('o')
$sampleNumber = 0
do {
    $processes = @(Get-Processes)
    $currentRoot = @($processes | Where-Object { $_.ProcessId -eq $root.ProcessId })
    if ($currentRoot.Count -ne 1 -or (Get-Identity $currentRoot[0]) -ne $rootKey) {
        throw 'Aether exited or restarted during the measurement; repeat the scenario.'
    }
    if ($runtimeVerified) {
        $runtime = Read-Runtime $runtimePath $currentRoot[0]
        if ($null -eq $runtime) { throw 'Runtime diagnostics became stale or unavailable; repeat the benchmark.' }
        Assert-Runtime $runtime $WidgetCount $SettingsState $Renderer
        if ((Get-RuntimeSignature $runtime) -ne $signature) {
            throw 'Runtime layout, surface count or settings state changed during the measurement.'
        }
    }
    $tree = @(Get-Tree $processes $currentRoot[0])
    $perf = @{}
    foreach ($counter in (Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PrivateBytes, PercentProcessorTime, Timestamp_Sys100NS)) {
        if ($counter.IDProcess -gt 0) { $perf[[int]$counter.IDProcess] = $counter }
    }
    # Cross-check the process identity after querying counters so a recycled PID
    # does not silently get counted as the original child.
    $verified = @{}
    foreach ($process in (Get-Processes)) {
        $verified[[int]$process.ProcessId] = Get-Identity $process
    }
    $current = @{}
    $details = @(
        foreach ($process in $tree) {
            $processId = [int]$process.ProcessId
            $key = Get-Identity $process
            $kind = if ($processId -eq $root.ProcessId) { 'Host' } elseif ($process.Name -eq 'msedgewebview2.exe') { 'WebView2' } else { 'Other' }
            $counter = $perf[$processId]
            $valid = $null -ne $counter -and $verified.ContainsKey($processId) -and $verified[$processId] -eq $key
            $privateWorkingSet = $null
            $privateBytes = $null
            if ($valid) {
                $privateWorkingSet = $counter.WorkingSetPrivate
                $privateBytes = $counter.PrivateBytes
                if ($null -ne $counter.PercentProcessorTime -and $null -ne $counter.Timestamp_Sys100NS) {
                    $current[$key] = @{ Cpu = [decimal]$counter.PercentProcessorTime; Time = [decimal]$counter.Timestamp_Sys100NS }
                }
            }
            [pscustomobject]@{ Kind = $kind; PrivateWorkingSet = $privateWorkingSet; PrivateBytes = $privateBytes }
        }
    )
    $hostRows = @($details | Where-Object Kind -eq 'Host')
    $webRows = @($details | Where-Object Kind -eq 'WebView2')
    $otherRows = @($details | Where-Object Kind -eq 'Other')
    $cpu = if ($current.Count -eq $tree.Count) { Get-NormalizedCpu $previous $current $logical } else { $null }
    $previous = if ($current.Count -eq $tree.Count) { $current } else { @{} }
    if ($WidgetCount -gt 0 -and $webRows.Count -eq 0) {
        throw 'No attributable WebView2 processes despite a nonzero declared widget count. Verify the widgets are rendered and retry.'
    }
    $gpu = @{ EngineSum = $null; DedicatedMiB = $null; SharedMiB = $null }
    if ($IncludeGpu -and $current.Count -eq $tree.Count) {
        $gpu = Get-GpuSample $tree
    }
    $rows.Add([pscustomobject][ordered]@{
        Sample = $sampleNumber
        ElapsedSeconds = [Math]::Round($clock.Elapsed.TotalSeconds, 3)
        ProcessCount = $tree.Count
        WebViewProcessCount = $webRows.Count
        OtherProcessCount = $otherRows.Count
        MissingMemoryCount = @($details | Where-Object { $null -eq $_.PrivateWorkingSet -or $null -eq $_.PrivateBytes }).Count
        HostPrivateWorkingSetMiB = Get-MemoryMiB $hostRows 'PrivateWorkingSet'
        WebViewPrivateWorkingSetMiB = Get-MemoryMiB $webRows 'PrivateWorkingSet'
        OtherPrivateWorkingSetMiB = Get-MemoryMiB $otherRows 'PrivateWorkingSet'
        TotalPrivateWorkingSetMiB = Get-MemoryMiB $details 'PrivateWorkingSet'
        HostPrivateBytesMiB = Get-MemoryMiB $hostRows 'PrivateBytes'
        WebViewPrivateBytesMiB = Get-MemoryMiB $webRows 'PrivateBytes'
        TotalPrivateBytesMiB = Get-MemoryMiB $details 'PrivateBytes'
        CpuPercent = $cpu
        ActiveWidgets = if ($runtimeVerified) { $runtime.widgets.activeWidgets } else { $null }
        NativeSurfaces = if ($runtimeVerified) { $runtime.widgets.liveSurfaces } else { $null }
        GpuEnginePercentSum = $gpu.EngineSum
        GpuDedicatedMiB = $gpu.DedicatedMiB
        GpuSharedMiB = $gpu.SharedMiB
    })
    $sampleNumber++
    if ($clock.Elapsed.TotalSeconds -ge $DurationSeconds) { break }
    # Schedule against elapsed time, avoiding a growing drift from CIM overhead.
    $delay = [Math]::Min($DurationSeconds, $sampleNumber * $IntervalSeconds) - $clock.Elapsed.TotalSeconds
    if ($delay -gt 0) { Start-Sleep -Milliseconds ([int][Math]::Ceiling($delay * 1000)) }
} while ($true)

$summary = [ordered]@{
    SchemaVersion = 2
    RuntimeVerified = $runtimeVerified
    Renderer = if ($runtimeVerified) { if ($runtime.widgets.individualRenderer) { 'Individual' } else { 'Grouped' } } else { $Renderer }
    ObservedWidgets = if ($runtimeVerified) { $runtime.widgets.activeWidgets } else { $null }
    ObservedSurfaces = if ($runtimeVerified) { $runtime.widgets.liveSurfaces } else { $null }
    LayoutFingerprint = if ($runtimeVerified) { $runtime.widgets.layoutFingerprint } else { $null }
    RestoreAttemptMs = if ($runtimeVerified) { $runtime.restoreAttemptMs } else { $null }
    GpuRequested = [bool]$IncludeGpu
    GpuAttribution = 'Sum of descendant PID engine percentages (can exceed 100%) and per-process dedicated/shared usage (may double count shared allocations); DWM excluded; unavailable counters are null.'
    StartedUtc = $startedUtc
    Scenario = $Scenario
    Commit = $Commit
    BuildKind = $BuildKind
    SettingsState = $SettingsState
    WidgetCount = $WidgetCount
    Notes = $Notes
    Windows = "$($os.Caption) $($os.Version) (build $($os.BuildNumber))"
    CpuModels = $processors
    LogicalProcessors = $logical
    SystemRamMiB = [Math]::Round([double]$computer.TotalPhysicalMemory / 1MB)
    SettleSeconds = $SettleSeconds
    RequestedDurationSeconds = $DurationSeconds
    RequestedIntervalSeconds = $IntervalSeconds
    ActualDurationSeconds = [Math]::Round($clock.Elapsed.TotalSeconds, 3)
    SampleCount = $rows.Count
    SamplesWithMissingMemory = @($rows | Where-Object MissingMemoryCount -gt 0).Count
    Attribution = 'Current descendants only; shared or reparented WebView processes may be omitted. CPU samples with churn/missing counters excluded.'
    Metrics = [ordered]@{}
}
foreach ($column in @('ProcessCount', 'WebViewProcessCount', 'HostPrivateWorkingSetMiB', 'WebViewPrivateWorkingSetMiB', 'TotalPrivateWorkingSetMiB', 'HostPrivateBytesMiB', 'WebViewPrivateBytesMiB', 'TotalPrivateBytesMiB', 'CpuPercent', 'ActiveWidgets', 'NativeSurfaces', 'GpuEnginePercentSum', 'GpuDedicatedMiB', 'GpuSharedMiB')) {
    $summary.Metrics[$column] = Get-Statistics @($rows | ForEach-Object { $_.$column })
}

$null = New-Item -ItemType Directory -Path $OutputDirectory -Force
$stem = 'aether-{0}-{1}' -f ([datetime]::UtcNow.ToString('yyyyMMdd-HHmmss')), ([guid]::NewGuid().ToString('N').Substring(0, 8))
$csv = Join-Path $OutputDirectory "$stem.csv"
$json = Join-Path $OutputDirectory "$stem.json"
$rows | Export-Csv -LiteralPath $csv -NoTypeInformation -Encoding UTF8
$summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $json -Encoding UTF8
Write-Host "CSV:  $csv"
Write-Host "JSON: $json"
$summary.Metrics.GetEnumerator() | ForEach-Object {
    [pscustomobject]@{ Metric = $_.Key; Samples = $_.Value.Count; Mean = $_.Value.Mean; P95 = $_.Value.P95; Max = $_.Value.Max }
} | Format-Table -AutoSize
