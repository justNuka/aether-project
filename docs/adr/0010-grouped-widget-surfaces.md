# ADR 0010 — Bounded grouped widget surfaces

Status: Proposed; Windows acceptance and comparable benchmarks pending.

## Context

The 0.2.1 release benchmark at commit 19cdca939ede04fbec88dfe53978bb84c5d41218 measured 147.186 MiB aggregate private working set with six widgets and closed settings, 233.721 MiB with settings open, and 4.806 MiB with no widgets/windows. The host is already small; WebView2 is the main attributable memory cost.

## Decision

Plan normal runtime surfaces from enabled, resolved widget placements. Pack compatible widgets on the same effective monitor and display mode in ascending widget ID order, using the smallest axis-aligned bounding rectangle for each group. Limit a grouped rectangle to 4096 pixels per axis and 4,194,304 physical pixels in area; split into additional surfaces rather than allocate unbounded transparent textures. Keep Normal mode independent because individual windows can have different stacking relative to applications. Desktop, Background and Always on top may be grouped separately. Within a group, overlapping tiles paint in ascending ID order (higher ID on top). Z-order between distinct groups remains native. This can differ from the previous independent-window overlap behavior.

A surface owns one WebView and one recovery budget. A member owns its saved layout, appearance, metric refresh cadence and bounded history. A single native sampler continues to collect only on demand; dispatch one numeric-only payload with due member IDs per surface. Render from a local HTML template using scoped elements and container-relative CSS units; ratios of physical bounds map to client coordinates. Individual windows use the same renderer. Do not grant normal surfaces IPC permissions. The entire surface, including transparent gaps, is click-through and non-focusable. Keep direct desktop editing as temporary single-member native windows with the existing restricted capability; restore grouped surfaces on save/cancel/close. Saved configuration schema and six-widget cap are unchanged.

A failed group is reported for all members. Do not silently create replacement windows after a failed cleanup. Preserve the bounded promotion retry and fail-closed demotion/visibility behavior at surface scope. Reconcile only changed plans. Changes to group membership/configuration may reset those members' transient histories. No new OS mutations.

Use AETHER_WIDGET_RENDERER=individual before process launch to disable grouping for troubleshooting and controlled A/B tests. Quit from tray before changing the environment; a second instance cannot change the first instance's renderer. This uses the same new rendering code with one window per widget, not a binary rollback. The settings snapshot displays requested grouping strategy, number of tracked surfaces and per-widget window label. A grouping request can still produce individual surfaces due to mode/geometry constraints.

## Validation

No guaranteed memory savings: WebView2 processes may share browser/GPU infrastructure, and large transparent rectangles can cost more compositor/GPU memory. Measure matched release scenarios and native behavior, including mixed DPI, gaps, overlap, sparse placements, all modes and repeated editing. Keep the six-widget limit until measurements support expansion. Event-driven focus and native rendering are separate experiments.
