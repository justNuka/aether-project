# Roadmap

Development milestones; not public release promises or delivery dates. Each milestone must be testable and leave Windows in a safe state.

| Milestone | State | Scope / remaining gates |
| --- | --- | --- |
| 0.0.1 Foundation | Prototype implemented | Workspace, settings, documentation and CI. License decision still pending. |
| 0.1.x Desktop engine | Prototype implemented | Tray, monitor enumeration, independent overlay; broader topology, sleep and crash acceptance pending. |
| 0.2.0 Widgets | Implemented | Persistent layouts, clock/CPU/RAM, direct editing. |
| 0.2.1 Performance | Implemented and measured | Grouped rendering, settings lifetime, verified benchmarks, 20 configured widgets. Aggregate budget exceptions documented. |
| 0.2.2 Widget expansion | Feature scope closed | Eight native widget kinds, storage layouts, media controls, reported targeted acceptance. CI closeout and compatibility gates remain. Advanced provider deferred per ADR 0019. |
| 0.3.0 Dock | In development | Independent opt-in launcher, window inventory and activation; optional reserved area only after separate review. |
| 0.4.0 Desktop icons | Planned | Import shortcuts, custom layout, virtual folders. No default file moves/deletions. |
| 0.5.0 Dynamic surface | Planned | Media reuse, volume and permissioned notifications; accessibility, fullscreen and privacy. |
| 0.6.0 Themes/profiles | Planned | Local data-only themes, per-monitor layouts, safe import/export. |
| 0.7.0 Extensions | Planned | Reviewed permission model before executable extensions. |
| 1.0.0 Stable | Planned | Support matrix, signed installer/update strategy, recovery and uninstall. |

## Next concrete steps

1. The 0.2.2 closeout PR CI passed (run 46534623626); retain the documented performance budgets and test limitations. No public release until license and distribution decisions are made.
2. Validate the first independently disableable launcher slice as proposed in [ADR 0020](adr/0020-independent-dock.md). Native taskbar remains intact.
3. Add running-window inventory and activation after the launcher lifecycle is accepted; validate multiple displays and fullscreen separately.
4. Address deferred optimization and advanced hardware provider only with a measured benefit and reviewed safety/permission design.

See [changelog](../CHANGELOG.md) for completed development scope. Revisit milestones after technical spikes; create independently testable work.
