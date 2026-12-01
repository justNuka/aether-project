import type { MonitorInfo, WidgetConfig, WidgetKind } from "./native";

export const maxWidgets = 20;

function clamp(value: number, min: number, max: number) {
  return Math.max(min, Math.min(max, Math.round(value)));
}

export function fitWidget(widget: WidgetConfig, monitor: MonitorInfo): WidgetConfig {
  const area = monitor.workArea;
  // Keep the persisted minimum valid even on an unusually small display.
  // The native host clamps the actual window to the available work area.
  const width = clamp(widget.width, 160, Math.max(160, Math.min(1600, area.width)));
  const height = clamp(widget.height, 80, Math.max(80, Math.min(900, area.height)));
  return {
    ...widget,
    width,
    height,
    x: clamp(widget.x, 0, Math.max(0, Math.min(32768, area.width - width))),
    y: clamp(widget.y, 0, Math.max(0, Math.min(32768, area.height - height))),
  };
}

export function createWidget(id: number, monitor: MonitorInfo, locale: "en" | "fr", kind: WidgetKind): WidgetConfig {
  return fitWidget({
    id, kind, enabled: true, monitor: monitor.device,
    x: Math.max(0, monitor.workArea.width - 324), y: 24,
    width: 300, height: 150, mode: "desktop", opacity: 85,
    color: kind === "ram" || kind === "network" ? "blue" : kind === "gpu" || kind === "storage" ? "green" : kind === "temperature" || kind === "sensor" ? "neutral" : "violet", locale, hour24: true, seconds: false, date: true,
    refreshSeconds: kind === "sensor" ? 2 : 1, metricStyle: kind === "ram" ? "ring" : "graph",
    ...(kind === "storage" ? { storageView: "combined" as const, storageDensity: "compact" as const, width: 300, height: 128 } : {}),
    ...(kind === "media" ? { mediaDensity: "compact" as const, width: 360, height: 144 } : {}),
  }, monitor);
}

export function createClock(id: number, monitor: MonitorInfo, locale: "en" | "fr"): WidgetConfig {
  return createWidget(id, monitor, locale, "clock");
}

export function nextWidgetId(widgets: WidgetConfig[]) {
  let id = 1;
  while (widgets.some((widget) => widget.id === id)) id++;
  return id;
}

export function resolveWidgetMonitor(widget: WidgetConfig, monitors: MonitorInfo[]): MonitorInfo | undefined {
  return monitors.find((monitor) => monitor.device === widget.monitor)
    ?? monitors.find((monitor) => monitor.primary)
    ?? monitors[0];
}

export function overviewBounds(monitors: MonitorInfo[]) {
  if (!monitors.length) return null;
  const x = Math.min(...monitors.map((monitor) => monitor.bounds.x));
  const y = Math.min(...monitors.map((monitor) => monitor.bounds.y));
  const right = Math.max(...monitors.map((monitor) => monitor.bounds.x + monitor.bounds.width));
  const bottom = Math.max(...monitors.map((monitor) => monitor.bounds.y + monitor.bounds.height));
  return { x, y, width: Math.max(1, right - x), height: Math.max(1, bottom - y) };
}

// Try a compact grid before overlapping an existing widget. The monitor's
// work area and physical coordinates match the host placement contract.
export function placeNewWidget(widget: WidgetConfig, monitor: MonitorInfo, widgets: WidgetConfig[], monitors: MonitorInfo[]): WidgetConfig {
  const preferred = fitWidget(widget, monitor);
  const area = monitor.workArea;
  const occupied = widgets.filter((item) => item.enabled && resolveWidgetMonitor(item, monitors)?.device === monitor.device)
    .map((item) => fitWidget(item, monitor));
  const fits = (candidate: WidgetConfig) => !occupied.some((item) =>
    candidate.x < item.x + item.width && candidate.x + candidate.width > item.x
    && candidate.y < item.y + item.height && candidate.y + candidate.height > item.y);
  if (fits(preferred)) return preferred;
  const stepX = preferred.width + 12;
  const stepY = preferred.height + 12;
  const maxX = Math.max(0, Math.min(32768, area.width - preferred.width));
  const maxY = Math.max(0, Math.min(32768, area.height - preferred.height));
  // Bounded by the supported widget count, even on extreme virtual displays.
  const columns = Math.min(maxWidgets + 1, Math.floor(maxX / stepX) + 1);
  const rows = Math.min(maxWidgets + 1, Math.floor(maxY / stepY) + 1);
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const candidate = { ...preferred, x: maxX - column * stepX, y: row * stepY };
      if (fits(candidate)) return candidate;
    }
  }
  // A small or crowded display may have no free rectangle at the saved size.
  // Preserve dimensions and leave manual positioning available.
  return preferred;
}


