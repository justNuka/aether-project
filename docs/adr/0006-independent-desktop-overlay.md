# ADR 0006 — Independent desktop overlay

Status: Proposed; Windows acceptance testing pending.

The 0.1.1 desktop-hosted WebView preview was never visible in a real Windows session, even after Wallpaper Engine was fully exited. HWND parenting and native visibility were not sufficient to establish composition. The independent Background, Normal and Always on top modes worked; tray shutdown was functional.

Use independent top-level windows for every preview mode. Desktop shares the verified bottommost path with Background, with a best-effort shell foreground transition signal to restore Z-order on return to the desktop. Query the foreground HWND and shell process/class; never activate the preview or change any Explorer-owned window. Restore minimized/hidden previews at the existing bounded one-second cadence and do not repeatedly reorder healthy windows. Remove the experimental SetParent implementation from active code. A separate native renderer or shell-hosted surface may be researched later if overlay behavior proves insufficient.

This is deliberately not a true shell child layer. Attachment must read No; Win+D behavior and Wallpaper Engine coexistence remain to be validated. No new dependencies or persisted shell state.
