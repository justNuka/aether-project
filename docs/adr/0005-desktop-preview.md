# ADR 0005 — Experimental desktop hosting

Status: Superseded by ADR 0006. The Windows acceptance test showed an invisible preview despite successful native attachment, with and without Wallpaper Engine.

## Context

The independent always-bottom preview in 0.1.0 is covered by normal windows as intended, but Win+D can hide it with other top-level windows. An actual desktop host is needed to investigate a surface that remains present when the desktop is shown.

## Decision

Expose four opt-in preview modes: desktop (experimental), background, normal and always on top. Discover an existing WorkerW or raised Progman host and validate that it belongs to the shell process. Use SetParent only for an Aether-owned HWND and only when the DPI awareness contexts match. Place the child in host client coordinates without repositioning Explorer-owned windows. Never send private messages to Explorer, inject code, change the registry, hide native icons or taskbar, or restart Explorer. Destroy and recreate the preview as an independent bottom window if attachment fails. Keep requested and effective modes distinct.

A bounded, two-second recovery check runs only when desktop mode is requested; it recreates the preview if its HWND or shell host changes. A failed rebuild stops the watcher until manual retry. No persistent configuration changes or privileged operations are required. Preview is off at startup.

## Consequences

Explorer's hierarchy is not a stable public API. Cross-process parenting remains experimental even with matched DPI contexts. Successful attachment is structural, not proof of correct composition or Win+D behavior. Validate Windows builds, monitor arrangements, mixed DPI, Explorer restart and shutdown manually. The independent fallback can still disappear on Win+D. Full widget rendering, positioning, persistence and hit testing are out of scope.