export const layoutPresets = ["left", "right", "top", "bottom"] as const;
export type LayoutPreset = (typeof layoutPresets)[number];

export function widgetLabel(widget: WidgetConfig, kindLabel: string): string {
  const name = widget.name?.trim();
  return name ? `${name} · ${kindLabel} #${widget.id}` : `${kindLabel} #${widget.id}`;
}

export function normalizeWidgetName(widget: WidgetConfig): WidgetConfig {
  const { name, ...rest } = widget;
  const trimmed = name?.trim();
  return trimmed ? { ...rest, name: trimmed } : rest;
}

type PresetResult =
  | { ok: true; widgets: WidgetConfig[] }
  | { ok: false; reason: "space" | "missingMonitor" | "noWidgets" };

// Pack in stable ID order, along the selected edge first, wrapping inward
// into columns/rows as needed. Work-area-relative physical pixel coordinates.
// A failed attempt is atomic: never shrink widgets or create overlaps.
function packEdge(widgets: WidgetConfig[], monitor: MonitorInfo, preset: LayoutPreset, gap: number): WidgetConfig[] | null {
  const { width, height } = monitor.workArea;
  const vertical = preset === "left" || preset === "right";
  const reverse = preset === "right" || preset === "bottom";
  const alongLimit = vertical ? height : width;
  const inwardLimit = vertical ? width : height;
  let along = gap;
  let inward = gap;
  let shelf = 0;
  const placed: WidgetConfig[] = [];
  for (const widget of [...widgets].sort((a, b) => a.id - b.id)) {
    const length = vertical ? widget.height : widget.width;
    const depth = vertical ? widget.width : widget.height;
    if (length + 2 * gap > alongLimit || depth + 2 * gap > inwardLimit) return null;
    if (along + length + gap > alongLimit) {
      along = gap;
      inward += shelf + gap;
      shelf = 0;
    }
    if (inward + depth + gap > inwardLimit) return null;
    const cross = reverse ? inwardLimit - inward - depth : inward;
    const x = vertical ? cross : along;
    const y = vertical ? along : cross;
    if (x > 32768 || y > 32768) return null;
    placed.push({ ...widget, x, y });
    along += length + gap;
    shelf = Math.max(shelf, depth);
  }
  return placed;
}

// null target applies to each connected screen separately. All configured
// widgets on the target (including disabled ones) participate. Missing saved
// screens are never silently reassigned or moved while using a fallback.
export function applyLayoutPreset(widgets: WidgetConfig[], monitors: MonitorInfo[], target: string | null, preset: LayoutPreset): PresetResult {
  const screens = monitors.filter((monitor) => target === null || monitor.device === target);
  if (screens.length === 0) return { ok: false, reason: "missingMonitor" };
  const replacements = new Map<number, WidgetConfig>();
  for (const screen of screens) {
    const group = widgets.filter((widget) => resolveWidgetMonitor(widget, monitors)?.device === screen.device);
    if (group.some((widget) => widget.monitor !== screen.device)) return { ok: false, reason: "missingMonitor" };
    if (!group.length) continue;
    const packed = packEdge(group, screen, preset, 12) ?? packEdge(group, screen, preset, 0);
    if (!packed) return { ok: false, reason: "space" };
    for (const widget of packed) replacements.set(widget.id, widget);
  }
  if (!replacements.size) return { ok: false, reason: "noWidgets" };
  return { ok: true, widgets: widgets.map((widget) => replacements.get(widget.id) ?? widget) };
}


// A presentation preset changes the selected storage tile only. Manual
// resize and placement remain available; use the existing work-area clamp.
export function storageSizePreset(widget: WidgetConfig, monitor: MonitorInfo, density: "compact" | "expanded"): WidgetConfig {
  if (widget.kind !== "storage") return widget;
  const [width, height] = density === "compact" ? [300, 128] : [400, 220];
  return fitWidget({ ...widget, storageDensity: density, width, height }, monitor);
}


export function mediaSizePreset(widget: WidgetConfig, monitor: MonitorInfo, density: "compact" | "expanded"): WidgetConfig {
  if (widget.kind !== "media") return widget;
  const [width, height] = density === "compact" ? [360, 144] : [440, 240];
  return fitWidget({ ...widget, mediaDensity: density, width, height }, monitor);
}
