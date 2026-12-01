# ADR 0020 — Independent custom dock, first implementation slice

Status: First launcher implementation in development; Windows acceptance pending.

## Goal

Aether 0.3.0 adds a customizable dock alongside Windows' native taskbar. Reuse the established Rust host, tray lifecycle, monitor inventory, validated per-user configuration and scoped Tauri capabilities. Do not replace Explorer or the taskbar, mutate shell registry settings, reserve screen space or inject into Explorer in the initial slice.

## Proposed first slice: launcher

- Disabled by default; explicit enable/save in settings. One independent, bounded interactive Aether-owned surface on a selected monitor, bottom-center of the usable work area by default. Keep the native taskbar visible and accessible. Surface dimensions and position clamp to the effective monitor, respecting negative coordinates and DPI. No broad transparent click-catching desktop surface.
- One local versioned dock configuration, separate from widgets. Bounded launcher list, stable local item IDs, labels, order, appearance and display target. Settings edits are draft until explicit save. Existing widget configuration is not migrated.
- Start with a narrow native allowlist of built-in launch targets (for example Explorer and Settings using reviewed fixed OS actions). Expand to explicitly selected installed-app shortcuts in a subsequent slice after Shell link/path/URI validation and icon provenance review. Do not expose a generic executable path, command line, shell interpreter, arbitrary URI or arguments to renderer IPC. Each launch is user initiated; validate caller label, live surface and configured item ID in Rust. No auto-launch on restore and no default elevation.
- Reuse local frontend styles, offline assets and settings localization. Start with one dock surface only while enabled; no extra worker or window when disabled. Independent window teardown on disable and explicit quit; keep settings closure independent. No second application/process or speculative crate.
- Visible keyboard focus and accessible buttons are required; exact nonactivation, focus, z-order and fullscreen behavior must be validated on Windows. Do not claim that a normal WebView window has native taskbar semantics. Prefer the least intrusive mode; defer always-on-top, edge reveal, screen reservation and native taskbar hiding until reviewed.

## Follow-on slices

1. Installed-app catalog, pin/unpin/reorder, bounded local icon retrieval and explicit launch target validation.
2. Read-only running-window inventory (documented EnumWindows/DWM filtering) and event-driven updates with bounded fallback. Filter Aether windows, invalid/stale HWNDs and unsuitable windows. Keep window titles transient and out of logs/exports.
3. Activation/minimize and running indicators. Revalidate HWND identity before action; respect Windows foreground restrictions, never inject or circumvent them.
4. Visual customization, optional auto-hide and multi-monitor behavior. Explicit fullscreen suppression; no persistent shell mutation.
5. Optional AppBar space reservation is a separate proposal requiring registration/cleanup, crash/Explorer recovery and independent acceptance. Taskbar replacement remains out of scope until the shell safety ADR is satisfied.

## First-slice acceptance

Test enable/save/restart, disable, tray quit, settings close/reopen, standard-user launch of allowed items, invalid item/caller rejection, native taskbar accessibility, widget coexistence, monitor clamping, negative coordinates, DPI, Explorer restart, focus/Win+D/fullscreen and forced process exit. Do not call unsupported cases passed. Use a matched release baseline on the same machine with dock disabled/enabled, settings closed and fixed widget layout. Extend benchmark verification for dock identity, presence and interaction before treating dock scenarios as verified; existing click-through widget benchmark alone is insufficient. Preserve the 20 MiB native, 100 MiB combined and 0.5% mean CPU targets, measure rather than promise.

The first implementation uses two enum-backed stable item IDs, localized fixed labels, separate versioned JSON, selectable display, opacity and one generation-labeled WebView. The Windows adapter exposes only fixed Explorer and Settings actions through ShellExecuteW. No arbitrary command/path/URI, taskbar mutation, elevation, polling or additional runtime dependency. Native window presence, focus, fullscreen behavior and resource budgets require Windows verification. Version metadata is bumped to the 0.3.0 development milestone.
