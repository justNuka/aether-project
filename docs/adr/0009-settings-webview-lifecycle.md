# ADR 0009 — Release and recreate settings

Status: Proposed; Windows acceptance and controlled benchmarks pending.

The independent widget engine passed the targeted manual checks, with reported preliminary memory usage of about 10 MB for the host and 150–180 MB for the WebView group. Releasing the settings surface is the smallest independent performance experiment. Keep the current widget surfaces and Z-order recovery unchanged.

Close settings by intercepting the close request, hiding the window immediately, cancelling any active desktop edit in a worker, and destroying the settings WebView. A bounded close-confirmation wait checks that its label is removed. The tray and single-instance callbacks use a coalesced worker to recreate settings from the existing Tauri window configuration; creation is off the GUI thread to avoid the documented WebView2 deadlock. The label, asset origin and capability remain unchanged. Requests during close wait briefly for completion; failures are logged and can be retried from the tray. No automatic exit on the last window closing, including when no widgets are enabled. Explicit tray Quit retains the existing cleanup path and explicitly exits after cleanup.

Saved widgets and the preview remain owned by Rust. Widget changes not saved and applied, and unsaved desktop edit positions, are discarded on settings close. Theme/language remain persisted by the same WebView profile; verify recreation and persistence in Windows acceptance. Window size/position, scroll state and unsaved React state are not preserved. Minimize is not close.

Destroying a WebView does not guarantee that WebView2 browser/GPU processes exit immediately, particularly when other widgets remain. Measure private working set, private bytes and CPU before/after under equivalent release scenarios. Do not promise the memory target based on the lifetime change alone. Grouped surfaces and native rendering remain separate experiments. No new permissions, dependencies, shell changes or persisted schema.
