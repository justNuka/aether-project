import { describe, expect, it } from "vitest";
import type { MonitorInfo, WidgetConfig } from "./native";
import { createClock, createWidget, fitWidget, nextWidgetId, overviewBounds, resolveWidgetMonitor, maxWidgets, placeNewWidget } from "./widget-layout";

const monitor: MonitorInfo = {
  device: "display", primary: true,
  bounds: { x: -1920, y: 0, width: 1920, height: 1080 },
  workArea: { x: -1920, y: 0, width: 1000, height: 600 },
  dpiX: 96, dpiY: 96,
};

describe("widget layout", () => {
  it("uses coordinates relative to a monitor", () => {
    const clock = createClock(1, monitor, "fr");
    expect(clock.x).toBe(676);
    expect(clock.y).toBe(24);
    expect(clock.locale).toBe("fr");
  });
  it("clamps a move and resize inside the work area", () => {
    const widget = createClock(1, monitor, "en");
    const fitted = fitWidget({ ...widget, x: 9999, y: -10, width: 2000 }, monitor);
    expect(fitted.width).toBe(1000);
    expect(fitted.x).toBe(0);
    expect(fitted.y).toBe(0);
  });
  it("creates distinct metric defaults", () => {
    expect(createWidget(1, monitor, "fr", "cpu").metricStyle).toBe("graph");
    expect(createWidget(2, monitor, "fr", "ram").metricStyle).toBe("ring");
  });
  it("finds an unused bounded identifier", () => {
    expect(nextWidgetId([createClock(1, monitor, "fr"), createClock(3, monitor, "fr")])).toBe(2);
  });
});

describe("multi-screen overview", () => {
  it("preserves relative physical coordinates for a screen left of the primary", () => {
    const primary = { ...monitor, device: "primary", primary: true, bounds: { x: 0, y: 0, width: 2560, height: 1440 } };
    const secondary = { ...monitor, primary: false, bounds: { x: -1920, y: 200, width: 1920, height: 1080 } };
    expect(overviewBounds([secondary, primary])).toEqual({ x: -1920, y: 0, width: 4480, height: 1440 });
    expect(resolveWidgetMonitor(createClock(1, secondary, "en"), [secondary, primary])?.device).toBe(secondary.device);
    expect(resolveWidgetMonitor({ ...createClock(1, secondary, "en"), monitor: "missing" }, [secondary, primary])?.device).toBe("primary");
    expect(overviewBounds([])).toBeNull();
  });
});

describe("widget capacity", () => {
  it("finds twenty non-overlapping default slots on a large work area", () => {
    const large = { ...monitor, workArea: { x: -1920, y: 0, width: 1920, height: 1080 } };
    const widgets: WidgetConfig[] = [];
    for (let id = 1; id <= maxWidgets; id++) {
      const next = placeNewWidget(createClock(id, large, "fr"), large, widgets, [large]);
      expect(widgets.every((item) => next.x >= item.x + item.width || next.x + next.width <= item.x
        || next.y >= item.y + item.height || next.y + next.height <= item.y)).toBe(true);
      widgets.push(next);
    }
    expect(widgets).toHaveLength(20);
    expect(nextWidgetId(widgets)).toBe(21);
  });
  it("keeps valid geometry when no free slot exists", () => {
    const small = { ...monitor, workArea: { x: 0, y: 0, width: 300, height: 150 } };
    const first = createClock(1, small, "fr");
    const next = placeNewWidget(createClock(2, small, "fr"), small, [first], [small]);
    expect([next.x, next.y, next.width, next.height]).toEqual([0, 0, 300, 150]);
  });
});
