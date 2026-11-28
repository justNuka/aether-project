# Product vision

Aether Project is the ecosystem; Aether Desktop is its first product. The first target is Windows desktop customization for users who want control over appearance and functionality without replacing their operating system.

## Principles and implications

| Principle | Engineering implication |
| --- | --- |
| Open-source intent | Public decisions, auditable code, documented contribution rules; license pending |
| Modular-first | Explicit lifecycle per feature; disabled modules have no workers or windows |
| Local-first | No required account, remote backend or internet for core functionality |
| Performance-first | Event-driven native integration, measured budgets, adaptive refresh |
| Privacy-first | No default telemetry; opt-in sensitive integrations; no sensitive logs |
| Non-intrusive | Keep Explorer, prefer documented APIs, recover native state after failure |
| Customization-first | Reusable themes and layouts, per-monitor configuration, accessibility |

## Initial scope

Start with a settings window, tray lifecycle, read-only system integration and a single desktop surface. Widgets, dock, icon layout and dynamic information surfaces follow after their foundations have been validated. Ship small vertical slices rather than a broad unfinished feature set.

## Non-goals

- Replacing Explorer as the Windows shell, patching system binaries, kernel drivers, or modifying games.
- Requiring an online account, external service or paid subscription for basic features.
- Building Studio, Hub, CLI, marketplace or a cross-platform abstraction before there is demonstrated demand.
- Claiming performance or Windows compatibility without evidence.

Potential future products: Aether Studio (visual editor), Aether SDK (extension contracts), Aether Hub (community catalog), Aether CLI (automation). These are possibilities, not commitments.
