# Changelog

Changes are recorded by development milestone. These entries are not public release announcements, Git tags, installer availability or claims of general Windows compatibility. The repository is still pre-alpha and the license decision is pending.

## 0.3.0 — Custom dock (development milestone, in progress)

- Independent opt-in launcher surface, separate versioned local configuration, display selection, order and opacity.
- Fixed Explorer and Windows Settings actions with a dock-only IPC capability and live caller/item validation.
- Runtime acceptance, benchmark verification, installed-app catalog and running-window integration remain pending. No public release.

## 0.2.2 — Widget expansion (development milestone)

### Added

- GPU utilization, dedicated/shared memory, memory clock and GPU/Windows thermal-zone temperature from demand-driven native telemetry (PRs #19–20).
- Network interface receive/transmit rates and bounded histories, explicit interface selection and routing-aware automatic selection (PRs #21–22).
- Fixed local volume capacity, free space, read/write rates and logical-volume activity; compact and expanded combined storage views.
- Windows GSMTC media sessions with local title/artist/album, bounded artwork, source selection, timeline, optional playback controls and seeking where supported (PR #23).
- Local timeline interpolation and faster publication after media commands; permanent progress track and stable command layout (PRs #24–25).
- Optional developer-only hardware feasibility probe with pinned LibreHardwareMonitor 0.9.6 and .NET 10; no runtime companion or driver installed (PR #26).

### Validation and limitations

- Native widget catalog comprises eight kinds: clock, CPU, RAM, GPU, temperature, network, storage and media; up to 20 configured instances. Hardware and application capability limits remain explicit.
- Reported targeted checks: GPU/thermal 11 passed and one source unavailable on the Ryzen test configuration; thermal-zone reading observed separately on an Intel laptop. Network/storage 13 passed and auto selection failed, followed by nine confirmed corrective checks and one untested multi-interface switch. Media initial acceptance 17 passed and one untested previous/next item; responsiveness 11/11 and layout polish 7/7 passed on reported configurations.
- Verified ten-widget passive-media laptop reference: one native surface, 125.932 MiB mean total private working set, 9.367 MiB native host, 0.266% mean CPU. The 100 MiB aggregate target is not met for that scenario. Preserve original budgets; further optimization deferred. See [performance references](docs/performance.md).
- Advanced CPU sensor provider deferred: standard-user probe completed, but CPU temperature, power and clocks were not usable. GPU values are plausible, not independently validated. See [ADR 0019](docs/adr/0019-advanced-hardware-provider.md).
- Closeout PR CI passed (run 46534623626). Full compatibility, installer, license, distribution, automatic topology handling and crash/sleep/fullscreen acceptance remain separate gates. No public binary release or version tag created.

## 0.2.1 — Widget engine performance and layout

- Destroy/recreate settings WebView on close/reopen; process-tree benchmark tooling.
- Bounded grouped surfaces, foreground-event wakeups and runtime-verified benchmark diagnostics.
- Expanded capacity to 20 widgets, shared timers, all-display overview, custom names and edge-layout presets.
- Measured grouped-versus-individual improvements in matched six-widget scenario and scaling at 6/10/20 widgets. See ADRs 0009–0013.

## 0.2.0 — Widget engine prototype

- Persistent local layouts, clock, CPU and RAM widgets, shared native metrics, editing on the desktop, graph/ring/bar styles and refresh options.
- Preserve safe independent overlay behavior and scoped settings/editing capabilities.

## 0.1.x — Desktop integration prototype

- Single-instance tray lifecycle, monitor enumeration, preview surface and four display modes.
- Removed unsuccessful Explorer cross-process parenting experiment; independent owned windows with best-effort desktop foreground recovery.

## 0.0.1 — Foundation

- Rust/Tauri/React workspace, bilingual settings, local preferences, CI, project documentation and non-invasive integration principles.
