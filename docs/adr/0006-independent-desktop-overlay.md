# ADR 0006 — Independent desktop overlay

Status: Proposed; Windows acceptance testing pending.

The 0.1.1 desktop-hosted WebView preview was never visible in a real Windows session, even after Wallpaper Engine was fully exited. HWND parenting and native visibility were not sufficient to establish composition. The independent Background, Normal and Always on top modes worked; tray shutdown was functional.

Use independent top-level windows for every preview mode. Desktop shares the verified bottommost path with Background, with a best-effort shell foreground transition signal to restore Z-order on return to the desktop. Query the foreground HWND and shell process/class; never activate the preview or change any Explorer-owned window. Restore minimized/hidden previews at the existing bounded one-second cadence and do not repeatedly reorder healthy windows. Remove the experimental SetParent implementation from active code. A separate native renderer or shell-hosted surface may be researched later if overlay behavior proves insufficient.

This is deliberately not a true shell child layer. Attachment must read No; Win+D behavior and Wallpaper Engine coexistence remain to be validated. No new dependencies or persisted shell state.

## Follow-up experiment: adaptive Z-order

Windows testing reported unchanged visible=true, minimized=false and shown=true through both Win+D transitions, while shell foreground detection correctly changed false → true → false. Actual rendering remained unreliable. Always sending HWND_BOTTOM cannot promote a preview over a desktop layer raised by Explorer. Temporarily use HWND_TOPMOST while the recognized shell desktop is foreground, then HWND_BOTTOM on application focus. No shell parenting or third-party window mutation. Check the native topmost style at 250 ms intervals only while Desktop is active, and re-evaluate shell focus on the GUI thread before applying the order. This is an experimental global focus heuristic, not a per-monitor shell layer; overlap for a short interval and DWM occlusion/cloaking remain possible. Other preview modes are unchanged. Validate real Windows behavior before declaring Win+D support.

## Acceptance of the prototype

After removing the competing permanent Tao bottom flag from Desktop mode, the tester confirmed the native topmost style follows desktop focus and the preview remains visible after the Win+D transition. All eight targeted checks passed. A short visual disappearance remains during the transition. Retain the independent adaptive overlay for the widget-engine prototype; revisit event-driven foreground notification and seamless composition separately. This does not establish universal Windows compatibility.
