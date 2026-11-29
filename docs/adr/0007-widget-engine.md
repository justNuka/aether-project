# ADR 0007 — Local widget engine, first vertical slice

Status: Proposed; Windows validation and measurement pending.

## Decision

Use a versioned local JSON layout managed by the Rust host. Each built-in widget has a stable positive ID, type, enabled state, monitor device ID, physical-pixel work-area-relative position and size, display mode, opacity and validated type-specific options. Only the settings window may read or replace this layout. Limit the initial catalog to clocks, with at most six instances. Render each instance in a separate small independent WebView2 window with no IPC capability, using local bundled assets and serialized, validated configuration. Reuse the desktop overlay's non-activating native presentation logic, avoiding a permanent bottom flag for adaptive Desktop mode.

The settings editor offers mouse drag/resize on a screen diagram and accessible numeric controls. Edits are drafts until Save and apply. Persist before reconciling changed windows; unchanged widgets keep their window. Missing screens fall back to the primary work area with clamped placement without rewriting the saved monitor. Startup restores explicitly enabled widgets. Corrupt/unsupported layouts are not overwritten automatically. Tray Quit invalidates the widget worker and destroys windows before application exit.

## Tradeoffs

Per-widget WebView2 is a measurement-driven prototype, not a claim of scalability. One bounded worker checks active widgets at 250 ms, with no worker when none run. The clock refreshes at minute boundaries by default (seconds opt-in). Native widgets do not receive arbitrary code or paths, and no remote content is loaded. Direct desktop editing, grouped surfaces, CPU/RAM, live monitor topology subscriptions and event-driven foreground notifications remain follow-ups. Monitor fallback is recalculated on Save and apply. Automatic recovery is bounded and failed windows are reported rather than repeatedly recreated. The adaptive mode still has global-focus and brief transition limitations. No Explorer parenting, taskbar replacement or shell mutation.
