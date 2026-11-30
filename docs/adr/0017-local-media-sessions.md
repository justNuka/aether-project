# ADR 0017 — Local media sessions and scoped interaction

Status: Accepted for the reported PR #23 functional test configuration, with timeline and command responsiveness follow-up pending. Previous/next was not tested. See ADR 0018.

## Native provider

Use Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager (GSMTC) via the already resolved windows 0.62.2 package. Base64 0.21.7 is also already resolved; both become direct platform dependencies, with no new dependency versions. No Spotify API, browser extension, account, network client or global key injection. Enabling a media widget is the opt-in to reading local media metadata; interactive playback is a separate explicit opt-in, off by default.

One dedicated MTA worker owns WinRT objects, polls the manager and selected sessions about every two seconds (plus provider call time), shares selected-session data across instances and stops on loss of demand/reconcile/exit. No media worker with no enabled healthy media widget. Bounded session enumeration (32), text (256 characters), command queue (4), freshness (8 seconds), and retry of unavailable managers (15 seconds). If a WinRT call blocks, it cannot be forcibly interrupted by this implementation; a process-wide guard prevents a second collector. No calls on the GUI thread or while holding the widget-state lock. No event subscription or asynchronous WinRT cancellation in this initial slice; measure before adding more complexity.

Automatic follows Windows GetCurrentSession. Explicit selection persists SourceAppUserModelId locally (max 256 UTF-16 code units, no controls, trimmed). When the current session matches the chosen app use it; otherwise select only an unambiguous exact match in a complete bounded inventory. Missing or ambiguous explicit selection is unavailable, not another app. Settings-only refresh returns application IDs and the current application, not track metadata; first save/enable a media widget to start discovery. Application IDs may be raw Windows identifiers rather than friendly product names. No stored playback history, exported media metadata, track filenames, external art URLs or logs containing titles.

Selected snapshots contain title, artist, album, app identifier, playing state and capability flags. Timeline values are relative to StartTime in milliseconds. Use a valid reported duration and seek range; estimate position using LastUpdatedTime and playback rate (1x fallback if absent), bounded to the track and a sane timestamp age. Unknown/live timelines stay unavailable. No claim that every provider has an accurate timeline.

Read thumbnails from the WinRT stream only. Accept PNG/JPEG with bounded dimensions (2048 each edge) and encoded input at most 256 KiB; unsupported, oversized, malformed or missing images use a placeholder. No image download or external URL. Read artwork on track/session change and at most every 30 seconds for an unchanged track. Cache in memory, share identical selected sessions, resend artwork on changes and periodically to recover from initial delivery loss. Render metadata via textContent and validated data URI only. No disk cache. Renderers expire stale snapshots.

## Interaction and surfaces

Passive media widgets share compatible existing click-through surfaces and have no native IPC capability. Optional interactive media widgets are isolated single-member surfaces with distinct widget-media-* labels. The entire rectangle intercepts pointer input; other widgets and gaps in their surfaces remain click-through. This avoids unreliable per-pixel hit-testing across WebView child HWNDs. Normal media windows remain nonfocusable, as before; desktop-mode mouse behavior and keyboard accessibility need real Windows testing. Edit windows use only the existing edit capability and media commands are disabled during editing. No shell mutation.

The new control_media command is permitted only for widget-media-*; Rust additionally requires a currently registered live single-member interactive surface, correct caller label, no edit/shutdown/error, and a fresh opaque media revision. No supplied target app/session ID. Re-resolve the selected session in the worker, compare it with the original session, recheck capabilities, and validate seek bounds and current track metadata. Commands are play, pause, previous, next and optional seek only. Reject stale, unsupported, ambiguous, expired or busy requests; no global fallback or repeated key events. A command reports success only if WinRT returns true. A timeout is an unknown result (an in-flight action may finish later), not an automatic retry. Queued actions expire after three seconds and are invalidated on reconcile/stop; an already issued OS operation may complete.

The compact (360x144) and expanded (440x240) presets use existing screen clamps and preserve other widget preferences; manual resizing is retained. Passive shows progress, interactive exposes buttons and a seek slider only when reported as supported. No volume control or advanced provider-specific functionality. Existing layout schema 1 defaults preserve older layouts; new kind/fields are rejected by older strict readers.

## Validation

Unit coverage for source validation, time units, artwork type/dimensions, opt-in and schema, independent surface grouping in both ID orders, and size presets. Manual checks: Spotify and browser or another GSMTC app; no session, application selection, simultaneous apps, track switches, artwork fallback, duration/progress, supported play/pause/previous/next/seek and unsupported actions, rapid switches during seek, FR/EN, compact/expanded, disable/reenable, restart, Win+D, click-through of passive/other widgets, edit and tray quit. Check that interactive media doesn't steal focus or remain topmost over apps in Desktop mode. Validate source list is only available after opt-in. The existing verified benchmark requires all active widgets to be click-through; use passive media for it. Interactive surface costs require a separate measurement contract; do not mark interactive layouts verified by bypassing that check. No local Windows build or measured compatibility/overhead claimed.

References:
- https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager
- https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession
- https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionplaybackcontrols
- https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties

## Acceptance — 2026-11-30

Maintainer reports 17 of 18 checks passed: automatic and explicit session selection, metadata, artwork, timeline, play/pause, seek, switching applications, both sizes, passive click-through, interactive controls, focus/Win+D, edit/resize, persistence, application closure and disable. Previous/next marked N/A; do not infer acceptance. Two usability issues remain: displayed timeline advances in two-second steps, and seek/track-change interaction feels slow (no measured latency supplied). See ADR 0018. Verified ten-widget passive-media laptop benchmark documented in docs/performance.md.
