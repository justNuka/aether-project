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
    color: kind === "ram" ? "blue" : "violet", locale, hour24: true, seconds: false, date: true,
    refreshSeconds: 1, metricStyle: kind === "ram" ? "ring" : "graph",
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
