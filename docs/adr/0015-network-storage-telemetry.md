# ADR 0015 — Network and fixed-volume telemetry

Status: Accepted for explicit selection and storage on the tested laptop; original automatic selection failed. Revised automatic selection and combined storage presentation pending acceptance (ADR 0016).

## Network

Use documented GetIfTable2 / FreeMibTable with bounded enumeration of up to 512 non-loopback interface records. Read only interface GUID, local alias, type, status, index, aggregate 64-bit receive/transmit octet counters and link speeds. No packet capture, network requests, IP/MAC addresses, destinations, process traffic or SSIDs are collected for presentation. Select an explicit interface by canonical 32-character lowercase hexadecimal GUID, not its mutable interface index. Empty selection automatically chooses one connected Ethernet/Wi-Fi interface with the highest reported link speed (minimum of receive/transmit speed; unknown last). Virtual Ethernet may qualify; explicit selection is recommended for VPN or multiple active adapters. This is not a default-route detector or aggregate internet throughput.

Rates use checked counter deltas divided by actual monotonic elapsed seconds. Missing/reset counters, changed index, disconnected interfaces and gaps outside 0.1–15 seconds are unavailable; require a fresh baseline. A changed automatic selection emits an unavailable sample to separate histories. Link utilization is the larger directional rate divided by its reported link speed, converted from bytes to bits; it is an estimate, not measured physical medium airtime. Unknown link speeds leave the utilization visualization unavailable. Graphs use two histories of at most 60 delivered samples, shared adaptive power-of-two scale (minimum 1 KiB/s), solid download and dashed upload. Ring/bar display link utilization. Byte rates use binary units. Explicit missing/disconnected selections never silently select another interface.

## Storage

Enumerate drive letters via GetLogicalDrives and restrict to local fixed volumes (GetDriveTypeW). Persist an uppercase drive letter and colon only; default C:. Reject arbitrary paths and remote/removable volumes. Drive letters are not permanent device identities: a reassigned letter can refer to a different volume; mounted volumes without letters are outside scope. GetDiskFreeSpaceExW returns caller-visible capacity and caller-available bytes, which may reflect quotas. Used = total minus available. Use English PDH LogicalDisk wildcard counters for read/write bytes per second and 100 minus % Idle Time, clamped to 0–100%. Match the selected volume's instance, exclude _Total. Logical-volume busy time is not necessarily physical-drive utilization, especially across partitions, virtual disks or storage pools. A missing PDH counter does not discard capacity; unavailable readings display a dash. Choose capacity or activity as main graph/ring/bar metric; show used/total/free and read/write/activity in details. Physical disk selection, SMART, temperature and latency are deferred.

## Lifecycle and security

One additional process-wide bounded I/O worker, independent of GPU/thermal queries, shared by all healthy enabled network/storage widgets. Fastest requested 1/2/5-second refresh, selected volumes only, network enumeration only when requested; capacity is sampled with the selected cadence. PDH uses the existing capped formatted array reader; missing disk sources are retried every 30 seconds. Latest cached immutable snapshot, no unbounded history or queues in Rust; freshness expires after twice the cadence plus two seconds. A blocked provider call cannot be forcibly cancelled, and a process-wide guard prevents overlapping I/O workers during rapid changes. No I/O collector when neither kind is active. Parameterless settings-only device discovery is explicit, asynchronous and rejects concurrent jobs. Aliases/GUIDs are available only to settings; the renderer receives only selected numeric readings/status per widget ID plus a validated drive-letter label. No arbitrary path, counter path or executable arguments exposed to UI. Local configuration may contain interface GUIDs; do not include them in logs or benchmark exports. No dependency version changes, extra driver, network access, elevation or shell mutation.

Schema 1 retains optional selection fields, existing files load unchanged, older binaries reject new kinds. Preserve 20-widget limit and grouped surfaces. All widget editing/presets/naming remain applicable.

References:
- https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-getiftable2
- https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2
- https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw
- https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew
- https://learn.microsoft.com/en-us/troubleshoot/windows-server/performance/troubleshoot-performance-problems-in-windows

## Acceptance

Compare selected NIC rates against Task Manager using the same interface and units (bytes vs bits), then normal download/upload, disconnection/reconnect, multiple adapters and explicit selection. Compare fixed-volume capacity against Explorer, logical-disk rates against PerfMon on the same volume during ordinary file copy. Test missing counters and unavailable volumes without substituting zero, graph/ring/bar, 1/2/5 s refresh, French/English, save/restart, edit/presets, grouped focus and teardown. Measure matched layouts with and without I/O demand, note actual surfaces, widget mix and cadence. No new performance measurements claimed until tested.

## Acceptance — 2026-11-30

Maintainer reported 13/14 checks passed on Windows 11 build 26200, Intel Core i7-1355U (12 logical processors), 16,028 MiB RAM. Explicit Ethernet/Wi-Fi selection, traffic comparison, reconnect, volume discovery and capacity, read/write rates, activity, three styles, concurrent widgets, Win+D/editing, persistence and disable passed. Automatic network selection failed; exact symptom or adapter selected was not reported. Follow-up requests: combined capacity/activity storage tile and compact/expanded presentation. See ADR 0016. Verified seven-widget mixed benchmark recorded in docs/performance.md.
