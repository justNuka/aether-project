# Development

## Current status

The 0.2.2 development milestone completes the native widget feature scope (eight kinds, up to 20 configured instances), with targeted acceptance and benchmark limitations documented in the changelog. The next feature milestone is the independent 0.3.0 dock. Installers and persistent shell changes are not implemented. The Windows build must be validated by CI and an interactive smoke test.

## Windows prerequisites

- Git, Node.js 24 LTS, pnpm 10.11.0.
- Rust stable MSVC toolchain with rustfmt and Clippy.
- Visual Studio Build Tools with Desktop development with C++ and Windows SDK.
- Microsoft Edge WebView2 Runtime.

See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and [Rust installation](https://www.rust-lang.org/tools/install).

```powershell
git clone https://github.com/justNuka/aether-project.git
cd aether-project
git switch dev
npm install --global pnpm@10.11.0
rustup toolchain install stable --profile minimal --component rustfmt --component clippy
pnpm install
pnpm dev
```

Run commands on the branch containing the changes. CI uses the committed pnpm and Cargo lockfiles with frozen/locked resolution. After deliberate dependency changes, update and commit the corresponding lockfile. CI disables automatic setup-node package-manager caching because pnpm is installed in the next step.

## Commands from the root

| Command | Purpose |
| --- | --- |
| `pnpm dev` | Run Tauri with Vite HMR |
| `pnpm dev:web` | Browser-only preview; native status unavailable |
| `pnpm build` | Release executable (no installer) |
| `pnpm build:web` | Typecheck and build static frontend |
| `pnpm typecheck` | TypeScript strict checks |
| `pnpm lint` | ESLint |
| `pnpm test` | Vitest unit tests |
| `pnpm format` | Format web source with Prettier |
| `pnpm format:check` | Check web formatting |
| `cargo fmt --all -- --check` | Rust formatting |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Rust lint |
| `cargo test --locked --workspace` | Rust tests |

Build the frontend before running standalone Rust tests/lint if required by the Tauri context generator. The release executable is under target/release/aether-desktop.exe. No installer or signed distribution yet.

## Smoke test on Windows

Start with `pnpm dev`. Verify that the settings window opens, the native engine reports connected and version 0.2.2, the platform is windows, shell changes and telemetry are disabled. Change language and theme, close/reopen and verify local preferences persist. Test system theme changes, keyboard navigation and window resizing. Close settings and verify the process and tray remain available; left-click the tray and verify settings reopens. Launch a second instance and verify it opens existing settings instead of starting another host. Compare reported monitor resolution, work area and DPI against Windows Display Settings (DPI is diagnostic and may depend on awareness). Select Desktop (overlay), enable the preview and note its effective mode. Attachment to Explorer must be No. Test Win+D twice, verify the preview returns on the desktop within two seconds, click through to underlying icons and confirm normal windows cover it. Test background, normal and always-on-top modes, switching and removing the preview. Restart Explorer manually only as an explicit recovery test, then refresh diagnostics and check that the preview remains available or recovers. For regression reports, record requested and effective modes plus the native diagnostic snapshot after Win+D and Explorer restart. Test click-through with the small preview overlapping an application, not the interactive settings window itself. Check that tray Quit returns the dev process to the shell on the first attempt and note any remaining tray/WebView2 warnings. The expected result is not yet validated on real Windows. Disconnect/reconnect a monitor and refresh; recreate the preview after topology changes. Test mixed DPI, negative positions, Win+D, fullscreen, sleep and Explorer restart. Quit through the tray and confirm all Aether windows and processes disappear and native desktop/taskbar state is unchanged. Forced termination should also leave the native desktop unchanged. In browser-only preview, confirm native engine is unavailable rather than a simulated connected state.

## Conventions

English code/docs, TypeScript strict mode, Rust 2024, stable supported dependencies and small PRs. Localized interface English/French, accessible keyboard navigation and reduced-motion support. Windows CI validates compilation and automated checks; real Windows sessions are required for desktop behavior. No secrets in public PR workflows.

### Desktop overlay regression

Test with Wallpaper Engine running, then fully exited if necessary. Verify visible rendering on the uncovered desktop, no repeated focus loss, applications covering the overlay, repeated Win+D with recovery, and correct click-through. The desktop foreground flag is advisory; the expected attached flag is false. Retest Background, Normal, Always on top and tray Quit. Record Windows build and actual terminal messages if any test fails.

### 0.1.2 acceptance and remaining Show desktop issue

Manual tester confirmed visible independent overlay, application occlusion, click-through, no repeated focus loss, coexistence with Wallpaper Engine, Explorer restart and tray Quit. The preview still disappears on the first Win+D and returns only on the second. Do not treat visibility while Show desktop is active as validated. This is an observed limitation of the current overlay, not evidence of actual HWND minimization.

To distinguish minimization/hidden style from occlusion, activate Desktop (overlay), focus an application, press Win+D, wait five seconds without changing focus, then press Win+D again and wait five seconds. Collect the terminal lines beginning with `desktop state (foreground, visible, minimized, shown)`. They log changed boolean tuples only, with no window titles or third-party content. A visible native HWND can still be occluded. Repeat once with Wallpaper Engine if desired. No renderer changes are included in this diagnostic patch.

### Adaptive Desktop Z-order follow-up

With Desktop enabled, focus VS Code, press Win+D and wait five seconds, then press Win+D again and wait five seconds. Repeat three times. Collect the changed `desktop state (foreground, visible, minimized, shown, topmost)` lines. The expected foreground/topmost pairs are (false,false) → (true,true) → (false,false), after a short transition; the preview should render on the desktop and be covered by the application on return. Verify focus does not flicker, click-through still works, and Wallpaper Engine remains compatible. Also focus an application on the second monitor while the desktop is uncovered on the first; document any temporary overlay or visibility issue. Confirm the other modes and tray exit still work. The overlay must never intentionally retain topmost when an application is foreground in Desktop mode.

### Desktop Z-order ownership regression

The adaptive experiment detected shell foreground correctly but the native topmost flag stayed false throughout the observed Win+D transitions. A competing Tao always-on-bottom builder flag was still set on Desktop windows. Remove that flag only for Desktop; its native controller owns the Z-order. Background, Normal and Always on top retain their previous construction and presentation. Log the requested native order and the immediate observed style after each Desktop presentation. Retry at most three mismatches per foreground interval; stop promoting until the next interval if rejected, and attempt removal if lowering is rejected. Manual test: focus VS Code, press Win+D, wait five seconds, press Win+D again, wait five seconds. Capture both `desktop order applied` and `desktop state` lines. The expected stable native topmost values are false → true → false. This is not yet proof that the overlay is actually composited.

### Adaptive Desktop acceptance result

The PR #9 follow-up passed all eight manual checks: activation, application occlusion, first/second/third Win+D, no focus loss, click-through, and tray Quit. The native trace confirmed successful Bottom → Top → Bottom transitions after removing the competing Tao always-on-bottom builder flag. Native visibility stayed true and minimization false at sampled states. A brief visual disappearance during Win+D remains observable before the overlay returns and stays visible. This is acceptable for the prototype, not a guarantee of seamless shell composition. Keep the 250 ms Desktop-only polling interval for now; consider an out-of-context foreground WinEvent hook with bounded dispatch and polling fallback if transition latency warrants it. Do not change the validated rendering path as part of this acceptance patch. Real multi-monitor and fullscreen compatibility beyond the reported tests remains open.

## Widget engine smoke test

1. In Settings > Widgets, add a clock; save and apply. Hide settings, then verify the clock appears on the selected monitor. Test the four display modes, repeated Win+D, click-through and absence of focus loss.
2. Drag the clock in the layout diagram and resize with its lower-right handle. Adjust coordinates, size, opacity, color, language, 12/24-hour mode, seconds and date. Verify changes are applied only on Save and apply.
3. Duplicate, disable, re-enable and remove widgets; save after each change. Verify unchanged instances do not get recreated. Confirm the catalog stops at six instances.
4. Select a second display and test negative virtual coordinates, mixed DPI and a missing display. On a disconnected screen, Save and apply should clamp to an available work area without changing the saved monitor ID; reconnect and apply again.
5. Close settings, reopen from tray, and verify the clocks continue running. Quit, relaunch and verify saved enabled instances are restored without opening the editor. Quit again and verify no Aether widget windows remain.
6. Test a corrupt widgets.json only in a disposable test profile or after backing up the original. Confirm loading reports an error rather than replacing the file; restore the backup before continuing.
7. Measure the process tree with zero, one, three and six widgets, settings shown/hidden, and seconds enabled/disabled. Do not claim the performance budget is met until measured.

Layout is stored under the per-user Tauri application data directory (normally %APPDATA%\\com.aetherproject.desktop\\widgets.json on Windows). It uses a versioned JSON document and same-directory temporary-file replacement. Direct desktop drag editing and system metrics are not included in this slice.

## CPU/RAM and direct desktop editing regression

The previous clock-only slice passed all 19 reported manual checks. Re-run core clock regression after updating and confirm the saved layout opens with default metric options (no migration necessary).

1. Add CPU and RAM, apply, compare idle/load trends with Task Manager. The CPU first sample is unavailable until a delta is available; RAM reports used/total physical GiB and available memory. Test 1, 2 and 5 second refresh and graph/ring/bar, duplicate and remove each metric widget. Check for stale values and ensure no collection while all metric widgets are disabled.
2. Save the normal layout, enter Edit on desktop, move a clock using its Move handle and resize using the bottom-right handle. Move a metric widget onto the secondary screen, including negative desktop coordinates. Save positions and exit. Verify selected display, geometry and the 16 px snap on commit. Repeat with snap disabled. Small rounding/visible border differences are possible with mixed DPI.
3. Enter again, move a widget, cancel, and confirm saved layout/normal Z-order and click-through are restored. Repeat while closing settings with X; reopen settings from the tray and confirm editing is off. Quit from tray during edit mode and check that no windows or processes remain. Relaunch and confirm unsaved editing changes were not persisted.
4. Repeat Win+D with a clock, CPU and RAM; confirm noninteractive normal overlays, mode behavior, and focus stability. Restart Explorer only as an explicit test. Measure process-tree RAM and CPU at idle with zero/one/three/six widgets, including clock-only and CPU/RAM, before raising the six-instance limit.

The 16 px grid is applied on Save, not while dragging. CPU is processor time, not necessarily identical to Task Manager's displayed CPU utility. GetSystemTimes is processor-group limited on systems with >64 logical processors. Direct editing uses temporary interactive windows, so normal desktop click-through is intentionally disabled only for them during the edit session.

## Widget overview and recovery regression

The maintainer reported 21/21 targeted checks passing for PR #12, including CPU/RAM monitoring, direct desktop edit, persistence and cancel-on-close. A RAM widget nevertheless occasionally disappeared after clicking through it; native logs showed repeated Top requests with topmost=false. The previous recovery budget destroyed a widget after three consecutive mismatches, regardless of direction. This is a likely explanation, not proof of why Windows rejected promotion.

- Verify the diagram shows every monitor in its relative virtual-desktop arrangement and all configured widgets, including disabled instances and missing-display fallbacks. Select a widget via its tile or the existing list, drag/resize on its screen, then Save and apply. Move between screens via the screen selector or direct desktop editing. Numeric inputs remain available for precise editing and keyboard use. Overlapping rectangles reflect the saved geometry; the selected widget is drawn above the others.
- With CPU/RAM and a clock in Desktop mode, click through each widget onto the desktop repeatedly, switch foreground applications and repeat Win+D. A failed promotion on a healthy non-topmost window must defer/retry at five-second intervals after three immediate attempts, not destroy the widget. Retry resets on a healthy state or foreground transition. A failed demotion remains fail-closed. Check native window-label logs and any widget-ID promotion deferred/recovered messages; use Reload to see a current runtime warning without changing the saved layout.
- Repeat direct edit save/cancel/settings close, check click-through and quit. Test Background, Normal and Always on top for regressions. No change to saved schema or capabilities.

## Settings WebView release (0.2.1)

The PR #13 overview and click-through recovery checks passed 13/13 in the maintainer's report. This follow-up changes only settings lifetime, adds the benchmark script, and applies the remaining reported rustfmt correction.

1. Launch with no widgets and the experimental preview disabled. Close settings with X. Confirm the Aether process and tray remain present even with zero windows. Reopen from the tray via left click and the Settings menu; verify native commands work and no duplicate settings windows appear.
2. Change theme/language, close and reopen. Verify saved preferences persist. Create an unsaved widget draft, close and reopen: only the saved layout should be loaded. Minimize and reopen without closing; the existing window should be reused.
3. Enable a clock/CPU/RAM, close settings, verify clocks and metrics continue and Win+D/click-through work. Open settings, start direct desktop editing, move a widget and close settings: cancel the session, restore the saved positions and click-through, then reopen. Repeat save-and-exit, cancel and Quit during close.
4. Rapidly close and reopen several times, including a second launch of the executable while settings are closed. Verify one process/one settings window, no deadlocks or class-unregister failure, and tray Quit with settings open, closed, with widgets and without widgets. Check the terminal for `settings WebView released` or explicit close/reopen errors. No automatic host restart should occur.
5. Follow [benchmarks/README.md](../benchmarks/README.md) for release process-tree measurements. First test a short run, then collect identical open/closed scenarios on 0.2.0 and 0.2.1. Review missing sample counts and attribution limitations before comparing.

Settings recreation resets window size/position and unsaved UI state. Saved widget configuration and theme/language must persist. Actual memory release is not guaranteed until measured.

## Grouped widget surface acceptance

1. Configure six widgets using the same mode on one display, close settings and verify all remain visible with independent styles, clock locale/seconds and CPU/RAM cadence. The settings snapshot should show fewer surfaces than enabled widgets when bounds fit. Check transparent gaps and widget pixels are click-through, no focus loss, repeated Win+D, foreground changes, Wallpaper Engine, Explorer restart and multi-display DPI.
2. Split across displays/modes; verify no cross-mode grouping, Normal stays individual and distant widgets exceeding the area budget split. Overlap within a group uses ascending widget ID paint order. Check positions against the overview, including negative monitor coordinates and missing-display fallback.
3. Add/remove/disable/change one member; unchanged surfaces stay live, changed groups may reset history. Test graph/ring/bar, per-widget refresh settings and stale values. Enter direct editing: each enabled widget is its own temporary window. Move/resize across monitors, save/cancel, close settings mid-edit, repeat and Quit. Ensure no orphan surfaces and restored click-through. Relaunch with saved layout.
4. Run matched individual/grouped release benchmarks per benchmarks/README.md. Keep six-widget cap; verify zero-window tray case remains at one host process. Actual memory and GPU improvement must be measured.

## Foreground event and diagnostic acceptance

- With clocks/CPU/RAM in Desktop mode, click through tiles and gaps, switch applications rapidly, repeat Win+D and test Explorer restart. Check no permanent disappearance, unintended topmost windows or focus theft. Repeat preview Desktop mode independently, then both preview and widgets. Verify other modes, direct edit save/cancel/close, shutdown, zero-widget tray survival, restart and sleep/resume. The hook has a periodic fallback; actual visual transition may still be delayed.
- Launch with AETHER_BENCHMARK=1. Run the sampler with zero widgets and closed settings; it should verify zero native surfaces. Run with six widgets declared while only zero are enabled; it must reject. Repeat with incorrect renderer or settings state; it must reject. Enable six, confirm the visible tiles and metrics, record matched individual/grouped tests and identical layout fingerprints. Change the layout or open settings during measurement: the run should reject when the next observed state changes. Check optional GPU counters; unavailable is null. Verify restore timing and that Quit deletes the status file; normal launches do not create it. Repeat with diagnostics off to measure ordinary idle. Older builds require -AllowUnverified.

## Twenty-widget capacity acceptance

- Save and restore a 20-widget layout; disabled widgets count toward the configured limit. Ensure creation/duplication stops at 20 and native validation rejects 21; preserve older six-widget layouts and 64 KiB file cap. Back up the layout before downgrading.
- Add default clocks/CPU/RAM and duplicate repeatedly. Check bounded non-overlap placement where space exists, filters by kind/status and name/ID/screen, select from list/overview, bulk enable/disable (requires save), configured/draft/native/surface counters and reload. Existing positions must not be reflowed; crowded screens may overlap.
- Test 6, 10, 15 and 20 enabled widgets in compatible grouped mode; verify actual native counts, visible content, distinct appearance, 1/2/5 s metric cadence, second/minute clocks, stale data, history graph and ring/bar, Win+D, click-through, and multi-screen/mode placement. Test sparse surfaces and mixed DPI. Edit/save/cancel/close settings with all 20 enabled, then quit/relaunch; watch temporary independent-window resource peaks and errors. Repeat with individual mode as a stress test only if machine resources permit.
- Run verified benchmarks with the same settings state and diagnostics for 6/10/15/20; collect actual surface counts, layout fingerprint, RAM, CPU and GPU. Compare repeat runs, not assumed linear scaling. No 20-widget performance result is claimed yet.

## Names and edge presets acceptance

- Rename clock/CPU/RAM independently of kind, search by custom name and original type/ID, inspect the overview, duplicate and clear a name, save/restart. Legacy files omit names; validate length and reject control characters natively. Verify name-only changes keep healthy native surface labels and current history. Back up named layouts before downgrading.
- Arrange one screen on each of the four edges. Verify sizes, IDs, names, type, enabled flags and saved screen unchanged. Check wrapping, variable dimensions, disabled tiles and negative-monitor coordinate offsets. Filters must not change preset scope. Try all connected displays, then a crowded layout and missing saved display; failure must leave the draft untouched. Undo immediately after a successful preset, and ensure subsequent edits prevent stale undo. Verify desktop positions change only after Save and apply, persist after restart and maintain click-through/focus behavior.

## GPU and thermal widgets (0.2.2)

PR #18 received a positive maintainer spot-check; exhaustive name/preset acceptance was not reported. The v0.2.1 reference remains PR #17's verified scaling measurements. Start 0.2.2 with GPU and temperature widgets; CPU package temperature is deferred rather than mislabeled.

- Add GPU and temperature (GPU source and Windows thermal-zone source) with graph/ring/bar, FR/EN and 1/2/5 s cadence. Verify distinct units, unavailable and partial readings, names, layout, grouping, direct editing, persistence and cleanup. Compare busy-engine usage and memory with Task Manager during an ordinary graphics workload; compare temperature/memory clock with an existing trusted hardware monitor. On multi-GPU systems the busiest engine and temperature/clock maxima may be from different devices. No GPU memory-capacity or CPU-package claim.
- Test absent GPU/thermal counters, unavailable sensors, sleep/resume, repeated enable/disable and edit/reconcile. No hardware collector when only clock/CPU/RAM remain. A slow provider must not block focus handling. Record manual Windows observations before claiming support.
- Run matched grouped-closed benchmarks with and without new hardware widgets. Record widget mix, refresh intervals, observed surfaces, fingerprints and resource/power overhead. Do not compare unlike layouts as causal evidence. Keep the original performance targets and twenty-widget cap.

## Network and storage widgets (0.2.2)

- Add a network widget, choose Detect / refresh devices and select Ethernet or Wi-Fi explicitly; test auto, two interfaces, unplug/reconnect and reselect. Compare download/upload rates with Task Manager for the same interface and convert bit/s to byte/s as needed. Verify idle 0 versus missing data, two graph lines, link utilization in ring/bar, and 1/2/5 s display cadence.
- Add storage widgets for two fixed volumes if available; check used/free/total against Explorer (quota caveat), capacity/activity modes, read/write and logical volume busy time against PerfMon during an ordinary file copy. Missing disk counters must preserve capacity, unavailable volume must not silently switch. Test no arbitrary paths/remote shares and persisted choices.
- Check all old widgets, FR/EN, name/filter, presets, edit/Win+D, restart, disabling the last I/O widget and repeated reconfiguration. Confirm single I/O worker and no worker without demand. For the first I/O benchmark, use six grouped closed widgets including network and storage, record mix/intervals/actual surface count in Notes, and compare a matching control. Return JSON only unless errors occur.

## Routing-aware auto selection and combined storage

Re-test failed PR #21 auto selection on laptop and desktop. After Detect / refresh devices, confirm the automatic choice against the explicitly selected active adapter; compare receive/send rates and test connection changes. Route lookup is local-only, IPv4 then IPv6; when ambiguous without a usable route, manual selection is required. Test combined compact and expanded views, independent capacity and activity readings, graph/ring/bar in expanded, missing activity, old capacity/activity views, size presets, overlap/reposition, save/restart and edit/focus behavior. Preserve PR #21 benchmark as separate laptop reference; do not compare directly with desktop results. No full benchmark required solely for the presentation change; repeat mixed scenario if regressions are observed.

## Media widgets (0.2.2)

PR #22 targeted acceptance: nine passed, one not tested (network switch unavailable on the maintainer's single-connection test configuration). See ADR 0016.

1. Start playback in Spotify or a browser, add and save a media widget, and check metadata, artwork, source and timeline. Refresh media applications after saving; choose automatic and an explicit application. With two applications, verify switching and no unintended fallback for a missing selection. Unsupported art/timeline is shown as unavailable.
2. Test compact/expanded, FR/EN, rename, presets, persistence and no active session. Enable interactive controls explicitly, check play/pause, previous/next and seek where supported; verify disabled capabilities and changed-track seek rejection. Test a passive tile and an interactive tile together with system widgets; verify only the opted-in rectangle intercepts clicks. Check focus, Win+D, edit (no playback commands), disable and tray quit. No persistent media history.
3. For a verified mixed benchmark use eight widgets, one of each kind, media controls disabled, settings closed and grouped renderer. Keep an ordinary track playing and record app type, cadence and number of surfaces (no song names). The existing benchmark intentionally rejects interactive layouts because not every active widget is click-through. Test interactive mode separately; do not bypass verification and call it comparable. Compare on the same machine and equivalent layout before attributing overhead.

## Media responsiveness follow-up

PR #23: 17 checks passed, previous/next N/A, timeline steps and slow seek/track changes reported. Record new native snapshot delivery and local timeline projection in ADR 0018. Re-test a playing track for smooth second-by-second time display and progress, pause/resume, seek forward/back (including drag), track changes when supported, provider refusal, rapid switching during seek, disable and quit. Report approximate click-to-observed-update latency and player if noticeable; no full benchmark required to check functional behavior, but repeat the verified ten-widget passive-media scenario on the same laptop to check the new presentation cadence. Prior benchmark is documented separately.

### Media layout polish

PR #24: all 11 targeted responsiveness checks passed; maintainer reports visual content jumps during commands and missing timeline before interaction in compact mode. Test the permanent progress track in passive and interactive modes, before hover/focus/click, at both preset sizes. Check pause/resume, seek, track change, pending/refused actions, unsupported seek and unknown duration (empty track, unknown time), long/empty metadata and small manual resize. Confirm unaffected widgets, click-through and edit behavior. No benchmark needed solely for this presentation change unless a regression is observed.


### Advanced sensor feasibility

PR #25 layout acceptance: seven of seven checks passed, further optimization deferred. The optional advanced hardware provider is a separate research task, not part of the native widget engine or a prerequisite for the Dock. See ADR 0019 and [manual probe instructions](../tools/hardware-probe/README.md). Run first on an approved personal Windows machine as a standard user. Use .NET 10, restore the committed NuGet lockfile in locked mode, build and run the pure self-test before opening the hardware provider. Do not install a driver or elevate merely for the probe. Record missing/available CPU/GPU temperature, clock, power and other requested values, then compare with a trusted monitor on the same hardware. Optional storage/motherboard groups require explicit flags. No new runtime dependencies or Windows shell changes.

## Widget milestone closeout

PR #26: maintainer restore/build and nine-check self-test passed; two standard-user probe snapshots contained 52 readings each. CPU data unusable, GPU readings plausible but unverified; advanced provider deferred (ADR 0019). The generated .NET 10 lockfile is committed. Aether runtime remains independent of .NET. PR #25's seven layout checks passed and further optimization is deferred. See [changelog](../CHANGELOG.md) for the actual acceptance scope and open release gates.

The closeout fixes the previously reported Clippy manual_range_patterns error in JPEG marker detection without changing accepted markers. Re-run the full Windows CI and perform a smoke test before treating the closeout commit as green. Do not mark the milestone as a public release or tag it automatically. For the dock implementation, use [ADR 0020](adr/0020-independent-dock.md); keep launcher permissions bounded and native taskbar unchanged.
